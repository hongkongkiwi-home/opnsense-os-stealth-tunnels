#!/bin/sh
# Build a native FreeBSD/OPNsense .pkg archive (os-stealth-tunnels-1.0.1.pkg).
# Run on FreeBSD/OPNsense (uses `pkg create`), or stage the package tree on macOS/Linux.
set -eu

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DEFAULT_ABI="$(pkg config ABI 2>/dev/null || echo FreeBSD:15:amd64)"
ABI="${STEALTHTUNNELS_ABI:-${DEFAULT_ABI}}"
DEFAULT_VERSION="$(awk -F= '/^PLUGIN_VERSION/ {gsub(/[ \t]/, "", $2); print $2; exit}' "$REPO_ROOT/Makefile" 2>/dev/null || echo 1.0.1)"
VERSION="${STEALTHTUNNELS_VERSION:-${DEFAULT_VERSION:-1.0.1}}"
STAGE="$REPO_ROOT/dist/pkg-stage"
OUT_DIR="$REPO_ROOT/dist"

rm -rf "$STAGE"
mkdir -p "$STAGE/usr/local/bin" "$OUT_DIR"

if [ ! -f "$REPO_ROOT/dist/stealthtunnels-daemon-freebsd-amd64" ]; then
  echo "ERROR: dist/stealthtunnels-daemon-freebsd-amd64 not found. Run scripts/build-freebsd.sh first." >&2
  exit 1
fi

cp -R "$REPO_ROOT/src/etc" "$REPO_ROOT/src/opnsense" "$STAGE/usr/local/"
mkdir -p "$STAGE/usr/local/opnsense/scripts/OPNsense/StealthTunnels"
install -m 0755 "$REPO_ROOT/scripts/install-cores.sh" "$STAGE/usr/local/opnsense/scripts/OPNsense/StealthTunnels/install_cores_impl.sh"
install -m 0755 "$REPO_ROOT/dist/stealthtunnels-daemon-freebsd-amd64" "$STAGE/usr/local/bin/stealthtunnels-daemon"
chmod 0755 "$STAGE/usr/local/etc/rc.d/stealthtunnels" \
           "$STAGE/usr/local/etc/rc.syshook.d/start/90-stealthtunnels" \
           "$STAGE/usr/local/opnsense/scripts/OPNsense/StealthTunnels/"* 2>/dev/null || true

# Generate pkg-plist from staged files
(cd "$STAGE" && find usr -type f | sed 's|^|/|' | sort) > "$STAGE/plist"

cat >"$STAGE/+MANIFEST" <<EOF
name: "os-stealth-tunnels"
version: "${VERSION}"
origin: "net/os-stealth-tunnels"
categories: ["net"]
licenses: ["BSD2CLAUSE"]
comment: "Stealth Tunnels plugin for VLESS+Reality, Hysteria2, AmneziaWG with residential Exit Nodes & GFW anti-censorship"
www: "https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels"
maintainer: "andy@starship.nexus"
prefix: "/"
abi: "${ABI}"
desc: "Unified OPNsense plugin + lightweight Rust daemon for VLESS+Reality, Hysteria2, and AmneziaWG with per-client residential exit nodes, failover, connection/bandwidth caps, and toggleable Self-Service Portal."
scripts: {
  post-install: "if [ -f /usr/local/etc/rc.d/configd ]; then /usr/local/etc/rc.d/configd restart; fi\nif [ -f /usr/local/opnsense/mvc/script/run_migrations.php ]; then /usr/local/opnsense/mvc/script/run_migrations.php OPNsense/StealthTunnels; fi\nif [ -x /usr/local/sbin/configctl ]; then /usr/local/sbin/configctl template reload OPNsense/StealthTunnels >/dev/null 2>&1 || true; /usr/local/sbin/configctl template reload OPNsense/Syslog >/dev/null 2>&1 || true; /usr/local/sbin/configctl syslog reload >/dev/null 2>&1 || true; fi\nif [ -f /usr/local/etc/rc.configure_plugins ]; then /usr/local/etc/rc.configure_plugins POST_INSTALL; fi\n/usr/local/etc/rc.syshook.d/start/90-stealthtunnels --no-reconfigure >/dev/null 2>&1 || true"
  pre-deinstall: "[ -x /usr/local/etc/rc.d/stealthtunnels ] && /usr/local/etc/rc.d/stealthtunnels stop >/dev/null 2>&1 || true; pfctl -a stealthtunnels -F all >/dev/null 2>&1 || true; rm -f /etc/rc.conf.d/stealthtunnels"
  post-deinstall: "if [ -f /usr/local/etc/rc.configure_plugins ]; then /usr/local/etc/rc.configure_plugins POST_DEINSTALL; fi"
}
EOF

if command -v pkg >/dev/null 2>&1 && [ "$(uname -s)" = "FreeBSD" ]; then
  pkg create -M "$STAGE/+MANIFEST" -r "$STAGE" -p "$STAGE/plist" -o "$OUT_DIR"
  ls -lh "$OUT_DIR/os-stealth-tunnels-${VERSION}.pkg"
else
  echo "==> Staged FreeBSD package manifest & plist in $STAGE (run on FreeBSD with 'pkg create' to emit .pkg)"
fi
