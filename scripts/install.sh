#!/bin/sh
# 1-line self-contained installer for OPNsense Self-Service VPN (run directly on OPNsense as root).
# Usage:
#   fetch -o - https://raw.githubusercontent.com/hongkongkiwi/opnsense-selfservice-vpn/main/scripts/install.sh | sh
set -eu

REPO="${SSVPN_REPO:-hongkongkiwi/opnsense-selfservice-vpn}"
BRANCH="${SSVPN_BRANCH:-main}"
WORKDIR="/tmp/ssvpn_install_$$"
mkdir -p "$WORKDIR"
trap 'rm -rf "$WORKDIR"' EXIT

echo "==> Downloading OPNsense Self-Service VPN ($REPO@$BRANCH)..."
TARBALL_URL="https://github.com/${REPO}/archive/refs/heads/${BRANCH}.tar.gz"
if command -v curl >/dev/null 2>&1; then
  curl -fsSL "$TARBALL_URL" -o "$WORKDIR/repo.tar.gz"
else
  fetch -o "$WORKDIR/repo.tar.gz" "$TARBALL_URL"
fi

tar -xzf "$WORKDIR/repo.tar.gz" -C "$WORKDIR"
SRC_DIR="$(find "$WORKDIR" -maxdepth 1 -type d -name 'opnsense-selfservice-vpn-*' | head -n 1)"
if [ -z "$SRC_DIR" ]; then
  echo "ERROR: Could not locate extracted repository directory" >&2
  exit 1
fi

echo "==> Installing OPNsense MVC/GUI plugin files..."
cp -R "$SRC_DIR/src/etc" "$SRC_DIR/src/opnsense" /usr/local/
mkdir -p /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN
install -m 0755 "$SRC_DIR/scripts/install-cores.sh" /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/install_cores_impl.sh

echo "==> Installing selfservicevpn-daemon (FreeBSD amd64)..."
if [ -f "$SRC_DIR/dist/selfservicevpn-daemon-freebsd-amd64" ]; then
  install -m 0755 "$SRC_DIR/dist/selfservicevpn-daemon-freebsd-amd64" /usr/local/bin/selfservicevpn-daemon
else
  echo "WARNING: Prebuilt daemon binary not found in tarball; building natively with cargo..."
  (cd "$SRC_DIR/daemon" && cargo build --release && install -m 0755 target/release/selfservicevpn-daemon /usr/local/bin/selfservicevpn-daemon)
fi

chmod 0755 /usr/local/etc/rc.d/selfservicevpn \
           /usr/local/etc/rc.syshook.d/start/90-selfservicevpn \
           /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/*.php \
           /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/*.sh 2>/dev/null || true

echo "==> Bootstrapping core VPN binaries (Xray-core, Hysteria2, AmneziaWG)..."
sh "$SRC_DIR/scripts/install-cores.sh"

echo "==> Reloading OPNsense configd, menu/ACL caches, and starting daemon..."
service configd restart
/usr/local/opnsense/mvc/script/run_migrations.php
rm -f /var/lib/php/tmp/opnsense_menu_cache.xml /var/lib/php/tmp/opnsense_acl_cache.json /var/lib/php/tmp/mdl_cache_OPNsense_SelfServiceVPN_*.json /tmp/opnsense_menu_cache.xml /tmp/opnsense_acl_cache.json
configctl webgui restart
/usr/local/etc/rc.syshook.d/start/90-selfservicevpn

echo "==> Done! Open OPNsense GUI -> VPN -> Self-Service VPN"
