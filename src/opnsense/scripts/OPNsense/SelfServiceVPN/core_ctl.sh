#!/bin/sh
# Per-core start/stop/restart helper for OPNsense Self-Service VPN.
# Usage: core_ctl.sh <xray|hysteria|awg|daemon> <start|stop|restart>
set -eu

CORE="${1:-}"
ACTION="${2:-}"

case "$CORE" in
    xray|hysteria|awg|daemon) ;;
    *)
        printf '{"status":"error","message":"invalid core"}\n'
        exit 0
        ;;
esac

case "$ACTION" in
    start|stop|restart) ;;
    *)
        printf '{"status":"error","message":"invalid action"}\n'
        exit 0
        ;;
esac

OK=1
ERR=""
case "$CORE" in
    xray|hysteria)
        if ! OUT=$(service "$CORE" "$ACTION" 2>&1); then
            OK=0
            ERR="$OUT"
        fi
        ;;
    awg)
        if [ -f /usr/local/etc/rc.d/amneziawg ] && ! command -v awg-quick >/dev/null 2>&1; then
            if ! OUT=$(service amneziawg "$ACTION" 2>&1); then
                OK=0
                ERR="$OUT"
            fi
        else
            CONF="/usr/local/etc/amnezia/awg0.conf"
            [ -f /usr/local/etc/amneziawg/awg0.conf ] && [ ! -f "$CONF" ] && CONF="/usr/local/etc/amneziawg/awg0.conf"
            case "$ACTION" in
                start)
                    if ! OUT=$(awg-quick up "$CONF" 2>&1); then OK=0; ERR="$OUT"; fi
                    ;;
                stop)
                    if ! OUT=$(awg-quick down "$CONF" 2>&1); then OK=0; ERR="$OUT"; fi
                    ;;
                restart)
                    awg-quick down "$CONF" >/dev/null 2>&1 || true
                    if ! OUT=$(awg-quick up "$CONF" 2>&1); then OK=0; ERR="$OUT"; fi
                    ;;
            esac
        fi
        ;;
    daemon)
        if [ -x /usr/local/etc/rc.d/selfservicevpn ]; then
            if ! OUT=$(SSVPN_SKIP_RECONFIGURE=1 /usr/local/etc/rc.d/selfservicevpn "$ACTION" 2>&1); then
                OK=0
                ERR="$OUT"
            fi
        else
            case "$ACTION" in
                stop)
                    PID=$(cat /var/run/selfservicevpn-daemon.pid 2>/dev/null || true)
                    if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
                        kill -TERM "$PID" 2>/dev/null || true
                    else
                        killall -TERM selfservicevpn-daemon 2>/dev/null || true
                    fi
                    rm -f /var/run/selfservicevpn-daemon.pid
                    ;;
                start|restart)
                    if ! OUT=$(/usr/local/etc/rc.syshook.d/start/90-selfservicevpn --no-reconfigure 2>&1); then
                        OK=0
                        ERR="$OUT"
                    fi
                    ;;
            esac
        fi
        ;;
esac

if [ "$OK" -eq 1 ]; then
    printf '{"status":"ok","core":"%s","action":"%s"}\n' "$CORE" "$ACTION"
else
    ESC=$(printf '%s' "$ERR" | tr '\r\n"' '   ' | cut -c1-300)
    printf '{"status":"error","core":"%s","action":"%s","message":"%s"}\n' "$CORE" "$ACTION" "$ESC"
fi
