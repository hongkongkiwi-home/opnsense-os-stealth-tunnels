#!/usr/bin/env sh
# Deploy OPNsense Self-Service VPN plugin + Rust daemon to an OPNsense host over SSH.
# Usage: ./scripts/deploy.sh root@192.168.30.1
set -eu

HOST="${1:-root@192.168.30.1}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BIN="$REPO_ROOT/dist/selfservicevpn-daemon-freebsd-amd64"

if [ ! -f "$BIN" ]; then
    echo "FreeBSD binary not found at $BIN — attempting to build..."
    "$SCRIPT_DIR/build-freebsd.sh"
fi

echo "==> Syncing OPNsense PHP/XML/Volt plugin files to $HOST:/usr/local/ ..."
rsync -av --chmod=Du=rwx,Dg=rx,Do=rx,Fu=rw,Fg=r,Fo=r \
    "$REPO_ROOT/src/" "$HOST:/usr/local/"

echo "==> Installing executable scripts & Rust daemon binary..."
scp "$BIN" "$HOST:/usr/local/bin/selfservicevpn-daemon"
ssh "$HOST" "chmod 0755 \
    /usr/local/bin/selfservicevpn-daemon \
    /usr/local/etc/rc.syshook.d/start/90-selfservicevpn \
    /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/*.php"

echo "==> Reloading OPNsense configd, menu/ACL caches, and starting daemon..."
ssh "$HOST" "service configd restart && \
    /usr/local/opnsense/mvc/script/run_migrations.php && \
    configctl webgui restart && \
    /usr/local/etc/rc.syshook.d/start/90-selfservicevpn"

echo "==> Done! Open OPNsense GUI -> VPN -> Self-Service VPN"
