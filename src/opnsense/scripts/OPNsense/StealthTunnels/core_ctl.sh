#!/bin/sh
# Per-core start/stop/restart helper for OPNsense Stealth Tunnels.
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

last_log_line() {
    LOG_FILE="$1"
    if [ -r "$LOG_FILE" ]; then
        tail -n 15 "$LOG_FILE" 2>/dev/null | grep -v '^[[:space:]]*$' | tail -n 1 || true
    fi
}

recommend_for_err() {
    C="$1"
    E="$2"
    LOWER=$(printf '%s' "$E" | tr '[:upper:]' '[:lower:]')
    case "$LOWER" in
        *tls.cert*|*tls.key*|*fullchain.pem*|*privkey.pem*|*"no such file"*)
            FOUND_CRT=""
            if [ "$C" = "hysteria" ] && [ -d /var/db/hysteria-acme/certificates ]; then
                FOUND_CRT=$(find /var/db/hysteria-acme/certificates -type f -name '*.crt' 2>/dev/null | head -n 1 || true)
            fi
            if [ -n "$FOUND_CRT" ]; then
                printf 'Select a valid OPNsense certificate or update TLS cert/key paths in Settings -> Hysteria2. Found CertMagic cert: %s' "$FOUND_CRT"
            elif [ "$C" = "hysteria" ]; then
                printf 'Select a valid OPNsense certificate or set existing TLS cert/key paths in Settings -> Hysteria2, then Apply & Reload Services.'
            else
                printf 'Binary or config file is missing. Run Install / Update Core Binaries in Settings -> Maintenance and click Apply & Reload Services.'
            fi
            ;;
        *x509:*|*expired*|*certificate*)
            printf 'Renew the TLS certificate or select a valid OPNsense Trust certificate in Settings -> Hysteria2, then Apply & Reload Services.'
            ;;
        *"address already in use"*|*bind:*)
            printf 'Another service is already using this port. Check for port conflicts or change the listening port in Settings.'
            ;;
        *"cannot 'start'"*|*"_enable to yes"*)
            printf 'Enable the service in /etc/rc.conf.d/%s or run Install / Update Core Binaries in Settings -> Maintenance.' "$C"
            ;;
        *"not found"*)
            printf 'Core binary or rc.d script is missing. Run Install / Update Core Binaries in Settings -> Maintenance.'
            ;;
        *"invalid config"*|*"failed to load"*|*"failed to parse"*)
            printf 'Click Apply & Reload Services to regenerate configuration and inspect Diagnostics -> Live Logs for %s.' "$C"
            ;;
        *)
            printf 'Inspect Diagnostics -> Live Logs for %s for full startup details.' "$C"
            ;;
    esac
}

OK=1
ERR=""
case "$CORE" in
    xray|hysteria)
        if ! OUT=$(service "$CORE" "$ACTION" 2>&1); then
            OK=0
            ERR="$OUT"
        elif [ "$ACTION" = "start" ] || [ "$ACTION" = "restart" ]; then
            sleep 1
            if ! service "$CORE" onestatus >/dev/null 2>&1 && ! pgrep -f "/usr/local/bin/$CORE" >/dev/null 2>&1; then
                OK=0
                LOG_LINE=""
                if [ "$CORE" = "hysteria" ]; then
                    LOG_LINE=$(last_log_line /var/log/hysteria/hysteria.log)
                elif [ "$CORE" = "xray" ]; then
                    LOG_LINE=$(last_log_line /var/log/xray/error.log)
                fi
                if [ -n "$LOG_LINE" ]; then
                    ERR="$LOG_LINE"
                else
                    ERR="$CORE exited immediately after $ACTION"
                fi
            fi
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
        if [ -x /usr/local/etc/rc.d/stealthtunnels ]; then
            if ! OUT=$(STEALTHTUNNELS_SKIP_RECONFIGURE=1 /usr/local/etc/rc.d/stealthtunnels "$ACTION" 2>&1); then
                OK=0
                ERR="$OUT"
            fi
        else
            case "$ACTION" in
                stop)
                    PID=$(cat /var/run/stealthtunnels-daemon.pid 2>/dev/null || true)
                    if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
                        kill -TERM "$PID" 2>/dev/null || true
                    else
                        killall -TERM stealthtunnels-daemon 2>/dev/null || true
                    fi
                    rm -f /var/run/stealthtunnels-daemon.pid
                    ;;
                start|restart)
                    if ! OUT=$(/usr/local/etc/rc.syshook.d/start/90-stealthtunnels --no-reconfigure 2>&1); then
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
    REC=$(recommend_for_err "$CORE" "$ERR")
    ESC=$(printf '%s' "$ERR" | tr '\000-\037"\\' ' ' | cut -c1-300)
    REC_ESC=$(printf '%s' "$REC" | tr '\000-\037"\\' ' ' | cut -c1-300)
    printf '{"status":"error","core":"%s","action":"%s","message":"%s","recommendation":"%s"}\n' "$CORE" "$ACTION" "$ESC" "$REC_ESC"
fi
