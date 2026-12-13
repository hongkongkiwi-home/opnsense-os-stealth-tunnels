/*
 * OPNsense Dashboard Widget for os-stealth-tunnels
 */
import BaseTableWidget from "./BaseTableWidget.js";

export default class StealthTunnels extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 15;
    }

    getGridOptions() {
        return {
            sizeToContent: 280
        };
    }

    getMarkup() {
        let $container = $('<div></div>');
        let $table = this.createTable('stealthtunnels-widget-table', {
            headerPosition: 'left'
        });
        $container.append($table);
        return $container;
    }

    async onWidgetTick() {
        const data = await this.ajaxCall('/api/stealthtunnels/service/stats');
        if (!data || !data.services) {
            return;
        }
        const badge = (ok, onTxt, offTxt) =>
            ok
                ? `<span class="badge bg-success">${onTxt || 'Running'}</span>`
                : `<span class="badge bg-danger">${offTxt || 'Stopped'}</span>`;
        const svc = data.services || {};
        const clients = data.clients || {};
        const exits = data.exit_nodes || {};
        const rows = [
            [['VLESS + Reality (Xray)'], badge(svc.xray)],
            [['Hysteria2 (QUIC)'], badge(svc.hysteria)],
            [['AmneziaWG (UDP)'], badge(svc.awg)],
            [['Online Clients'], `${clients.online || 0} / ${clients.total || 0}`],
            [['Total Traffic'], data.traffic_human || '0 B'],
            [['Healthy Exit Nodes'], `${exits.healthy || 0} / ${exits.total || 0}`],
            [['Self-Service Portal'], svc.portal ? '<span class="badge bg-info">Enabled</span>' : '<span class="badge bg-secondary">Disabled</span>']
        ];
        this.updateTable('stealthtunnels-widget-table', rows);
    }
}
