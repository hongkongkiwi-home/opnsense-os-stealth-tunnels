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

CTL_SOCK="/tmp/ssvpn-deploy-$$.sock"
SSH_OPTS="-o ControlMaster=auto -o ControlPath=$CTL_SOCK -o ControlPersist=60"
trap 'ssh -o ControlPath="$CTL_SOCK" -O exit "$HOST" >/dev/null 2>&1 || true; rm -f "$CTL_SOCK"' EXIT

echo "==> Syncing OPNsense PHP/XML/Volt plugin files to $HOST:/usr/local/ ..."
COPYFILE_DISABLE=1 tar -C "$REPO_ROOT/src" -cf - etc opnsense | \
    ssh $SSH_OPTS "$HOST" "tar --no-same-owner --no-same-permissions -C /usr/local -xf -"
scp -o ControlPath="$CTL_SOCK" "$SCRIPT_DIR/install-cores.sh" "$HOST:/usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/install_cores_impl.sh"

echo "==> Installing executable scripts & Rust daemon binary..."
scp -o ControlPath="$CTL_SOCK" "$BIN" "$HOST:/usr/local/bin/selfservicevpn-daemon.new"
ssh $SSH_OPTS "$HOST" "chmod 0755 \
    /usr/local/bin/selfservicevpn-daemon.new \
    /usr/local/etc/rc.d/selfservicevpn \
    /usr/local/etc/rc.syshook.d/start/90-selfservicevpn \
    /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/* && \
    mv -f /usr/local/bin/selfservicevpn-daemon.new /usr/local/bin/selfservicevpn-daemon"

echo "==> Reloading OPNsense configd, menu/ACL caches, and starting daemon..."
ssh $SSH_OPTS "$HOST" "service configd restart && \
    /usr/local/opnsense/mvc/script/run_migrations.php && \
    rm -f /var/lib/php/tmp/opnsense_menu_cache.xml /var/lib/php/tmp/opnsense_acl_cache.json /var/lib/php/tmp/mdl_cache_OPNsense_SelfServiceVPN_*.json /tmp/opnsense_menu_cache.xml /tmp/opnsense_acl_cache.json && \
    configctl webgui restart && \
    /usr/local/etc/rc.syshook.d/start/90-selfservicevpn"

echo "==> Done! Open OPNsense GUI -> VPN -> Self-Service VPN"
