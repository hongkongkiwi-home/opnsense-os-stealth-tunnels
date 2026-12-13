#!/bin/sh
# OPNsense configd wrapper to install/update core VPN binaries (Xray-core, Hysteria2, AmneziaWG)
# Safe & non-destructive: never overwrites existing configs.
set -eu
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
if [ -x /usr/local/opnsense/scripts/OPNsense/StealthTunnels/install_cores_impl.sh ]; then
  exec /usr/local/opnsense/scripts/OPNsense/StealthTunnels/install_cores_impl.sh --json "$@"
fi
# Inline minimal fallback if called standalone
XRAY_BIN="/usr/local/bin/xray"
HYSTERIA_BIN="/usr/local/bin/hysteria"
TMPDIR="$(mktemp -d /tmp/stealthtunnels_bootstrap.XXXXXX)"
mkdir -p /usr/local/bin /usr/local/share/xray
trap 'rm -rf "$TMPDIR"' EXIT

XRAY_S="present"
HY_S="present"
AWG_S="present"

if [ ! -x "$XRAY_BIN" ]; then
  if command -v pkg >/dev/null 2>&1 && pkg install -y xray-core >/dev/null 2>&1; then
    XRAY_S="installed (pkg)"
  elif fetch -T 30 -o "$TMPDIR/xray.zip" "https://github.com/XTLS/Xray-core/releases/latest/download/Xray-freebsd-64.zip" 2>/dev/null; then
    tar -xf "$TMPDIR/xray.zip" -C "$TMPDIR" 2>/dev/null || true
    if [ -f "$TMPDIR/xray" ]; then
      install -m 0755 "$TMPDIR/xray" "$XRAY_BIN"
      [ -f "$TMPDIR/geoip.dat" ] && install -m 0644 "$TMPDIR/geoip.dat" /usr/local/share/xray/geoip.dat
      [ -f "$TMPDIR/geosite.dat" ] && install -m 0644 "$TMPDIR/geosite.dat" /usr/local/share/xray/geosite.dat
      XRAY_S="installed"
    else
      XRAY_S="failed"
    fi
  else
    XRAY_S="failed"
  fi
fi

if [ ! -x "$HYSTERIA_BIN" ]; then
  if command -v pkg >/dev/null 2>&1 && pkg install -y hysteria >/dev/null 2>&1; then
    HY_S="installed (pkg)"
  elif fetch -T 30 -o "$TMPDIR/hysteria" "https://github.com/apernet/hysteria/releases/latest/download/hysteria-freebsd-amd64" 2>/dev/null; then
    install -m 0755 "$TMPDIR/hysteria" "$HYSTERIA_BIN"
    HY_S="installed"
  else
    HY_S="failed"
  fi
fi

if [ -x /usr/local/bin/amneziawg-go ] || [ -x /usr/local/bin/awg ]; then
  AWG_S="present"
elif command -v pkg >/dev/null 2>&1; then
  pkg install -y amnezia-tools >/dev/null 2>&1 && AWG_S="installed (pkg)" || AWG_S="pkg_unavailable"
else
  AWG_S="skipped"
fi

printf '{"status":"ok","xray":"%s","hysteria":"%s","amneziawg":"%s"}\n' "$XRAY_S" "$HY_S" "$AWG_S"
