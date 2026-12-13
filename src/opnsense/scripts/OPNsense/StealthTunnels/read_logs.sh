#!/bin/sh
# Safe log reader for OPNsense Stealth Tunnels Admin UI.
# Usage: read_logs.sh <all|daemon|xray|hysteria> [lines]
set -eu

SOURCE="${1:-all}"
LINES="${2:-120}"

case "$SOURCE" in
    all|daemon|xray|hysteria) ;;
    *) SOURCE="all" ;;
esac

# Clamp line count to 20..500
case "$LINES" in
    ''|*[!0-9]*) LINES=120 ;;
esac
[ "$LINES" -lt 20 ] && LINES=20
[ "$LINES" -gt 500 ] && LINES=500

TMP=$(mktemp /tmp/stealthtunnels_logs.XXXXXX)
trap 'rm -f "$TMP"' EXIT

collect() {
    case "$1" in
        daemon)
            [ -f /var/log/stealthtunnels.log ] && tail -n "$LINES" /var/log/stealthtunnels.log 2>/dev/null || true
            [ -f /var/log/system/latest.log ] && grep -i "stealthtunnels" /var/log/system/latest.log 2>/dev/null | tail -n "$LINES" || true
            ;;
        xray)
            for f in /var/log/xray-core/*.log /var/log/xray/*.log /var/log/xray.log; do
                [ -f "$f" ] && tail -n "$LINES" "$f" 2>/dev/null || true
            done
            [ -f /var/log/system/latest.log ] && grep -i "xray" /var/log/system/latest.log 2>/dev/null | tail -n "$LINES" || true
            ;;
        hysteria)
            for f in /var/log/hysteria/*.log /var/log/hysteria.log; do
                [ -f "$f" ] && tail -n "$LINES" "$f" 2>/dev/null || true
            done
            [ -f /var/log/system/latest.log ] && grep -i "hysteria" /var/log/system/latest.log 2>/dev/null | tail -n "$LINES" || true
            ;;
        all)
            collect daemon
            collect xray
            collect hysteria
            ;;
    esac
}

collect "$SOURCE" | tail -n "$LINES" > "$TMP"

/usr/local/bin/php -r '
$src = $argv[1];
$txt = file_get_contents($argv[2]);
if ($txt === false || trim($txt) === "") {
    $txt = "(no matching log lines found)";
}
echo json_encode(["status" => "ok", "source" => $src, "text" => $txt]);
' "$SOURCE" "$TMP"
