/*
 * OPNsense Dashboard Widget for os-stealth-tunnels Exit Nodes
 */
import BaseTableWidget from "./BaseTableWidget.js";

const esc = (v) => $('<div>').text(v == null ? '' : String(v)).html();
const label = (cls, text) => `<span class="label label-${cls}">${esc(text)}</span>`;

export default class StealthTunnelsExits extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 30;
    }

    getGridOptions() {
        return {
            sizeToContent: 360
        };
    }

    getMarkup() {
        const $container = $('<div></div>');
        const $table = this.createTable('stealthtunnels-exits-widget-table', {
            headerPosition: 'top',
            headers: [
                this.translations.exit_node,
                this.translations.status,
                this.translations.latency,
                this.translations.load,
            ]
        });
        $container.append($table);
        return $container;
    }

    async onWidgetTick() {
        const data = await this.ajaxCall('/api/stealthtunnels/exit_node/search');
        if (!data || !Array.isArray(data.rows)) {
            this.updateTable('stealthtunnels-exits-widget-table', [
                [label('default', this.translations.unavailable), '', '', '']
            ]);
            return;
        }
        const enabled = data.rows.filter((r) => String(r.enabled) === '1');
        if (enabled.length === 0) {
            this.updateTable('stealthtunnels-exits-widget-table', [
                [esc(this.translations.no_exits), '', '', '']
            ]);
            return;
        }
        const rows = enabled.map((r) => {
            const name = `${r.flag ? r.flag + ' ' : ''}${r.name || r.tag || r.host || '-'}`;
            let statusHtml = label('default', this.translations.unknown);
            if (r.healthy === '1' && r.congested === '1') {
                statusHtml = label('warning', this.translations.congested);
            } else if (r.healthy === '1') {
                statusHtml = label('success', this.translations.healthy);
            } else if (r.healthy === '0') {
                statusHtml = label('danger', this.translations.down);
            }
            const latency = r.latency_ms != null && r.latency_ms !== ''
                ? `${Number(r.latency_ms)} ms`
                : '-';
            const conns = Number(r.active_connections || 0);
            const mbps = Number(r.current_mbps || 0);
            const load = (conns === 0 && mbps === 0 && r.exit_ip)
                ? r.exit_ip
                : `${conns} conn / ${mbps.toFixed(1)} Mbps`;
            return [esc(name), statusHtml, esc(latency), esc(load)];
        });
        this.updateTable('stealthtunnels-exits-widget-table', rows);
    }
}
