#!/bin/sh
# Cleanly uninstall os-selfservicevpn from OPNsense.
# Usage: sh scripts/uninstall.sh [--purge]
set -eu

PURGE=0
if [ "${1:-}" = "--purge" ]; then
    PURGE=1
fi

echo "==> Stopping selfservicevpn-daemon and flushing PF anchor..."
PID=$(cat /var/run/selfservicevpn-daemon.pid 2>/dev/null || true)
if [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; then
    kill -TERM "$PID" 2>/dev/null || true
else
    killall -TERM selfservicevpn-daemon 2>/dev/null || true
fi
rm -f /var/run/selfservicevpn-daemon.pid
pfctl -a selfservicevpn -F all 2>/dev/null || true

echo "==> Removing plugin files..."
rm -f /usr/local/bin/selfservicevpn-daemon
rm -f /usr/local/etc/rc.syshook.d/start/90-selfservicevpn
rm -f /usr/local/opnsense/service/conf/actions.d/actions_selfservicevpn.conf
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

echo "==> Restarting configd and webgui..."
service configd restart >/dev/null 2>&1 || true
configctl webgui restart >/dev/null 2>&1 || true
echo "==> os-selfservicevpn uninstalled."
