#!/bin/sh
# Cleanly uninstall os-stealth-tunnels from OPNsense.
# Usage: sh scripts/uninstall.sh [--purge]
set -eu

PURGE=0
if [ "${1:-}" = "--purge" ]; then
    PURGE=1
fi

echo "==> Stopping stealthtunnels-daemon and flushing PF anchor..."
if [ -x /usr/local/etc/rc.d/stealthtunnels ]; then
    /usr/local/etc/rc.d/stealthtunnels stop >/dev/null 2>&1 || true
else
    PID=$(cat /var/run/stealthtunnels-daemon.pid 2>/dev/null || true)
    if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
        kill -TERM "$PID" 2>/dev/null || true
    else
        killall -TERM stealthtunnels-daemon 2>/dev/null || true
    fi
    rm -f /var/run/stealthtunnels-daemon.pid
fi
pfctl -a stealthtunnels -F all 2>/dev/null || true

echo "==> Removing plugin files..."
rm -f /usr/local/bin/stealthtunnels-daemon
rm -f /usr/local/etc/rc.d/stealthtunnels
rm -f /etc/rc.conf.d/stealthtunnels
rm -f /usr/local/etc/rc.syshook.d/start/90-stealthtunnels
rm -f /usr/local/etc/inc/plugins.inc.d/stealthtunnels.inc
rm -f /usr/local/opnsense/version/stealth-tunnels
rm -f /usr/local/opnsense/service/conf/actions.d/actions_stealthtunnels.conf
rm -rf /usr/local/opnsense/service/templates/OPNsense/StealthTunnels
rm -f /usr/local/opnsense/www/js/widgets/StealthTunnels.js
rm -f /usr/local/opnsense/www/js/widgets/StealthTunnelsExits.js
rm -f /usr/local/opnsense/www/js/widgets/Metadata/StealthTunnels.xml
rm -rf /usr/local/opnsense/mvc/app/models/OPNsense/StealthTunnels
rm -rf /usr/local/opnsense/mvc/app/controllers/OPNsense/StealthTunnels
rm -rf /usr/local/opnsense/mvc/app/views/OPNsense/StealthTunnels
rm -rf /usr/local/opnsense/mvc/app/library/OPNsense/StealthTunnels
rm -rf /usr/local/opnsense/scripts/OPNsense/StealthTunnels

if [ "$PURGE" -eq 1 ]; then
    echo "==> Purging state files (/var/db/stealthtunnels_*)..."
    rm -f /var/db/stealthtunnels_* /var/etc/stealthtunnels_pf.conf /var/log/stealthtunnels.log
fi

echo "==> Flushing OPNsense plugin & menu caches..."
[ -f /usr/local/etc/rc.d/configd ] && /usr/local/etc/rc.d/configd restart >/dev/null 2>&1 || true
[ -f /usr/local/etc/rc.configure_plugins ] && /usr/local/etc/rc.configure_plugins POST_DEINSTALL >/dev/null 2>&1 || true
echo "==> os-stealth-tunnels uninstalled."
