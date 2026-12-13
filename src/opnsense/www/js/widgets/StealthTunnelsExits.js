/*
 * OPNsense Dashboard Widget for os-stealth-tunnels Exit Nodes
 */

const esc = (v) => $('<div>').text(v == null ? '' : String(v)).html();

const injectStyles = () => {
    if (document.getElementById('st-exits-styles')) return;
    const style = document.createElement('style');
    style.id = 'st-exits-styles';
    style.textContent = `
        .st-ex-root { container-type: inline-size; min-width: 0; overflow: hidden; padding: 10px 12px 12px; display: flex; flex-direction: column; gap: 8px; font-variant-numeric: tabular-nums; }
        .st-ex-summary { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding-bottom: 6px; border-bottom: 1px solid rgba(148, 163, 184, 0.18); font-size: 11.5px; }
        .st-ex-pill { display: inline-flex; align-items: center; gap: 5px; padding: 2px 8px; border-radius: 999px; font-size: 11px; font-weight: 600; line-height: 1.3; white-space: nowrap; }
        .st-ex-pill.ok { background: rgba(34, 197, 94, 0.16); color: #22c55e; border: 1px solid rgba(34, 197, 94, 0.38); }
        .st-ex-pill.warn { background: rgba(245, 158, 11, 0.16); color: #f59e0b; border: 1px solid rgba(245, 158, 11, 0.40); }
        .st-ex-pill.err { background: rgba(239, 68, 68, 0.16); color: #ef4444; border: 1px solid rgba(239, 68, 68, 0.40); }
        .st-ex-pill.muted { background: rgba(148, 163, 184, 0.12); color: #9ca3af; border: 1px solid rgba(148, 163, 184, 0.28); }
        .st-ex-dot { width: 6px; height: 6px; border-radius: 50%; background: currentColor; flex-shrink: 0; }
        .st-ex-list { display: flex; flex-direction: column; gap: 6px; }
        .st-ex-row { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; padding: 8px 10px; border-radius: 7px; background: rgba(148, 163, 184, 0.08); border: 1px solid rgba(148, 163, 184, 0.20); }
        .st-ex-main { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1 1 140px; }
        .st-ex-name { font-size: 12.5px; font-weight: 700; line-height: 1.25; }
        .st-ex-ip { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11px; opacity: 0.72; word-break: break-all; }
        .st-ex-meta { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
        .st-ex-load { font-size: 11.5px; opacity: 0.78; white-space: nowrap; }
        .st-ex-empty { text-align: center; padding: 18px 12px; border-radius: 8px; border: 1px dashed rgba(148, 163, 184, 0.30); background: rgba(148, 163, 184, 0.05); display: flex; flex-direction: column; align-items: center; gap: 8px; }
        .st-ex-empty-title { font-size: 12.5px; font-weight: 600; opacity: 0.9; }
        .st-ex-empty-sub { font-size: 11.5px; opacity: 0.68; }
        .st-ex-link { display: inline-flex; align-items: center; gap: 5px; font-size: 11.5px; font-weight: 600; color: #38bdf8; text-decoration: none; padding: 3px 10px; border-radius: 999px; border: 1px solid rgba(56, 189, 248, 0.38); background: rgba(56, 189, 248, 0.10); }
        .st-ex-link:hover { background: rgba(56, 189, 248, 0.20); color: #7dd3fc; text-decoration: none; }
    `;
    document.head.appendChild(style);
};

export default class StealthTunnelsExits extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 30;
        this._lastData = null;
        this._retryCount = 0;
    }

    getGridOptions() {
        return {
            minW: 4,
            sizeToContent: 380
        };
    }

    getMarkup() {
        injectStyles();
        const $container = $('<div class="st-ex-root" id="stealthtunnels-exits-widget-body"></div>');
        $container.html('<div class="st-ex-empty"><div class="st-ex-empty-sub">Loading...</div></div>');
        return $container;
    }

    async onWidgetTick() {
        const $root = $('#stealthtunnels-exits-widget-body');
        let data = null;
        try {
            data = await this.ajaxCall('/api/stealthtunnels/exit_node/search');
        } catch (_e) {
            data = null;
        }
        if (!data || !Array.isArray(data.rows)) {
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
            $root.html(`<div class="st-ex-empty"><span class="st-ex-pill muted"><span class="st-ex-dot"></span>${esc(this.translations.unavailable || 'Unavailable')}</span></div>`);
            return;
        }
        this._retryCount = 0;
        this._lastData = data;
        const enabled = data.rows.filter((r) => String(r.enabled) === '1');
        if (enabled.length === 0) {
            $root.html(`
                <div class="st-ex-empty">
                    <div class="st-ex-empty-title">${esc(this.translations.direct_egress || 'Direct router egress active')}</div>
                    <div class="st-ex-empty-sub">${esc(this.translations.no_exits || 'No upstream exit nodes enabled')}</div>
                    <a class="st-ex-link" href="/ui/stealthtunnels/index/routing">${esc(this.translations.manage_exits || 'Manage Exits')} &rarr;</a>
                </div>
            `);
            return;
        }

        let healthyCount = 0;
        let congestedCount = 0;
        let downCount = 0;

        const itemsHtml = enabled.map((r) => {
            const name = `${r.flag ? r.flag + ' ' : ''}${r.name || r.tag || r.host || '-'}`;
            const ip = r.exit_ip_v4 || r.exit_ip || r.exit_ip_v6 || '-';
            let stCls = 'muted';
            let stText = this.translations.unknown || 'Unknown';
            if (r.healthy === '1' && r.congested === '1') {
                stCls = 'warn';
                stText = this.translations.congested || 'Congested';
                congestedCount++;
            } else if (r.healthy === '1') {
                stCls = 'ok';
                stText = this.translations.healthy || 'Healthy';
                healthyCount++;
            } else if (r.healthy === '0') {
                stCls = 'err';
                stText = this.translations.down || 'Down';
                downCount++;
            }

            let rttHtml = `<span class="st-ex-pill muted">-</span>`;
            if (r.latency_ms != null && r.latency_ms !== '') {
                const ms = Number(r.latency_ms);
                const rttCls = ms < 80 ? 'ok' : (ms < 180 ? 'warn' : 'err');
                rttHtml = `<span class="st-ex-pill ${rttCls}">${esc(ms)} ms</span>`;
            }

            const conns = Number(r.active_connections || 0);
            const mbps = Number(r.current_mbps || 0);
            const loadText = `${conns} conn · ${mbps.toFixed(1)} Mbps`;

            return `
                <div class="st-ex-row">
                    <div class="st-ex-main">
                        <div class="st-ex-name">${esc(name)}</div>
                        <div class="st-ex-ip">${esc(ip)}</div>
                    </div>
                    <div class="st-ex-meta">
                        <span class="st-ex-pill ${stCls}"><span class="st-ex-dot"></span>${esc(stText)}</span>
                        ${rttHtml}
                        <span class="st-ex-load">${esc(loadText)}</span>
                    </div>
                </div>
            `;
        }).join('');

        const summaryHtml = `
            <div class="st-ex-summary">
                <span class="st-ex-pill ok"><span class="st-ex-dot"></span>${healthyCount} ${esc(this.translations.healthy || 'Healthy')}</span>
                ${congestedCount > 0 ? `<span class="st-ex-pill warn"><span class="st-ex-dot"></span>${congestedCount} ${esc(this.translations.congested || 'Congested')}</span>` : ''}
                ${downCount > 0 ? `<span class="st-ex-pill err"><span class="st-ex-dot"></span>${downCount} ${esc(this.translations.down || 'Down')}</span>` : ''}
            </div>
        `;

        $root.html(`${summaryHtml}<div class="st-ex-list">${itemsHtml}</div>`);
    }
}
