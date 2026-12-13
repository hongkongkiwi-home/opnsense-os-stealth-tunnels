/*
 * OPNsense Dashboard Widget for os-stealth-tunnels
 */
import BaseTableWidget from "./BaseTableWidget.js";

const esc = (v) => $('<div>').text(v == null ? '' : String(v)).html();
const label = (cls, text) => `<span class="label label-${cls}">${esc(text)}</span>`;

export default class StealthTunnels extends BaseTableWidget {
    constructor() {
        super();
        this.tickTimeout = 15;
    }

    getGridOptions() {
        return {
            sizeToContent: 320
        };
    }

    getMarkup() {
        const $container = $('<div></div>');
        const $table = this.createTable('stealthtunnels-widget-table', {
            headerPosition: 'left'
        });
        $container.append($table);
        return $container;
    }

    async onWidgetTick() {
        const data = await this.ajaxCall('/api/stealthtunnels/service/stats');
        if (!data || data.status === 'error' || !data.services) {
            this.updateTable('stealthtunnels-widget-table', [
                [[this.translations.status], label('default', this.translations.unavailable)]
            ]);
            return;
        }
        const svc = data.services || {};
        const cfg = data.config || {};
        const clients = data.clients || {};
        const exits = data.exit_nodes || {};
        const coreStatus = (running, enabledFlag) => {
            if (enabledFlag === false) {
                return label('default', this.translations.disabled);
            }
            return running
                ? label('success', this.translations.running)
                : label('danger', this.translations.stopped);
        };

        const exitTotal = Number(exits.total || 0);
        const exitHealthy = Number(exits.healthy || 0);
        const exitCongested = Number(exits.congested || 0);
        let exitHtml = `${exitHealthy} / ${exitTotal}`;
        if (exitCongested > 0) {
            exitHtml += ` ${label('warning', `${exitCongested} ${this.translations.congested}`)}`;
        }

        const issues = Array.isArray(data.issues) ? data.issues : [];
        let healthHtml = label('success', this.translations.ok);
        if (issues.length > 0) {
            const hasError = issues.some((i) => i && i.severity === 'error');
            healthHtml = label(hasError ? 'danger' : 'warning', `${issues.length} ${this.translations.issues}`);
        }

        const rows = [
            [[this.translations.xray], coreStatus(svc.xray, cfg.xray_enabled)],
            [[this.translations.hysteria], coreStatus(svc.hysteria, cfg.hysteria_enabled)],
            [[this.translations.awg], coreStatus(svc.awg, cfg.awg_enabled)],
            [[this.translations.portal], svc.portal ? label('info', this.translations.enabled) : label('default', this.translations.disabled)],
            [[this.translations.clients], esc(`${clients.online || 0} / ${clients.total || 0}`)],
            [[this.translations.traffic], esc(data.traffic_human || '0 B')],
            [[this.translations.exit_nodes], exitHtml],
            [[this.translations.health], healthHtml],
        ];
        this.updateTable('stealthtunnels-widget-table', rows);
    }
}
