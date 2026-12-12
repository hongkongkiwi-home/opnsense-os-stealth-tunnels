#!/bin/sh
# Cleanly uninstall os-selfservicevpn from OPNsense.
# Usage: sh scripts/uninstall.sh [--purge]
set -eu

PURGE=0
if [ "${1:-}" = "--purge" ]; then
    PURGE=1
fi

echo "==> Stopping selfservicevpn-daemon and flushing PF anchor..."
if [ -x /usr/local/etc/rc.d/selfservicevpn ]; then
    /usr/local/etc/rc.d/selfservicevpn stop >/dev/null 2>&1 || true
else
    PID=$(cat /var/run/selfservicevpn-daemon.pid 2>/dev/null || true)
    if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
        kill -TERM "$PID" 2>/dev/null || true
    else
        killall -TERM selfservicevpn-daemon 2>/dev/null || true
    fi
    rm -f /var/run/selfservicevpn-daemon.pid
fi
pfctl -a selfservicevpn -F all 2>/dev/null || true

echo "==> Removing plugin files..."
rm -f /usr/local/bin/selfservicevpn-daemon
rm -f /usr/local/etc/rc.d/selfservicevpn
rm -f /etc/rc.conf.d/selfservicevpn
rm -f /usr/local/etc/rc.syshook.d/start/90-selfservicevpn
rm -f /usr/local/etc/inc/plugins.inc.d/selfservicevpn.inc
rm -f /usr/local/opnsense/version/selfservicevpn
rm -f /usr/local/opnsense/service/conf/actions.d/actions_selfservicevpn.conf
rm -rf /usr/local/opnsense/service/templates/OPNsense/SelfServiceVPN
rm -f /usr/local/opnsense/www/js/widgets/SelfServiceVPN.js
rm -f /usr/local/opnsense/www/js/widgets/Metadata/SelfServiceVPN.xml
rm -rf /usr/local/opnsense/mvc/app/models/OPNsense/SelfServiceVPN
rm -rf /usr/local/opnsense/mvc/app/controllers/OPNsense/SelfServiceVPN
rm -rf /usr/local/opnsense/mvc/app/views/OPNsense/SelfServiceVPN
rm -rf /usr/local/opnsense/mvc/app/library/OPNsense/SelfServiceVPN
rm -rf /usr/local/opnsense/scripts/OPNsense/SelfServiceVPN

if [ "$PURGE" -eq 1 ]; then
    echo "==> Purging state files (/var/db/selfservicevpn_*)..."
    rm -f /var/db/selfservicevpn_* /var/etc/selfservicevpn_pf.conf /var/log/selfservicevpn.log
fi

echo "==> Flushing OPNsense plugin & menu caches..."
[ -f /usr/local/etc/rc.d/configd ] && /usr/local/etc/rc.d/configd restart >/dev/null 2>&1 || true
[ -f /usr/local/etc/rc.configure_plugins ] && /usr/local/etc/rc.configure_plugins POST_DEINSTALL >/dev/null 2>&1 || true
echo "==> os-selfservicevpn uninstalled."
