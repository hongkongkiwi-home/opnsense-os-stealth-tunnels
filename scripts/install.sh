#!/bin/sh
# 1-line self-contained installer for OPNsense Stealth Tunnels (run directly on OPNsense as root).
# Usage:
#   fetch -o - https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/main/scripts/install.sh | sh
set -eu

REPO="${STEALTHTUNNELS_REPO:-hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels}"
BRANCH="${STEALTHTUNNELS_BRANCH:-main}"
WORKDIR="$(mktemp -d /tmp/stealthtunnels_install.XXXXXX)"
trap 'rm -rf "$WORKDIR"' EXIT

echo "==> Downloading OPNsense Stealth Tunnels ($REPO@$BRANCH)..."
TARBALL_URL="https://github.com/${REPO}/archive/refs/heads/${BRANCH}.tar.gz"
if command -v curl >/dev/null 2>&1; then
  curl -fsSL "$TARBALL_URL" -o "$WORKDIR/repo.tar.gz"
else
  fetch -o "$WORKDIR/repo.tar.gz" "$TARBALL_URL"
fi

tar -xzf "$WORKDIR/repo.tar.gz" -C "$WORKDIR"
SRC_DIR="$(find "$WORKDIR" -maxdepth 1 -type d -name "${REPO##*/}-*" | head -n 1)"
if [ -z "$SRC_DIR" ]; then
  echo "ERROR: Could not locate extracted repository directory" >&2
  exit 1
fi

echo "==> Installing OPNsense MVC/GUI/rc.d/template plugin files..."
cp -R "$SRC_DIR/src/etc" "$SRC_DIR/src/opnsense" /usr/local/
mkdir -p /usr/local/opnsense/scripts/OPNsense/StealthTunnels
install -m 0755 "$SRC_DIR/scripts/install-cores.sh" /usr/local/opnsense/scripts/OPNsense/StealthTunnels/install_cores_impl.sh

echo "==> Installing stealthtunnels-daemon (FreeBSD amd64)..."
if [ -f "$SRC_DIR/dist/stealthtunnels-daemon-freebsd-amd64" ]; then
  install -m 0755 "$SRC_DIR/dist/stealthtunnels-daemon-freebsd-amd64" /usr/local/bin/stealthtunnels-daemon
else
  echo "WARNING: Prebuilt daemon binary not found in tarball; building natively with cargo..."
  (cd "$SRC_DIR/daemon" && cargo build --release && install -m 0755 target/release/stealthtunnels-daemon /usr/local/bin/stealthtunnels-daemon)
fi

chmod 0755 /usr/local/etc/rc.d/stealthtunnels \
           /usr/local/etc/rc.syshook.d/start/90-stealthtunnels \
           /usr/local/opnsense/scripts/OPNsense/StealthTunnels/*.php \
           /usr/local/opnsense/scripts/OPNsense/StealthTunnels/*.sh 2>/dev/null || true

echo "==> Bootstrapping core VPN packages & binaries (xray-core, Hysteria2, AmneziaWG)..."
sh "$SRC_DIR/scripts/install-cores.sh"

echo "==> Registering plugin with OPNsense (configd, migrations, templates, cache flush)..."
[ -f /usr/local/etc/rc.d/configd ] && /usr/local/etc/rc.d/configd restart
[ -f /usr/local/opnsense/mvc/script/run_migrations.php ] && /usr/local/opnsense/mvc/script/run_migrations.php OPNsense/StealthTunnels
[ -x /usr/local/sbin/configctl ] && /usr/local/sbin/configctl template reload OPNsense/StealthTunnels >/dev/null 2>&1 || true
[ -f /usr/local/etc/rc.configure_plugins ] && /usr/local/etc/rc.configure_plugins POST_INSTALL
/usr/local/etc/rc.syshook.d/start/90-stealthtunnels --no-reconfigure

echo "==> Done! Open OPNsense GUI -> VPN -> Stealth Tunnels"
