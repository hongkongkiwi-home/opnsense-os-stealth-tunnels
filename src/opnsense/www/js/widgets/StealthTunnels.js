/*
 * OPNsense Dashboard Widget for os-stealth-tunnels
 */

const esc = (v) => $('<div>').text(v == null ? '' : String(v)).html();

const fmtBytes = (bytes) => {
    const n = Number(bytes || 0);
    if (!isFinite(n) || n <= 0) return '0 B';
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    const idx = Math.min(units.length - 1, Math.floor(Math.log(n) / Math.log(1024)));
    const val = n / Math.pow(1024, idx);
    return (idx === 0 ? Math.round(val) : val.toFixed(val >= 100 ? 0 : 1)) + ' ' + units[idx];
};

const injectStyles = () => {
    if (document.getElementById('st-widget-styles')) return;
    const style = document.createElement('style');
    style.id = 'st-widget-styles';
    style.textContent = `
        .st-w-root { container-type: inline-size; min-width: 0; overflow: hidden; padding: 8px 12px 10px; display: flex; flex-direction: column; gap: 8px; font-variant-numeric: tabular-nums; }
        .st-w-top { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; }
        .st-w-host { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; opacity: 0.78; overflow-wrap: anywhere; word-break: normal; }
        .st-w-pill { display: inline-flex; align-items: center; gap: 6px; padding: 3px 9px; border-radius: 999px; font-size: 11.5px; font-weight: 600; line-height: 1.3; white-space: nowrap; }
        .st-w-pill.ok { background: rgba(34, 197, 94, 0.16); color: #22c55e; border: 1px solid rgba(34, 197, 94, 0.38); }
        .st-w-pill.warn { background: rgba(245, 158, 11, 0.16); color: #f59e0b; border: 1px solid rgba(245, 158, 11, 0.40); }
        .st-w-pill.err { background: rgba(239, 68, 68, 0.16); color: #ef4444; border: 1px solid rgba(239, 68, 68, 0.40); }
        .st-w-pill.info { background: rgba(56, 189, 248, 0.16); color: #38bdf8; border: 1px solid rgba(56, 189, 248, 0.38); }
        .st-w-pill.muted { background: rgba(148, 163, 184, 0.12); color: #9ca3af; border: 1px solid rgba(148, 163, 184, 0.28); }
        .st-w-dot { width: 7px; height: 7px; border-radius: 50%; flex-shrink: 0; background: currentColor; }
        .st-w-dot.glow { box-shadow: 0 0 0 3px rgba(34, 197, 94, 0.22); }
        .st-w-dot.err.glow { box-shadow: 0 0 0 3px rgba(239, 68, 68, 0.24); }
        .st-w-dot.warn.glow { box-shadow: 0 0 0 3px rgba(245, 158, 11, 0.24); }
        .st-w-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
        @container (max-width: 320px) { .st-w-grid { grid-template-columns: 1fr; } }
        .st-w-proto { background: rgba(148, 163, 184, 0.08); border: 1px solid rgba(148, 163, 184, 0.22); border-radius: 8px; padding: 8px 10px; display: flex; flex-direction: column; gap: 4px; min-width: 0; }
        .st-w-proto-hdr { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
        .st-w-proto-name { font-size: 12.5px; font-weight: 700; white-space: nowrap; }
        .st-w-proto-sub { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11px; opacity: 0.72; word-break: break-word; }
        .st-w-kpis { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; padding-top: 8px; border-top: 1px solid rgba(148, 163, 184, 0.18); }
        @container (max-width: 340px) { .st-w-kpis { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
        @container (max-width: 220px) { .st-w-kpis { grid-template-columns: 1fr; } }
        .st-w-kpi { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
        .st-w-kpi-label { font-size: 10.5px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.05em; opacity: 0.65; }
        .st-w-kpi-val { font-size: 17px; font-weight: 700; line-height: 1.25; }
        .st-w-kpi-sub { font-size: 11px; opacity: 0.7; }
        .st-w-empty { text-align: center; padding: 14px 10px; opacity: 0.75; font-size: 12.5px; }
    `;
    document.head.appendChild(style);
};

export default class StealthTunnels extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 15;
        this._lastData = null;
        this._retryCount = 0;
    }

    getGridOptions() {
        return {
            minW: 4,
            sizeToContent: 410
        };
    }

    getMarkup() {
        injectStyles();
        const $container = $('<div class="st-w-root" id="stealthtunnels-widget-body"></div>');
        $container.html(`<div class="st-w-empty">${esc(this.translations.loading || 'Loading...')}</div>`);
        return $container;
    }

    async onWidgetTick() {
        const $root = $('#stealthtunnels-widget-body');
        let data = null;
        try {
            data = await this.ajaxCall('/api/stealthtunnels/service/stats');
        } catch (_e) {
            data = null;
        }
        if (!data || data.status === 'error' || !data.services) {
            if (this._lastData) {
                return;
            }
            if (!this._retryCount) {
                this._retryCount = 1;
                setTimeout(() => { this.onWidgetTick(); }, 800);
                return;
            }
            if (this._retryCount === 1) {
                this._retryCount = 2;
                setTimeout(() => { this.onWidgetTick(); }, 2000);
                return;
            }
            $root.html(`<div class="st-w-empty"><span class="st-w-pill muted"><span class="st-w-dot"></span>${esc(this.translations.unavailable || 'Unavailable')}</span></div>`);
            return;
        }
        this._retryCount = 0;
        this._lastData = data;

        const svc = data.services || {};
        const cfg = data.config || {};
        const clients = data.clients || {};
        const exits = data.exit_nodes || {};
        const issues = Array.isArray(data.issues) ? data.issues : [];

        let healthPill = `<span class="st-w-pill ok"><span class="st-w-dot glow"></span>${esc(this.translations.ok || 'OK')}</span>`;
        if (issues.length > 0) {
            const hasError = issues.some((i) => i && i.severity === 'error');
            const cls = hasError ? 'err' : 'warn';
            healthPill = `<span class="st-w-pill ${cls}"><span class="st-w-dot ${cls} glow"></span>${issues.length} ${esc(this.translations.issues || 'issue(s)')}</span>`;
        }
        const hostHtml = cfg.public_host ? `<span class="st-w-host">${esc(cfg.public_host)}</span>` : '';

        const protoCard = (name, running, enabledFlag, sub, isPortal = false) => {
            let cls = 'muted';
            let text = this.translations.disabled || 'Disabled';
            let dotCls = 'st-w-dot';
            if (isPortal) {
                if (running) {
                    cls = 'info';
                    text = this.translations.enabled || 'Enabled';
                    dotCls = 'st-w-dot glow';
                } else if (enabledFlag === true) {
                    cls = 'warn';
                    text = this.translations.stopped || 'Stopped';
                    dotCls = 'st-w-dot warn glow';
                } else {
                    cls = 'muted';
                    text = this.translations.admin_only || 'Admin Only';
                }
            } else if (enabledFlag === false) {
                cls = 'muted';
                text = this.translations.disabled || 'Disabled';
            } else if (running) {
                cls = 'ok';
                text = this.translations.running || 'Running';
                dotCls = 'st-w-dot glow';
            } else {
                cls = 'err';
                text = this.translations.stopped || 'Stopped';
                dotCls = 'st-w-dot err glow';
            }
            return `
                <div class="st-w-proto">
                    <div class="st-w-proto-hdr">
                        <span class="st-w-proto-name">${esc(name)}</span>
                        <span class="st-w-pill ${cls}"><span class="${dotCls}"></span>${esc(text)}</span>
                    </div>
                    <div class="st-w-proto-sub">${esc(sub)}</div>
                </div>
            `;
        };

        const xraySub = cfg.xray_enabled === false
            ? (this.translations.disabled || 'Disabled')
            : `TCP :${cfg.xray_port || 443}${Number(cfg.xray_fallback_port || 0) > 0 ? ` · FB :${cfg.xray_fallback_port}` : ''}`;
        const hySub = cfg.hysteria_enabled === false
            ? (this.translations.disabled || 'Disabled')
            : `UDP :${cfg.hysteria_port || 443}`;
        const awgSub = cfg.awg_enabled === false
            ? (this.translations.disabled || 'Disabled')
            : `${cfg.awg_interface || 'awg0'} :${cfg.awg_port || 51820}`;
        const portalSub = svc.portal || cfg.portal_enabled
            ? `${this.translations.enabled || 'Enabled'} :${cfg.portal_listen_port || 8444}`
            : (this.translations.admin_only || 'Admin Only');

        const clientOnline = Number(clients.online ?? data.online_clients ?? 0);
        const clientTotal = Number(clients.total ?? data.total_clients ?? 0);
        const txBytes = Number(data.total_tx_bytes || 0);
        const rxBytes = Number(data.total_rx_bytes || 0);
        const trafficText = data.traffic_human || fmtBytes(txBytes + rxBytes);
        const exitTotal = Number(exits.total ?? data.total_exit_nodes ?? 0);
        const exitHealthy = Number(exits.healthy ?? data.healthy_exit_nodes ?? 0);
        const exitCongested = Number(exits.congested || 0);

        let exitSub = this.translations.direct_egress || 'Direct egress';
        if (exitCongested > 0) {
            exitSub = `<span class="st-w-pill warn" style="padding:1px 6px;font-size:10px;">${exitCongested} ${esc(this.translations.congested || 'Congested')}</span>`;
        } else if (exitTotal > 0) {
            exitSub = esc(`${exitHealthy === exitTotal ? 'All healthy' : `${exitTotal - exitHealthy} degraded`}`);
        }

        $root.html(`
            <div class="st-w-top">${healthPill}${hostHtml}</div>
            <div class="st-w-grid">
                ${protoCard('VLESS + Reality', svc.xray, cfg.xray_enabled, xraySub)}
                ${protoCard('Hysteria2', svc.hysteria, cfg.hysteria_enabled, hySub)}
                ${protoCard('AmneziaWG', svc.awg, cfg.awg_enabled, awgSub)}
                ${protoCard('Self-Service Portal', svc.portal, cfg.portal_enabled, portalSub, true)}
            </div>
            <div class="st-w-kpis">
                <div class="st-w-kpi">
                    <span class="st-w-kpi-label">${esc(this.translations.clients || 'Online Clients')}</span>
                    <span class="st-w-kpi-val">${clientOnline} / ${clientTotal}</span>
                    <span class="st-w-kpi-sub">${clientOnline > 0 ? 'Active now' : 'Idle'}</span>
                </div>
                <div class="st-w-kpi">
                    <span class="st-w-kpi-label">${esc(this.translations.traffic || 'Total Traffic')}</span>
                    <span class="st-w-kpi-val">${esc(trafficText)}</span>
                    <span class="st-w-kpi-sub">↑${esc(fmtBytes(txBytes))} ↓${esc(fmtBytes(rxBytes))}</span>
                </div>
                <div class="st-w-kpi">
                    <span class="st-w-kpi-label">${esc(this.translations.exit_nodes || 'Exit Nodes')}</span>
                    <span class="st-w-kpi-val">${exitHealthy} / ${exitTotal}</span>
                    <span class="st-w-kpi-sub">${exitSub}</span>
                </div>
            </div>
        `);
    }
}
