#!/usr/bin/env sh
# Deploy OPNsense Self-Service VPN plugin + Rust daemon to an OPNsense host over SSH.
# Usage: ./scripts/deploy.sh [root@192.168.30.1]
set -eu

HOST="${1:-root@192.168.30.1}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BIN="$REPO_ROOT/dist/selfservicevpn-daemon-freebsd-amd64"

if [ ! -f "$BIN" ]; then
    echo "FreeBSD binary not found at $BIN — attempting to build..."
    "$SCRIPT_DIR/build-freebsd.sh"
fi

CTL_DIR="$(mktemp -d /tmp/ssvpn-deploy.XXXXXX)"
CTL_SOCK="$CTL_DIR/ssh.sock"
SSH_OPTS="-o ControlMaster=auto -o ControlPath=$CTL_SOCK -o ControlPersist=60"
trap 'ssh -o ControlPath="$CTL_SOCK" -O exit "$HOST" >/dev/null 2>&1 || true; rm -rf "$CTL_DIR"' EXIT

echo "==> Syncing OPNsense PHP/XML/Volt/rc.d/template plugin files to $HOST:/usr/local/ ..."
COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata --uid 0 --gid 0 --uname root --gname wheel -C "$REPO_ROOT/src" -cf - etc opnsense | \
    ssh $SSH_OPTS "$HOST" "tar --no-same-owner --no-same-permissions -C /usr/local -xf -"
scp -o ControlPath="$CTL_SOCK" "$SCRIPT_DIR/install-cores.sh" "$HOST:/usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/install_cores_impl.sh"

echo "==> Installing executable scripts & Rust daemon binary..."
scp -o ControlPath="$CTL_SOCK" "$BIN" "$HOST:/usr/local/bin/selfservicevpn-daemon.new"
ssh $SSH_OPTS "$HOST" /bin/sh <<'EOF'
chown root:wheel /usr/local/etc /usr/local/opnsense/mvc/app/controllers/OPNsense /usr/local/bin/selfservicevpn-daemon.new 2>/dev/null || true
chmod 0755 \
    /usr/local/bin/selfservicevpn-daemon.new \
    /usr/local/etc/rc.d/selfservicevpn \
    /usr/local/etc/rc.syshook.d/start/90-selfservicevpn \
    /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/*
mv -f /usr/local/bin/selfservicevpn-daemon.new /usr/local/bin/selfservicevpn-daemon
EOF

echo "==> Running OPNsense plugin registration, migrations, template reload, and cache flush..."
ssh $SSH_OPTS "$HOST" /bin/sh <<'EOF'
if [ -f /usr/local/etc/rc.d/configd ]; then
    /usr/local/etc/rc.d/configd restart
fi
if [ -f /usr/local/opnsense/mvc/script/run_migrations.php ]; then
    /usr/local/opnsense/mvc/script/run_migrations.php OPNsense/SelfServiceVPN
fi
if [ -x /usr/local/sbin/configctl ]; then
    /usr/local/sbin/configctl template reload OPNsense/SelfServiceVPN >/dev/null 2>&1 || true
fi
if [ -f /usr/local/etc/rc.configure_plugins ]; then
    /usr/local/etc/rc.configure_plugins POST_INSTALL
fi
/usr/local/etc/rc.syshook.d/start/90-selfservicevpn --no-reconfigure
EOF

echo "==> Done! Open OPNsense GUI -> VPN -> Self-Service VPN"
