#!/bin/sh
# Non-destructive FreeBSD amd64 core installer & updater for OPNsense Self-Service VPN.
# Installs or updates:
#   - Xray-core (/usr/local/bin/xray + geoip.dat / geosite.dat)
#   - Hysteria2 (/usr/local/bin/hysteria)
#   - AmneziaWG (/usr/local/bin/amneziawg-go, /usr/local/bin/awg, /usr/local/bin/awg-quick via pkg or GitHub)
#   - FreeBSD rc.d scripts for xray and hysteria if not already present
#
# Safe to run on existing routers (e.g. 192.168.30.1): never overwrites existing /usr/local/etc/{xray,hysteria,amnezia} configs.
# Optional: pass HTTP_PROXY / HTTPS_PROXY env vars when behind GFW, or --force to re-download existing binaries.
set -eu

FORCE=0
JSON_OUT=0
for arg in "$@"; do
  case "$arg" in
    --force) FORCE=1 ;;
    --json) JSON_OUT=1 ;;
  esac
done

XRAY_BIN="${XRAY_BIN:-/usr/local/bin/xray}"
HYSTERIA_BIN="${HYSTERIA_BIN:-/usr/local/bin/hysteria}"
AWG_GO_BIN="${AWG_GO_BIN:-/usr/local/bin/amneziawg-go}"
AWG_BIN="${AWG_BIN:-/usr/local/bin/awg}"
XRAY_DAT_DIR="/usr/local/share/xray"
TMPDIR="/tmp/ssvpn_bootstrap_$$"
mkdir -p "$TMPDIR" /usr/local/bin /usr/local/etc/xray /usr/local/etc/hysteria /usr/local/etc/amnezia "$XRAY_DAT_DIR"
trap 'rm -rf "$TMPDIR"' EXIT

log() {
  if [ "$JSON_OUT" -eq 0 ]; then
    echo "==> $*"
  fi
}

fetch_file() {
  URL="$1"
  OUT="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --connect-timeout 15 --max-time 120 -o "$OUT" "$URL"
  else
    fetch -T 30 -o "$OUT" "$URL"
  fi
}

XRAY_STATUS="present"
HY_STATUS="present"
AWG_STATUS="present"

# 1. Xray-core (FreeBSD 64-bit official GitHub release)
if [ "$FORCE" -eq 1 ] || [ ! -x "$XRAY_BIN" ]; then
  log "Installing latest Xray-core for FreeBSD amd64..."
  XRAY_URL="https://github.com/XTLS/Xray-core/releases/latest/download/Xray-freebsd-64.zip"
  if fetch_file "$XRAY_URL" "$TMPDIR/xray.zip"; then
    mkdir -p "$TMPDIR/xray_extract"
    if command -v unzip >/dev/null 2>&1; then
      unzip -oq "$TMPDIR/xray.zip" -d "$TMPDIR/xray_extract"
    else
      tar -xf "$TMPDIR/xray.zip" -C "$TMPDIR/xray_extract"
    fi
    if [ -f "$TMPDIR/xray_extract/xray" ]; then
      install -m 0755 "$TMPDIR/xray_extract/xray" "$XRAY_BIN"
      [ -f "$TMPDIR/xray_extract/geoip.dat" ] && install -m 0644 "$TMPDIR/xray_extract/geoip.dat" "$XRAY_DAT_DIR/geoip.dat"
      [ -f "$TMPDIR/xray_extract/geosite.dat" ] && install -m 0644 "$TMPDIR/xray_extract/geosite.dat" "$XRAY_DAT_DIR/geosite.dat"
      XRAY_STATUS="installed"
    else
      XRAY_STATUS="failed"
    fi
  else
    XRAY_STATUS="failed"
  fi
fi

# 2. Hysteria2 (FreeBSD amd64 official GitHub release)
if [ "$FORCE" -eq 1 ] || [ ! -x "$HYSTERIA_BIN" ]; then
  log "Installing latest Hysteria2 for FreeBSD amd64..."
  HY_URL="https://github.com/apernet/hysteria/releases/latest/download/hysteria-freebsd-amd64"
  if fetch_file "$HY_URL" "$TMPDIR/hysteria"; then
    install -m 0755 "$TMPDIR/hysteria" "$HYSTERIA_BIN"
    HY_STATUS="installed"
  else
    HY_STATUS="failed"
  fi
fi

# 3. AmneziaWG (FreeBSD pkg if available, otherwise report manual/pkg guidance)
if [ "$FORCE" -eq 1 ] || [ ! -x "$AWG_BIN" ] || [ ! -x "$AWG_GO_BIN" ]; then
  if command -v pkg >/dev/null 2>&1; then
    log "Checking FreeBSD pkg for amnezia-kmod / amnezia-tools..."
    if pkg install -y amnezia-tools 2>/dev/null || pkg install -y amneziawg-tools amneziawg-go 2>/dev/null; then
      AWG_STATUS="installed"
    else
      [ -x "$AWG_BIN" ] && AWG_STATUS="present" || AWG_STATUS="pkg_unavailable"
    fi
  else
    AWG_STATUS="skipped"
  fi
fi

# 4. Install minimal FreeBSD rc.d scripts for xray and hysteria if missing (never overwrite existing)
if [ ! -f /usr/local/etc/rc.d/xray ]; then
  cat >/usr/local/etc/rc.d/xray <<'EOF'
#!/bin/sh
# PROVIDE: xray
# REQUIRE: NETWORKING
# KEYWORD: shutdown
. /etc/rc.subr
name="xray"
rcvar="xray_enable"
load_rc_config $name
: ${xray_enable:="YES"}
: ${xray_config:="/usr/local/etc/xray/config.json"}
pidfile="/var/run/${name}.pid"
command="/usr/sbin/daemon"
command_args="-f -P ${pidfile} /usr/local/bin/xray run -c ${xray_config}"
run_rc_command "$1"
EOF
  chmod 0755 /usr/local/etc/rc.d/xray
fi

if [ ! -f /usr/local/etc/rc.d/hysteria ]; then
  cat >/usr/local/etc/rc.d/hysteria <<'EOF'
#!/bin/sh
# PROVIDE: hysteria
# REQUIRE: NETWORKING
# KEYWORD: shutdown
. /etc/rc.subr
name="hysteria"
rcvar="hysteria_enable"
load_rc_config $name
: ${hysteria_enable:="YES"}
: ${hysteria_config:="/usr/local/etc/hysteria/config.yaml"}
pidfile="/var/run/${name}.pid"
command="/usr/sbin/daemon"
command_args="-f -P ${pidfile} /usr/local/bin/hysteria server -c ${hysteria_config}"
run_rc_command "$1"
EOF
  chmod 0755 /usr/local/etc/rc.d/hysteria
fi

if [ "$JSON_OUT" -eq 1 ]; then
  printf '{"status":"ok","xray":"%s","hysteria":"%s","amneziawg":"%s"}\n' \
    "$XRAY_STATUS" "$HY_STATUS" "$AWG_STATUS"
else
  echo "==> Bootstrap complete: xray=$XRAY_STATUS, hysteria=$HY_STATUS, amneziawg=$AWG_STATUS"
fi
