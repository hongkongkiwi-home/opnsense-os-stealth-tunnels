{#
 # OPNsense Stealth Tunnels — Unified Control Plane
 # Sidebar sections: overview, clients, routing, settings, diagnostics
 #}
{% set curSection = section|default('overview') %}
<style>
    .stealthtunnels-header {
        display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap;
        gap: 12px; margin-bottom: 14px;
    }
    .stealthtunnels-header-title h3 { margin: 0; font-size: 21px; font-weight: 700; display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
    .stealthtunnels-header-title p { margin: 0; font-size: 13px; opacity: 0.80; }
    .stealthtunnels-header-actions { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
    .stealthtunnels-ov-meta { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin-top: 6px; font-size: 12px; opacity: 0.85; font-variant-numeric: tabular-nums; }
    .stealthtunnels-ov-panels {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(460px, 1fr));
        gap: 14px;
        align-items: start;
    }
    .stealthtunnels-ov-panels > .panel {
        min-width: 0;
        overflow: hidden;
        margin-bottom: 0;
    }
    .stealthtunnels-table-wrap {
        width: 100%;
        max-width: 100%;
        overflow-x: auto;
        padding-bottom: 16px;
        -webkit-overflow-scrolling: touch;
    }
    .stealthtunnels-table-wrap .table-responsive {
        overflow-x: auto;
        padding-bottom: 16px;
    }
    .stealthtunnels-table-wrap .bootgrid-table { width: 100%; min-width: 760px; margin-bottom: 0; }
    .stealthtunnels-table-wrap .bootgrid-table th { white-space: nowrap; }
    .stealthtunnels-table-wrap .bootgrid-table td.no-results,
    .stealthtunnels-table-wrap td.no-results {
        padding: 20px 12px 26px !important;
        line-height: 1.6 !important;
        height: auto !important;
    }
    .stealthtunnels-table-wrap .tabulator .tabulator-tableholder { min-height: 76px !important; }
    .stealthtunnels-table-wrap .tabulator .tabulator-placeholder { padding: 14px 12px 24px !important; }
    .stealthtunnels-table-wrap .tabulator .tabulator-col[tabulator-field="healthy"] { min-width: 82px !important; }
    #maintabs.nav-tabs, #settings-tabs.nav-tabs { display: flex; flex-wrap: wrap; gap: 2px; }
    #frm_general_settings .advanced_mode,
    #frm_general_settings tr.advanced_mode_row,
    #frm_general_settings .stealthtunnels-native-adv-hidden { display: none !important; }
    #frm_general_settings td > span:has(#show_advanced_frm_general_settings) { display: none !important; }
    .stealthtunnels-host-chip {
        font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
        font-size: 11.5px; padding: 2px 8px; border-radius: 999px;
        background: rgba(148, 163, 184, 0.12); border: 1px solid rgba(148, 163, 184, 0.28);
    }

    .stealthtunnels-card-grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
        gap: 14px;
        margin-bottom: 18px;
        font-variant-numeric: tabular-nums;
    }
    .stealthtunnels-stat-card {
        background: rgba(148, 163, 184, 0.06);
        border: 1px solid rgba(148, 163, 184, 0.24);
        border-radius: 8px;
        padding: 14px 16px;
        display: flex;
        flex-direction: column;
        justify-content: space-between;
        transition: border-color 0.15s ease, background 0.15s ease;
    }
    .stealthtunnels-stat-card:hover {
        border-color: rgba(56, 189, 248, 0.45);
        background: rgba(148, 163, 184, 0.09);
    }
    .stealthtunnels-stat-card h5 {
        margin: 0 0 8px; font-size: 11.5px; font-weight: 700;
        text-transform: uppercase; letter-spacing: 0.05em; opacity: 0.78;
        display: flex; align-items: center; gap: 7px;
    }
    .stealthtunnels-stat-card h5 i { opacity: 0.85; color: #38bdf8; }
    .stealthtunnels-stat-val { font-size: 20px; font-weight: 700; line-height: 1.3; }
    .stealthtunnels-stat-sub { font-size: 12px; opacity: 0.76; margin-top: 5px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
    .stealthtunnels-stat-actions { margin-top: 10px; padding-top: 8px; border-top: 1px solid rgba(148, 163, 184, 0.16); display: flex; gap: 6px; flex-wrap: wrap; align-items: center; min-height: 26px; }

    .stealthtunnels-badge {
        display: inline-flex; align-items: center; gap: 6px; padding: 3px 9px; border-radius: 999px;
        font-size: 11.5px; font-weight: 600; line-height: 1.3; margin-right: 3px; margin-bottom: 2px;
        white-space: nowrap;
    }
    .stealthtunnels-badge-ok { background: rgba(34, 197, 94, 0.16); color: #22c55e; border: 1px solid rgba(34, 197, 94, 0.38); }
    .stealthtunnels-badge-warn { background: rgba(245, 158, 11, 0.16); color: #f59e0b; border: 1px solid rgba(245, 158, 11, 0.40); }
    .stealthtunnels-badge-err { background: rgba(239, 68, 68, 0.16); color: #ef4444; border: 1px solid rgba(239, 68, 68, 0.40); }
    .stealthtunnels-badge-info { background: rgba(56, 189, 248, 0.16); color: #38bdf8; border: 1px solid rgba(56, 189, 248, 0.38); }
    .stealthtunnels-badge-muted { background: rgba(148, 163, 184, 0.12); color: #9ca3af; border: 1px solid rgba(148, 163, 184, 0.28); }
    .stealthtunnels-dot { width: 7px; height: 7px; border-radius: 50%; display: inline-block; flex-shrink: 0; background: currentColor; }
    .stealthtunnels-dot.ok { box-shadow: 0 0 0 3px rgba(34, 197, 94, 0.22); }
    .stealthtunnels-dot.warn { box-shadow: 0 0 0 3px rgba(245, 158, 11, 0.24); }
    .stealthtunnels-dot.err { box-shadow: 0 0 0 3px rgba(239, 68, 68, 0.24); }
    .stealthtunnels-dot.muted { box-shadow: none; opacity: 0.7; }
    .stealthtunnels-empty-state {
        text-align: center; padding: 22px 14px;
        display: flex; flex-direction: column; align-items: center; gap: 8px;
    }
    .stealthtunnels-empty-state i { font-size: 20px; opacity: 0.55; color: #38bdf8; }
    .stealthtunnels-empty-title { font-size: 13px; font-weight: 600; opacity: 0.9; }
    .stealthtunnels-empty-sub { font-size: 12px; opacity: 0.7; }

    .stealthtunnels-qr-box {
        text-align: center; padding: 14px; background: #ffffff; color: #0f172a;
        border: 1px solid rgba(128, 128, 128, 0.3); border-radius: 6px; margin-bottom: 10px;
    }
    .stealthtunnels-qr-box svg, .stealthtunnels-qr-box canvas { display: inline-block; max-width: 100%; height: auto; }
    .stealthtunnels-code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; word-break: break-all; }

    .stealthtunnels-pbar {
        background: rgba(128, 128, 128, 0.2); border-radius: 999px; height: 6px;
        width: 100%; overflow: hidden; margin-top: 4px;
    }
    .stealthtunnels-pbar-fill { background: #337ab7; height: 100%; transition: width 0.2s ease; }
    .stealthtunnels-pbar-fill.warn { background: #f0ad4e; }
    .stealthtunnels-pbar-fill.err { background: #d9534f; }

    .stealthtunnels-toolbar {
        display: flex; flex-wrap: wrap; gap: 8px; align-items: center;
        margin-bottom: 12px; padding: 10px 12px;
        background: rgba(128, 128, 128, 0.05);
        border: 1px solid rgba(128, 128, 128, 0.22);
        border-radius: 5px;
    }
    .stealthtunnels-toolbar-label { font-size: 11px; font-weight: 700; text-transform: uppercase; opacity: 0.7; margin-right: 4px; }
    .stealthtunnels-adv-toggle {
        display: inline-flex; align-items: center; gap: 6px; margin: 0; padding: 5px 10px;
        border: 1px solid rgba(128, 128, 128, 0.35); border-radius: 4px;
        background: rgba(128, 128, 128, 0.08); font-size: 12px; font-weight: 600;
        cursor: pointer; user-select: none;
    }
    .stealthtunnels-adv-toggle input { margin: 0; cursor: pointer; }
    .stealthtunnels-panel-hdr {
        display: flex; align-items: center; justify-content: space-between;
        flex-wrap: wrap; gap: 8px;
    }
    .stealthtunnels-maint-grid { display: flex; flex-wrap: wrap; gap: 14px; }
    .stealthtunnels-maint-card {
        flex: 1 1 280px;
        border: 1px solid rgba(128, 128, 128, 0.25);
        border-radius: 6px;
        padding: 14px 16px;
        background: rgba(128, 128, 128, 0.04);
    }
    .stealthtunnels-maint-card h4 { margin: 0 0 6px; font-size: 14px; font-weight: 700; }
    .stealthtunnels-maint-card p { font-size: 12px; opacity: 0.8; margin-bottom: 12px; }
    .stealthtunnels-sec-hidden { display: none !important; }
    .stealthtunnels-adv-hidden { display: none !important; }
    .stealthtunnels-sec-nav {
        display: inline-flex; flex-wrap: wrap; gap: 6px; margin-bottom: 16px;
        padding: 6px; border: 1px solid rgba(148, 163, 184, 0.24);
        border-radius: 10px; background: rgba(148, 163, 184, 0.06);
    }
    .stealthtunnels-sec-nav .btn { border-radius: 7px; font-weight: 600; padding: 5px 12px; }
    .stealthtunnels-user-card {
        border: 1px solid rgba(128, 128, 128, 0.28);
        border-radius: 6px;
        margin-bottom: 12px;
        background: rgba(128, 128, 128, 0.02);
        overflow: hidden;
    }
    .stealthtunnels-unattached-card { border-style: dashed; }
    .stealthtunnels-user-card-hdr {
        display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap;
        gap: 10px; padding: 10px 14px;
        background: rgba(128, 128, 128, 0.07);
        border-bottom: 1px solid rgba(128, 128, 128, 0.2);
    }
    .stealthtunnels-user-card.collapsed .stealthtunnels-user-card-hdr { border-bottom: none; }
    .stealthtunnels-user-card.collapsed .stealthtunnels-user-card-body { display: none; }
    .stealthtunnels-user-card-title { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; min-width: 220px; }
    .stealthtunnels-user-card-meta { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; font-size: 12px; }
    .stealthtunnels-user-card-actions { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; }
    .stealthtunnels-user-card-body { padding: 0; width: 100%; max-width: 100%; overflow-x: auto; -webkit-overflow-scrolling: touch; }
    .stealthtunnels-group-table { margin-bottom: 0; font-size: 12px; width: 100%; min-width: 720px; }
    .stealthtunnels-group-table > thead > tr > th { font-size: 11px; text-transform: uppercase; opacity: 0.72; border-top: none; white-space: nowrap; }
    .stealthtunnels-group-table td:last-child, .stealthtunnels-group-table th:last-child { white-space: nowrap; }
    .stealthtunnels-group-table .st-dev-name { min-width: 150px; word-break: normal; overflow-wrap: break-word; white-space: normal; }
    .stealthtunnels-view-switch { display: inline-flex; gap: 2px; }
    .stealthtunnels-filter-pill { border-radius: 999px; }
    .stealthtunnels-collapse-btn { cursor: pointer; background: transparent; border: none; padding: 2px 6px; color: inherit; opacity: 0.8; }
    #stealthtunnels-alerts { margin-bottom: 12px; }
    #exportClientModal .nav-tabs { display: flex; flex-wrap: wrap; gap: 2px; }
    .stealthtunnels-rp-picker { background: rgba(128,128,128,0.04); border: 1px solid rgba(128,128,128,0.22); border-radius: 6px; padding: 10px 12px; margin-bottom: 10px; }
    .stealthtunnels-rp-pills { display: flex; flex-wrap: wrap; gap: 5px; margin: 8px 0; }
    .stealthtunnels-rp-pill { border-radius: 999px; font-size: 11.5px; padding: 3px 10px; border: 1px solid rgba(128,128,128,0.3); background: transparent; cursor: pointer; }
    .stealthtunnels-rp-pill.active { background: #337ab7; color: #fff; border-color: #2e6da4; }
    .stealthtunnels-rp-pill .badge { margin-left: 4px; font-size: 10px; padding: 1px 5px; background: rgba(0,0,0,0.14); color: inherit; }
    .stealthtunnels-rp-pill.active .badge { background: rgba(255,255,255,0.25); }
    .stealthtunnels-rp-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 6px; max-height: 220px; overflow-y: auto; padding: 2px; }
    .stealthtunnels-rp-card { display: flex; align-items: flex-start; gap: 6px; padding: 6px 8px; border: 1px solid rgba(128,128,128,0.24); border-radius: 4px; cursor: pointer; font-size: 12px; line-height: 1.25; user-select: none; }
    .stealthtunnels-rp-card:hover { border-color: #337ab7; }
    .stealthtunnels-rp-card.selected { border-color: #337ab7; background: rgba(51,122,183,0.12); }
    .stealthtunnels-rp-card-title { font-weight: 600; }
    .stealthtunnels-rp-card-meta { font-size: 10.5px; opacity: 0.72; }
    .stealthtunnels-rp-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 8px; padding-top: 8px; border-top: 1px solid rgba(128,128,128,0.2); }
    .stealthtunnels-rp-dialog-wide .modal-dialog { width: 92%; max-width: 920px; }
    .stealthtunnels-feed-chips { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 6px; }
    .stealthtunnels-feed-chip { font-size: 11px; padding: 2px 8px; border-radius: 999px; border: 1px solid rgba(56,189,248,0.4); background: rgba(56,189,248,0.12); color: #38bdf8; cursor: pointer; }
    .stealthtunnels-feed-chip:hover { background: rgba(56,189,248,0.22); }
</style>

<script>
$(document).ready(function () {
    // --- Shared UI Helpers ---
    function esc(s) {
        return $('<div>').text(s === undefined || s === null ? '' : String(s)).html();
    }

    function fmtBytes(b) {
        b = Number(b || 0);
        if (b < 1024) return b + ' B';
        if (b < 1048576) return (b / 1024).toFixed(1) + ' KB';
        if (b < 1073741824) return (b / 1048576).toFixed(1) + ' MB';
        return (b / 1073741824).toFixed(2) + ' GB';
    }

    function showAlert(msg, kind, recommendation) {
        const cls = kind === 'err' ? 'alert-danger' : (kind === 'warn' ? 'alert-warning' : (kind === 'info' ? 'alert-info' : 'alert-success'));
        let inner = '<span>' + esc(msg) + '</span>';
        if (recommendation) {
            inner += '<div style="margin-top:4px;font-size:12px;"><strong>Recommendation:</strong> ' + esc(recommendation) + '</div>';
        }
        const box = $('<div class="alert ' + cls + ' alert-dismissible" role="alert" style="margin-bottom:8px;">' +
            '<button type="button" class="close" data-dismiss="alert" aria-label="Close"><span aria-hidden="true">&times;</span></button>' +
            inner + '</div>');
        $('#stealthtunnels-alerts').empty().append(box);
        if (kind !== 'err') {
            setTimeout(function () { box.fadeOut(250, function () { $(this).remove(); }); }, 5000);
        }
    }

    function copyText(text, $btn) {
        if (!text) { showAlert('Nothing to copy yet.', 'warn'); return; }
        function done(ok) {
            if (ok) {
                if ($btn && $btn.length) {
                    const orig = $btn.text();
                    $btn.text('Copied!');
                    setTimeout(function () { $btn.text(orig); }, 1400);
                }
            } else {
                showAlert('Browser blocked clipboard write — select text manually.', 'warn');
            }
        }
        if (navigator.clipboard && window.isSecureContext) {
            navigator.clipboard.writeText(text).then(function () { done(true); }, function () { done(false); });
        } else {
            const ta = document.createElement('textarea');
            ta.value = text;
            ta.style.position = 'fixed';
            ta.style.opacity = '0';
            document.body.appendChild(ta);
            ta.select();
            let ok = false;
            try { ok = document.execCommand('copy'); } catch (_) {}
            ta.remove();
            done(ok);
        }
    }

    function downloadText(filename, content) {
        if (!content) return;
        const blob = new Blob([content], { type: 'text/plain;charset=utf-8' });
        const a = document.createElement('a');
        a.href = URL.createObjectURL(blob);
        a.download = filename;
        document.body.appendChild(a);
        a.click();
        setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 500);
    }

    function postApi(url, payload, $btn, onOk, errMsg) {
        if ($btn && $btn.length) $btn.prop('disabled', true);
        $.ajax({
            url: url,
            type: 'POST',
            data: payload || {},
            dataType: 'json'
        }).done(function (res) {
            if (onOk) onOk(res);
        }).fail(function (xhr) {
            showAlert((errMsg || 'Request failed') + (xhr && xhr.status ? ' (HTTP ' + xhr.status + ')' : ''), 'err');
        }).always(function () {
            if ($btn && $btn.length) $btn.prop('disabled', false);
        });
    }

    function getApi(url, $btn, onOk, errMsg) {
        if ($btn && $btn.length) $btn.prop('disabled', true);
        $.ajax({
            url: url,
            type: 'GET',
            dataType: 'json'
        }).done(function (res) {
            if (onOk) onOk(res);
        }).fail(function (xhr) {
            showAlert((errMsg || 'Request failed') + (xhr && xhr.status ? ' (HTTP ' + xhr.status + ')' : ''), 'err');
        }).always(function () {
            if ($btn && $btn.length) $btn.prop('disabled', false);
        });
    }

    $(document).on('click', '.stealthtunnels-copy-btn', function () {
        const $btn = $(this);
        const target = $($btn.data('target'));
        if (target.length) copyText(target.val(), $btn);
    });

    $(document).ajaxError(function (_evt, xhr, settings) {
        if (!settings || !settings.url || settings.url.indexOf('/api/stealthtunnels/') === -1) return;
        let detail = '';
        try {
            const j = xhr.responseJSON || JSON.parse(xhr.responseText || '{}');
            detail = j.errorMessage || j.message || '';
        } catch (_) {}
        const status = xhr && xhr.status ? ('HTTP ' + xhr.status) : 'Network error';
        showAlert('API error on ' + settings.url + ' (' + status + ')' + (detail ? ': ' + detail : ''), 'err');
    });

    function activateHashTab(selector) {
        const hash = window.location.hash;
        if (hash && /^#[a-zA-Z0-9_-]+$/.test(hash) && $(selector + ' a[href="' + hash + '"]').length) {
            $(selector + ' a[href="' + hash + '"]').tab('show');
            return hash;
        }
        return '';
    }

    {% if curSection in ['clients', 'routing'] %}
    // --- Pure-JS ISO 18004 QR SVG Generator (Zero external CDN dependencies) ---
    const QR_AP = [
        [],[],[6,18],[6,22],[6,26],[6,30],[6,34],
        [6,22,38],[6,24,42],[6,26,46],[6,28,50],[6,30,54],[6,32,58],[6,34,62],
        [6,26,46,66],[6,26,48,70],[6,26,50,74],[6,30,54,78],[6,30,56,82],[6,30,58,86],[6,34,62,90],
        [6,28,50,72,94],[6,26,50,74,98],[6,30,54,78,102],[6,28,54,80,106],[6,32,58,84,110],[6,30,58,86,114],[6,34,62,90,118],
        [6,26,50,74,98,122],[6,30,54,78,102,126],[6,26,52,78,104,130],[6,30,56,82,108,134],[6,34,60,86,112,138],[6,30,58,86,114,142],[6,34,62,90,118,146],
        [6,30,54,78,102,126,150],[6,24,50,76,102,128,154],[6,28,54,80,106,132,158],[6,32,58,84,110,136,162],[6,26,54,82,110,138,166],[6,30,58,86,114,142,170]
    ];
    const QR_ECL = [
        [0,0],[7,1],[10,1],[15,1],[20,1],[26,1],[18,2],[20,2],[24,2],[30,2],[18,4],
        [20,4],[24,4],[26,4],[30,4],[22,6],[24,6],[28,6],[30,6],[28,7],[28,8],
        [28,8],[28,9],[30,9],[30,10],[26,12],[28,12],[30,12],[30,13],[30,14],[30,15],
        [30,16],[30,17],[30,18],[30,19],[30,19],[30,20],[30,21],[30,22],[30,24],[30,25]
    ];
    const GF_EXP = new Uint8Array(512), GF_LOG = new Uint8Array(256);
    for (let x = 1, i = 0; i < 255; i++) { GF_EXP[i] = x; GF_LOG[x] = i; x <<= 1; if (x & 256) x ^= 285; }
    for (let i = 255; i < 512; i++) GF_EXP[i] = GF_EXP[i - 255];
    function gfMul(a, b) { return a && b ? GF_EXP[GF_LOG[a] + GF_LOG[b]] : 0; }
    function rsRem(data, ecLen) {
        let g = [1];
        for (let i = 0; i < ecLen; i++) {
            const ng = new Array(g.length + 1).fill(0);
            for (let j = 0; j < g.length; j++) { ng[j] ^= g[j]; ng[j + 1] ^= gfMul(g[j], GF_EXP[i]); }
            g = ng;
        }
        const res = new Uint8Array(data.length + ecLen);
        res.set(data);
        for (let i = 0; i < data.length; i++) {
            const f = res[i];
            if (f) for (let j = 0; j < g.length; j++) res[i + j] ^= gfMul(g[j], f);
        }
        return res.slice(data.length);
    }
    function makeQrSvg(text, px) {
        const bytes = new TextEncoder().encode(text);
        let ver = 0, n = 0, func = null, totalCW = 0, dataCW = 0, ecPer = 0, nb = 0;
        for (let v = 1; v <= 40; v++) {
            n = 17 + 4 * v;
            const f = Array.from({ length: n }, () => new Uint8Array(n));
            const mark = (r, c, h, w) => { for (let i = r; i < r + h; i++) for (let j = c; j < c + w; j++) if (i >= 0 && i < n && j >= 0 && j < n) f[i][j] = 1; };
            mark(0, 0, 9, 9); mark(0, n - 8, 9, 8); mark(n - 8, 0, 8, 9);
            for (let i = 8; i < n - 8; i++) { f[6][i] = 1; f[i][6] = 1; }
            for (const r of QR_AP[v]) for (const c of QR_AP[v]) {
                if ((r === 6 && c === 6) || (r === 6 && c === n - 7) || (r === n - 7 && c === 6)) continue;
                mark(r - 2, c - 2, 5, 5);
            }
            if (v >= 7) { mark(0, n - 11, 6, 3); mark(n - 11, 0, 3, 6); }
            let free = 0;
            for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) if (!f[i][j]) free++;
            totalCW = free >> 3; ecPer = QR_ECL[v][0]; nb = QR_ECL[v][1]; dataCW = totalCW - ecPer * nb;
            if (bytes.length * 8 + 4 + (v <= 9 ? 8 : 16) <= dataCW * 8) { ver = v; func = f; break; }
        }
        if (!ver) return '';
        const bits = [];
        const pushBits = (val, len) => { for (let i = len - 1; i >= 0; i--) bits.push((val >> i) & 1); };
        pushBits(4, 4); pushBits(bytes.length, ver <= 9 ? 8 : 16);
        for (const b of bytes) pushBits(b, 8);
        for (let i = 0; i < 4 && bits.length < dataCW * 8; i++) bits.push(0);
        while (bits.length % 8) bits.push(0);
        const cw = [];
        for (let i = 0; i < bits.length; i += 8) { let b = 0; for (let j = 0; j < 8; j++) b = (b << 1) | bits[i + j]; cw.push(b); }
        for (let p = 0; cw.length < dataCW; p++) cw.push(p % 2 ? 17 : 236);
        const k = Math.floor(dataCW / nb), g2 = dataCW % nb, g1 = nb - g2;
        const dBlocks = [], eBlocks = [];
        let off = 0;
        for (let b = 0; b < nb; b++) { const len = b < g1 ? k : k + 1; const blk = cw.slice(off, off + len); off += len; dBlocks.push(blk); eBlocks.push(rsRem(blk, ecPer)); }
        const finalCW = [];
        for (let i = 0; i < k + 1; i++) for (const blk of dBlocks) if (i < blk.length) finalCW.push(blk[i]);
        for (let i = 0; i < ecPer; i++) for (const blk of eBlocks) finalCW.push(blk[i]);
        const base = Array.from({ length: n }, () => new Uint8Array(n));
        const setFinder = (r0, c0) => {
            for (let r = -1; r <= 7; r++) for (let c = -1; c <= 7; c++) {
                const rr = r0 + r, cc = c0 + c;
                if (rr < 0 || rr >= n || cc < 0 || cc >= n) continue;
                base[rr][cc] = (r >= 0 && r <= 6 && c >= 0 && c <= 6 && (r === 0 || r === 6 || c === 0 || c === 6 || (r >= 2 && r <= 4 && c >= 2 && c <= 4))) ? 1 : 0;
            }
        };
        setFinder(0, 0); setFinder(0, n - 7); setFinder(n - 7, 0);
        for (let i = 8; i < n - 8; i++) { base[6][i] = (i % 2 === 0) ? 1 : 0; base[i][6] = (i % 2 === 0) ? 1 : 0; }
        for (const r0 of QR_AP[ver]) for (const c0 of QR_AP[ver]) {
            if ((r0 === 6 && c0 === 6) || (r0 === 6 && c0 === n - 7) || (r0 === n - 7 && c0 === 6)) continue;
            for (let r = -2; r <= 2; r++) for (let c = -2; c <= 2; c++) base[r0 + r][c0 + c] = Math.max(Math.abs(r), Math.abs(c)) !== 1 ? 1 : 0;
        }
        base[n - 8][8] = 1;
        if (ver >= 7) {
            let rem = ver << 12;
            for (let i = 5; i >= 0; i--) if ((rem >> (i + 12)) & 1) rem ^= 0x1f25 << i;
            const vb = (ver << 12) | rem;
            for (let i = 0; i < 18; i++) { const b = (vb >> i) & 1, a = Math.floor(i / 3), c = n - 11 + (i % 3); base[a][c] = b; base[c][a] = b; }
        }
        let bitIdx = 0, dir = -1;
        const totalBits = finalCW.length * 8;
        for (let col = n - 1; col >= 1; col -= 2) {
            if (col === 6) col--;
            for (let i = 0; i < n; i++) {
                const r = dir === -1 ? n - 1 - i : i;
                for (let dc = 0; dc < 2; dc++) {
                    const c = col - dc;
                    if (!func[r][c]) {
                        base[r][c] = bitIdx < totalBits ? ((finalCW[bitIdx >> 3] >> (7 - (bitIdx & 7))) & 1) : 0;
                        bitIdx++;
                    }
                }
            }
            dir = -dir;
        }
        const maskFn = [
            (r, c) => ((r + c) % 2) === 0, (r, c) => (r % 2) === 0, (r, c) => (c % 3) === 0, (r, c) => ((r + c) % 3) === 0,
            (r, c) => ((Math.floor(r / 2) + Math.floor(c / 3)) % 2) === 0, (r, c) => (((r * c) % 2) + ((r * c) % 3)) === 0,
            (r, c) => ((((r * c) % 2) + ((r * c) % 3)) % 2) === 0, (r, c) => ((((r + c) % 2) + ((r * c) % 3)) % 2) === 0
        ];
        let bestPen = 1e9, bestMat = null;
        for (let m = 0; m < 8; m++) {
            const mat = base.map((row, r) => row.map((v, c) => func[r][c] ? v : (v ^ (maskFn[m](r, c) ? 1 : 0))));
            const fb = (1 << 3) | m;
            let rem = fb << 10;
            for (let i = 4; i >= 0; i--) if ((rem >> (i + 10)) & 1) rem ^= 0x537 << i;
            const fmt = ((fb << 10) | rem) ^ 0x5412;
            for (let i = 0; i < 15; i++) {
                const b = (fmt >> i) & 1;
                if (i < 6) mat[i][8] = b;
                else if (i < 8) mat[i + 1][8] = b;
                else if (i === 8) mat[8][7] = b;
                else mat[8][14 - i] = b;
                if (i < 8) mat[8][n - 1 - i] = b;
                else mat[n - 15 + i][8] = b;
            }
            let pen = 0, dark = 0;
            for (let r = 0; r < n; r++) {
                let rl = 1, cl = 1;
                for (let c = 0; c < n; c++) {
                    dark += mat[r][c];
                    if (c > 0) {
                        if (mat[r][c] === mat[r][c - 1]) rl++; else { if (rl >= 5) pen += rl - 2; rl = 1; }
                        if (mat[c][r] === mat[c - 1][r]) cl++; else { if (cl >= 5) pen += cl - 2; cl = 1; }
                    }
                    if (r < n - 1 && c < n - 1 && mat[r][c] === mat[r + 1][c] && mat[r][c] === mat[r][c + 1] && mat[r][c] === mat[r + 1][c + 1]) pen += 3;
                }
                if (rl >= 5) pen += rl - 2;
                if (cl >= 5) pen += cl - 2;
            }
            pen += Math.floor(Math.abs(dark * 20 - n * n * 10) / n / n) * 10;
            if (pen < bestPen) { bestPen = pen; bestMat = mat; }
        }
        let path = '';
        for (let r = 0; r < n; r++) {
            for (let c = 0; c < n; c++) {
                if (bestMat[r][c]) path += 'M' + (c + 4) + ',' + (r + 4) + 'h1v1h-1z';
            }
        }
        const vb = n + 8;
        return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ' + vb + ' ' + vb + '" width="' + px + '" height="' + px + '" shape-rendering="crispEdges"><rect width="100%" height="100%" fill="#ffffff"/><path d="' + path + '" fill="#0f172a"/></svg>';
    }

    function renderQr(containerId, text) {
        const el = $(containerId).empty();
        if (!text) {
            el.html('<span class="text-muted">Not enabled for this client</span>');
            return;
        }
        const svg = makeQrSvg(text, 200);
        if (svg) {
            el.html(svg);
        } else if (typeof $.fn.qrcode === 'function') {
            el.qrcode({ text: text, width: 200, height: 200 });
        } else {
            el.html('<span class="text-muted">Config exceeds QR capacity — copy or download below</span>');
        }
    }
    {% endif %}

    {% if curSection == 'overview' %}
    // --- Overview Page ---
    function renderServiceCard(prefix, core, enabled, running, subText) {
        const $val = $('#stat-' + prefix);
        const $sub = $('#sub-' + prefix);
        const $act = $('#act-' + prefix).empty();
        $sub.text(subText);
        if (!enabled) {
            $val.html('<span class="stealthtunnels-badge stealthtunnels-badge-muted"><span class="stealthtunnels-dot muted"></span>Disabled</span>');
            return;
        }
        if (running) {
            $val.html('<span class="stealthtunnels-badge stealthtunnels-badge-ok"><span class="stealthtunnels-dot ok"></span>Running</span>');
            $act.append(
                '<button type="button" class="btn btn-xs btn-default stealthtunnels-core-ctl" data-core="' + core + '" data-action="restart" title="Restart"><i class="fa fa-refresh"></i> Restart</button>' +
                '<button type="button" class="btn btn-xs btn-default stealthtunnels-core-ctl" data-core="' + core + '" data-action="stop" title="Stop"><i class="fa fa-stop"></i> Stop</button>'
            );
        } else {
            $val.html('<span class="stealthtunnels-badge stealthtunnels-badge-err"><span class="stealthtunnels-dot err"></span>Stopped</span>');
            $act.append(
                '<button type="button" class="btn btn-xs btn-success stealthtunnels-core-ctl" data-core="' + core + '" data-action="start" title="Start"><i class="fa fa-play"></i> Start</button>'
            );
        }
    }

    function loadOverviewStats() {
        getApi('/api/stealthtunnels/service/stats', null, function (data) {
            if (!data || data.status === 'error') { return; }
            const svcs = data.services || {};
            const cfg = data.config || {};
            const hasCfg = typeof cfg.xray_enabled !== 'undefined';

            const xrayEn = hasCfg ? !!cfg.xray_enabled : true;
            const xraySub = xrayEn
                ? ('TCP :' + (cfg.xray_port || 443) + (Number(cfg.xray_fallback_port || 0) > 0 ? (' · Fallback :' + cfg.xray_fallback_port) : ''))
                : 'Disabled in Settings';
            renderServiceCard('xray', 'xray', xrayEn, !!svcs.xray, xraySub);

            const hyEn = hasCfg ? !!cfg.hysteria_enabled : true;
            const hySub = hyEn
                ? ('UDP :' + (cfg.hysteria_port || 443) + (cfg.hysteria_port_hopping ? (' · mport ' + cfg.hysteria_port_hopping) : ''))
                : 'Disabled in Settings';
            renderServiceCard('hysteria', 'hysteria', hyEn, !!svcs.hysteria, hySub);

            const awgEn = hasCfg ? !!cfg.awg_enabled : true;
            const awgSub = awgEn
                ? ((cfg.awg_interface || 'awg0') + ' · UDP :' + (cfg.awg_port || 51820))
                : 'Disabled in Settings';
            renderServiceCard('awg', 'awg', awgEn, !!svcs.awg, awgSub);

            const portalEn = hasCfg ? !!cfg.portal_enabled : !!svcs.portal;
            if (svcs.portal) {
                $('#stat-portal').html('<span class="stealthtunnels-badge stealthtunnels-badge-ok"><span class="stealthtunnels-dot ok"></span>Enabled</span>');
            } else if (portalEn) {
                $('#stat-portal').html('<span class="stealthtunnels-badge stealthtunnels-badge-warn"><span class="stealthtunnels-dot warn"></span>Starting / Down</span>');
            } else {
                $('#stat-portal').html('<span class="stealthtunnels-badge stealthtunnels-badge-muted"><span class="stealthtunnels-dot muted"></span>Admin Only</span>');
            }
            const hostTxt = cfg.public_host ? cfg.public_host : 'Host not set';
            $('#sub-portal').text((portalEn && cfg.portal_listen_port ? (':' + cfg.portal_listen_port + ' · ') : '') + hostTxt);
            if (cfg.public_host) {
                $('#ov-host-chip').text(cfg.public_host).show();
            } else {
                $('#ov-host-chip').hide();
            }

            const txBytes = Number(data.total_tx_bytes || 0);
            const rxBytes = Number(data.total_rx_bytes || 0);
            const totBytes = txBytes + rxBytes;
            const onlineC = Number(data.online_clients || 0);
            const totalC = Number(data.total_clients || 0);
            $('#stat-clients').html(onlineC + ' / ' + totalC + ' <small style="font-size:12px;opacity:0.7;">online</small>');
            $('#sub-clients').text(fmtBytes(totBytes) + ' · ↑' + fmtBytes(txBytes) + ' ↓' + fmtBytes(rxBytes));

            const healthyE = Number(data.healthy_exit_nodes || 0);
            const totalE = Number(data.total_exit_nodes || 0);
            const congestedE = Number((data.exit_nodes && data.exit_nodes.congested) || 0);
            $('#stat-exits').text(healthyE + ' / ' + totalE);
            $('#sub-exits').text(
                totalE === 0
                    ? 'Direct router egress'
                    : (congestedE > 0 ? (congestedE + ' congested (spillover)') : 'All checks normal')
            );

            if (sessionStorage.getItem('stealthtunnels_onb_dismissed') !== '1') {
                const missing = Array.isArray(cfg.missing_setup) ? cfg.missing_setup : [];
                if (missing.length) {
                    $('#stealthtunnels-onboarding-text').text('Missing: ' + missing.join(', ') + '.');
                    $('#stealthtunnels-onboarding').show();
                } else {
                    $('#stealthtunnels-onboarding').hide();
                }
            }

            const issues = Array.isArray(data.issues) ? data.issues : [];
            const $issuesBox = $('#stealthtunnels-issues-box').empty();
            const $hdrHealth = $('#ov-health-pill');
            if (issues.length) {
                const hasErr = issues.some(function (i) { return i.severity === 'error'; });
                const hCls = hasErr ? 'err' : 'warn';
                $hdrHealth.attr('class', 'stealthtunnels-badge stealthtunnels-badge-' + hCls)
                    .html('<span class="stealthtunnels-dot ' + hCls + '"></span>' + issues.length + ' issue(s)');
                let html = '<div class="alert ' + (hasErr ? 'alert-danger' : 'alert-warning') + '" style="margin-bottom:0;">' +
                    '<strong><i class="fa fa-exclamation-triangle"></i> Active Issues &amp; Recommendations</strong>' +
                    '<ul style="margin:6px 0 0 18px;padding:0;">';
                issues.forEach(function (i) {
                    const cls = i.severity === 'error' ? 'stealthtunnels-badge-err' : 'stealthtunnels-badge-warn';
                    const link = i.section === 'diagnostics' ? '/ui/stealthtunnels/index/diagnostics' : '/ui/stealthtunnels/index/settings';
                    const linkLabel = i.section === 'diagnostics' ? 'Open Diagnostics' : 'Open Settings';
                    html += '<li style="margin-bottom:6px;">' +
                        '<span class="stealthtunnels-badge ' + cls + '">' + esc((i.severity || 'warn').toUpperCase()) + '</span> ' +
                        '<strong>' + esc(i.title || '') + '</strong>' +
                        (i.detail ? (' — ' + esc(i.detail)) : '') +
                        (i.recommendation ? ('<div style="font-size:12px;margin-top:2px;"><strong>Recommendation:</strong> ' + esc(i.recommendation) + ' <a href="' + link + '" style="margin-left:6px;text-decoration:underline;">' + linkLabel + '</a></div>') : '') +
                        '</li>';
                });
                html += '</ul></div>';
                $issuesBox.html(html).show();
            } else {
                $hdrHealth.attr('class', 'stealthtunnels-badge stealthtunnels-badge-ok')
                    .html('<span class="stealthtunnels-dot ok"></span>All Healthy');
                $issuesBox.hide();
            }
            const now = new Date();
            const hh = String(now.getHours()).padStart(2, '0');
            const mm = String(now.getMinutes()).padStart(2, '0');
            const ss = String(now.getSeconds()).padStart(2, '0');
            $('#ov-updated-at').text('Updated ' + hh + ':' + mm + ':' + ss);
        }, 'Could not load dashboard stats');
    }

    function loadOverviewClients() {
        getApi('/api/stealthtunnels/client/search?rowCount=100&current=1', null, function (res) {
            const rows = (res && Array.isArray(res.rows)) ? res.rows : [];
            const now = Date.now();
            const sevenDaysMs = 7 * 86400 * 1000;
            const enabledRows = rows.filter(function (r) { return r.enabled === '1'; });
            const attention = enabledRows.filter(function (r) {
                if (r.online === '1') return true;
                const used = Number(r.tx_bytes || 0) + Number(r.rx_bytes || 0);
                const q = Number(r.quota_gb || 0);
                if (q > 0 && (used / (q * 1073741824)) >= 0.8) return true;
                if (r.expiry_date) {
                    const exp = Date.parse(r.expiry_date);
                    if (!isNaN(exp) && exp - now <= sevenDaysMs) return true;
                }
                return false;
            });
            const picked = attention.length ? attention : enabledRows.slice(0, 6);
            const $tb = $('#ov-clients-body').empty();
            if (!picked.length) {
                $tb.html(
                    '<tr><td colspan="5">' +
                    '<div class="stealthtunnels-empty-state">' +
                    '<i class="fa fa-users"></i>' +
                    '<div class="stealthtunnels-empty-title">No enabled clients configured</div>' +
                    '<div class="stealthtunnels-empty-sub">Create a device to generate VLESS, Hysteria2, and AmneziaWG configs.</div>' +
                    '<a href="/ui/stealthtunnels/index/clients" class="btn btn-xs btn-default">Manage Clients &rarr;</a>' +
                    '</div></td></tr>'
                );
                return;
            }
            picked.slice(0, 12).forEach(function (r) {
                const protos = [];
                if (r.enable_vless === '1') protos.push('<span class="stealthtunnels-badge stealthtunnels-badge-info">VLESS</span>');
                if (r.enable_hysteria === '1') protos.push('<span class="stealthtunnels-badge stealthtunnels-badge-info">Hy2</span>');
                if (r.enable_awg === '1') protos.push('<span class="stealthtunnels-badge stealthtunnels-badge-info">AWG</span>');

                const used = Number(r.tx_bytes || 0) + Number(r.rx_bytes || 0);
                const q = Number(r.quota_gb || 0);
                let traffic = fmtBytes(used);
                let warn = '';
                if (q > 0) {
                    const pct = Math.min(100, Math.round((used / (q * 1073741824)) * 100));
                    traffic += ' / ' + q + ' GB (' + pct + '%)';
                    if (pct >= 95) warn = ' <span class="stealthtunnels-badge stealthtunnels-badge-err">Quota!</span>';
                    else if (pct >= 80) warn = ' <span class="stealthtunnels-badge stealthtunnels-badge-warn">' + pct + '%</span>';
                }
                if (r.expiry_date) {
                    const exp = Date.parse(r.expiry_date);
                    if (!isNaN(exp) && exp - now <= sevenDaysMs) {
                        warn += ' <span class="stealthtunnels-badge stealthtunnels-badge-warn">Exp ' + esc(r.expiry_date) + '</span>';
                    }
                }
                const stBadge = r.online === '1'
                    ? '<span class="stealthtunnels-badge stealthtunnels-badge-ok">Online</span>'
                    : '<span class="stealthtunnels-badge stealthtunnels-badge-muted">Idle</span>';
                const route = esc(r.effective_exit_label || 'Direct (Router)');
                $tb.append(
                    '<tr>' +
                    '<td style="white-space:nowrap;"><strong>' + esc(r.name || r.uuid) + '</strong></td>' +
                    '<td style="white-space:nowrap;">' + (protos.join('') || '<span class="text-muted">-</span>') + '</td>' +
                    '<td>' + route + '</td>' +
                    '<td style="white-space:nowrap;">' + traffic + '</td>' +
                    '<td style="white-space:nowrap;">' + stBadge + warn + '</td>' +
                    '</tr>'
                );
            });
        }, 'Could not load client summary');
    }

    function loadOverviewExits() {
        getApi('/api/stealthtunnels/exit_node/search?rowCount=100&current=1', null, function (res) {
            const rows = (res && Array.isArray(res.rows)) ? res.rows.filter(function (r) { return r.enabled === '1'; }) : [];
            const $tb = $('#ov-exits-body').empty();
            if (!rows.length) {
                $tb.html(
                    '<tr><td colspan="4">' +
                    '<div class="stealthtunnels-empty-state">' +
                    '<i class="fa fa-globe"></i>' +
                    '<div class="stealthtunnels-empty-title">Direct router egress active</div>' +
                    '<div class="stealthtunnels-empty-sub">No upstream exit nodes enabled.</div>' +
                    '<a href="/ui/stealthtunnels/index/routing" class="btn btn-xs btn-default">Manage Exits &rarr;</a>' +
                    '</div></td></tr>'
                );
                return;
            }
            rows.slice(0, 12).forEach(function (r) {
                let badge = '<span class="stealthtunnels-badge stealthtunnels-badge-warn">Unchecked</span>';
                if (r.healthy === '1') {
                    badge = r.congested === '1'
                        ? '<span class="stealthtunnels-badge stealthtunnels-badge-warn">Congested</span>'
                        : '<span class="stealthtunnels-badge stealthtunnels-badge-ok">Healthy</span>';
                } else if (r.healthy === '0') {
                    badge = '<span class="stealthtunnels-badge stealthtunnels-badge-err">Down</span>';
                }
                const ms = r.latency_ms ? (r.latency_ms + ' ms') : '-';
                const ip = r.exit_ip_v4 || r.exit_ip || r.exit_ip_v6 || '-';
                const name = [r.flag, r.name || r.uuid].filter(Boolean).join(' ');
                const load = Number(r.max_connections || 0) > 0
                    ? ((r.active_connections || 0) + '/' + r.max_connections)
                    : String(r.active_connections || 0);
                $tb.append(
                    '<tr>' +
                    '<td><strong>' + esc(name) + '</strong><br><small class="text-muted stealthtunnels-code">' + esc(ip) + '</small></td>' +
                    '<td>' + badge + '</td>' +
                    '<td>' + esc(ms) + '</td>' +
                    '<td>' + esc(load) + '</td>' +
                    '</tr>'
                );
            });
        }, 'Could not load exit node summary');
    }

    function refreshOverview() {
        loadOverviewStats();
        loadOverviewClients();
        loadOverviewExits();
    }

    refreshOverview();
    const ovAutoTimer = setInterval(refreshOverview, 15000);
    $(window).on('beforeunload', function () { clearInterval(ovAutoTimer); });
    $('#btn-refresh-stats').on('click', refreshOverview);
    $('#btn-onb-dismiss').on('click', function () {
        sessionStorage.setItem('stealthtunnels_onb_dismissed', '1');
        $('#stealthtunnels-onboarding').hide();
    });

    $(document).on('click', '.stealthtunnels-core-ctl', function () {
        const btn = $(this);
        const core = btn.data('core');
        const action = btn.data('action');
        postApi('/api/stealthtunnels/service/core', { core: core, action: action }, btn, function (res) {
            loadOverviewStats();
            if (res && res.status === 'ok') {
                showAlert('Service ' + core + ' ' + action + ' complete.', 'ok');
            } else {
                showAlert(
                    (res && res.message) ? res.message : ('Failed to ' + action + ' ' + core),
                    'err',
                    res && res.recommendation
                );
            }
        }, 'Core service action failed');
    });

    $('#btn-ov-probe-exits').on('click', function () {
        postApi('/api/stealthtunnels/exit_node/check_all', {}, $(this), function () {
            loadOverviewExits();
            loadOverviewStats();
            showAlert('Exit node health probes completed.', 'ok');
        }, 'Exit node health check failed');
    });
    {% endif %}

    {% if curSection == 'clients' %}
    // --- Users & Devices Section ---
    const INIT_GRIDS = {};
    const COLLAPSED_GROUPS = new Set();
    let GROUPED_CACHE = { users: [], unattached: [] };
    let GROUP_FILTER = 'all';
    let CLIENT_VIEW_MODE = 'grouped';

    function reloadGrid(sel) {
        if (INIT_GRIDS[sel]) { $(sel).bootgrid('reload'); }
    }

    function refreshClientViews() {
        loadGroupedClients();
        reloadGrid('#grid-clients');
        reloadGrid('#grid-users');
    }

    function isExpiredYmd(ymd) {
        if (!ymd || !/^\d{4}-\d{2}-\d{2}$/.test(ymd)) return false;
        const today = new Date().toISOString().slice(0, 10);
        return ymd < today;
    }

    function renderProtocols(row) {
        let html = '';
        if (row.enable_vless === '1') html += '<span class="stealthtunnels-badge stealthtunnels-badge-info">VLESS</span>';
        if (row.enable_hysteria === '1') html += '<span class="stealthtunnels-badge stealthtunnels-badge-info">Hysteria2</span>';
        if (row.enable_awg === '1') html += '<span class="stealthtunnels-badge stealthtunnels-badge-info">AWG</span>';
        return html || '<span class="stealthtunnels-badge stealthtunnels-badge-warn">None</span>';
    }

    function renderExitRoute(row) {
        const lbl = row.effective_exit_label || 'Direct (Router)';
        let html;
        if (row.effective_mode === 'block') html = '<span class="stealthtunnels-badge stealthtunnels-badge-err">' + esc(lbl) + '</span>';
        else if (row.failed_over === '1') html = '<span class="stealthtunnels-badge stealthtunnels-badge-warn">Failover: ' + esc(lbl) + '</span>';
        else if (row.effective_mode === 'exit_node') html = '<span class="stealthtunnels-badge stealthtunnels-badge-ok">' + esc(lbl) + '</span>';
        else html = '<span class="stealthtunnels-badge stealthtunnels-badge-info">' + esc(lbl) + '</span>';
        if (row.routing_profile_name) {
            html += ' <span class="stealthtunnels-badge stealthtunnels-badge-info" title="Split-tunnel routing profile"><i class="fa fa-random"></i> ' + esc(row.routing_profile_name) + (row.split_rule_count ? (' (' + row.split_rule_count + ')') : '') + '</span>';
        } else if (Number(row.split_rule_count || 0) > 0) {
            html += ' <span class="stealthtunnels-badge stealthtunnels-badge-info"><i class="fa fa-random"></i> ' + row.split_rule_count + ' custom</span>';
        }
        return html;
    }

    function renderTraffic(row) {
        const used = Number(row.tx_bytes || 0) + Number(row.rx_bytes || 0);
        const quotaGb = Number(row.quota_gb || 0);
        const onlineBadge = row.online === '1'
            ? '<span class="stealthtunnels-badge stealthtunnels-badge-ok">Online</span>'
            : '<span class="stealthtunnels-badge stealthtunnels-badge-info">Idle</span>';
        let html = onlineBadge + ' ' + fmtBytes(used);
        if (quotaGb > 0) {
            const pct = Math.min(100, Math.round((used / (quotaGb * 1073741824)) * 100));
            const cls = pct >= 95 ? 'err' : (pct >= 80 ? 'warn' : '');
            html += ' / ' + quotaGb + ' GB<div class="stealthtunnels-pbar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="' + pct + '"><div class="stealthtunnels-pbar-fill ' + cls + '" style="width:' + pct + '%"></div></div>';
        }
        return html;
    }

    function openClientDialog(uuid, ownerUserUuid) {
        const isNew = !uuid;
        const url = isNew
            ? ('/api/stealthtunnels/client/get/' + (ownerUserUuid ? ('?owner_user=' + encodeURIComponent(ownerUserUuid)) : ''))
            : ('/api/stealthtunnels/client/get/' + encodeURIComponent(uuid));
        getApi(url, null, function (data) {
            mapDataToFormUI(data).done(function () {
                formatTokenizersUI();
                $('.selectpicker').selectpicker('refresh');
                const title = isNew
                    ? (ownerUserUuid ? 'Add Device to User' : 'Add Unattached Device')
                    : 'Edit Device';
                $('#dialogClient .modal-title').text(title);
                $('#btn_dialogClient_save').off('click').on('click', function () {
                    const saveUrl = isNew
                        ? '/api/stealthtunnels/client/add/'
                        : ('/api/stealthtunnels/client/set/' + encodeURIComponent(uuid));
                    saveFormToEndpoint(saveUrl, 'frm_dialogClient', function () {
                        $('#dialogClient').modal('hide');
                        refreshClientViews();
                        showAlert(isNew ? 'Device created.' : 'Device updated.', 'ok');
                    }, true);
                });
                $('#dialogClient').modal('show');
            });
        }, 'Failed to load device form');
    }

    function openUserDialog(uuid) {
        const isNew = !uuid;
        const url = isNew
            ? '/api/stealthtunnels/user/get/'
            : ('/api/stealthtunnels/user/get/' + encodeURIComponent(uuid));
        getApi(url, null, function (data) {
            mapDataToFormUI(data).done(function () {
                formatTokenizersUI();
                $('.selectpicker').selectpicker('refresh');
                $('#dialogUser .modal-title').text(isNew ? 'Add User' : 'Edit User');
                $('#btn_dialogUser_save').off('click').on('click', function () {
                    const saveUrl = isNew
                        ? '/api/stealthtunnels/user/add/'
                        : ('/api/stealthtunnels/user/set/' + encodeURIComponent(uuid));
                    saveFormToEndpoint(saveUrl, 'frm_dialogUser', function (res) {
                        $('#dialogUser').modal('hide');
                        refreshClientViews();
                        const baseMsg = isNew ? 'User created.' : 'User updated.';
                        if (res && res.invite_status === 'ok') {
                            showAlert(baseMsg + ' ' + (res.invite_message || 'Invitation email sent.'), 'ok');
                        } else if (res && (res.invite_status === 'error' || res.invite_status === 'skipped')) {
                            showAlert(baseMsg + ' ' + (res.invite_message || 'Invitation email failed.'), 'warn');
                        } else {
                            showAlert(baseMsg, 'ok');
                        }
                    }, true);
                });
                $('#dialogUser').modal('show');
            });
        }, 'Failed to load user form');
    }

    function openUserSubModal(uuid) {
        getApi('/api/stealthtunnels/user/export/' + encodeURIComponent(uuid), null, function (res) {
            if (!res || res.status !== 'ok') {
                showAlert('Could not load user bundle subscription.', 'err');
                return;
            }
            const url = res.sub_url || res.sub_path || '';
            $('#user-sub-title').text('Multi-Profile Bundle Sub: ' + (res.username || uuid));
            $('#user-sub-url').val(url);
            $('#userSubModal').data('user-uuid', uuid);
            renderQr('#qr-user-sub', url);
            $('#userSubModal').modal('show');
        }, 'Failed to load user subscription');
    }

    function deleteUsersBatch(uuids, cascade, $btn) {
        if (!uuids || !uuids.length) return;
        if ($btn && $btn.length) $btn.prop('disabled', true);
        const suffix = cascade ? '?cascade=1' : '';
        const reqs = uuids.map(function (id) {
            return $.ajax({
                url: '/api/stealthtunnels/user/del/' + encodeURIComponent(id) + suffix,
                type: 'POST',
                data: {},
                dataType: 'json'
            });
        });
        $.when.apply($, reqs).done(function () {
            $('#deleteUserModal').modal('hide');
            refreshClientViews();
            const n = uuids.length;
            showAlert(
                cascade
                    ? ('Deleted ' + n + ' user(s) and their attached devices.')
                    : ('Deleted ' + n + ' user(s). Any attached devices were moved to Unattached Devices.'),
                'ok'
            );
        }).fail(function () {
            showAlert('Failed to delete one or more users.', 'err');
        }).always(function () {
            if ($btn && $btn.length) $btn.prop('disabled', false);
        });
    }

    function openDeleteUserModal(uuids, label, deviceCount) {
        const list = Array.isArray(uuids) ? uuids.filter(Boolean) : (uuids ? [String(uuids)] : []);
        if (!list.length) return;
        if (!deviceCount || Number(deviceCount) <= 0) {
            const promptLabel = list.length === 1 ? ('user "' + (label || list[0]) + '"') : (list.length + ' selected users');
            if (!confirm('Delete ' + promptLabel + '?')) return;
            deleteUsersBatch(list, false, null);
            return;
        }
        $('#delete-user-name').text(label || (list.length + ' selected user(s)'));
        $('#delete-user-count').text(String(deviceCount));
        $('#delete-user-count-detach').text(String(deviceCount));
        $('#delete-user-count-cascade').text(String(deviceCount));
        $('#deleteUserModal').data('user-uuids', list).modal('show');
    }

    function openAssignDeviceModal(deviceUuid, deviceName, currentOwnerUuid) {
        const $sel = $('#assign-owner-select').empty();
        $sel.append($('<option>').val('').text('— Unattached (Standalone Device) —'));
        (GROUPED_CACHE.users || []).forEach(function (u) {
            const label = (u.display_name ? (u.display_name + ' (@' + u.username + ')') : u.username);
            $sel.append($('<option>').val(u.uuid).text(label));
        });
        $sel.val(currentOwnerUuid || '');
        $('#assign-device-name').text(deviceName || deviceUuid);
        $('#assignDeviceModal').data('device-uuid', deviceUuid).modal('show');
    }

    function renderDeviceRowHtml(d, isUnattached) {
        const enabled = d.enabled === '1';
        const toggleCls = enabled ? 'btn-success' : 'btn-default';
        const toggleIcon = enabled ? 'fa-toggle-on' : 'fa-toggle-off';
        const expHtml = d.expiry_date
            ? (isExpiredYmd(d.expiry_date)
                ? '<span class="stealthtunnels-badge stealthtunnels-badge-err">' + esc(d.expiry_date) + '</span>'
                : esc(d.expiry_date))
            : '<span class="text-muted">—</span>';
        const assignTitle = isUnattached ? 'Attach to User…' : 'Move / Detach User…';
        const assignIcon = isUnattached ? 'fa-user-plus' : 'fa-exchange';
        return '<tr>' +
            '<td style="width:48px;"><button type="button" class="btn btn-xs ' + toggleCls + ' grp-toggle-device" data-uuid="' + esc(d.uuid) + '" data-enabled="' + (enabled ? '1' : '0') + '" title="' + (enabled ? 'Disable Device' : 'Enable Device') + '"><i class="fa ' + toggleIcon + '"></i></button></td>' +
            '<td class="st-dev-name"><strong>' + esc(d.name) + '</strong></td>' +
            '<td>' + renderProtocols(d) + '</td>' +
            '<td><code>' + esc(d.awg_address || '—') + '</code></td>' +
            '<td>' + renderExitRoute(d) + '</td>' +
            '<td style="min-width:140px;">' + renderTraffic(d) + '</td>' +
            '<td>' + expHtml + '</td>' +
            '<td style="white-space:nowrap;">' +
                '<button type="button" class="btn btn-xs btn-primary grp-export-device" data-uuid="' + esc(d.uuid) + '" title="QR / Config Export"><i class="fa fa-qrcode"></i></button> ' +
                '<button type="button" class="btn btn-xs btn-default grp-assign-device" data-uuid="' + esc(d.uuid) + '" data-name="' + esc(d.name) + '" data-owner="' + esc(d.owner_user_uuid || '') + '" title="' + assignTitle + '"><i class="fa ' + assignIcon + '"></i></button> ' +
                '<button type="button" class="btn btn-xs btn-default grp-reset-device" data-uuid="' + esc(d.uuid) + '" title="Reset Traffic Counter"><i class="fa fa-refresh"></i></button> ' +
                '<button type="button" class="btn btn-xs btn-default grp-rotate-device" data-uuid="' + esc(d.uuid) + '" title="Rotate Subscription Token"><i class="fa fa-key"></i></button> ' +
                '<button type="button" class="btn btn-xs btn-default grp-edit-device" data-uuid="' + esc(d.uuid) + '" title="Edit Device"><span class="fa fa-pencil"></span></button> ' +
                '<button type="button" class="btn btn-xs btn-default grp-del-device" data-uuid="' + esc(d.uuid) + '" data-name="' + esc(d.name) + '" title="Delete Device"><span class="fa fa-trash-o"></span></button>' +
            '</td>' +
        '</tr>';
    }

    function renderGroupedView() {
        const $wrap = $('#stealthtunnels-grouped-view').empty();
        const q = ($('#stealthtunnels-group-search').val() || '').trim().toLowerCase();
        const users = GROUPED_CACHE.users || [];
        const unattached = GROUPED_CACHE.unattached || [];
        let renderedAny = false;

        if (GROUP_FILTER !== 'unattached') {
            users.forEach(function (u) {
                const label = u.display_name || u.username;
                const userMatch = !q || label.toLowerCase().includes(q) || (u.username || '').toLowerCase().includes(q);
                const devices = (u.devices || []).filter(function (d) {
                    if (GROUP_FILTER === 'online' && d.online !== '1') return false;
                    if (!q || userMatch) return true;
                    return (d.name || '').toLowerCase().includes(q) || (d.awg_address || '').toLowerCase().includes(q) || (d.effective_exit_label || '').toLowerCase().includes(q);
                });
                if (GROUP_FILTER === 'online' && devices.length === 0) return;
                if (q && !userMatch && devices.length === 0) return;

                renderedAny = true;
                const collapsed = COLLAPSED_GROUPS.has(u.uuid);
                const enabled = u.enabled === '1';
                const maxC = Number(u.max_clients || 0);
                const devBadge = u.online_count + ' online · ' + u.device_count + (maxC > 0 ? (' / ' + maxC) : ' / ∞') + ' devices';
                const used = Number(u.used_bytes || 0);
                const qgb = Number(u.quota_gb || 0);
                let quotaHtml = '<span>' + fmtBytes(used) + (qgb > 0 ? (' / ' + qgb + ' GB') : ' / ∞') + '</span>';
                if (qgb > 0) {
                    const pct = Math.min(100, Math.round((used / (qgb * 1073741824)) * 100));
                    const pcls = pct >= 95 ? 'err' : (pct >= 80 ? 'warn' : '');
                    quotaHtml += '<div class="stealthtunnels-pbar" style="width:90px;display:inline-block;vertical-align:middle;margin:0 0 0 6px;"><div class="stealthtunnels-pbar-fill ' + pcls + '" style="width:' + pct + '%"></div></div>';
                }
                const portalBadge = u.opnsense_user ? '<span class="stealthtunnels-badge stealthtunnels-badge-info" title="OPNsense Portal login: ' + esc(u.opnsense_user) + '">Portal</span>' : '';
                const expBadge = u.expiry_date
                    ? (isExpiredYmd(u.expiry_date)
                        ? '<span class="stealthtunnels-badge stealthtunnels-badge-err">Expired ' + esc(u.expiry_date) + '</span>'
                        : '<span class="stealthtunnels-badge stealthtunnels-badge-muted">Exp ' + esc(u.expiry_date) + '</span>')
                    : '';

                const $card = $('<div class="stealthtunnels-user-card' + (collapsed ? ' collapsed' : '') + '"></div>');
                const hdr = '<div class="stealthtunnels-user-card-hdr">' +
                    '<div class="stealthtunnels-user-card-title">' +
                        '<button type="button" class="stealthtunnels-collapse-btn" data-group-id="' + esc(u.uuid) + '" title="Collapse / Expand"><i class="fa ' + (collapsed ? 'fa-chevron-right' : 'fa-chevron-down') + '"></i></button>' +
                        '<button type="button" class="btn btn-xs ' + (enabled ? 'btn-success' : 'btn-default') + ' grp-toggle-user" data-uuid="' + esc(u.uuid) + '" data-enabled="' + (enabled ? '1' : '0') + '" title="' + (enabled ? 'Disable User & All Devices' : 'Enable User') + '"><i class="fa ' + (enabled ? 'fa-toggle-on' : 'fa-toggle-off') + '"></i></button>' +
                        '<strong>' + esc(label) + '</strong>' +
                        (u.display_name ? ('<span class="text-muted">@' + esc(u.username) + '</span>') : '') +
                        portalBadge + expBadge +
                    '</div>' +
                    '<div class="stealthtunnels-user-card-meta">' +
                        '<span class="stealthtunnels-badge ' + (u.online_count > 0 ? 'stealthtunnels-badge-ok' : 'stealthtunnels-badge-muted') + '">' + esc(devBadge) + '</span>' +
                        quotaHtml +
                    '</div>' +
                    '<div class="stealthtunnels-user-card-actions">' +
                        '<button type="button" class="btn btn-xs btn-primary grp-add-user-device" data-user-uuid="' + esc(u.uuid) + '"><i class="fa fa-plus"></i> Add Device</button> ' +
                        '<button type="button" class="btn btn-xs btn-default grp-user-sub" data-uuid="' + esc(u.uuid) + '" title="Multi-Profile Bundle Subscription"><i class="fa fa-qrcode"></i></button> ' +
                        (u.email ? ('<button type="button" class="btn btn-xs btn-default grp-send-invite" data-uuid="' + esc(u.uuid) + '" data-email="' + esc(u.email) + '" title="Send Portal Invitation Email"><i class="fa fa-envelope-o"></i></button> ') : '') +
                        '<button type="button" class="btn btn-xs btn-default grp-edit-user" data-uuid="' + esc(u.uuid) + '" title="Edit User"><span class="fa fa-pencil"></span></button> ' +
                        '<button type="button" class="btn btn-xs btn-default grp-del-user" data-uuid="' + esc(u.uuid) + '" data-label="' + esc(label) + '" data-count="' + esc(u.device_count) + '" title="Delete User"><span class="fa fa-trash-o"></span></button>' +
                    '</div>' +
                '</div>';

                let body;
                if (devices.length === 0) {
                    body = '<div class="stealthtunnels-user-card-body" style="padding:10px 14px;"><span class="text-muted" style="font-size:12px;">No devices assigned to this user yet.</span></div>';
                } else {
                    body = '<div class="stealthtunnels-user-card-body"><table class="table table-condensed table-hover stealthtunnels-group-table">' +
                        '<thead><tr><th>On</th><th>Device</th><th>Protocols</th><th>AWG IP</th><th>Active Exit Route</th><th>Online / Traffic</th><th>Expiry</th><th>Actions</th></tr></thead>' +
                        '<tbody>' + devices.map(function (d) { return renderDeviceRowHtml(d, false); }).join('') + '</tbody>' +
                    '</table></div>';
                }
                $card.append(hdr).append(body);
                $wrap.append($card);
            });
        }

        // Unattached Devices Card
        const filtUnattached = unattached.filter(function (d) {
            if (GROUP_FILTER === 'online' && d.online !== '1') return false;
            if (!q) return true;
            return (d.name || '').toLowerCase().includes(q) || (d.awg_address || '').toLowerCase().includes(q) || (d.effective_exit_label || '').toLowerCase().includes(q) || 'unattached'.includes(q);
        });
        const showUnattached = (GROUP_FILTER === 'unattached') || (filtUnattached.length > 0) || (!q && GROUP_FILTER === 'all');
        if (showUnattached) {
            renderedAny = true;
            const uCollapsed = COLLAPSED_GROUPS.has('__unattached__');
            const onlineU = unattached.filter(function (d) { return d.online === '1'; }).length;
            const $uCard = $('<div class="stealthtunnels-user-card stealthtunnels-unattached-card' + (uCollapsed ? ' collapsed' : '') + '"></div>');
            const uHdr = '<div class="stealthtunnels-user-card-hdr">' +
                '<div class="stealthtunnels-user-card-title">' +
                    '<button type="button" class="stealthtunnels-collapse-btn" data-group-id="__unattached__" title="Collapse / Expand"><i class="fa ' + (uCollapsed ? 'fa-chevron-right' : 'fa-chevron-down') + '"></i></button>' +
                    '<i class="fa fa-cube text-muted"></i> <strong>Unattached Devices</strong>' +
                    '<span class="text-muted" style="font-size:12px;">Standalone devices not bound to a User</span>' +
                '</div>' +
                '<div class="stealthtunnels-user-card-meta">' +
                    '<span class="stealthtunnels-badge ' + (onlineU > 0 ? 'stealthtunnels-badge-ok' : 'stealthtunnels-badge-muted') + '">' + onlineU + ' online · ' + unattached.length + ' standalone</span>' +
                '</div>' +
                '<div class="stealthtunnels-user-card-actions">' +
                    '<button type="button" class="btn btn-xs btn-primary grp-add-unattached"><i class="fa fa-plus"></i> New Unattached Device</button>' +
                '</div>' +
            '</div>';
            let uBody;
            if (filtUnattached.length === 0) {
                uBody = '<div class="stealthtunnels-user-card-body" style="padding:10px 14px;"><span class="text-muted" style="font-size:12px;">No standalone devices. Click &ldquo;New Unattached Device&rdquo; for guest, IoT, or throwaway configs.</span></div>';
            } else {
                uBody = '<div class="stealthtunnels-user-card-body"><table class="table table-condensed table-hover stealthtunnels-group-table">' +
                    '<thead><tr><th>On</th><th>Device</th><th>Protocols</th><th>AWG IP</th><th>Active Exit Route</th><th>Online / Traffic</th><th>Expiry</th><th>Actions</th></tr></thead>' +
                    '<tbody>' + filtUnattached.map(function (d) { return renderDeviceRowHtml(d, true); }).join('') + '</tbody>' +
                '</table></div>';
            }
            $uCard.append(uHdr).append(uBody);
            $wrap.append($uCard);
        }

        if (!renderedAny) {
            $wrap.html('<div class="alert alert-info" style="margin:0;">No users or devices match the current filter.</div>');
        }
    }

    function loadGroupedClients() {
        getApi('/api/stealthtunnels/client/grouped', null, function (res) {
            if (!res || res.status !== 'ok') {
                $('#stealthtunnels-grouped-view').html('<div class="alert alert-warning">Could not load grouped devices view.</div>');
                return;
            }
            GROUPED_CACHE = { users: res.users || [], unattached: res.unattached || [] };
            renderGroupedView();
        }, 'Failed to load grouped users and devices');
    }

    // Grouped view event delegation
    $('#stealthtunnels-grouped-view')
        .on('click', '.stealthtunnels-collapse-btn', function () {
            const gid = String($(this).data('group-id'));
            if (COLLAPSED_GROUPS.has(gid)) { COLLAPSED_GROUPS.delete(gid); } else { COLLAPSED_GROUPS.add(gid); }
            renderGroupedView();
        })
        .on('click', '.grp-toggle-user', function () {
            const btn = $(this);
            const uuid = btn.data('uuid');
            const next = String(btn.attr('data-enabled')) === '1' ? '0' : '1';
            postApi('/api/stealthtunnels/user/toggle/' + encodeURIComponent(uuid) + '/' + next, {}, btn, function () {
                refreshClientViews();
            }, 'Failed to toggle user');
        })
        .on('click', '.grp-toggle-device', function () {
            const btn = $(this);
            const uuid = btn.data('uuid');
            const next = String(btn.attr('data-enabled')) === '1' ? '0' : '1';
            postApi('/api/stealthtunnels/client/toggle/' + encodeURIComponent(uuid) + '/' + next, {}, btn, function () {
                refreshClientViews();
            }, 'Failed to toggle device');
        })
        .on('click', '.grp-add-user-device', function () {
            openClientDialog(null, String($(this).data('user-uuid') || ''));
        })
        .on('click', '.grp-add-unattached', function () {
            openClientDialog(null, '');
        })
        .on('click', '.grp-user-sub', function () {
            openUserSubModal(String($(this).data('uuid')));
        })
        .on('click', '.grp-send-invite', function () {
            const $b = $(this);
            const uuid = String($b.data('uuid'));
            postApi('/api/stealthtunnels/user/send_invite/' + encodeURIComponent(uuid), {}, $b, function (res) {
                if (res && res.status === 'ok') {
                    showAlert(res.message || 'Invitation email sent.', 'ok');
                } else {
                    showAlert((res && res.message) ? res.message : 'Failed to send invitation email.', 'err');
                }
            }, 'Failed to send invitation email');
        })
        .on('click', '.grp-edit-user', function () {
            openUserDialog(String($(this).data('uuid')));
        })
        .on('click', '.grp-del-user', function () {
            const $b = $(this);
            openDeleteUserModal(String($b.data('uuid')), String($b.data('label')), Number($b.data('count') || 0));
        })
        .on('click', '.grp-export-device', function () {
            openExportModal(String($(this).data('uuid')));
        })
        .on('click', '.grp-assign-device', function () {
            const $b = $(this);
            openAssignDeviceModal(String($b.data('uuid')), String($b.data('name')), String($b.data('owner') || ''));
        })
        .on('click', '.grp-reset-device', function () {
            const btn = $(this);
            const uuid = btn.data('uuid');
            if (!confirm('Reset traffic usage counter for this device?')) return;
            postApi('/api/stealthtunnels/client/reset_usage/' + encodeURIComponent(uuid), {}, btn, function () {
                refreshClientViews();
                showAlert('Device traffic counter reset.', 'ok');
            }, 'Failed to reset device usage');
        })
        .on('click', '.grp-rotate-device', function () {
            const btn = $(this);
            const uuid = btn.data('uuid');
            if (!confirm('Rotate subscription token? Existing /sub/ links for this device will stop working.')) return;
            postApi('/api/stealthtunnels/client/rotate_token/' + encodeURIComponent(uuid), {}, btn, function (res) {
                if (res && res.status === 'ok') showAlert('Subscription token rotated.', 'ok');
                else showAlert('Could not rotate subscription token.', 'err');
            }, 'Failed to rotate subscription token');
        })
        .on('click', '.grp-edit-device', function () {
            openClientDialog(String($(this).data('uuid')), '');
        })
        .on('click', '.grp-del-device', function () {
            const btn = $(this);
            const uuid = btn.data('uuid');
            const name = btn.data('name') || uuid;
            if (!confirm('Delete device "' + name + '"? Its WireGuard/AWG keys will be permanently removed.')) return;
            postApi('/api/stealthtunnels/client/del/' + encodeURIComponent(uuid), {}, btn, function () {
                refreshClientViews();
                showAlert('Device deleted.', 'ok');
            }, 'Failed to delete device');
        });

    // Toolbar controls
    $('#btn-new-user').on('click', function () { openUserDialog(null); });
    $('#btn-new-unattached').on('click', function () { openClientDialog(null, ''); });
    $('#stealthtunnels-group-search').on('input', function () { renderGroupedView(); });
    $('.stealthtunnels-filter-pill').on('click', function () {
        GROUP_FILTER = $(this).data('filter') || 'all';
        $('.stealthtunnels-filter-pill').removeClass('btn-primary').addClass('btn-default');
        $(this).removeClass('btn-default').addClass('btn-primary');
        renderGroupedView();
    });
    $('.stealthtunnels-view-btn').on('click', function () {
        CLIENT_VIEW_MODE = $(this).data('view') || 'grouped';
        $('.stealthtunnels-view-btn').removeClass('active btn-primary').addClass('btn-default');
        $(this).removeClass('btn-default').addClass('active btn-primary');
        if (CLIENT_VIEW_MODE === 'flat') {
            $('#stealthtunnels-grouped-view').hide();
            $('#stealthtunnels-flat-view').show();
            initClientsGrid();
        } else {
            $('#stealthtunnels-flat-view').hide();
            $('#stealthtunnels-grouped-view').show();
            loadGroupedClients();
        }
    });

    // Delete User Modal actions
    $('#btn-delete-user-detach').on('click', function () {
        const uuids = $('#deleteUserModal').data('user-uuids') || [];
        deleteUsersBatch(uuids, false, $(this));
    });
    $('#btn-delete-user-cascade').on('click', function () {
        const uuids = $('#deleteUserModal').data('user-uuids') || [];
        deleteUsersBatch(uuids, true, $(this));
    });

    // Safe bulk delete for Manage Users Bootgrid
    $(document).on('click', '#btn-users-delete-selected', function () {
        if (!INIT_GRIDS['#grid-users']) return;
        const sel = $('#grid-users').bootgrid('getSelectedRows') || [];
        if (!sel.length) {
            showAlert('Select one or more users first.', 'warn');
            return;
        }
        const rows = ($('#grid-users').bootgrid('getCurrentRows') || []);
        const countByUuid = {};
        rows.forEach(function (r) { countByUuid[String(r.uuid)] = Number(r.device_count || 0); });
        (GROUPED_CACHE.users || []).forEach(function (u) {
            if (countByUuid[String(u.uuid)] === undefined) countByUuid[String(u.uuid)] = Number(u.device_count || 0);
        });
        let totalDevices = 0;
        sel.forEach(function (id) { totalDevices += Number(countByUuid[String(id)] || 0); });
        openDeleteUserModal(sel, sel.length + ' selected user(s)', totalDevices);
    });

    // Keep grouped cache synced when dialogs are closed after Bootgrid edits
    $('#dialogClient, #dialogUser').on('hidden.bs.modal', function () {
        if (CLIENT_VIEW_MODE === 'grouped') { loadGroupedClients(); }
    });

    // Assign / Detach Device Modal submit
    $('#btn-assign-device-save').on('click', function () {
        const uuid = $('#assignDeviceModal').data('device-uuid');
        if (!uuid) return;
        const ownerUser = $('#assign-owner-select').val() || '';
        postApi('/api/stealthtunnels/client/assign/' + encodeURIComponent(uuid), { owner_user: ownerUser }, $(this), function (res) {
            if (res && res.status === 'ok') {
                $('#assignDeviceModal').modal('hide');
                refreshClientViews();
                showAlert(ownerUser ? 'Device assigned to user.' : 'Device detached to Unattached Devices.', 'ok');
            } else {
                showAlert((res && res.message) || 'Failed to update device owner.', 'err');
            }
        }, 'Failed to update device owner');
    });

    function initClientsGrid() {
        if (INIT_GRIDS['#grid-clients']) return;
        INIT_GRIDS['#grid-clients'] = true;
        const gridClients = $('#grid-clients').UIBootgrid({
            search: '/api/stealthtunnels/client/search',
            get: '/api/stealthtunnels/client/get/',
            set: '/api/stealthtunnels/client/set/',
            add: '/api/stealthtunnels/client/add/',
            del: '/api/stealthtunnels/client/del/',
            toggle: '/api/stealthtunnels/client/toggle/',
            options: {
                formatters: {
                    ownerBadge: function (column, row) {
                        const lbl = row.owner_user_label || '';
                        if (!lbl) return '<span class="stealthtunnels-badge stealthtunnels-badge-muted">Unattached</span>';
                        return '<span class="stealthtunnels-badge stealthtunnels-badge-info">' + esc(lbl) + '</span>';
                    },
                    protocols: function (column, row) { return renderProtocols(row); },
                    exitRoute: function (column, row) { return renderExitRoute(row); },
                    traffic: function (column, row) { return renderTraffic(row); },
                    clientActions: function (column, row) {
                        return '<button type="button" class="btn btn-xs btn-primary command-export" data-row-id="' + row.uuid + '" title="QR / Config Export" aria-label="QR and Config Export"><i class="fa fa-qrcode"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-reset-usage" data-row-id="' + row.uuid + '" title="Reset Traffic Counter" aria-label="Reset Traffic Counter"><i class="fa fa-refresh"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-rotate-token" data-row-id="' + row.uuid + '" title="Rotate Subscription Token" aria-label="Rotate Subscription Token"><i class="fa fa-key"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '" title="Edit Device" aria-label="Edit Device"><span class="fa fa-pencil"></span></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '" title="Delete Device" aria-label="Delete Device"><span class="fa fa-trash-o"></span></button>';
                    }
                }
            }
        });

        gridClients.on('loaded.rs.jquery.bootgrid', function () {
            gridClients.find('.command-export').off('click').on('click', function () {
                openExportModal($(this).data('row-id'));
            });
            gridClients.find('.command-reset-usage').off('click').on('click', function () {
                const btn = $(this);
                const uuid = btn.data('row-id');
                if (!confirm('Reset traffic usage counter for this device?')) { return; }
                postApi('/api/stealthtunnels/client/reset_usage/' + uuid, {}, btn, function () {
                    refreshClientViews();
                    showAlert('Device traffic counter reset.', 'ok');
                }, 'Failed to reset device usage');
            });
            gridClients.find('.command-rotate-token').off('click').on('click', function () {
                const btn = $(this);
                const uuid = btn.data('row-id');
                if (!confirm('Rotate subscription token? Existing /sub/ links for this device will stop working.')) { return; }
                postApi('/api/stealthtunnels/client/rotate_token/' + uuid, {}, btn, function (res) {
                    if (res && res.status === 'ok') {
                        showAlert('Subscription token rotated.', 'ok');
                    } else {
                        showAlert('Could not rotate subscription token.', 'err');
                    }
                }, 'Failed to rotate subscription token');
            });
        });
    }

    function initUsersGrid() {
        if (INIT_GRIDS['#grid-users']) return;
        INIT_GRIDS['#grid-users'] = true;
        const gridUsers = $('#grid-users').UIBootgrid({
            search: '/api/stealthtunnels/user/search',
            get: '/api/stealthtunnels/user/get/',
            set: '/api/stealthtunnels/user/set/',
            add: '/api/stealthtunnels/user/add/',
            del: '/api/stealthtunnels/user/del/',
            toggle: '/api/stealthtunnels/user/toggle/',
            options: {
                formatters: {
                    opnUser: function (column, row) {
                        return row.opnsense_user ? esc(row.opnsense_user) : '<span class="text-muted">—</span>';
                    },
                    userExpiry: function (column, row) {
                        if (!row.expiry_date) return '<span class="text-muted">—</span>';
                        return isExpiredYmd(row.expiry_date)
                            ? '<span class="stealthtunnels-badge stealthtunnels-badge-err">' + esc(row.expiry_date) + '</span>'
                            : esc(row.expiry_date);
                    },
                    userActions: function (column, row) {
                        const lbl = row.display_name || row.username || row.uuid;
                        return '<button type="button" class="btn btn-xs btn-primary command-user-export" data-row-id="' + row.uuid + '" title="Multi-Profile Bundle Subscription QR / URL" aria-label="User Subscription QR"><i class="fa fa-qrcode"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '" title="Edit User" aria-label="Edit User"><span class="fa fa-pencil"></span></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-user-safe-del" data-row-id="' + row.uuid + '" data-label="' + esc(lbl) + '" data-count="' + esc(row.device_count || 0) + '" title="Delete User" aria-label="Delete User"><span class="fa fa-trash-o"></span></button>';
                    }
                }
            }
        });

        gridUsers.on('loaded.rs.jquery.bootgrid', function () {
            gridUsers.find('.command-user-export').off('click').on('click', function () {
                openUserSubModal($(this).data('row-id'));
            });
            gridUsers.find('.command-user-safe-del').off('click').on('click', function () {
                const $b = $(this);
                openDeleteUserModal(String($b.data('row-id')), String($b.data('label')), Number($b.data('count') || 0));
            });
        });
    }

    $('a[href="#tab-clients"]').on('shown.bs.tab', function () {
        if (CLIENT_VIEW_MODE === 'flat') { initClientsGrid(); reloadGrid('#grid-clients'); }
        else { loadGroupedClients(); }
    });
    $('a[href="#tab-users"]').one('shown.bs.tab', initUsersGrid);
    const activeClientHash = activateHashTab('#maintabs');
    if (activeClientHash === '#tab-clients') {
        loadGroupedClients();
    } else {
        initUsersGrid();
    }

    let CURRENT_EXPORT_UUID = '';
    function openExportModal(uuid) {
        CURRENT_EXPORT_UUID = uuid;
        getApi('/api/stealthtunnels/client/export/' + uuid, null, function (data) {
            if (!data || data.status !== 'ok') { showAlert('Failed to load client export bundle.', 'err'); return; }
            $('#export-modal-title').text('Export Config: ' + (data.name || uuid));
            $('#export-vless-uri').val(data.vless_uri || '');
            $('#export-vless-xhttp-uri').val(data.vless_xhttp_uri || '');
            $('#export-hysteria-uri').val(data.hysteria2_uri || '');
            $('#export-awg-conf').val(data.awg_conf || '');
            $('#export-wg-plain-conf').val(data.wg_plain_conf || '');
            $('#export-amnezia-uri').val(data.amnezia_vpn_uri || '');
            $('#export-clash-yaml').val(data.clash_yaml || '');
            $('#export-singbox-json').val(data.singbox_json || '');
            $('#export-surge-conf').val(data.surge_conf || '');
            $('#export-qx-conf').val(data.qx_conf || '');
            $('#export-loon-conf').val(data.loon_conf || '');
            $('#export-backup-uris').val((data.backup_uris || []).join('\n'));
            $('#export-sub-url').val(data.sub_url || 'Enable Portal & set Portal Public URL in Settings to use /sub/ links');
            renderQr('#qr-vless', data.vless_uri);
            renderQr('#qr-hysteria', data.hysteria2_uri);
            renderQr('#qr-awg', data.awg_conf);
            renderQr('#qr-amnezia', data.amnezia_vpn_uri);
            $('#exportClientModal').data('client-name', data.name || uuid).modal('show');
        }, 'Failed to export client config');
    }

    $(document).on('click', '.stealthtunnels-dl-btn', function () {
        const $btn = $(this);
        const target = $($btn.data('target'));
        const ext = $btn.data('ext') || 'txt';
        const cname = ($('#exportClientModal').data('client-name') || 'vpn-client').replace(/[^a-zA-Z0-9._-]/g, '_');
        if (target.length && target.val()) downloadText(cname + '.' + ext, target.val());
    });

    $('#btn-export-rotate').on('click', function () {
        if (!CURRENT_EXPORT_UUID) return;
        if (!confirm('Rotate subscription token for this client? Existing /sub/ links will stop working.')) return;
        postApi('/api/stealthtunnels/client/rotate_token/' + CURRENT_EXPORT_UUID, {}, $(this), function (res) {
            if (res && res.status === 'ok') {
                showAlert('Subscription token rotated.', 'ok');
                openExportModal(CURRENT_EXPORT_UUID);
            }
        }, 'Failed to rotate token');
    });

    $('#btn-user-rotate-token').on('click', function () {
        const uuid = $('#userSubModal').data('user-uuid');
        if (!uuid) return;
        if (!confirm('Rotate this user\'s All-Devices subscription token? Existing apps using the old link will stop updating.')) return;
        postApi('/api/stealthtunnels/user/rotate_token/' + uuid, {}, $(this), function (res) {
            if (res && res.status === 'ok') {
                const url = res.sub_url || res.sub_path || '';
                $('#user-sub-url').val(url);
                renderQr('#qr-user-sub', url);
                showAlert('User subscription token rotated.', 'ok');
            }
        }, 'Failed to rotate user token');
    });

    $('.stealthtunnels-bulk-btn').on('click', function () {
        const op = $(this).data('op');
        const sel = $('#grid-clients').bootgrid('getSelectedRows') || [];
        if (!sel.length) {
            showAlert('Select one or more clients first.', 'warn');
            return;
        }
        if (op === 'reset_usage' && !confirm('Reset traffic usage for ' + sel.length + ' selected client(s)?')) return;
        postApi('/api/stealthtunnels/client/bulk', { op: op, uuids: sel }, $(this), function (res) {
            refreshClientViews();
            showAlert('Bulk ' + op + ' applied to ' + ((res && res.count) || 0) + ' device(s).', 'ok');
        }, 'Bulk action failed');
    });
    {% endif %}

    {% if curSection == 'routing' %}
    // --- Routing & Exits Section ---
    const INIT_GRIDS = {};
    function reloadGrid(sel) {
        if (INIT_GRIDS[sel]) { $(sel).bootgrid('reload'); }
    }

    let currentHealthExitUuid = '';
    function openExitHealthModal(row) {
        currentHealthExitUuid = row.uuid || '';
        $('#exit-health-title').text('Health: ' + (row.name || row.uuid));
        const rows = [
            ['Status', row.healthy === '1' ? (row.congested === '1' ? 'Congested' : 'Healthy') : (row.healthy === '0' ? 'Down' : 'Unchecked')],
            ['Exit IPv4', row.exit_ip_v4 || row.exit_ip || '-'],
            ['Exit IPv6', row.exit_ip_v6 || '-'],
            ['Latency', row.latency_ms ? (row.latency_ms + ' ms') : '-'],
            ['Connections', (row.active_connections || 0) + (Number(row.max_connections || 0) > 0 ? (' / ' + row.max_connections) : ' (Unlimited)')],
            ['Bandwidth', (row.current_mbps ? Number(row.current_mbps).toFixed(2) + ' Mbps' : '0 Mbps') + (Number(row.max_bandwidth_mbps || 0) > 0 ? (' / ' + row.max_bandwidth_mbps + ' Mbps') : '')],
            ['Last Checked', (row.checked_at || row.last_checked) ? new Date(Number(row.checked_at || row.last_checked) * 1000).toLocaleString() : '-'],
            ['Last Error', row.last_error || 'None']
        ];
        const html = '<table class="table table-condensed" style="margin:0;">' +
            rows.map(function (kv) { return '<tr><th style="width:40%;">' + esc(kv[0]) + '</th><td class="stealthtunnels-code">' + esc(String(kv[1])) + '</td></tr>'; }).join('') +
            '</table>';
        $('#exit-health-body').html(html);
        $('#exitHealthModal').modal('show');
    }

    $('#btn-exit-health-probe').on('click', function () {
        if (!currentHealthExitUuid) return;
        postApi('/api/stealthtunnels/exit_node/test/' + currentHealthExitUuid, {}, $(this), function (res) {
            reloadGrid('#grid-exitnodes');
            if (res && res.result) {
                const r = res.result;
                openExitHealthModal({
                    uuid: currentHealthExitUuid,
                    name: $('#exit-health-title').text().replace(/^Health:\s*/, ''),
                    healthy: r.healthy ? '1' : '0',
                    congested: r.congested ? '1' : '0',
                    exit_ip: r.exit_ip, exit_ip_v4: r.exit_ip_v4, exit_ip_v6: r.exit_ip_v6,
                    latency_ms: r.latency_ms, active_connections: r.active_connections,
                    current_mbps: r.current_mbps, checked_at: r.checked_at, last_error: r.error
                });
            }
        }, 'Failed to probe exit node');
    });

    function initExitNodesGrid() {
        if (INIT_GRIDS['#grid-exitnodes']) return;
        INIT_GRIDS['#grid-exitnodes'] = true;
        const gridExitNodes = $('#grid-exitnodes').UIBootgrid({
            search: '/api/stealthtunnels/exit_node/search',
            get: '/api/stealthtunnels/exit_node/get/',
            set: '/api/stealthtunnels/exit_node/set/',
            add: '/api/stealthtunnels/exit_node/add/',
            del: '/api/stealthtunnels/exit_node/del/',
            toggle: '/api/stealthtunnels/exit_node/toggle/',
            options: {
                formatters: {
                    exitName: function (column, row) {
                        let html = '<strong>' + esc(row.name || '') + '</strong>';
                        if (row.external_source === 'proxycheap') {
                            html += ' <span class="stealthtunnels-badge stealthtunnels-badge-info" title="Linked from os-proxycheap">Proxy-Cheap</span>';
                        } else if (row.provider_type === 'mesh_peer' || row.external_source === 'mesh_peer') {
                            html += ' <span class="stealthtunnels-badge stealthtunnels-badge-ok" title="OPNsense Mesh Peer">Mesh</span>';
                        }
                        if (row.via_exit_name) {
                            html += '<div class="text-muted" style="font-size:11px;"><i class="fa fa-link"></i> via ' + esc(row.via_exit_name) + '</div>';
                        }
                        return html;
                    },
                    exitProto: function (column, row) {
                        const map = {
                            socks5: ['SOCKS5', 'stealthtunnels-badge-info'],
                            socks5_tls: ['SOCKS5+TLS', 'stealthtunnels-badge-ok'],
                            http: ['HTTP', 'stealthtunnels-badge-warn'],
                            https: ['HTTPS TLS', 'stealthtunnels-badge-ok'],
                            vless_reality: ['VLESS', 'stealthtunnels-badge-ok'],
                            warp: ['WG/WARP', 'stealthtunnels-badge-info']
                        };
                        const info = map[row.protocol] || [String(row.protocol || '').toUpperCase(), 'stealthtunnels-badge-info'];
                        return '<span class="stealthtunnels-badge ' + info[1] + '">' + esc(info[0]) + '</span>';
                    },
                    country: function (column, row) {
                        const flag = row.flag || '';
                        const label = [row.country_code, row.city].filter(Boolean).join(' / ');
                        const fam = row.ip_family === 'ipv6_only' ? '<span class="stealthtunnels-badge stealthtunnels-badge-info">IPv6</span>'
                                  : (row.ip_family === 'dual_stack' ? '<span class="stealthtunnels-badge stealthtunnels-badge-ok">Dual</span>'
                                  : '<span class="stealthtunnels-badge stealthtunnels-badge-info">IPv4</span>');
                        return esc(flag + ' ' + label) + ' ' + fam;
                    },
                    capacity: function (column, row) {
                        const maxC = Number(row.max_connections || 0);
                        const curC = Number(row.active_connections || 0);
                        const maxB = Number(row.max_bandwidth_mbps || 0);
                        const parts = [];
                        if (maxC > 0) parts.push(curC + '/' + maxC + ' conn');
                        if (maxB > 0) parts.push(maxB + ' Mbps');
                        if (!parts.length) return '<span class="text-muted">Unlimited</span>';
                        const badge = row.congested === '1' ? ' <span class="stealthtunnels-badge stealthtunnels-badge-warn">Congested</span>' : '';
                        return esc(parts.join(' · ')) + badge;
                    },
                    health: function (column, row) {
                        if (row.healthy === '1') {
                            const ms = row.latency_ms ? ' (' + row.latency_ms + 'ms)' : '';
                            const ips = [row.exit_ip_v4, row.exit_ip_v6].filter(Boolean).join(' / ') || (row.exit_ip || '');
                            const cls = row.congested === '1' ? 'stealthtunnels-badge-warn' : 'stealthtunnels-badge-ok';
                            const txt = row.congested === '1' ? 'Congested' : 'Healthy';
                            return '<button type="button" class="btn btn-link btn-xs command-exit-health" style="padding:0;text-decoration:none;" data-row-id="' + row.uuid + '" title="' + esc(ips) + '"><span class="stealthtunnels-badge ' + cls + '">' + txt + ms + ' <i class="fa fa-info-circle"></i></span></button>';
                        }
                        if (row.healthy === '0') {
                            return '<button type="button" class="btn btn-link btn-xs command-exit-health" style="padding:0;text-decoration:none;" data-row-id="' + row.uuid + '" title="' + esc(row.last_error || '') + '"><span class="stealthtunnels-badge stealthtunnels-badge-err">Down <i class="fa fa-info-circle"></i></span></button>';
                        }
                        return '<button type="button" class="btn btn-link btn-xs command-exit-health" style="padding:0;text-decoration:none;" data-row-id="' + row.uuid + '"><span class="stealthtunnels-badge stealthtunnels-badge-warn">Unchecked <i class="fa fa-info-circle"></i></span></button>';
                    },
                    exitActions: function (column, row) {
                        return '<button type="button" class="btn btn-xs btn-info command-test-exit" data-row-id="' + row.uuid + '" title="Test Exit Node Now" aria-label="Test Exit Node"><i class="fa fa-bolt"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '" title="Edit Exit Node" aria-label="Edit Exit Node"><span class="fa fa-pencil"></span></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '" title="Delete Exit Node" aria-label="Delete Exit Node"><span class="fa fa-trash-o"></span></button>';
                    }
                }
            }
        });

        gridExitNodes.on('loaded.rs.jquery.bootgrid', function () {
            gridExitNodes.find('.command-exit-health').off('click').on('click', function () {
                const uuid = $(this).data('row-id');
                const rows = $('#grid-exitnodes').bootgrid('getCurrentRows') || [];
                const row = rows.find(function (r) { return r.uuid === uuid; }) || { uuid: uuid };
                openExitHealthModal(row);
            });
            gridExitNodes.find('.command-test-exit').off('click').on('click', function () {
                const btn = $(this);
                const uuid = btn.data('row-id');
                postApi('/api/stealthtunnels/exit_node/test/' + uuid, {}, btn, function (res) {
                    reloadGrid('#grid-exitnodes');
                    if (res && res.result) {
                        const r = res.result;
                        showAlert(r.healthy ? ('Exit node healthy — IP: ' + (r.exit_ip || 'n/a') + ' (' + (r.latency_ms || 0) + ' ms)') : ('Exit node probe failed: ' + (r.error || 'unreachable')), r.healthy ? 'ok' : 'err');
                    }
                }, 'Failed to probe exit node');
            });
        });

        refreshProxyCheapStatus();
    }

    function refreshProxyCheapStatus() {
        getApi('/api/stealthtunnels/exit_node/proxy_cheap_status', null, function (res) {
            const btn = $('#btn-sync-proxycheap');
            if (!btn.length) return;
            if (res && res.installed) {
                btn.show();
                $('#pc-sync-count').text(Number(res.proxy_count || 0));
            } else {
                btn.hide();
            }
        });
    }

    function setupExitNodeDialogUX() {
        const $dlg = $('#dialogExitNode');
        if (!$dlg.length || $dlg.data('stUxBound')) return;
        $dlg.data('stUxBound', true);

        const $body = $dlg.find('.modal-body');
        if (!$body.find('#st-exit-ux-bar').length) {
            const uxHtml =
                '<div id="st-exit-ux-bar" style="margin-bottom:12px;padding:10px;border:1px solid rgba(128,128,128,0.25);border-radius:6px;">' +
                  '<div class="btn-group btn-group-justified btn-group-sm" role="group" id="st-exit-mode-tabs" style="margin-bottom:8px;">' +
                    '<a class="btn btn-default" data-mode="proxy">Upstream Proxy</a>' +
                    '<a class="btn btn-default" data-mode="mesh">Mesh Peer</a>' +
                    '<a class="btn btn-default" data-mode="external">VLESS / WireGuard</a>' +
                    '<a class="btn btn-default" data-mode="proxycheap">Proxy-Cheap</a>' +
                  '</div>' +
                  '<div id="st-exit-import-row" class="input-group input-group-sm" style="margin-bottom:6px;">' +
                    '<input id="st-exit-uri-input" type="text" class="form-control stealthtunnels-code" placeholder="Paste socks5://, socks5s://, http://, https://, vless:// or WireGuard .conf">' +
                    '<span class="input-group-btn">' +
                      '<button id="st-btn-parse-uri" type="button" class="btn btn-info"><i class="fa fa-magic"></i> Auto-Fill</button>' +
                      '<button id="st-btn-reg-warp" type="button" class="btn btn-success" style="display:none;"><i class="fa fa-bolt"></i> Free WARP</button>' +
                    '</span>' +
                  '</div>' +
                  '<div id="st-exit-pc-notice" class="alert alert-info" style="display:none;margin:6px 0 0;padding:6px 10px;font-size:12px;">' +
                    '<i class="fa fa-link"></i> Managed by <strong>os-proxycheap</strong>. Connection details sync automatically; local overrides (Enabled, Self-Service, Route Via, Fallback, Priority) remain editable.' +
                  '</div>' +
                  '<div id="st-exit-tls-warn" class="alert alert-warning" style="display:none;margin:6px 0 0;padding:6px 10px;font-size:12px;">' +
                    '<i class="fa fa-exclamation-triangle"></i> Plain HTTP/SOCKS5 sends credentials unencrypted over WAN. Use HTTPS/SOCKS5+TLS or chain through a Mesh/VLESS/WireGuard node via <strong>Route Via</strong>.' +
                  '</div>' +
                '</div>';
            $body.prepend(uxHtml);
        }

        function setRowVis(fieldId, show) {
            const $tr = $('#row_' + fieldId.replace(/\./g, '\\.'));
            if ($tr.length) {
                if (show) $tr.show(); else $tr.hide();
            }
        }

        function applyExitDialogVisibility() {
            const proto = String($('[id="exitnode.protocol"]').val() || 'socks5');
            const src = String($('[id="exitnode.external_source"]').val() || 'manual');
            const via = String($('[id="exitnode.via_exit_node"]').val() || '');
            const user = String($('[id="exitnode.username"]').val() || '');
            const isProxy = ['socks5', 'socks5_tls', 'http', 'https'].indexOf(proto) !== -1;
            const isTls = (proto === 'https' || proto === 'socks5_tls');
            const isVless = (proto === 'vless_reality');
            const isWarp = (proto === 'warp');
            const isPc = (src === 'proxycheap');

            setRowVis('exitnode.username', isProxy);
            setRowVis('exitnode.password', isProxy);
            setRowVis('exitnode.udp_enabled', proto === 'socks5' || proto === 'socks5_tls' || isWarp || isVless);
            setRowVis('exitnode.tls_sni', isTls);
            setRowVis('exitnode.tls_insecure', isTls);

            ['mesh_peer_id','mesh_api_url','mesh_api_secret','vless_uuid','vless_reality_public_key','vless_reality_sni','vless_reality_short_id','vless_fingerprint','vless_fallback_port'].forEach(function (f) {
                setRowVis('exitnode.' + f, isVless);
            });
            ['warp_private_key','warp_peer_public_key','warp_preshared_key','warp_local_address','warp_reserved','warp_mtu'].forEach(function (f) {
                setRowVis('exitnode.' + f, isWarp);
            });

            $('#st-btn-reg-warp').toggle(isWarp);
            $('#st-exit-pc-notice').toggle(isPc);
            $('#st-exit-tls-warn').toggle((proto === 'http' || proto === 'socks5') && user !== '' && via === '');

            const lockedFields = ['name','tag','protocol','host','port','username','password','ip_family','country_code'];
            lockedFields.forEach(function (f) {
                $('[id="exitnode.' + f + '"]').prop('disabled', isPc);
            });
            if (isPc) {
                const $es = $('[id="exitnode.external_source"]');
                if ($es.selectpicker) $es.selectpicker('refresh');
            }

            let activeMode = 'proxy';
            if (isPc) activeMode = 'proxycheap';
            else if (isVless && String($('[id="exitnode.mesh_peer_id"]').val() || '') !== '') activeMode = 'mesh';
            else if (isVless || isWarp) activeMode = 'external';
            $('#st-exit-mode-tabs a').removeClass('btn-primary').addClass('btn-default');
            $('#st-exit-mode-tabs a[data-mode="' + activeMode + '"]').removeClass('btn-default').addClass('btn-primary');
        }

        function setFieldVal(id, val) {
            const $el = $('[id="exitnode.' + id + '"]');
            if (!$el.length) return;
            if ($el.is(':checkbox')) {
                $el.prop('checked', String(val) === '1' || val === true);
            } else {
                $el.val(String(val));
                if ($el.hasClass('selectpicker') && $el.selectpicker) {
                    $el.selectpicker('refresh');
                }
            }
        }

        $dlg.on('shown.bs.modal', function () {
            setTimeout(applyExitDialogVisibility, 80);
        });
        $dlg.on('change input', '[id="exitnode.protocol"], [id="exitnode.via_exit_node"], [id="exitnode.username"], [id="exitnode.external_source"]', applyExitDialogVisibility);

        $dlg.on('click', '#st-exit-mode-tabs a', function (e) {
            e.preventDefault();
            const mode = $(this).data('mode');
            if (mode === 'proxy') {
                setFieldVal('external_source', 'manual');
                if (['socks5','socks5_tls','http','https'].indexOf(String($('[id="exitnode.protocol"]').val())) === -1) {
                    setFieldVal('protocol', 'socks5');
                }
            } else if (mode === 'mesh') {
                setFieldVal('external_source', 'mesh_peer');
                setFieldVal('provider_type', 'mesh_peer');
                setFieldVal('protocol', 'vless_reality');
            } else if (mode === 'external') {
                setFieldVal('external_source', 'manual');
                if (['vless_reality','warp'].indexOf(String($('[id="exitnode.protocol"]').val())) === -1) {
                    setFieldVal('protocol', 'warp');
                }
            }
            applyExitDialogVisibility();
        });

        $dlg.on('click', '#st-btn-parse-uri', function () {
            const uri = String($('#st-exit-uri-input').val() || '').trim();
            if (!uri) { showAlert('Paste a proxy URI, vless:// link, or WireGuard .conf first.', 'err'); return; }
            postApi('/api/stealthtunnels/exit_node/parse_uri', { uri: uri }, $(this), function (res) {
                if (!res || !res.ok || !res.fields) {
                    showAlert((res && res.error) ? res.error : 'Could not parse URI/config.', 'err');
                    return;
                }
                Object.keys(res.fields).forEach(function (k) {
                    setFieldVal(k, res.fields[k]);
                });
                applyExitDialogVisibility();
                showAlert('Imported fields from URI/config.', 'ok');
            }, 'Failed to parse URI');
        });

        $dlg.on('click', '#st-btn-reg-warp', function () {
            postApi('/api/stealthtunnels/exit_node/register_warp', {}, $(this), function (res) {
                if (!res || !res.ok || !res.fields) {
                    showAlert((res && res.error) ? res.error : 'WARP registration failed.', 'err');
                    return;
                }
                Object.keys(res.fields).forEach(function (k) {
                    setFieldVal(k, res.fields[k]);
                });
                applyExitDialogVisibility();
                showAlert('Registered free Cloudflare WARP profile. Review & save.', 'ok');
            }, 'WARP registration failed');
        });
    }

    function initMeshGrid() {
        if (INIT_GRIDS['#grid-meshpeers']) return;
        INIT_GRIDS['#grid-meshpeers'] = true;
        const gridMesh = $('#grid-meshpeers').UIBootgrid({
            search: '/api/stealthtunnels/mesh/search',
            get: '/api/stealthtunnels/mesh/get/',
            set: '/api/stealthtunnels/mesh/set/',
            add: '/api/stealthtunnels/mesh/add/',
            del: '/api/stealthtunnels/mesh/del/',
            toggle: '/api/stealthtunnels/mesh/toggle/',
            options: {
                formatters: {
                    meshActions: function (column, row) {
                        return '<button type="button" class="btn btn-xs btn-warning command-revoke-peer" data-row-id="' + row.uuid + '" title="Revoke Peer" aria-label="Revoke Mesh Peer"><i class="fa fa-ban"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '" title="Edit Peer"><span class="fa fa-pencil"></span></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '" title="Delete Peer"><span class="fa fa-trash-o"></span></button>';
                    }
                }
            }
        });
        gridMesh.on('loaded.rs.jquery.bootgrid', function () {
            gridMesh.find('.command-revoke-peer').off('click').on('click', function () {
                const btn = $(this);
                const uuid = btn.data('row-id');
                if (!confirm('Revoke this mesh peer? It will be removed locally and notified best-effort.')) return;
                postApi('/api/stealthtunnels/mesh/revoke/' + uuid, {}, btn, function (res) {
                    reloadGrid('#grid-meshpeers');
                    reloadGrid('#grid-exitnodes');
                    showAlert(res && res.status === 'ok' ? ('Mesh peer revoked' + (res.remote_notified ? ' (remote notified).' : '.')) : ((res && res.message) || 'Revoke completed'), res && res.status === 'ok' ? 'ok' : 'warn');
                }, 'Failed to revoke mesh peer');
            });
        });
    }

    function initBackupsGrid() {
        if (INIT_GRIDS['#grid-backups']) return;
        INIT_GRIDS['#grid-backups'] = true;
        const gridBackups = $('#grid-backups').UIBootgrid({
            search: '/api/stealthtunnels/backup_server/search',
            get: '/api/stealthtunnels/backup_server/get/',
            set: '/api/stealthtunnels/backup_server/set/',
            add: '/api/stealthtunnels/backup_server/add/',
            del: '/api/stealthtunnels/backup_server/del/',
            toggle: '/api/stealthtunnels/backup_server/toggle/',
            options: {
                formatters: {
                    backupActions: function (column, row) {
                        return '<button type="button" class="btn btn-xs btn-info command-test-backup" data-row-id="' + row.uuid + '" title="Test Reachability" aria-label="Test Backup Server"><i class="fa fa-plug"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '" title="Edit Backup"><span class="fa fa-pencil"></span></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '" title="Delete Backup"><span class="fa fa-trash-o"></span></button>';
                    }
                }
            }
        });
        gridBackups.on('loaded.rs.jquery.bootgrid', function () {
            gridBackups.find('.command-test-backup').off('click').on('click', function () {
                const btn = $(this);
                const uuid = btn.data('row-id');
                postApi('/api/stealthtunnels/backup_server/test/' + uuid, {}, btn, function (res) {
                    if (res && res.reachable) {
                        showAlert('Backup server reachable (' + (res.tls ? 'TLS' : 'TCP') + ', ' + (res.latency_ms || 0) + ' ms).', 'ok');
                    } else {
                        showAlert('Backup server unreachable: ' + ((res && res.error) || 'timeout'), 'err');
                    }
                }, 'Failed to test backup server');
            });
        });
    }

    let ADMIN_LISTS = null;
    function loadAdminLists() {
        getApi('/api/stealthtunnels/service/lists', $('#btn-refresh-lists'), function (res) {
            if (!res || !res.lists) {
                $('#admin-lists-body').html('<tr><td colspan="5" class="text-muted">Preset list catalog unavailable (ensure stealthtunnels-daemon is installed).</td></tr>');
                return;
            }
            ADMIN_LISTS = res;
            const catSel = $('#admin-list-cat').empty().append('<option value="">All Categories</option>');
            (res.categories || []).forEach(function (c) { catSel.append($('<option>').val(c.id).text(c.name)); });
            const fmtSel = $('#admin-list-fmt').empty();
            (res.formats || []).forEach(function (f) { fmtSel.append($('<option>').val(f.id).text(f.label)); });
            renderAdminLists();
        }, 'Failed to load preset rule lists');
    }

    function renderAdminLists() {
        if (!ADMIN_LISTS) return;
        const cat = $('#admin-list-cat').val() || '';
        const q = ($('#admin-list-q').val() || '').trim().toLowerCase();
        const fmt = $('#admin-list-fmt').val() || 'plain';
        const fmtMeta = (ADMIN_LISTS.formats || []).find(function (f) { return f.id === fmt; }) || { ext: 'txt' };
        const base = (ADMIN_LISTS.github_raw_base || 'https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists').replace(/\/$/, '');
        const items = (ADMIN_LISTS.lists || []).filter(function (it) {
            if (cat && it.category !== cat) return false;
            if (q && !(it.id + ' ' + it.name + ' ' + it.description + ' ' + it.category).toLowerCase().includes(q)) return false;
            return true;
        });
        const tbody = $('#admin-lists-body').empty();
        if (!items.length) {
            tbody.html('<tr><td colspan="5" class="text-muted">No matching preset lists.</td></tr>');
            return;
        }
        items.forEach(function (it) {
            const rawUrl = base + '/' + fmt + '/' + it.category + '/' + it.id + '.' + (fmtMeta.ext || 'txt');
            const polCls = it.default_policy === 'DIRECT' ? 'stealthtunnels-badge-ok' : (it.default_policy === 'REJECT' ? 'stealthtunnels-badge-err' : 'stealthtunnels-badge-warn');
            const tr = $('<tr>');
            tr.append('<td><strong>' + esc(it.name) + '</strong><br><small class="text-muted">' + esc(it.description) + '</small></td>');
            tr.append('<td><span class="stealthtunnels-badge stealthtunnels-badge-info">' + esc(it.category) + '</span></td>');
            tr.append('<td><span class="stealthtunnels-badge ' + polCls + '">' + esc(it.default_policy) + '</span></td>');
            tr.append('<td>' + (it.local_available ? (it.entry_count + ' entries') : '<span class="text-muted">GitHub Mirror</span>') + '</td>');
            const tdAct = $('<td>');
            const cpBtn = $('<button type="button" class="btn btn-xs btn-default">Copy Mirror URL</button>').on('click', function () {
                copyText(rawUrl, $(this));
            });
            const syncBtn = $('<button type="button" class="btn btn-xs btn-info" style="margin-left:4px;" title="Sync and cache locally on router"><i class="fa fa-download"></i> Sync</button>').on('click', function () {
                postApi('/api/stealthtunnels/service/sync_lists', { list_ref: it.category + '/' + it.id }, $(this), function (r) {
                    showAlert('Synced ' + it.category + '/' + it.id + ' (' + ((r.results && r.results[0] && r.results[0].entry_count) || 0) + ' entries)', 'success');
                    loadAdminLists();
                });
            });
            tdAct.append(cpBtn, syncBtn);
            tr.append(tdAct);
            tbody.append(tr);
        });
    }

    let RP_EXIT_NODES = [];
    let RP_LIST_OPTS = [];
    let RP_RULES = [];
    let RP_PICKER_OPEN = false;
    let RP_ACTIVE_CAT = 'countries';
    let RP_PICKER_Q = '';
    let RP_SELECTED = {};
    let RP_EDIT_MANUAL_IDX = -1;

    const RP_CAT_LABELS = {
        'countries': 'Countries',
        'streaming': 'Streaming',
        'regional-media': 'Regional Media',
        'ai': 'AI & Dev',
        'social-gaming': 'Social & Gaming',
        'adblock-privacy': 'Ad-Block & Privacy',
        'cloud-dev': 'Cloud & Tech',
        'split-tunnel': 'Split-Tunnel',
        'finance-shopping': 'Finance & Shopping',
        'custom': 'My Lists & Subscriptions'
    };

    const RP_CAT_ORDER = [
        'countries', 'streaming', 'regional-media', 'ai', 'social-gaming',
        'adblock-privacy', 'cloud-dev', 'split-tunnel', 'finance-shopping', 'custom'
    ];

    const CL_PRESET_FEEDS = [
        { label: 'HaGeZi Pro (Adblock)', name: 'HaGeZi Pro Adblock', tag: 'hagezi-pro', format: 'adblock_hosts', url: 'https://raw.githubusercontent.com/hagezi/dns-blocklists/main/domains/pro.txt', hours: 24 },
        { label: 'OISD Big (Adblock)', name: 'OISD Big Blocklist', tag: 'oisd-big', format: 'adblock_hosts', url: 'https://big.oisd.nl/domainswild2', hours: 24 },
        { label: 'MetaCubeX OpenAI (Clash YAML)', name: 'MetaCubeX OpenAI', tag: 'mcx-openai', format: 'clash', url: 'https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/meta/geo/geosite/openai.yaml', hours: 24 },
        { label: 'sing-box Netflix (JSON)', name: 'sing-box Netflix', tag: 'sb-netflix', format: 'singbox', url: 'https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-netflix.json', hours: 24 },
        { label: 'Cloudflare IPv4 (Plain)', name: 'Cloudflare IPv4', tag: 'cloudflare-v4', format: 'plain', url: 'https://www.cloudflare.com/ips-v4', hours: 24 }
    ];

    function rpCatLabel(cat) {
        return RP_CAT_LABELS[cat] || cat || 'Other';
    }

    function rpFindListMeta(ref) {
        return RP_LIST_OPTS.find(function (it) { return (it.category + '/' + it.id) === ref; }) || null;
    }

    function formatRelativeAge(ts) {
        const n = Number(ts || 0);
        if (!n) return '';
        const diff = Math.max(0, Math.floor(Date.now() / 1000) - n);
        if (diff < 60) return 'just now';
        if (diff < 3600) return Math.floor(diff / 60) + 'm ago';
        if (diff < 86400) return Math.floor(diff / 3600) + 'h ago';
        return Math.floor(diff / 86400) + 'd ago';
    }

    function slugifyListTag(str) {
        return String(str || '').toLowerCase()
            .replace(/[^a-z0-9]+/g, '-')
            .replace(/^-+|-+$/g, '')
            .slice(0, 48);
    }

    function loadRuleBuilderMeta(cb) {
        let done = 0;
        const finish = function () { if (++done >= 2 && cb) cb(); };
        getApi('/api/stealthtunnels/exit_node/search', null, function (res) {
            RP_EXIT_NODES = (res && res.rows) || [];
            finish();
        }, null);
        getApi('/api/stealthtunnels/service/lists', null, function (res) {
            RP_LIST_OPTS = (res && res.lists) || [];
            ADMIN_LISTS = res || ADMIN_LISTS;
            finish();
        }, null);
    }

    function rpBuildExitOptions($sel, includeEmpty) {
        $sel.empty();
        if (includeEmpty) $sel.append('<option value="">-- Pick Exit --</option>');
        RP_EXIT_NODES.forEach(function (en) {
            $sel.append($('<option>').val(en.uuid).text(en.name + ' (' + (en.country_code || en.tag) + ')'));
        });
    }

    function renderProfilePicker() {
        const panel = $('#rp-picker-panel');
        if (!panel.length) return;
        panel.toggle(RP_PICKER_OPEN);
        if (!RP_PICKER_OPEN) return;

        const counts = {};
        RP_CAT_ORDER.forEach(function (c) { counts[c] = 0; });
        RP_LIST_OPTS.forEach(function (it) {
            counts[it.category] = (counts[it.category] || 0) + 1;
        });

        const pills = $('#rp-cat-pills').empty();
        const cats = RP_CAT_ORDER.slice();
        Object.keys(counts).sort().forEach(function (c) {
            if (cats.indexOf(c) === -1) cats.push(c);
        });
        cats.forEach(function (c) {
            const btn = $('<button type="button" class="stealthtunnels-rp-pill">')
                .toggleClass('active', !RP_PICKER_Q && RP_ACTIVE_CAT === c)
                .append(document.createTextNode(rpCatLabel(c) + ' '))
                .append($('<span class="badge">').text(counts[c] || 0))
                .on('click', function () {
                    RP_ACTIVE_CAT = c;
                    RP_PICKER_Q = '';
                    $('#rp-picker-search').val('');
                    RP_EDIT_MANUAL_IDX = -1;
                    renderProfilePicker();
                });
            pills.append(btn);
        });
        pills.append(
            $('<button type="button" class="stealthtunnels-rp-pill">')
                .toggleClass('active', !RP_PICKER_Q && RP_ACTIVE_CAT === '__manual__')
                .html('<i class="fa fa-pencil"></i> Manual')
                .on('click', function () {
                    RP_ACTIVE_CAT = '__manual__';
                    RP_PICKER_Q = '';
                    $('#rp-picker-search').val('');
                    renderProfilePicker();
                })
        );

        const isManual = !RP_PICKER_Q && RP_ACTIVE_CAT === '__manual__';
        $('#rp-grid-wrap').toggle(!isManual);
        $('#rp-manual-wrap').toggle(isManual);

        if (isManual) {
            $('#btn-rp-manual-save').text(RP_EDIT_MANUAL_IDX >= 0 ? 'Update Manual Rule' : 'Add Manual Rule');
            $('#btn-rp-manual-cancel').toggle(RP_EDIT_MANUAL_IDX >= 0);
            rpBuildExitOptions($('#rp-manual-exit'), true);
            const mAct = $('#rp-manual-action').val() || 'exit_node';
            $('#rp-manual-exit').prop('disabled', mAct !== 'exit_node');
            return;
        }

        const addedRefs = {};
        RP_RULES.forEach(function (r) { if (r.list && r.list !== 'manual') addedRefs[r.list] = true; });

        const q = RP_PICKER_Q.trim().toLowerCase();
        const items = RP_LIST_OPTS.filter(function (it) {
            if (q) {
                return (it.name + ' ' + it.id + ' ' + it.category + ' ' + (it.description || '') + ' ' + rpCatLabel(it.category)).toLowerCase().includes(q);
            }
            return it.category === RP_ACTIVE_CAT;
        });

        const grid = $('#rp-picker-grid').empty();
        if (!items.length) {
            const msg = (!q && RP_ACTIVE_CAT === 'custom')
                ? 'No custom or subscribed lists yet. Create remote auto-updating feeds in the "Custom & Subscribed Lists" tab.'
                : 'No matching lists.';
            grid.append('<div class="text-muted" style="grid-column:1/-1;padding:10px 4px;font-size:12px;">' + esc(msg) + '</div>');
        } else {
            items.forEach(function (it) {
                const ref = it.category + '/' + it.id;
                const sel = !!RP_SELECTED[ref];
                const added = !!addedRefs[ref];
                const card = $('<div class="stealthtunnels-rp-card">').toggleClass('selected', sel);
                const cb = $('<input type="checkbox" style="margin:2px 0 0 0;">').prop('checked', sel);
                const info = $('<div style="min-width:0;flex:1;">');
                const titleLine = $('<div class="stealthtunnels-rp-card-title">').text(it.name);
                if (added) {
                    titleLine.append(' <span class="stealthtunnels-badge stealthtunnels-badge-muted" style="font-size:9.5px;padding:0 4px;">Added</span>');
                }
                const metaText = (q ? rpCatLabel(it.category) + ' · ' : '') + ref + (it.entry_count ? ' · ' + it.entry_count : '');
                info.append(titleLine, $('<div class="stealthtunnels-rp-card-meta">').text(metaText));
                card.append(cb, info).on('click', function (e) {
                    if (e.target !== cb[0]) cb.prop('checked', !cb.prop('checked'));
                    if (cb.prop('checked')) RP_SELECTED[ref] = true;
                    else delete RP_SELECTED[ref];
                    card.toggleClass('selected', !!RP_SELECTED[ref]);
                    updatePickerAddBtn();
                });
                grid.append(card);
            });
        }

        const customHint = $('#rp-custom-hint');
        customHint.toggle(!q && RP_ACTIVE_CAT === 'custom');

        const curExit = $('#rp-pick-exit').val();
        rpBuildExitOptions($('#rp-pick-exit'), true);
        if (curExit) $('#rp-pick-exit').val(curExit);
        $('#rp-pick-exit').prop('disabled', ($('#rp-pick-action').val() || 'exit_node') !== 'exit_node');
        updatePickerAddBtn();
    }

    function updatePickerAddBtn() {
        const n = Object.keys(RP_SELECTED).length;
        $('#btn-rp-add-selected').prop('disabled', n === 0).text('Add Selected (' + n + ')');
    }

    function renderProfileRuleBuilder() {
        const host = $('#rp-rule-builder');
        if (!host.length) return;
        const body = $('#rp-rules-rows').empty();
        if (!RP_RULES.length) {
            body.append('<tr><td colspan="5" class="text-muted" style="text-align:center;padding:12px;">No split rules yet. Pick lists by category or add manual entries below.</td></tr>');
        }
        RP_RULES.forEach(function (rule, idx) {
            const tr = $('<tr>');
            const tdTarget = $('<td>');
            if (rule.list === 'manual') {
                const entries = Array.isArray(rule.entries) ? rule.entries : [];
                const preview = entries.slice(0, 3).join(', ') + (entries.length > 3 ? ' (+' + (entries.length - 3) + ' more)' : '');
                const top = $('<div>').append(
                    '<span class="stealthtunnels-badge stealthtunnels-badge-warn" style="margin-right:5px;">Manual</span>',
                    $('<strong>').text(rule.label || 'Manual Entries'),
                    ' ',
                    $('<button type="button" class="btn btn-xs btn-link" style="padding:0 4px;" title="Edit manual entries"><i class="fa fa-pencil"></i></button>').on('click', function () {
                        RP_EDIT_MANUAL_IDX = idx;
                        RP_PICKER_OPEN = true;
                        RP_ACTIVE_CAT = '__manual__';
                        RP_PICKER_Q = '';
                        $('#rp-picker-search').val('');
                        $('#rp-manual-label').val(rule.label || '');
                        $('#rp-manual-entries').val(entries.join('\n'));
                        $('#rp-manual-action').val(rule.action || 'exit_node');
                        renderProfilePicker();
                        $('#rp-manual-exit').val(rule.exit_node || '');
                    })
                );
                tdTarget.append(top, $('<div class="text-muted" style="font-size:11px;">').text(preview || '(empty)'));
            } else {
                const meta = rpFindListMeta(rule.list);
                const cat = meta ? meta.category : String(rule.list || '').split('/')[0];
                const badgeCls = cat === 'custom' ? 'stealthtunnels-badge-ok' : 'stealthtunnels-badge-info';
                const top = $('<div>').append(
                    $('<span class="stealthtunnels-badge ' + badgeCls + '" style="margin-right:5px;">').text(rpCatLabel(cat)),
                    $('<strong>').text(meta ? meta.name : rule.list)
                );
                tdTarget.append(top, $('<div class="text-muted" style="font-size:11px;">').text(rule.list));
            }

            const isExit = (rule.action || 'exit_node') === 'exit_node';
            const exitSel = $('<select class="form-control input-sm">');
            const failSel = $('<select class="form-control input-sm">')
                .append('<option value="inherit">Inherit</option>')
                .append('<option value="fallback_then_direct">Direct</option>')
                .append('<option value="fallback_then_block">Block</option>')
                .append('<option value="direct_only">No Failover</option>')
                .val(rule.failover_policy || 'inherit')
                .on('change', function () { RP_RULES[idx].failover_policy = $(this).val(); syncRulesJsonField(); });

            rpBuildExitOptions(exitSel, true);
            exitSel.val(rule.exit_node || '').on('change', function () { RP_RULES[idx].exit_node = $(this).val(); syncRulesJsonField(); });

            const tdExit = $('<td>');
            const tdFail = $('<td>');
            const updateExitCells = function (mode) {
                if (mode === 'exit_node') {
                    tdExit.empty().append(exitSel);
                    tdFail.empty().append(failSel);
                } else {
                    tdExit.html('<span class="text-muted">&mdash;</span>');
                    tdFail.html('<span class="text-muted">&mdash;</span>');
                }
            };
            updateExitCells(isExit ? 'exit_node' : rule.action);

            const actSel = $('<select class="form-control input-sm">')
                .append('<option value="exit_node">Exit Node</option>')
                .append('<option value="direct">Direct WAN</option>')
                .append('<option value="client_direct">Client + Server Direct</option>')
                .append('<option value="block">Block / Reject</option>')
                .val(rule.action || 'exit_node')
                .on('change', function () {
                    RP_RULES[idx].action = $(this).val();
                    updateExitCells(RP_RULES[idx].action);
                    syncRulesJsonField();
                });

            const ops = $('<td style="white-space:nowrap;">');
            ops.append($('<button type="button" class="btn btn-xs btn-default" title="Move up"><i class="fa fa-arrow-up"></i></button>').prop('disabled', idx === 0).on('click', function () {
                const t = RP_RULES[idx - 1]; RP_RULES[idx - 1] = RP_RULES[idx]; RP_RULES[idx] = t; renderProfileRuleBuilder(); syncRulesJsonField();
            }));
            ops.append(' ');
            ops.append($('<button type="button" class="btn btn-xs btn-default" title="Move down"><i class="fa fa-arrow-down"></i></button>').prop('disabled', idx === RP_RULES.length - 1).on('click', function () {
                const t = RP_RULES[idx + 1]; RP_RULES[idx + 1] = RP_RULES[idx]; RP_RULES[idx] = t; renderProfileRuleBuilder(); syncRulesJsonField();
            }));
            ops.append(' ');
            ops.append($('<button type="button" class="btn btn-xs btn-danger" title="Remove"><i class="fa fa-trash-o"></i></button>').on('click', function () {
                RP_RULES.splice(idx, 1);
                if (RP_EDIT_MANUAL_IDX === idx) RP_EDIT_MANUAL_IDX = -1;
                renderProfileRuleBuilder();
                renderProfilePicker();
                syncRulesJsonField();
            }));

            tr.append(tdTarget, $('<td>').append(actSel), tdExit, tdFail, ops);
            body.append(tr);
        });
        renderProfilePicker();
    }

    function syncRulesJsonField() {
        $('#routingprofile\\.rules_json').val(JSON.stringify(RP_RULES));
    }

    function mountRuleBuilderInDialog() {
        if ($('#rp-rule-builder').length) return;
        const box = $(
            '<div id="rp-rule-builder" style="margin-top:12px;border-top:1px solid #ddd;padding-top:10px;">' +
                '<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">' +
                    '<strong><i class="fa fa-random"></i> Ordered Split-Routing Rules <small class="text-muted">(first match wins)</small></strong>' +
                    '<button type="button" class="btn btn-xs btn-primary" id="btn-rp-toggle-picker"><i class="fa fa-plus"></i> Add Rules</button>' +
                '</div>' +
                '<div id="rp-picker-panel" class="stealthtunnels-rp-picker" style="display:none;">' +
                    '<input id="rp-picker-search" type="text" class="form-control input-sm" placeholder="Search across all categories (e.g. japan, netflix, openai, ads)...">' +
                    '<div id="rp-cat-pills" class="stealthtunnels-rp-pills"></div>' +
                    '<div id="rp-grid-wrap">' +
                        '<div id="rp-custom-hint" class="text-muted" style="font-size:11.5px;margin-bottom:6px;display:none;">Add remote auto-updating subscriptions (Clash, sing-box, AdBlock, Plain, ASN) in the <strong>Custom &amp; Subscribed Lists</strong> tab.</div>' +
                        '<div id="rp-picker-grid" class="stealthtunnels-rp-grid"></div>' +
                        '<div class="stealthtunnels-rp-bar">' +
                            '<select id="rp-pick-action" class="form-control input-sm" style="width:auto;">' +
                                '<option value="exit_node">Exit Node</option>' +
                                '<option value="direct">Direct WAN</option>' +
                                '<option value="client_direct">Client + Server Direct</option>' +
                                '<option value="block">Block / Reject</option>' +
                            '</select>' +
                            '<select id="rp-pick-exit" class="form-control input-sm" style="width:auto;min-width:170px;"></select>' +
                            '<button type="button" class="btn btn-xs btn-primary" id="btn-rp-add-selected" disabled>Add Selected (0)</button>' +
                            '<button type="button" class="btn btn-xs btn-default" id="btn-rp-close-picker" style="margin-left:auto;">Close</button>' +
                        '</div>' +
                    '</div>' +
                    '<div id="rp-manual-wrap" style="display:none;">' +
                        '<div class="row" style="margin:0 -4px;">' +
                            '<div class="col-sm-6" style="padding:0 4px 6px;"><input id="rp-manual-label" type="text" class="form-control input-sm" placeholder="Label (optional, e.g. Work SaaS)"></div>' +
                            '<div class="col-sm-3" style="padding:0 4px 6px;"><select id="rp-manual-action" class="form-control input-sm"><option value="exit_node">Exit Node</option><option value="direct">Direct WAN</option><option value="client_direct">Client + Server Direct</option><option value="block">Block / Reject</option></select></div>' +
                            '<div class="col-sm-3" style="padding:0 4px 6px;"><select id="rp-manual-exit" class="form-control input-sm"></select></div>' +
                        '</div>' +
                        '<textarea id="rp-manual-entries" class="form-control input-sm" rows="3" placeholder="One per line or comma-separated: example.com, full:api.example.com, keyword:openai, 1.2.3.0/24, 2001:db8::/32"></textarea>' +
                        '<div class="stealthtunnels-rp-bar">' +
                            '<button type="button" class="btn btn-xs btn-primary" id="btn-rp-manual-save">Add Manual Rule</button>' +
                            '<button type="button" class="btn btn-xs btn-default" id="btn-rp-manual-cancel" style="display:none;">Cancel Edit</button>' +
                        '</div>' +
                    '</div>' +
                '</div>' +
                '<table class="table table-condensed table-bordered" style="margin-bottom:0;">' +
                    '<thead><tr><th>List / Target</th><th style="width:165px;">Action</th><th style="width:170px;">Exit Node</th><th style="width:110px;">Failover</th><th style="width:88px;"></th></tr></thead>' +
                    '<tbody id="rp-rules-rows"></tbody>' +
                '</table>' +
            '</div>'
        );
        $('#frm_dialogRoutingProfile').append(box);

        $('#btn-rp-toggle-picker').on('click', function () {
            RP_PICKER_OPEN = !RP_PICKER_OPEN;
            renderProfilePicker();
        });
        $('#btn-rp-close-picker').on('click', function () {
            RP_PICKER_OPEN = false;
            renderProfilePicker();
        });
        $('#rp-picker-search').on('input', function () {
            RP_PICKER_Q = $(this).val() || '';
            renderProfilePicker();
        });
        $('#rp-pick-action').on('change', function () {
            $('#rp-pick-exit').prop('disabled', $(this).val() !== 'exit_node');
        });
        $('#rp-manual-action').on('change', function () {
            $('#rp-manual-exit').prop('disabled', $(this).val() !== 'exit_node');
        });
        $('#btn-rp-add-selected').on('click', function () {
            const refs = Object.keys(RP_SELECTED);
            if (!refs.length) return;
            const act = $('#rp-pick-action').val() || 'exit_node';
            const en = act === 'exit_node' ? ($('#rp-pick-exit').val() || '') : '';
            refs.forEach(function (ref) {
                RP_RULES.push({ enabled: true, list: ref, action: act, exit_node: en, failover_policy: 'inherit' });
            });
            RP_SELECTED = {};
            renderProfileRuleBuilder();
            syncRulesJsonField();
        });
        $('#btn-rp-manual-save').on('click', function () {
            const raw = $('#rp-manual-entries').val() || '';
            const entries = raw.split(/[\r\n,]+/).map(function (s) { return s.trim(); }).filter(function (s) { return s && s[0] !== '#'; });
            if (!entries.length) {
                showAlert('Enter at least one domain or CIDR for the manual rule.', 'warning');
                return;
            }
            const act = $('#rp-manual-action').val() || 'exit_node';
            const obj = {
                enabled: true,
                list: 'manual',
                label: ($('#rp-manual-label').val() || '').trim() || 'Manual Entries',
                entries: entries,
                action: act,
                exit_node: act === 'exit_node' ? ($('#rp-manual-exit').val() || '') : '',
                failover_policy: 'inherit'
            };
            if (RP_EDIT_MANUAL_IDX >= 0 && RP_EDIT_MANUAL_IDX < RP_RULES.length) {
                RP_RULES[RP_EDIT_MANUAL_IDX] = obj;
                RP_EDIT_MANUAL_IDX = -1;
            } else {
                RP_RULES.push(obj);
            }
            $('#rp-manual-label').val('');
            $('#rp-manual-entries').val('');
            renderProfileRuleBuilder();
            syncRulesJsonField();
        });
        $('#btn-rp-manual-cancel').on('click', function () {
            RP_EDIT_MANUAL_IDX = -1;
            $('#rp-manual-label').val('');
            $('#rp-manual-entries').val('');
            renderProfilePicker();
        });
    }

    function initProfilesGrid() {
        if (INIT_GRIDS['#grid-profiles']) return;
        INIT_GRIDS['#grid-profiles'] = true;
        $('#grid-profiles').UIBootgrid({
            search: '/api/stealthtunnels/routing_profile/search',
            get: '/api/stealthtunnels/routing_profile/get/',
            set: '/api/stealthtunnels/routing_profile/set/',
            add: '/api/stealthtunnels/routing_profile/add/',
            del: '/api/stealthtunnels/routing_profile/del/',
            toggle: '/api/stealthtunnels/routing_profile/toggle/',
            options: {
                formatters: {
                    rpRules: function (col, row) {
                        return '<span class="stealthtunnels-badge stealthtunnels-badge-info">' + (row.rule_count || 0) + ' rules</span>';
                    },
                    rpSelfService: function (col, row) {
                        return row.allow_self_service === '1'
                            ? '<span class="stealthtunnels-badge stealthtunnels-badge-ok">Public</span>'
                            : '<span class="stealthtunnels-badge stealthtunnels-badge-warn">Admin</span>';
                    }
                }
            }
        });
        $('#dialogRoutingProfile').addClass('stealthtunnels-rp-dialog-wide').on('shown.bs.modal', function () {
            mountRuleBuilderInDialog();
            try {
                RP_RULES = JSON.parse($('#routingprofile\\.rules_json').val() || '[]');
                if (!Array.isArray(RP_RULES)) RP_RULES = [];
            } catch (e) { RP_RULES = []; }
            RP_SELECTED = {};
            RP_PICKER_Q = '';
            RP_EDIT_MANUAL_IDX = -1;
            RP_PICKER_OPEN = RP_RULES.length === 0;
            $('#rp-picker-search').val('');
            loadRuleBuilderMeta(renderProfileRuleBuilder);
        });
    }

    let CL_TAG_MANUAL = false;

    function updateRoutingListDialogFields() {
        const src = $('#routinglist\\.source_type').val() || 'inline';
        const row = function (id) { return $('#routinglist\\.' + id).closest('tr'); };
        row('source_url').toggle(src === 'url' || src === 'asn');
        row('format_parser').toggle(src === 'url');
        row('refresh_interval_hours').toggle(src === 'url' || src === 'asn');
        row('inline_entries').toggle(true);
        $('#cl-feed-examples').toggle(src === 'url');
        const $url = $('#routinglist\\.source_url');
        if (src === 'asn') {
            $url.attr('placeholder', 'AS13335, AS209242');
        } else if (src === 'url') {
            $url.attr('placeholder', 'https://example.com/rules.yaml');
        }
    }

    function mountRoutingListHelpers() {
        if ($('#cl-feed-examples').length) return;
        const bar = $('<div id="cl-feed-examples" style="margin:6px 0 4px;">' +
            '<div class="text-muted" style="font-size:11px;"><strong>Supported Formats &amp; Quick Examples</strong> (click to fill, auto-updates in background):</div>' +
            '<div class="stealthtunnels-feed-chips"></div></div>');
        const chips = bar.find('.stealthtunnels-feed-chips');
        CL_PRESET_FEEDS.forEach(function (f) {
            $('<button type="button" class="stealthtunnels-feed-chip">').text(f.label).on('click', function () {
                $('#routinglist\\.source_type').val('url').trigger('change');
                $('#routinglist\\.name').val(f.name);
                $('#routinglist\\.tag').val(f.tag);
                CL_TAG_MANUAL = true;
                $('#routinglist\\.source_url').val(f.url);
                $('#routinglist\\.format_parser').val(f.format);
                $('#routinglist\\.refresh_interval_hours').val(String(f.hours));
            }).appendTo(chips);
        });
        $('#routinglist\\.source_url').closest('td').append(bar);
        $('#routinglist\\.source_type').on('change', updateRoutingListDialogFields);
        $('#routinglist\\.tag').on('input', function () { CL_TAG_MANUAL = true; });
        $('#routinglist\\.name').on('input', function () {
            if (!CL_TAG_MANUAL) {
                $('#routinglist\\.tag').val(slugifyListTag($(this).val()));
            }
        });
    }

    function initCustomListsGrid() {
        if (INIT_GRIDS['#grid-custom-lists']) return;
        INIT_GRIDS['#grid-custom-lists'] = true;
        const grid = $('#grid-custom-lists').UIBootgrid({
            search: '/api/stealthtunnels/routing_list/search',
            get: '/api/stealthtunnels/routing_list/get/',
            set: '/api/stealthtunnels/routing_list/set/',
            add: '/api/stealthtunnels/routing_list/add/',
            del: '/api/stealthtunnels/routing_list/del/',
            toggle: '/api/stealthtunnels/routing_list/toggle/',
            options: {
                formatters: {
                    clSchedule: function (col, row) {
                        if (row.source_type === 'inline') {
                            return '<span class="stealthtunnels-badge stealthtunnels-badge-muted">Inline</span>';
                        }
                        const h = Number(row.refresh_interval_hours || 0);
                        if (h > 0) {
                            return '<span class="stealthtunnels-badge stealthtunnels-badge-ok">Every ' + h + 'h</span>';
                        }
                        return '<span class="stealthtunnels-badge stealthtunnels-badge-muted">Manual</span>';
                    },
                    clStatus: function (col, row) {
                        if (row.last_error) return '<span class="stealthtunnels-badge stealthtunnels-badge-err" title="' + esc(row.last_error) + '">Error</span>';
                        if (Number(row.last_sync_ts || 0) > 0) {
                            const age = formatRelativeAge(row.last_sync_ts);
                            return '<span class="stealthtunnels-badge stealthtunnels-badge-ok">' + Number(row.entry_count || 0).toLocaleString() + ' entries' + (age ? ' &middot; ' + age : '') + '</span>';
                        }
                        return '<span class="stealthtunnels-badge stealthtunnels-badge-warn">Not synced</span>';
                    },
                    clActions: function (col, row) {
                        return '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '"><span class="fa fa-pencil"></span></button> ' +
                            '<button type="button" class="btn btn-xs btn-info command-sync-cl" data-row-id="' + row.uuid + '" title="Sync Now"><span class="fa fa-refresh"></span></button> ' +
                            '<button type="button" class="btn btn-xs btn-default command-preview-cl" data-row-id="' + row.uuid + '" title="Preview Entries"><span class="fa fa-eye"></span></button> ' +
                            '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '"><span class="fa fa-trash-o"></span></button>';
                    }
                }
            }
        });
        $('#dialogRoutingList').on('shown.bs.modal', function () {
            mountRoutingListHelpers();
            CL_TAG_MANUAL = ($('#routinglist\\.tag').val() || '').trim() !== '';
            updateRoutingListDialogFields();
        });
        grid.on('loaded.rs.jquery.bootgrid', function () {
            grid.find('.command-sync-cl').on('click', function () {
                const uuid = $(this).data('row-id');
                postApi('/api/stealthtunnels/routing_list/sync/' + uuid, {}, $(this), function (r) {
                    const ok = r && r.ok;
                    showAlert(ok ? 'Synced custom list successfully.' : ('Sync failed: ' + (r.error || 'unknown')), ok ? 'success' : 'warning');
                    reloadGrid('#grid-custom-lists');
                });
            });
            grid.find('.command-preview-cl').on('click', function () {
                const uuid = $(this).data('row-id');
                getApi('/api/stealthtunnels/routing_list/preview/' + uuid, $(this), function (r) {
                    const lines = (r && r.entries) || [];
                    $('#exit-health-title').text('List Preview: custom/' + (r.tag || '') + ' (' + (r.total || 0) + ' total)');
                    $('#exit-health-body').html('<pre style="max-height:320px;overflow:auto;font-size:11px;">' + esc(lines.join('\n') || '(empty)') + '</pre>');
                    $('#btn-exit-health-probe').hide();
                    $('#exitHealthModal').modal('show');
                });
            });
        });
        $('#btn-sync-all-cl').on('click', function () {
            postApi('/api/stealthtunnels/routing_list/sync_all', {}, $(this), function (r) {
                showAlert('Synced ' + ((r && r.results && r.results.length) || 0) + ' list(s).', (r && r.ok) ? 'success' : 'warning');
                reloadGrid('#grid-custom-lists');
            });
        });
    }

    $('a[href="#tab-exitnodes"]').one('shown.bs.tab', initExitNodesGrid);
    $('a[href="#tab-profiles"]').one('shown.bs.tab', initProfilesGrid);
    $('a[href="#tab-custom-lists"]').one('shown.bs.tab', initCustomListsGrid);
    $('a[href="#tab-mesh"]').one('shown.bs.tab', initMeshGrid);
    $('a[href="#tab-backups"]').one('shown.bs.tab', initBackupsGrid);
    $('a[href="#tab-lists"]').one('shown.bs.tab', loadAdminLists);
    const activeRoutingHash = activateHashTab('#maintabs');
    if (activeRoutingHash === '#tab-profiles') {
        initProfilesGrid();
    } else if (activeRoutingHash === '#tab-custom-lists') {
        initCustomListsGrid();
    } else if (activeRoutingHash === '#tab-mesh') {
        initMeshGrid();
    } else if (activeRoutingHash === '#tab-backups') {
        initBackupsGrid();
    } else if (activeRoutingHash === '#tab-lists') {
        loadAdminLists();
    } else {
        initExitNodesGrid();
    }

    $('#btn-check-exits').on('click', function () {
        postApi('/api/stealthtunnels/exit_node/check_all', {}, $(this), function () {
            reloadGrid('#grid-exitnodes');
            showAlert('Exit node health probes completed.', 'ok');
        }, 'Exit node health check failed');
    });
    $('#btn-sync-proxycheap').on('click', function () {
        postApi('/api/stealthtunnels/exit_node/sync_proxy_cheap', {}, $(this), function (res) {
            reloadGrid('#grid-exitnodes');
            refreshProxyCheapStatus();
            if (res && res.ok) {
                showAlert('Proxy-Cheap synced — added: ' + (res.added || 0) + ', updated: ' + (res.updated || 0) + ', disabled: ' + (res.disabled || 0), 'ok');
            } else {
                showAlert((res && res.message) ? res.message : 'Proxy-Cheap sync failed.', 'err');
            }
        }, 'Proxy-Cheap sync failed');
    });
    setupExitNodeDialogUX();

    $('#btn-mesh-invite').on('click', function () {
        postApi('/api/stealthtunnels/mesh/create_invite', {}, $(this), function (res) {
            if (res && res.status === 'ok' && res.token) {
                $('#mesh-invite-box').show();
                $('#mesh-invite-token').val(res.token);
                renderQr('#qr-mesh-invite', res.token);
            } else {
                showAlert((res && res.message) ? res.message : 'Failed to generate mesh invite (check Portal Public URL and Mesh Settings)', 'err');
            }
        }, 'Failed to create mesh invite');
    });

    $('#btn-mesh-join').on('click', function () {
        const token = ($('#mesh-join-token').val() || '').trim();
        if (!token) { showAlert('Paste an stealthtunnels-mesh:// invite token first.', 'warn'); return; }
        postApi('/api/stealthtunnels/mesh/join', { token: token }, $(this), function (res) {
            if (res && res.status === 'ok') {
                $('#mesh-join-token').val('');
                reloadGrid('#grid-exitnodes');
                reloadGrid('#grid-meshpeers');
                showAlert('Paired remote mesh router: ' + (res.name || res.peer_id || 'OK'), 'ok');
            } else {
                showAlert((res && res.message) ? res.message : 'Failed to pair remote mesh router', 'err');
            }
        }, 'Failed to join mesh router');
    });

    $('#btn-mesh-sync').on('click', function () {
        postApi('/api/stealthtunnels/mesh/sync', {}, $(this), function (res) {
            reloadGrid('#grid-exitnodes');
            showAlert(res && res.status === 'ok' ? 'Mesh sync complete.' : ((res && res.message) || 'Mesh sync finished'), 'info');
        }, 'Failed to sync mesh peers');
    });

    $('#btn-refresh-lists').on('click', loadAdminLists);
    $('#admin-list-cat, #admin-list-fmt').on('change', renderAdminLists);
    $('#admin-list-q').on('input', renderAdminLists);
    {% endif %}

    {% if curSection == 'settings' %}
    // --- Settings Section (Protocol Tabs over 1 Unified Form) ---
    let currentSettingsSec = 'general';
    let currentAdvMode = (() => {
        try { return localStorage.getItem('stealthtunnels_advanced_mode') === '1'; } catch (_) { return false; }
    })();

    function mapHeaderToSec(text) {
        const t = (text || '').trim().toLowerCase();
        if (!t) return '';
        if (t.indexOf('vless') !== -1 || t.indexOf('xray') !== -1) return 'vless';
        if (t.indexOf('hysteria') !== -1) return 'hysteria';
        if (t.indexOf('amneziawg') !== -1) return 'awg';
        if (t.indexOf('self-service user portal') !== -1 || t.indexOf('portal') !== -1) return 'general';
        if (t.indexOf('ipv6') !== -1 || t.indexOf('gfw') !== -1 || t.indexOf('upstream exit') !== -1 || t.indexOf('residential router mesh') !== -1 || t.indexOf('notifications') !== -1) return 'routing';
        return '';
    }

    function partitionSettingsForm() {
        let sec = 'general';
        $('#frm_general_settings tr').each(function () {
            const $tr = $(this);
            const hasInput = $tr.find('input, select, textarea').length > 0;
            if (!hasInput) {
                const mapped = mapHeaderToSec($tr.text());
                if (mapped) sec = mapped;
            }
            $tr.attr('data-stealthtunnels-sec', sec);
        });
    }

    function updateSettingsVisibility() {
        $('#toggle-advanced-mode').prop('checked', !!currentAdvMode);
        const $nativeAdvIcon = $('#show_advanced_frm_general_settings');
        if ($nativeAdvIcon.length) {
            $nativeAdvIcon.closest('span').addClass('stealthtunnels-native-adv-hidden');
            const isNativeOn = $nativeAdvIcon.hasClass('fa-toggle-on');
            if (isNativeOn !== !!currentAdvMode) {
                $nativeAdvIcon.trigger('click');
            }
        }
        $('.stealthtunnels-settings-toolbar').each(function () {
            const tSec = $(this).attr('data-stealthtunnels-sec');
            $(this).toggleClass('stealthtunnels-sec-hidden', tSec !== currentSettingsSec);
        });
        $('#frm_general_settings tr').each(function () {
            const $tr = $(this);
            const rowSec = $tr.attr('data-stealthtunnels-sec');
            const isAdv = $tr.attr('data-advanced') === 'true' || $tr.hasClass('advanced');
            const secMatch = !rowSec || rowSec === currentSettingsSec;
            const advMatch = !isAdv || currentAdvMode;
            $tr.toggleClass('stealthtunnels-sec-hidden', !secMatch);
            $tr.toggleClass('stealthtunnels-adv-hidden', !advMatch);
            $tr.toggle(secMatch && advMatch);
        });
    }

    function switchSettingsSec(sec) {
        currentSettingsSec = sec || 'general';
        $('#settings-tabs li').removeClass('active');
        $('#settings-tabs a[data-sec="' + currentSettingsSec + '"]').closest('li').addClass('active');
        updateSettingsVisibility();
    }

    partitionSettingsForm();
    const data_get_map = { 'frm_general_settings': '/api/stealthtunnels/general/get' };
    mapDataToFormUI(data_get_map).done(function () {
        formatTokenizersUI();
        $('.selectpicker').selectpicker('refresh');
        partitionSettingsForm();
        updateSettingsVisibility();
    });
    updateSettingsVisibility();

    $('#settings-tabs a[data-sec]').on('click', function (e) {
        e.preventDefault();
        switchSettingsSec($(this).data('sec'));
    });

    $('#toggle-advanced-mode').on('change', function () {
        currentAdvMode = !!$(this).prop('checked');
        try { localStorage.setItem('stealthtunnels_advanced_mode', currentAdvMode ? '1' : '0'); } catch (_) {}
        updateSettingsVisibility();
    });

    $('#btn-save-general').on('click', function () {
        const btn = $(this).prop('disabled', true);
        saveFormToEndpoint('/api/stealthtunnels/general/set', 'frm_general_settings', function () {
            postApi('/api/stealthtunnels/service/reconfigure', {}, btn, function (res) {
                if (res && res.status === 'error') {
                    showAlert(res.message || 'Settings saved, but reconfigure failed.', 'err', res.recommendation);
                } else if (res && res.pf_warning) {
                    showAlert('Settings saved, with PF warning: ' + res.pf_warning, 'warn');
                } else {
                    showAlert('Settings saved and services reconfigured.', 'ok');
                }
            }, 'Settings saved, but reconfigure failed');
        }, function () {
            btn.prop('disabled', false);
            const $errRow = $('#frm_general_settings .has-error').first().closest('tr');
            const errSec = $errRow.attr('data-stealthtunnels-sec');
            if (errSec) switchSettingsSec(errSec);
            showAlert('Validation error — check highlighted fields.', 'err');
        });
    });

    $('#btn-gen-reality').on('click', function () {
        getApi('/api/stealthtunnels/general/generate_reality_keypair', $(this), function (res) {
            if (res && res.status === 'ok') {
                $('#general\\.xray_reality_private_key').val(res.private_key);
                $('#general\\.xray_reality_public_key').val(res.public_key);
                $('#general\\.xray_reality_short_ids').val(res.short_id);
                showAlert('Generated Reality X25519 keypair and Short ID. Click "Save Settings & Apply" to activate.', 'info');
            }
        }, 'Failed to generate Reality keypair');
    });

    $('#btn-gen-salamander').on('click', function () {
        getApi('/api/stealthtunnels/general/generate_salamander', $(this), function (res) {
            if (res && res.status === 'ok' && res.password) {
                $('#general\\.hysteria_obfs_password').val(res.password);
                showAlert('Generated Hysteria2 Salamander password. Click "Save Settings & Apply" to activate.', 'info');
            }
        }, 'Failed to generate Salamander password');
    });

    $('#btn-gen-awg').on('click', function () {
        getApi('/api/stealthtunnels/general/generate_keypair', $(this), function (res) {
            if (res && res.status === 'ok') {
                $('#general\\.awg_private_key').val(res.private_key);
                $('#general\\.awg_public_key').val(res.public_key);
                showAlert('Generated AmneziaWG server keypair. Click "Save Settings & Apply" to activate.', 'info');
            }
        }, 'Failed to generate AWG keypair');
    });

    $('#btn-rand-awg').on('click', function () {
        getApi('/api/stealthtunnels/general/randomize_awg_obfs', $(this), function (res) {
            if (res && res.status === 'ok') {
                ['awg_jc', 'awg_jmin', 'awg_jmax', 'awg_s1', 'awg_s2', 'awg_h1', 'awg_h2', 'awg_h3', 'awg_h4'].forEach(function (k) {
                    if (typeof res[k] !== 'undefined') $('#general\\.' + k).val(res[k]);
                });
                showAlert('Randomized AmneziaWG anti-DPI parameters. Click "Save Settings & Apply" to activate.', 'info');
            }
        }, 'Failed to randomize AWG parameters');
    });
    {% endif %}

    {% if curSection == 'diagnostics' %}
    // --- Diagnostics & Logs Section ---
    let logsTimer = null;
    let logsLoaded = false;
    let rawLogText = '';

    function renderLogs() {
        const q = ($('#logs-filter').val() || '').trim().toLowerCase();
        const errsOnly = $('#logs-errors-only').is(':checked');
        if (!rawLogText) {
            $('#logs-output').val('(no log output)');
            return;
        }
        const errRe = /\b(warn|warning|err|error|fatal|panic|crit|critical|fail|failed)\b/i;
        const lines = rawLogText.split(/\r?\n/).filter(function (ln) {
            if (errsOnly && !errRe.test(ln)) return false;
            if (q && ln.toLowerCase().indexOf(q) === -1) return false;
            return true;
        });
        $('#logs-output').val(lines.length ? lines.join('\n') : '(no lines match current filter)');
    }

    function loadLogs() {
        logsLoaded = true;
        const src = $('#logs-source').val() || 'all';
        const lines = $('#logs-lines').val() || '120';
        getApi('/api/stealthtunnels/service/logs?source=' + encodeURIComponent(src) + '&lines=' + encodeURIComponent(lines), $('#btn-logs-refresh'), function (res) {
            rawLogText = ((res && res.text) ? res.text : '').replace(/\x1b\[[0-9;]*[A-Za-z]/g, '');
            renderLogs();
        }, 'Failed to load logs');
    }

    const activeDiagHash = activateHashTab('#maintabs');
    if (!activeDiagHash || activeDiagHash === '#tab-diag-logs') {
        loadLogs();
    }
    $('a[href="#tab-diag-logs"]').on('shown.bs.tab', function () {
        if (!logsLoaded) loadLogs();
    });
    $('a[href="#tab-diag-logs"]').on('hidden.bs.tab', function () {
        if (logsTimer) { clearInterval(logsTimer); logsTimer = null; }
        $('#logs-auto-refresh').prop('checked', false);
    });
    $('#btn-logs-refresh, #logs-source, #logs-lines').on('click change', function (e) {
        if (e.type === 'click' && this.tagName === 'SELECT') return;
        loadLogs();
    });
    $('#logs-filter').on('input', renderLogs);
    $('#logs-errors-only').on('change', renderLogs);
    $('#logs-auto-refresh').on('change', function () {
        if (logsTimer) { clearInterval(logsTimer); logsTimer = null; }
        if ($(this).is(':checked')) {
            logsTimer = setInterval(loadLogs, 5000);
        }
    });
    $('#btn-logs-download').on('click', function () {
        const src = $('#logs-source').val() || 'all';
        downloadText('stealthtunnels-' + src + '.log', $('#logs-output').val() || rawLogText);
    });

    // Audit & Probes
    $('#btn-run-audit').on('click', function () {
        getApi('/api/stealthtunnels/service/audit', $(this), function (res) {
            const box = $('#audit-results-box').empty().show();
            if (!res || !res.checks) {
                box.html('<div class="alert alert-warning">Audit unavailable (ensure stealthtunnels-daemon is installed).</div>');
                return;
            }
            const s = res.summary || {};
            let html = '<div class="panel panel-default" style="margin-bottom:0;"><div class="panel-heading"><strong>Censorship &amp; Core Audit</strong> — ' +
                '<span class="stealthtunnels-badge stealthtunnels-badge-ok">' + (s.pass || 0) + ' Pass</span> ' +
                '<span class="stealthtunnels-badge stealthtunnels-badge-warn">' + (s.warn || 0) + ' Warn</span> ' +
                '<span class="stealthtunnels-badge stealthtunnels-badge-err">' + (s.fail || 0) + ' Fail</span></div><div class="panel-body"><ul style="margin-bottom:0;">';
            res.checks.forEach(function (c) {
                const cls = c.status === 'pass' ? 'stealthtunnels-badge-ok' : (c.status === 'warn' ? 'stealthtunnels-badge-warn' : 'stealthtunnels-badge-err');
                html += '<li style="margin-bottom:6px;"><span class="stealthtunnels-badge ' + cls + '">' + esc(c.status.toUpperCase()) + '</span> <strong>' +
                    esc(c.title) + '</strong> — ' + esc(c.detail) +
                    (c.recommendation ? ('<div style="font-size:12px;color:#666;margin-top:2px;"><strong>Recommendation:</strong> ' + esc(c.recommendation) + '</div>') : '') +
                    '</li>';
            });
            html += '</ul></div></div>';
            box.html(html);
        }, 'Failed to run censorship audit');
    });

    $('#btn-test-reality').on('click', function () {
        const btn = $(this);
        const box = $('#audit-results-box').html('<div class="text-muted"><i class="fa fa-spinner fa-spin"></i> Probing Reality target over TLS 1.3 + HTTP/2...</div>');
        getApi('/api/stealthtunnels/service/test_reality', btn, function (res) {
            if (res && res.ok) {
                box.html('<div class="alert alert-success" style="margin:0;"><strong>Reality target OK:</strong> '
                    + esc(res.dest || '') + ' (HTTP ' + esc(res.http_code || '')
                    + ' / v' + esc(res.http_version || '')
                    + ', connect ' + esc(String(res.connect_ms || 0))
                    + 'ms, TLS ' + esc(String(res.tls_ms || 0)) + 'ms)</div>');
            } else {
                box.html('<div class="alert alert-warning" style="margin:0;"><strong>Reality target probe failed:</strong> '
                    + esc((res && res.error) ? res.error : 'Unknown error') + '</div>');
            }
        }, 'Reality target probe failed');
    });

    $('#btn-test-notify').on('click', function () {
        const btn = $(this);
        const box = $('#audit-results-box').html('<div class="text-muted"><i class="fa fa-spinner fa-spin"></i> Sending test notification...</div>');
        postApi('/api/stealthtunnels/service/test_notify', {}, btn, function (res) {
            if (res && res.status === 'ok') {
                box.html('<div class="alert alert-success" style="margin:0;"><strong>Notification sent:</strong> '
                    + esc(res.message || 'OK') + '</div>');
            } else {
                box.html('<div class="alert alert-danger" style="margin:0;"><strong>Notification failed:</strong> '
                    + esc((res && res.message) ? res.message : 'Check Webhook / Telegram settings') + '</div>');
            }
        }, 'Failed to send test notification');
    });

    $('#btn-diag-check-exits').on('click', function () {
        const box = $('#audit-results-box').html('<div class="text-muted"><i class="fa fa-spinner fa-spin"></i> Probing all exit nodes...</div>');
        postApi('/api/stealthtunnels/exit_node/check_all', {}, $(this), function () {
            box.html('<div class="alert alert-success" style="margin:0;">Exit node health probes completed. Check <a href="/ui/stealthtunnels/index/routing">Routing &amp; Exits</a> for details.</div>');
        }, 'Exit node health check failed');
    });

    // Maintenance & Backup
    $('#btn-bootstrap-cores').on('click', function () {
        if (!confirm('Install or update Xray-core, Hysteria2, and AmneziaWG binaries on this OPNsense router? Existing configs will NOT be overwritten.')) return;
        postApi('/api/stealthtunnels/service/bootstrap_cores', {}, $(this), function (res) {
            if (res && res.status === 'ok') {
                showAlert('Core binaries synced — Xray: ' + (res.xray || 'ok') + ', Hysteria2: ' + (res.hysteria || 'ok') + ', AmneziaWG: ' + (res.amneziawg || 'ok'), 'ok');
            } else {
                showAlert((res && res.message) ? res.message : 'Core bootstrap completed.', 'info');
            }
        }, 'Core binary bootstrap failed');
    });

    $('#btn-import-live').on('click', function () {
        if (!confirm('Import existing Xray, Hysteria2, and AmneziaWG settings from /usr/local/etc into Stealth Tunnels config?')) return;
        postApi('/api/stealthtunnels/service/import_live', {}, $(this), function (res) {
            showAlert((res && res.message) ? res.message : 'Imported live router configs into OPNsense config.xml.', 'ok');
        }, 'Live config import failed');
    });

    $('#btn-export-plugin-cfg').on('click', function () {
        getApi('/api/stealthtunnels/service/export_config', $(this), function (res) {
            if (res && res.snapshot) {
                downloadText('os-stealth-tunnels-backup.json', JSON.stringify(res.snapshot, null, 2));
                showAlert('Plugin config snapshot exported.', 'ok');
            }
        }, 'Failed to export config snapshot');
    });

    $('#input-import-plugin-cfg').on('change', function () {
        const file = this.files && this.files[0];
        if (!file) return;
        const reader = new FileReader();
        reader.onload = function (ev) {
            postApi('/api/stealthtunnels/service/import_config', { snapshot: String(ev.target.result || '') }, null, function (res) {
                if (res && res.status === 'ok') {
                    showAlert(res.message || 'Config imported.', 'ok');
                } else {
                    showAlert((res && res.message) || 'Import failed.', 'err');
                }
            }, 'Failed to import config snapshot');
        };
        reader.readAsText(file);
        this.value = '';
    });
    {% endif %}

    // --- Shared Apply Button ---
    $('#btn-reconfigure').SimpleActionButton({
        onAction: function (data) {
            if (data && data.status === 'error') {
                showAlert(data.message || 'Reconfigure failed.', 'err', data.recommendation);
            } else if (data && data.pf_warning) {
                showAlert('Services reloaded, with PF warning: ' + data.pf_warning, 'warn');
            } else {
                showAlert('Services reloaded and configurations synchronized.', 'ok');
            }
            {% if curSection == 'overview' %}
            refreshOverview();
            {% elseif curSection == 'clients' %}
            refreshClientViews();
            {% elseif curSection == 'routing' %}
            reloadGrid('#grid-exitnodes');
            {% endif %}
        }
    });
});
</script>

<div id="stealthtunnels-alerts" aria-live="polite"></div>

<div class="stealthtunnels-header">
    <div class="stealthtunnels-header-title">
        <p>
            {% if curSection == 'clients' %}{{ lang._('Manage VPN client devices, quotas, QR exports, and self-service portal accounts') }}
            {% elseif curSection == 'routing' %}{{ lang._('Upstream residential exit nodes, router mesh peers, backup servers, and preset rule lists') }}
            {% elseif curSection == 'settings' %}{{ lang._('Protocol configuration, keys, portal access, failover policies, and alerts') }}
            {% elseif curSection == 'diagnostics' %}{{ lang._('Live service logs, censorship & Reality probes, core binary updates, and config backups') }}
            {% else %}{{ lang._('Live health overview for VLESS+Reality, Hysteria2, AmneziaWG, clients, and exit nodes') }}{% endif %}
        </p>
        {% if curSection == 'overview' %}
        <div class="stealthtunnels-ov-meta">
            <span id="ov-health-pill" class="stealthtunnels-badge stealthtunnels-badge-muted"><span class="stealthtunnels-dot muted"></span>Checking...</span>
            <span id="ov-host-chip" class="stealthtunnels-host-chip" style="display:none;"></span>
            <span id="ov-updated-at">Updated —</span>
        </div>
        {% endif %}
    </div>
    <div class="stealthtunnels-header-actions">
        {% if curSection == 'settings' %}
        <label class="stealthtunnels-adv-toggle" title="Show advanced protocol, obfuscation, routing, and mesh fields">
            <input type="checkbox" id="toggle-advanced-mode"> {{ lang._('Advanced') }}
        </label>
        {% endif %}
        {% if curSection == 'overview' %}
        <button id="btn-refresh-stats" type="button" class="btn btn-sm btn-default">
            <i class="fa fa-refresh"></i> {{ lang._('Refresh') }}
        </button>
        {% endif %}
        <button id="btn-reconfigure"
                type="button"
                class="btn btn-sm btn-primary"
                data-endpoint="/api/stealthtunnels/service/reconfigure"
                data-label="{{ lang._('Apply & Reload Services') }}"
                data-error-title="{{ lang._('Error reconfiguring Stealth Tunnels') }}">
        </button>
    </div>
</div>

<nav class="stealthtunnels-sec-nav" aria-label="Stealth Tunnels sections">
    <a class="btn btn-xs {{ curSection == 'overview' ? 'btn-primary' : 'btn-default' }}" href="/ui/stealthtunnels/index"><i class="fa fa-dashboard"></i> {{ lang._('Overview') }}</a>
    <a class="btn btn-xs {{ curSection == 'clients' ? 'btn-primary' : 'btn-default' }}" href="/ui/stealthtunnels/index/clients"><i class="fa fa-users"></i> {{ lang._('Clients & Users') }}</a>
    <a class="btn btn-xs {{ curSection == 'routing' ? 'btn-primary' : 'btn-default' }}" href="/ui/stealthtunnels/index/routing"><i class="fa fa-globe"></i> {{ lang._('Routing & Exits') }}</a>
    <a class="btn btn-xs {{ curSection == 'settings' ? 'btn-primary' : 'btn-default' }}" href="/ui/stealthtunnels/index/settings"><i class="fa fa-cogs"></i> {{ lang._('Settings') }}</a>
    <a class="btn btn-xs {{ curSection == 'diagnostics' ? 'btn-primary' : 'btn-default' }}" href="/ui/stealthtunnels/index/diagnostics"><i class="fa fa-stethoscope"></i> {{ lang._('Diagnostics & Logs') }}</a>
</nav>

{% if curSection == 'overview' %}
<div class="content-box" style="padding: 16px;">
    <div id="stealthtunnels-onboarding" class="alert alert-warning" style="display:none; margin-bottom:14px;">
        <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;">
            <div>
                <strong><i class="fa fa-rocket"></i> First-Run Setup Checklist:</strong>
                <span id="stealthtunnels-onboarding-text">Complete basic setup to start serving VPN clients.</span>
            </div>
            <div style="display:flex;gap:6px;flex-wrap:wrap;">
                <a class="btn btn-xs btn-default" href="/ui/stealthtunnels/index/settings"><i class="fa fa-cogs"></i> Open Settings</a>
                <a class="btn btn-xs btn-success" href="/ui/stealthtunnels/index/diagnostics#tab-diag-maint"><i class="fa fa-cube"></i> Install Cores</a>
                <button type="button" class="btn btn-xs btn-default" id="btn-onb-dismiss" aria-label="Dismiss">&times;</button>
            </div>
        </div>
    </div>

    <div id="stealthtunnels-issues-box" style="display:none;margin-bottom:14px;"></div>

    <div class="stealthtunnels-card-grid">
        <div class="stealthtunnels-stat-card">
            <div>
                <h5><i class="fa fa-shield"></i> VLESS + Reality (Xray)</h5>
                <div class="stealthtunnels-stat-val" id="stat-xray"><span class="stealthtunnels-badge stealthtunnels-badge-muted">...</span></div>
                <div class="stealthtunnels-stat-sub" id="sub-xray">&nbsp;</div>
            </div>
            <div class="stealthtunnels-stat-actions" id="act-xray"></div>
        </div>
        <div class="stealthtunnels-stat-card">
            <div>
                <h5><i class="fa fa-bolt"></i> Hysteria2 (QUIC)</h5>
                <div class="stealthtunnels-stat-val" id="stat-hysteria"><span class="stealthtunnels-badge stealthtunnels-badge-muted">...</span></div>
                <div class="stealthtunnels-stat-sub" id="sub-hysteria">&nbsp;</div>
            </div>
            <div class="stealthtunnels-stat-actions" id="act-hysteria"></div>
        </div>
        <div class="stealthtunnels-stat-card">
            <div>
                <h5><i class="fa fa-lock"></i> AmneziaWG (UDP)</h5>
                <div class="stealthtunnels-stat-val" id="stat-awg"><span class="stealthtunnels-badge stealthtunnels-badge-muted">...</span></div>
                <div class="stealthtunnels-stat-sub" id="sub-awg">&nbsp;</div>
            </div>
            <div class="stealthtunnels-stat-actions" id="act-awg"></div>
        </div>
        <div class="stealthtunnels-stat-card">
            <div>
                <h5><i class="fa fa-user-circle"></i> Self-Service Portal</h5>
                <div class="stealthtunnels-stat-val" id="stat-portal"><span class="stealthtunnels-badge stealthtunnels-badge-muted">...</span></div>
                <div class="stealthtunnels-stat-sub" id="sub-portal">&nbsp;</div>
            </div>
            <div class="stealthtunnels-stat-actions">
                <a href="/ui/stealthtunnels/index/diagnostics#tab-diag-audit" style="font-size:12px;">Diagnostics &amp; Logs &rarr;</a>
            </div>
        </div>
        <div class="stealthtunnels-stat-card">
            <div>
                <h5><i class="fa fa-users"></i> Online Clients / Traffic</h5>
                <div class="stealthtunnels-stat-val" id="stat-clients">-</div>
                <div class="stealthtunnels-stat-sub" id="sub-clients">Quota &amp; expiry enforced</div>
            </div>
            <div class="stealthtunnels-stat-actions">
                <a href="/ui/stealthtunnels/index/clients" style="font-size:12px;">Manage Clients &rarr;</a>
            </div>
        </div>
        <div class="stealthtunnels-stat-card">
            <div>
                <h5><i class="fa fa-globe"></i> Healthy Exit Nodes</h5>
                <div class="stealthtunnels-stat-val" id="stat-exits">-</div>
                <div class="stealthtunnels-stat-sub" id="sub-exits">Hysteresis &amp; 90% spillover</div>
            </div>
            <div class="stealthtunnels-stat-actions">
                <a href="/ui/stealthtunnels/index/routing" style="font-size:12px;">Manage Exits &rarr;</a>
            </div>
        </div>
    </div>

    <div class="stealthtunnels-ov-panels">
        <div class="panel panel-default">
            <div class="panel-heading stealthtunnels-panel-hdr">
                <strong><i class="fa fa-users"></i> {{ lang._('Active & Attention Clients') }}</strong>
                <a href="/ui/stealthtunnels/index/clients" class="btn btn-xs btn-default" style="flex-shrink:0;white-space:nowrap;">{{ lang._('Manage Clients') }} &rarr;</a>
            </div>
            <div class="stealthtunnels-table-wrap">
                <table class="table table-condensed table-hover" style="margin-bottom:0;font-size:12.5px;">
                    <thead>
                        <tr>
                            <th>{{ lang._('Client') }}</th>
                            <th>{{ lang._('Protocols') }}</th>
                            <th>{{ lang._('Exit Route') }}</th>
                            <th>{{ lang._('Traffic') }}</th>
                            <th>{{ lang._('Status') }}</th>
                        </tr>
                    </thead>
                    <tbody id="ov-clients-body">
                        <tr><td colspan="5" class="text-muted">Loading...</td></tr>
                    </tbody>
                </table>
            </div>
        </div>
        <div class="panel panel-default">
            <div class="panel-heading stealthtunnels-panel-hdr">
                <strong><i class="fa fa-globe"></i> {{ lang._('Exit Node Health') }}</strong>
                <div style="display:flex;gap:6px;flex-shrink:0;white-space:nowrap;">
                    <button type="button" id="btn-ov-probe-exits" class="btn btn-xs btn-info"><i class="fa fa-bolt"></i> {{ lang._('Probe Now') }}</button>
                    <a href="/ui/stealthtunnels/index/routing" class="btn btn-xs btn-default">{{ lang._('Manage Exits') }} &rarr;</a>
                </div>
            </div>
            <div class="stealthtunnels-table-wrap">
                <table class="table table-condensed table-hover" style="margin-bottom:0;font-size:12.5px;">
                    <thead>
                        <tr>
                            <th>{{ lang._('Node / Exit IP') }}</th>
                            <th>{{ lang._('Health') }}</th>
                            <th>{{ lang._('RTT') }}</th>
                            <th>{{ lang._('Load') }}</th>
                        </tr>
                    </thead>
                    <tbody id="ov-exits-body">
                        <tr><td colspan="4" class="text-muted">Loading...</td></tr>
                    </tbody>
                </table>
            </div>
        </div>
    </div>
</div>
{% endif %}

{% if curSection == 'clients' %}
<ul class="nav nav-tabs" data-tabs="tabs" id="maintabs">
    <li class="active"><a data-toggle="tab" href="#tab-users"><i class="fa fa-user-circle"></i> {{ lang._('Manage Users') }}</a></li>
    <li><a data-toggle="tab" href="#tab-clients"><i class="fa fa-users"></i> {{ lang._('Users & Devices') }}</a></li>
</ul>
<div class="tab-content content-box">
    <div id="tab-clients" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="stealthtunnels-toolbar" style="justify-content:space-between;">
                    <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap;">
                        <div class="btn-group btn-group-sm stealthtunnels-view-switch" role="group" aria-label="View mode">
                            <button type="button" class="btn btn-primary active stealthtunnels-view-btn" data-view="grouped"><i class="fa fa-sitemap"></i> Grouped by User</button>
                            <button type="button" class="btn btn-default stealthtunnels-view-btn" data-view="flat"><i class="fa fa-table"></i> All Devices (Table)</button>
                        </div>
                        <input id="stealthtunnels-group-search" type="search" class="form-control input-sm" style="width:190px;" placeholder="Search users or devices…" aria-label="Search users or devices">
                        <div class="btn-group btn-group-xs" role="group" aria-label="Quick filter">
                            <button type="button" class="btn btn-primary stealthtunnels-filter-pill" data-filter="all">All</button>
                            <button type="button" class="btn btn-default stealthtunnels-filter-pill" data-filter="online">Online</button>
                            <button type="button" class="btn btn-default stealthtunnels-filter-pill" data-filter="unattached">Unattached</button>
                        </div>
                    </div>
                    <div style="display:flex;gap:6px;align-items:center;flex-wrap:wrap;">
                        <button type="button" id="btn-new-user" class="btn btn-sm btn-default"><i class="fa fa-user-plus"></i> New User</button>
                        <button type="button" id="btn-new-unattached" class="btn btn-sm btn-primary"><i class="fa fa-plus"></i> New Unattached Device</button>
                    </div>
                </div>

                <div id="stealthtunnels-grouped-view">
                    <div class="text-muted" style="padding:12px;">Loading users and devices…</div>
                </div>

                <div id="stealthtunnels-flat-view" style="display:none;">
                    <div class="stealthtunnels-toolbar" style="margin-bottom:8px;">
                        <span class="stealthtunnels-toolbar-label">Bulk:</span>
                        <button type="button" class="btn btn-xs btn-default stealthtunnels-bulk-btn" data-op="enable"><i class="fa fa-check"></i> Enable Selected</button>
                        <button type="button" class="btn btn-xs btn-default stealthtunnels-bulk-btn" data-op="disable"><i class="fa fa-pause"></i> Disable Selected</button>
                        <button type="button" class="btn btn-xs btn-warning stealthtunnels-bulk-btn" data-op="reset_usage"><i class="fa fa-undo"></i> Reset Usage</button>
                    </div>
                    <div class="stealthtunnels-table-wrap">
                    <table id="grid-clients" class="table table-condensed table-hover table-striped" data-editDialog="dialogClient">
                        <thead>
                            <tr>
                                <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                                <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                                <th data-column-id="name" data-type="string">{{ lang._('Device Name') }}</th>
                                <th data-column-id="owner_user_label" data-type="string" data-formatter="ownerBadge" data-sortable="false">{{ lang._('Owner') }}</th>
                                <th data-column-id="protocols" data-formatter="protocols" data-sortable="false">{{ lang._('Protocols') }}</th>
                                <th data-column-id="awg_address" data-type="string">{{ lang._('AWG IP') }}</th>
                                <th data-column-id="effective_exit_label" data-formatter="exitRoute" data-sortable="false">{{ lang._('Active Exit Route') }}</th>
                                <th data-column-id="quota_gb" data-formatter="traffic" data-sortable="false" data-width="12em">{{ lang._('Online / Traffic') }}</th>
                                <th data-column-id="expiry_date" data-type="string" data-width="8em">{{ lang._('Expiry') }}</th>
                                <th data-column-id="commands" data-width="13em" data-formatter="clientActions" data-sortable="false">{{ lang._('Actions') }}</th>
                            </tr>
                        </thead>
                        <tbody></tbody>
                        <tfoot>
                            <tr>
                                <td></td>
                                <td>
                                    <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add Device"><span class="fa fa-plus"></span></button>
                                    <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Devices"><span class="fa fa-trash-o"></span></button>
                                </td>
                            </tr>
                        </tfoot>
                    </table>
                    </div>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-users" class="tab-pane fade in active">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="stealthtunnels-table-wrap">
                <table id="grid-users" class="table table-condensed table-hover table-striped" data-editDialog="dialogUser">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                            <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                            <th data-column-id="username" data-type="string">{{ lang._('Username') }}</th>
                            <th data-column-id="display_name" data-type="string">{{ lang._('Display Name') }}</th>
                            <th data-column-id="opnsense_user" data-type="string" data-formatter="opnUser">{{ lang._('OPNsense Auth User') }}</th>
                            <th data-column-id="devices_display" data-type="string" data-width="11em" data-sortable="false">{{ lang._('Devices') }}</th>
                            <th data-column-id="quota_display" data-type="string" data-width="10em" data-sortable="false">{{ lang._('Traffic / Quota') }}</th>
                            <th data-column-id="expiry_date" data-type="string" data-formatter="userExpiry" data-width="8em">{{ lang._('Expiry') }}</th>
                            <th data-column-id="allow_exit_nodes" data-type="string" data-formatter="boolean" data-width="7em">{{ lang._('Exit Nodes') }}</th>
                            <th data-column-id="commands" data-width="9em" data-formatter="userActions" data-sortable="false">{{ lang._('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody></tbody>
                    <tfoot>
                        <tr>
                            <td></td>
                            <td>
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add User"><span class="fa fa-plus"></span></button>
                                <button id="btn-users-delete-selected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Users"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
                </div>
            </div>
        </div>
    </div>
</div>

<!-- Export QR / Config Modal -->
<div class="modal fade" id="exportClientModal" tabindex="-1" role="dialog" aria-labelledby="export-modal-title">
    <div class="modal-dialog modal-lg" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <button type="button" class="close" data-dismiss="modal" aria-label="Close">&times;</button>
                <h4 class="modal-title" id="export-modal-title">Export Client Config</h4>
            </div>
            <div class="modal-body">
                <div style="margin-bottom: 12px;">
                    <label for="export-sub-url" style="font-size:12px;">Smart Subscription URL (auto-detects Shadowrocket / Clash / Mihomo / Sing-Box / Hiddify / Karing / Surge / Quantumult X / Loon / V2RayN)</label>
                    <div class="input-group input-group-sm">
                        <input id="export-sub-url" type="text" class="form-control stealthtunnels-code" readonly>
                        <span class="input-group-btn">
                            <button type="button" id="btn-export-rotate" class="btn btn-default" title="Rotate Subscription Token">Rotate</button>
                            <button type="button" class="btn btn-primary stealthtunnels-copy-btn" data-target="#export-sub-url">Copy</button>
                        </span>
                    </div>
                </div>
                <ul class="nav nav-tabs">
                    <li class="active"><a data-toggle="tab" href="#exp-vless">VLESS + Reality</a></li>
                    <li><a data-toggle="tab" href="#exp-vless-xhttp">VLESS XHTTP</a></li>
                    <li><a data-toggle="tab" href="#exp-hysteria">Hysteria2</a></li>
                    <li><a data-toggle="tab" href="#exp-awg">AmneziaWG (.conf)</a></li>
                    <li><a data-toggle="tab" href="#exp-wg-plain">Plain WG (.conf)</a></li>
                    <li><a data-toggle="tab" href="#exp-amnezia">AmneziaVPN (vpn://)</a></li>
                    <li><a data-toggle="tab" href="#exp-clash">Clash / Mihomo</a></li>
                    <li><a data-toggle="tab" href="#exp-singbox">Sing-Box JSON</a></li>
                    <li><a data-toggle="tab" href="#exp-surge">Surge</a></li>
                    <li><a data-toggle="tab" href="#exp-qx">Quantumult X</a></li>
                    <li><a data-toggle="tab" href="#exp-loon">Loon</a></li>
                    <li><a data-toggle="tab" href="#exp-backups">Backup URIs</a></li>
                </ul>
                <div class="tab-content" style="padding-top: 12px;">
                    <div id="exp-vless" class="tab-pane fade in active">
                        <div class="stealthtunnels-qr-box" id="qr-vless"></div>
                        <textarea id="export-vless-uri" class="form-control stealthtunnels-code" rows="3" readonly aria-label="VLESS URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-vless-uri" style="margin-top:6px;">Copy URI</button>
                    </div>
                    <div id="exp-vless-xhttp" class="tab-pane fade">
                        <textarea id="export-vless-xhttp-uri" class="form-control stealthtunnels-code" rows="3" readonly aria-label="VLESS XHTTP URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-vless-xhttp-uri" style="margin-top:6px;">Copy XHTTP URI</button>
                    </div>
                    <div id="exp-hysteria" class="tab-pane fade">
                        <div class="stealthtunnels-qr-box" id="qr-hysteria"></div>
                        <textarea id="export-hysteria-uri" class="form-control stealthtunnels-code" rows="3" readonly aria-label="Hysteria2 URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-hysteria-uri" style="margin-top:6px;">Copy URI</button>
                    </div>
                    <div id="exp-awg" class="tab-pane fade">
                        <div class="stealthtunnels-qr-box" id="qr-awg"></div>
                        <textarea id="export-awg-conf" class="form-control stealthtunnels-code" rows="10" readonly aria-label="AmneziaWG config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-awg-conf">Copy .conf</button>
                            <button type="button" class="btn btn-xs btn-primary stealthtunnels-dl-btn" data-target="#export-awg-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-wg-plain" class="tab-pane fade">
                        <textarea id="export-wg-plain-conf" class="form-control stealthtunnels-code" rows="10" readonly aria-label="Plain WireGuard config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-wg-plain-conf">Copy .conf</button>
                            <button type="button" class="btn btn-xs btn-primary stealthtunnels-dl-btn" data-target="#export-wg-plain-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-amnezia" class="tab-pane fade">
                        <div class="stealthtunnels-qr-box" id="qr-amnezia"></div>
                        <textarea id="export-amnezia-uri" class="form-control stealthtunnels-code" rows="4" readonly aria-label="AmneziaVPN URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-amnezia-uri" style="margin-top:6px;">Copy vpn:// URI</button>
                    </div>
                    <div id="exp-clash" class="tab-pane fade">
                        <textarea id="export-clash-yaml" class="form-control stealthtunnels-code" rows="12" readonly aria-label="Clash YAML"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-clash-yaml">Copy Clash YAML</button>
                            <button type="button" class="btn btn-xs btn-primary stealthtunnels-dl-btn" data-target="#export-clash-yaml" data-ext="yaml">Download .yaml</button>
                        </div>
                    </div>
                    <div id="exp-singbox" class="tab-pane fade">
                        <textarea id="export-singbox-json" class="form-control stealthtunnels-code" rows="12" readonly aria-label="Sing-Box JSON"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-singbox-json">Copy Sing-Box JSON</button>
                            <button type="button" class="btn btn-xs btn-primary stealthtunnels-dl-btn" data-target="#export-singbox-json" data-ext="json">Download .json</button>
                        </div>
                    </div>
                    <div id="exp-surge" class="tab-pane fade">
                        <textarea id="export-surge-conf" class="form-control stealthtunnels-code" rows="12" readonly aria-label="Surge config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-surge-conf">Copy Surge Config</button>
                            <button type="button" class="btn btn-xs btn-primary stealthtunnels-dl-btn" data-target="#export-surge-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-qx" class="tab-pane fade">
                        <textarea id="export-qx-conf" class="form-control stealthtunnels-code" rows="12" readonly aria-label="Quantumult X config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-qx-conf">Copy Quantumult X Config</button>
                            <button type="button" class="btn btn-xs btn-primary stealthtunnels-dl-btn" data-target="#export-qx-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-loon" class="tab-pane fade">
                        <textarea id="export-loon-conf" class="form-control stealthtunnels-code" rows="12" readonly aria-label="Loon config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-loon-conf">Copy Loon Config</button>
                            <button type="button" class="btn btn-xs btn-primary stealthtunnels-dl-btn" data-target="#export-loon-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-backups" class="tab-pane fade">
                        <textarea id="export-backup-uris" class="form-control stealthtunnels-code" rows="8" readonly aria-label="Backup URIs"></textarea>
                        <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#export-backup-uris" style="margin-top:6px;">Copy Backup URIs</button>
                    </div>
                </div>
            </div>
        </div>
    </div>
</div>

<!-- User Multi-Profile Bundle Subscription Modal -->
<div class="modal fade" id="userSubModal" tabindex="-1" role="dialog" aria-labelledby="user-sub-title">
    <div class="modal-dialog modal-sm" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <button type="button" class="close" data-dismiss="modal" aria-label="Close">&times;</button>
                <h4 class="modal-title" id="user-sub-title">Multi-Profile Bundle Sub</h4>
            </div>
            <div class="modal-body">
                <p class="text-muted" style="font-size:11px;margin-bottom:8px;">Bundles all enabled profiles owned by this user. For separate physical devices (especially AmneziaWG), use each device's own QR/subscription URL instead.</p>
                <div class="stealthtunnels-qr-box" id="qr-user-sub"></div>
                <div class="input-group input-group-sm">
                    <input id="user-sub-url" type="text" class="form-control stealthtunnels-code" readonly aria-label="User bundle subscription URL">
                    <span class="input-group-btn">
                        <button type="button" class="btn btn-default" id="btn-user-rotate-token" title="Rotate User Subscription Token">Rotate</button>
                        <button type="button" class="btn btn-primary stealthtunnels-copy-btn" data-target="#user-sub-url">Copy</button>
                    </span>
                </div>
            </div>
        </div>
    </div>
</div>

<!-- Safe Delete User Modal -->
<div class="modal fade" id="deleteUserModal" tabindex="-1" role="dialog" aria-labelledby="delete-user-modal-title">
    <div class="modal-dialog modal-sm" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <button type="button" class="close" data-dismiss="modal" aria-label="Close">&times;</button>
                <h4 class="modal-title" id="delete-user-modal-title">Delete User</h4>
            </div>
            <div class="modal-body">
                <p style="font-size:13px;">User <strong id="delete-user-name"></strong> still owns <strong id="delete-user-count">0</strong> device(s). What should happen to them?</p>
                <div style="display:flex;flex-direction:column;gap:8px;margin-top:12px;">
                    <button type="button" class="btn btn-primary btn-sm" id="btn-delete-user-detach"><i class="fa fa-unlink"></i> Detach <span id="delete-user-count-detach">0</span> Devices to Unattached</button>
                    <button type="button" class="btn btn-danger btn-sm" id="btn-delete-user-cascade"><i class="fa fa-trash"></i> Delete User &amp; Revoke <span id="delete-user-count-cascade">0</span> Devices</button>
                    <button type="button" class="btn btn-default btn-sm" data-dismiss="modal">Cancel</button>
                </div>
            </div>
        </div>
    </div>
</div>

<!-- Assign / Detach Device Owner Modal -->
<div class="modal fade" id="assignDeviceModal" tabindex="-1" role="dialog" aria-labelledby="assign-device-modal-title">
    <div class="modal-dialog modal-sm" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <button type="button" class="close" data-dismiss="modal" aria-label="Close">&times;</button>
                <h4 class="modal-title" id="assign-device-modal-title">Assign / Detach Device</h4>
            </div>
            <div class="modal-body">
                <p style="font-size:12px;">Choose owner for <strong id="assign-device-name"></strong>:</p>
                <select id="assign-owner-select" class="form-control input-sm" aria-label="Owner User"></select>
            </div>
            <div class="modal-footer">
                <button type="button" class="btn btn-default btn-sm" data-dismiss="modal">Cancel</button>
                <button type="button" class="btn btn-primary btn-sm" id="btn-assign-device-save">Save Owner</button>
            </div>
        </div>
    </div>
</div>

{{ partial("layout_partials/base_dialog", ['fields': formDialogClient, 'id': 'dialogClient', 'label': lang._('Edit Device')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogUser, 'id': 'dialogUser', 'label': lang._('Edit User')]) }}
{% endif %}

{% if curSection == 'routing' %}
<ul class="nav nav-tabs" data-tabs="tabs" id="maintabs">
    <li class="active"><a data-toggle="tab" href="#tab-exitnodes"><i class="fa fa-globe"></i> {{ lang._('Exit Nodes') }}</a></li>
    <li><a data-toggle="tab" href="#tab-mesh"><i class="fa fa-share-alt"></i> {{ lang._('Mesh Network') }}</a></li>
    <li><a data-toggle="tab" href="#tab-backups"><i class="fa fa-cloud"></i> {{ lang._('Backup Servers') }}</a></li>
    <li><a data-toggle="tab" href="#tab-profiles"><i class="fa fa-random"></i> {{ lang._('Routing Profiles') }}</a></li>
    <li><a data-toggle="tab" href="#tab-custom-lists"><i class="fa fa-rss"></i> {{ lang._('Custom & Subscribed Lists') }}</a></li>
    <li><a data-toggle="tab" href="#tab-lists"><i class="fa fa-list-alt"></i> {{ lang._('Preset Rule Lists') }}</a></li>
</ul>
<div class="tab-content content-box">
    <div id="tab-exitnodes" class="tab-pane fade in active">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="stealthtunnels-toolbar">
                    <button id="btn-check-exits" type="button" class="btn btn-sm btn-info">
                        <i class="fa fa-heartbeat"></i> {{ lang._('Run Exit Node Health Check Now') }}
                    </button>
                    <button id="btn-sync-proxycheap" type="button" class="btn btn-sm btn-default" style="display:none;">
                        <i class="fa fa-refresh"></i> {{ lang._('Sync from Proxy-Cheap') }} (<span id="pc-sync-count">0</span>)
                    </button>
                    <span class="text-muted" style="font-size:12px;">Supports SOCKS5/HTTP/HTTPS TLS, Mesh Peers, VLESS/WireGuard, 2-hop chaining, and Proxy-Cheap auto-sync.</span>
                </div>
                <div class="stealthtunnels-table-wrap">
                <table id="grid-exitnodes" class="table table-condensed table-hover table-striped" data-editDialog="dialogExitNode">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                            <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                            <th data-column-id="name" data-formatter="exitName" data-type="string">{{ lang._('Name') }}</th>
                            <th data-column-id="country_code" data-formatter="country">{{ lang._('Country / City') }}</th>
                            <th data-column-id="protocol" data-formatter="exitProto" data-type="string" data-width="8em">{{ lang._('Proto') }}</th>
                            <th data-column-id="host" data-type="string">{{ lang._('Proxy Host') }}</th>
                            <th data-column-id="port" data-type="string" data-width="6em">{{ lang._('Port') }}</th>
                            <th data-column-id="max_connections" data-formatter="capacity" data-sortable="false">{{ lang._('Limits / Load') }}</th>
                            <th data-column-id="healthy" data-formatter="health" data-sortable="false" data-width="7em">{{ lang._('Health') }}</th>
                            <th data-column-id="commands" data-width="9em" data-formatter="exitActions" data-sortable="false">{{ lang._('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody></tbody>
                    <tfoot>
                        <tr>
                            <td></td>
                            <td>
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add Exit Node"><span class="fa fa-plus"></span></button>
                                <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Exit Nodes"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-mesh" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="alert alert-info" style="margin-bottom: 12px;">
                    <strong>{{ lang._('Residential Router Mesh:') }}</strong>
                    {{ lang._('Disabled by default to minimize exposure. Enable Mesh REST API under Settings → Failover & Alerts when pairing or syncing with another OPNsense router.') }}
                </div>
                <div class="stealthtunnels-toolbar">
                    <button id="btn-mesh-invite" type="button" class="btn btn-sm btn-primary">
                        <i class="fa fa-ticket"></i> {{ lang._('1-Click Generate Mesh Invite') }}
                    </button>
                    <button id="btn-mesh-sync" type="button" class="btn btn-sm btn-info">
                        <i class="fa fa-refresh"></i> {{ lang._('Sync Mesh Peers Now') }}
                    </button>
                    <div class="input-group input-group-sm" style="max-width: 460px; flex: 1;">
                        <input id="mesh-join-token" type="text" class="form-control stealthtunnels-code" placeholder="Paste stealthtunnels-mesh://... invite token" aria-label="Mesh invite token">
                        <span class="input-group-btn">
                            <button id="btn-mesh-join" type="button" class="btn btn-success">
                                <i class="fa fa-link"></i> {{ lang._('Join Remote Mesh Router') }}
                            </button>
                        </span>
                    </div>
                </div>
                <div id="mesh-invite-box" class="panel panel-default" style="display:none; margin-bottom: 12px;">
                    <div class="panel-heading"><strong>{{ lang._('One-Time Mesh Invite Token (valid 15m)') }}</strong></div>
                    <div class="panel-body">
                        <div class="stealthtunnels-qr-box" id="qr-mesh-invite"></div>
                        <div class="input-group input-group-sm">
                            <input id="mesh-invite-token" type="text" class="form-control stealthtunnels-code" readonly aria-label="Generated mesh invite token">
                            <span class="input-group-btn">
                                <button type="button" class="btn btn-default stealthtunnels-copy-btn" data-target="#mesh-invite-token">Copy</button>
                            </span>
                        </div>
                    </div>
                </div>
                <div class="stealthtunnels-table-wrap">
                <table id="grid-meshpeers" class="table table-condensed table-hover table-striped" data-editDialog="dialogMeshPeer">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                            <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                            <th data-column-id="peer_name" data-type="string">{{ lang._('Peer Name') }}</th>
                            <th data-column-id="peer_id" data-type="string">{{ lang._('Peer ID') }}</th>
                            <th data-column-id="peer_api_url" data-type="string">{{ lang._('Peer API URL') }}</th>
                            <th data-column-id="max_connections" data-type="string" data-width="7em">{{ lang._('Max Conn') }}</th>
                            <th data-column-id="max_bandwidth_mbps" data-type="string" data-width="7em">{{ lang._('Max Mbps') }}</th>
                            <th data-column-id="commands" data-width="9em" data-formatter="meshActions" data-sortable="false">{{ lang._('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody></tbody>
                    <tfoot>
                        <tr>
                            <td></td>
                            <td>
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add Mesh Peer"><span class="fa fa-plus"></span></button>
                                <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Mesh Peers"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-backups" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="alert alert-info" style="margin-bottom: 12px;">
                    <strong>{{ lang._('Emergency Backup Cloudflare Servers:') }}</strong>
                    {{ lang._('Opt-in fallback tier strictly ordered after primary router nodes in Auto-Failover and excluded from Auto-Fastest.') }}
                </div>
                <div class="stealthtunnels-table-wrap">
                <table id="grid-backups" class="table table-condensed table-hover table-striped" data-editDialog="dialogBackupServer">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                            <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                            <th data-column-id="name" data-type="string">{{ lang._('Name') }}</th>
                            <th data-column-id="provider_type" data-type="string">{{ lang._('Type') }}</th>
                            <th data-column-id="address" data-type="string">{{ lang._('Address') }}</th>
                            <th data-column-id="port" data-type="string" data-width="6em">{{ lang._('Port') }}</th>
                            <th data-column-id="priority" data-type="string" data-width="6em">{{ lang._('Priority') }}</th>
                            <th data-column-id="commands" data-width="9em" data-formatter="backupActions" data-sortable="false">{{ lang._('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody></tbody>
                    <tfoot>
                        <tr>
                            <td></td>
                            <td>
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add Backup Server"><span class="fa fa-plus"></span></button>
                                <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Backup Servers"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-profiles" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <p class="text-muted" style="margin-bottom:10px;">Define reusable split-tunnel routing profiles (e.g., AI traffic → US Exit, Japan IPs → JP Exit, Ads → Block) and assign them to users or clients.</p>
                <div class="stealthtunnels-table-wrap">
                <table id="grid-profiles" class="table table-condensed table-hover table-striped" data-editDialog="dialogRoutingProfile">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">UUID</th>
                            <th data-column-id="enabled" data-formatter="rowtoggle" data-width="7em">{{ lang._('Enabled') }}</th>
                            <th data-column-id="name">{{ lang._('Profile Name') }}</th>
                            <th data-column-id="description">{{ lang._('Description') }}</th>
                            <th data-column-id="rule_count" data-formatter="rpRules" data-sortable="false">{{ lang._('Rules') }}</th>
                            <th data-column-id="default_action">{{ lang._('Catch-All') }}</th>
                            <th data-column-id="allow_self_service" data-formatter="rpSelfService">{{ lang._('Portal') }}</th>
                            <th data-column-id="commands" data-width="7em" data-formatter="commands" data-sortable="false">{{ lang._('Edit') }}</th>
                        </tr>
                    </thead>
                    <tbody></tbody>
                    <tfoot>
                        <tr>
                            <td></td>
                            <td>
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add Routing Profile"><span class="fa fa-fw fa-plus"></span></button>
                                <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Profiles"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-custom-lists" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="stealthtunnels-toolbar">
                    <button id="btn-sync-all-cl" type="button" class="btn btn-sm btn-info">
                        <i class="fa fa-refresh"></i> {{ lang._('Sync All Lists Now') }}
                    </button>
                    <span class="text-muted" style="font-size:12px;">Reference custom lists in Routing Profiles as <code>custom/&lt;tag&gt;</code>.</span>
                </div>
                <div class="stealthtunnels-table-wrap">
                <table id="grid-custom-lists" class="table table-condensed table-hover table-striped" data-editDialog="dialogRoutingList">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">UUID</th>
                            <th data-column-id="enabled" data-formatter="rowtoggle" data-width="7em">{{ lang._('Enabled') }}</th>
                            <th data-column-id="name">{{ lang._('Name') }}</th>
                            <th data-column-id="tag">{{ lang._('Tag') }}</th>
                            <th data-column-id="source_type">{{ lang._('Source') }}</th>
                            <th data-column-id="format_parser">{{ lang._('Parser') }}</th>
                            <th data-column-id="refresh_interval_hours" data-formatter="clSchedule" data-sortable="false">{{ lang._('Auto-Update') }}</th>
                            <th data-column-id="entry_count" data-formatter="clStatus" data-sortable="false">{{ lang._('Status') }}</th>
                            <th data-column-id="commands" data-width="11em" data-formatter="clActions" data-sortable="false">{{ lang._('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody></tbody>
                    <tfoot>
                        <tr>
                            <td></td>
                            <td>
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add Custom List"><span class="fa fa-fw fa-plus"></span></button>
                                <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Lists"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-lists" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <p class="text-muted" style="margin-bottom:10px;font-size:12px;">All preset lists are organized by category inside <strong>Routing Profiles &rarr; Add Rules</strong> and auto-sync when referenced. Use this tab to browse, copy mirror URLs, or pre-cache lists locally.</p>
                <div class="stealthtunnels-toolbar">
                    <select id="admin-list-cat" class="form-control input-sm" style="width:auto;min-width:190px;" aria-label="Filter by category">
                        <option value="">All Categories</option>
                    </select>
                    <input id="admin-list-q" type="text" class="form-control input-sm" style="flex:1;min-width:200px;" placeholder="Search lists (e.g. cn, openai, netflix, telegram)" aria-label="Search preset lists">
                    <select id="admin-list-fmt" class="form-control input-sm" style="width:auto;min-width:180px;" aria-label="Output format"></select>
                    <button id="btn-refresh-lists" type="button" class="btn btn-sm btn-default">
                        <i class="fa fa-refresh"></i> {{ lang._('Reload Catalog') }}
                    </button>
                </div>
                <div class="table-responsive">
                    <table class="table table-condensed table-hover table-striped">
                        <thead>
                            <tr>
                                <th>{{ lang._('List') }}</th>
                                <th>{{ lang._('Category') }}</th>
                                <th>{{ lang._('Policy') }}</th>
                                <th>{{ lang._('Source / Size') }}</th>
                                <th>{{ lang._('Mirror URL') }}</th>
                            </tr>
                        </thead>
                        <tbody id="admin-lists-body">
                            <tr><td colspan="5" class="text-muted">Open this tab to load the Preset Rule &amp; GeoIP catalog...</td></tr>
                        </tbody>
                    </table>
                </div>
            </div>
        </div>
    </div>
</div>

<!-- Exit Node Health Detail Modal -->
<div class="modal fade" id="exitHealthModal" tabindex="-1" role="dialog" aria-labelledby="exit-health-title">
    <div class="modal-dialog modal-sm" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <button type="button" class="close" data-dismiss="modal" aria-label="Close">&times;</button>
                <h4 class="modal-title" id="exit-health-title">Exit Node Health</h4>
            </div>
            <div class="modal-body" id="exit-health-body" style="font-size:12.5px;"></div>
            <div class="modal-footer">
                <button type="button" class="btn btn-sm btn-info" id="btn-exit-health-probe"><i class="fa fa-bolt"></i> Probe Now</button>
                <button type="button" class="btn btn-sm btn-default" data-dismiss="modal">Close</button>
            </div>
        </div>
    </div>
</div>

{{ partial("layout_partials/base_dialog", ['fields': formDialogExitNode, 'id': 'dialogExitNode', 'label': lang._('Edit Upstream Exit Node')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogMeshPeer, 'id': 'dialogMeshPeer', 'label': lang._('Edit Inbound Mesh Peer')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogBackupServer, 'id': 'dialogBackupServer', 'label': lang._('Edit Emergency Backup Server')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogRoutingList, 'id': 'dialogRoutingList', 'label': lang._('Edit Custom / Subscribed List')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogRoutingProfile, 'id': 'dialogRoutingProfile', 'label': lang._('Edit Routing Profile')]) }}
{% endif %}

{% if curSection == 'settings' %}
<ul class="nav nav-tabs" id="settings-tabs">
    <li class="active"><a href="#" data-sec="general"><i class="fa fa-sliders"></i> {{ lang._('General & Portal') }}</a></li>
    <li><a href="#" data-sec="vless"><i class="fa fa-lock"></i> {{ lang._('VLESS + Reality') }}</a></li>
    <li><a href="#" data-sec="hysteria"><i class="fa fa-bolt"></i> {{ lang._('Hysteria2') }}</a></li>
    <li><a href="#" data-sec="awg"><i class="fa fa-shield"></i> {{ lang._('AmneziaWG') }}</a></li>
    <li><a href="#" data-sec="routing"><i class="fa fa-random"></i> {{ lang._('Failover & Alerts') }}</a></li>
</ul>
<div class="content-box" style="padding: 14px 15px;">
    <div class="stealthtunnels-toolbar stealthtunnels-settings-toolbar stealthtunnels-sec-hidden" data-stealthtunnels-sec="vless">
        <span class="stealthtunnels-toolbar-label">VLESS + Reality Tools</span>
        <button id="btn-gen-reality" type="button" class="btn btn-sm btn-default">
            <i class="fa fa-key"></i> {{ lang._('Generate Reality Keypair + ShortID') }}
        </button>
    </div>
    <div class="stealthtunnels-toolbar stealthtunnels-settings-toolbar stealthtunnels-sec-hidden" data-stealthtunnels-sec="hysteria">
        <span class="stealthtunnels-toolbar-label">Hysteria2 Tools</span>
        <button id="btn-gen-salamander" type="button" class="btn btn-sm btn-default">
            <i class="fa fa-lock"></i> {{ lang._('Generate Salamander Password') }}
        </button>
    </div>
    <div class="stealthtunnels-toolbar stealthtunnels-settings-toolbar stealthtunnels-sec-hidden" data-stealthtunnels-sec="awg">
        <span class="stealthtunnels-toolbar-label">AmneziaWG Tools</span>
        <button id="btn-gen-awg" type="button" class="btn btn-sm btn-default">
            <i class="fa fa-key"></i> {{ lang._('Generate AWG Server Keypair') }}
        </button>
        <button id="btn-rand-awg" type="button" class="btn btn-sm btn-default">
            <i class="fa fa-random"></i> {{ lang._('Randomize AWG Obfuscation') }}
        </button>
    </div>

    {{ partial("layout_partials/base_form", ['fields': generalForm, 'id': 'frm_general_settings']) }}

    <div style="margin-top: 14px; padding-top: 12px; border-top: 1px solid rgba(128,128,128,0.2);">
        <button id="btn-save-general" type="button" class="btn btn-primary">
            <i class="fa fa-save"></i> {{ lang._('Save Settings & Apply') }}
        </button>
    </div>
</div>
{% endif %}

{% if curSection == 'diagnostics' %}
<ul class="nav nav-tabs" data-tabs="tabs" id="maintabs">
    <li class="active"><a data-toggle="tab" href="#tab-diag-logs"><i class="fa fa-file-text-o"></i> {{ lang._('Live Logs') }}</a></li>
    <li><a data-toggle="tab" href="#tab-diag-audit"><i class="fa fa-shield"></i> {{ lang._('Audit & Probes') }}</a></li>
    <li><a data-toggle="tab" href="#tab-diag-maint"><i class="fa fa-wrench"></i> {{ lang._('Maintenance & Backup') }}</a></li>
</ul>
<div class="tab-content content-box">
    <div id="tab-diag-logs" class="tab-pane fade in active">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="stealthtunnels-toolbar">
                    <select id="logs-source" class="form-control input-sm" style="width:auto;height:30px;padding:3px 8px;line-height:1.4;" aria-label="Log source">
                        <option value="all">All Sources</option>
                        <option value="daemon">stealthtunnels-daemon</option>
                        <option value="xray">Xray-core</option>
                        <option value="hysteria">Hysteria2</option>
                    </select>
                    <select id="logs-lines" class="form-control input-sm" style="width:auto;height:30px;padding:3px 8px;line-height:1.4;" aria-label="Line count">
                        <option value="80">80 lines</option>
                        <option value="120" selected>120 lines</option>
                        <option value="250">250 lines</option>
                        <option value="500">500 lines</option>
                    </select>
                    <input id="logs-filter" type="text" class="form-control input-sm" style="flex:1;min-width:180px;max-width:300px;height:30px;" placeholder="Filter log text..." aria-label="Filter log lines">
                    <label style="margin:0 4px;font-weight:normal;font-size:12px;">
                        <input type="checkbox" id="logs-errors-only"> Warn / Error
                    </label>
                    <button type="button" class="btn btn-xs btn-primary" id="btn-logs-refresh"><i class="fa fa-refresh"></i> Refresh</button>
                    <label style="margin:0 4px;font-weight:normal;font-size:12px;">
                        <input type="checkbox" id="logs-auto-refresh"> Auto (5s)
                    </label>
                    <button type="button" class="btn btn-xs btn-default stealthtunnels-copy-btn" data-target="#logs-output"><i class="fa fa-copy"></i> Copy</button>
                    <button type="button" class="btn btn-xs btn-default" id="btn-logs-download"><i class="fa fa-download"></i> Download .log</button>
                </div>
                <textarea id="logs-output" class="form-control stealthtunnels-code" rows="24" readonly style="width:100%;max-width:100%;font-size:11.5px;white-space:pre;overflow-x:auto;resize:vertical;"></textarea>
            </div>
        </div>
    </div>

    <div id="tab-diag-audit" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="stealthtunnels-toolbar">
                    <button id="btn-run-audit" type="button" class="btn btn-sm btn-info">
                        <i class="fa fa-shield"></i> {{ lang._('Run Censorship Audit') }}
                    </button>
                    <button id="btn-test-reality" type="button" class="btn btn-sm btn-default">
                        <i class="fa fa-lock"></i> {{ lang._('Test Reality Target') }}
                    </button>
                    <button id="btn-test-notify" type="button" class="btn btn-sm btn-default">
                        <i class="fa fa-bell"></i> {{ lang._('Test Notification') }}
                    </button>
                    <button id="btn-diag-check-exits" type="button" class="btn btn-sm btn-default">
                        <i class="fa fa-heartbeat"></i> {{ lang._('Probe All Exit Nodes') }}
                    </button>
                </div>
                <div id="audit-results-box">
                    <span class="text-muted">Click <strong>Run Censorship Audit</strong> or a probe button above to inspect obfuscation, TLS 1.3 camouflage, notifications, and exit node reachability.</span>
                </div>
            </div>
        </div>
    </div>

    <div id="tab-diag-maint" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="stealthtunnels-maint-grid">
                    <div class="stealthtunnels-maint-card">
                        <h4><i class="fa fa-cube"></i> {{ lang._('Core Binaries') }}</h4>
                        <p>{{ lang._('Install or update Xray-core, Hysteria2, and AmneziaWG binaries on this router. Existing configs are preserved.') }}</p>
                        <button id="btn-bootstrap-cores" type="button" class="btn btn-sm btn-success">
                            <i class="fa fa-cube"></i> {{ lang._('Install / Update Core Binaries') }}
                        </button>
                    </div>
                    <div class="stealthtunnels-maint-card">
                        <h4><i class="fa fa-download"></i> {{ lang._('Live Router Import') }}</h4>
                        <p>{{ lang._('Scan /usr/local/etc and import existing Xray, Hysteria2, and AmneziaWG configurations into OPNsense config.xml.') }}</p>
                        <button id="btn-import-live" type="button" class="btn btn-sm btn-warning">
                            <i class="fa fa-download"></i> {{ lang._('Import Live Config (/usr/local/etc)') }}
                        </button>
                    </div>
                    <div class="stealthtunnels-maint-card">
                        <h4><i class="fa fa-archive"></i> {{ lang._('Plugin Config Snapshot') }}</h4>
                        <p>{{ lang._('Export or restore a validated JSON snapshot of Stealth Tunnels settings, clients, users, exits, mesh peers, and backups.') }}</p>
                        <div style="display:flex;gap:8px;flex-wrap:wrap;">
                            <button id="btn-export-plugin-cfg" type="button" class="btn btn-sm btn-default">
                                <i class="fa fa-upload"></i> {{ lang._('Export Config JSON') }}
                            </button>
                            <label class="btn btn-sm btn-default" style="margin:0;">
                                <i class="fa fa-download"></i> {{ lang._('Import Config JSON') }}
                                <input id="input-import-plugin-cfg" type="file" accept=".json,application/json" style="display:none;">
                            </label>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </div>
</div>
{% endif %}
