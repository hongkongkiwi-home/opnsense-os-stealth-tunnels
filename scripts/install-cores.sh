#!/bin/sh
# OPNsense-compliant FreeBSD amd64 core installer & updater for Stealth Tunnels.
# Prefers native OPNsense/FreeBSD `pkg` packages (e.g. `xray-core`) so binaries, rc.d scripts,
# and checksums remain managed by OPNsense Firmware/pkg, falling back to official upstream
# FreeBSD amd64 release binaries only when a package is not in the configured pkg repository.
#
# Never overwrites existing /usr/local/etc/{xray,xray-core,hysteria,amnezia,amneziawg} configs
# or pkg-owned binaries.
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
TMPDIR="$(mktemp -d /tmp/stealthtunnels_bootstrap.XXXXXX)"
mkdir -p /usr/local/bin /usr/local/etc/xray /usr/local/etc/hysteria /usr/local/etc/amnezia "$XRAY_DAT_DIR"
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

HAS_PKG=0
if command -v pkg >/dev/null 2>&1; then
  HAS_PKG=1
fi

XRAY_STATUS="present"
HY_STATUS="present"
AWG_STATUS="present"

# 1. Xray-core — prefer official OPNsense pkg (`xray-core`)
if [ "$HAS_PKG" -eq 1 ] && pkg info -e xray-core >/dev/null 2>&1; then
  if [ "$FORCE" -eq 1 ]; then
    log "Upgrading OPNsense pkg xray-core..."
    pkg upgrade -y xray-core >/dev/null 2>&1 && XRAY_STATUS="upgraded (pkg)" || XRAY_STATUS="present (pkg)"
  else
    XRAY_STATUS="present (pkg)"
  fi
elif [ "$FORCE" -eq 1 ] || [ ! -x "$XRAY_BIN" ]; then
  if [ "$HAS_PKG" -eq 1 ] && pkg install -y xray-core >/dev/null 2>&1; then
    XRAY_STATUS="installed (pkg)"
  else
    log "xray-core pkg not available; installing official FreeBSD amd64 release..."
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
fi

# 2. Hysteria2 — prefer pkg if available, fallback to official FreeBSD amd64 binary
if [ "$HAS_PKG" -eq 1 ] && pkg info -e hysteria >/dev/null 2>&1; then
  if [ "$FORCE" -eq 1 ]; then
    pkg upgrade -y hysteria >/dev/null 2>&1 && HY_STATUS="upgraded (pkg)" || HY_STATUS="present (pkg)"
  else
    HY_STATUS="present (pkg)"
  fi
elif [ "$FORCE" -eq 1 ] || [ ! -x "$HYSTERIA_BIN" ]; then
  if [ "$HAS_PKG" -eq 1 ] && pkg install -y hysteria >/dev/null 2>&1; then
    HY_STATUS="installed (pkg)"
  else
    log "Installing latest Hysteria2 for FreeBSD amd64..."
    HY_URL="https://github.com/apernet/hysteria/releases/latest/download/hysteria-freebsd-amd64"
    if fetch_file "$HY_URL" "$TMPDIR/hysteria"; then
      install -m 0755 "$TMPDIR/hysteria" "$HYSTERIA_BIN"
      HY_STATUS="installed"
    else
      HY_STATUS="failed"
    fi
  fi
fi

# 3. AmneziaWG — check existing FreeBSD amneziawg-go / awg installation or pkg
if [ "$FORCE" -eq 0 ] && { [ -x "$AWG_GO_BIN" ] || [ -x "$AWG_BIN" ]; }; then
  AWG_STATUS="present"
elif [ "$HAS_PKG" -eq 1 ]; then
  log "Checking OPNsense/FreeBSD pkg for AmneziaWG..."
  if pkg install -y amnezia-tools >/dev/null 2>&1 || pkg install -y amneziawg-tools amneziawg-go >/dev/null 2>&1; then
    AWG_STATUS="installed (pkg)"
  elif [ -x "$AWG_GO_BIN" ] || [ -x "$AWG_BIN" ]; then
    AWG_STATUS="present"
  else
    AWG_STATUS="pkg_unavailable"
  fi
else
  AWG_STATUS="skipped"
fi

# 4. Install fallback FreeBSD rc.d scripts ONLY if neither pkg nor admin provided one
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
: ${xray_enable:="NO"}
: ${xray_config:="/usr/local/etc/xray/config.json"}
pidfile="/var/run/${name}.pid"
command="/usr/sbin/daemon"
command_args="-f -P ${pidfile} -T ${name} /usr/local/bin/xray run -c ${xray_config}"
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
: ${hysteria_enable:="NO"}
: ${hysteria_config:="/usr/local/etc/hysteria/config.yaml"}
pidfile="/var/run/${name}.pid"
command="/usr/sbin/daemon"
command_args="-f -P ${pidfile} -T ${name} /usr/local/bin/hysteria server -c ${hysteria_config}"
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
