{#
 # OPNsense Self-Service VPN — Unified Control Plane
 # Supports: VLESS+Reality (Xray), Hysteria2, AmneziaWG + Residential Exit Nodes, Mesh & Smart Subscriptions
 #}
<style>
    .ssvpn-header {
        display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap;
        gap: 12px; margin-bottom: 14px;
    }
    .ssvpn-header-title h3 { margin: 0; font-size: 20px; font-weight: 700; }
    .ssvpn-header-title p { margin: 2px 0 0; font-size: 12px; opacity: 0.75; }
    .ssvpn-header-actions { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }

    .ssvpn-card-grid { display: flex; flex-wrap: wrap; gap: 12px; margin-bottom: 16px; }
    .ssvpn-stat-card {
        flex: 1 1 175px;
        background: rgba(128, 128, 128, 0.05);
        border: 1px solid rgba(128, 128, 128, 0.25);
        border-radius: 6px;
        padding: 12px 14px;
    }
    .ssvpn-stat-card h5 {
        margin: 0 0 6px; font-size: 11px; font-weight: 700;
        text-transform: uppercase; letter-spacing: 0.04em; opacity: 0.72;
    }
    .ssvpn-stat-val { font-size: 18px; font-weight: 700; line-height: 1.3; }
    .ssvpn-stat-sub { font-size: 11px; opacity: 0.72; margin-top: 4px; }

    .ssvpn-badge {
        display: inline-block; padding: 2px 7px; border-radius: 3px;
        font-size: 11px; font-weight: 600; margin-right: 3px; margin-bottom: 2px;
    }
    .ssvpn-badge-ok { background: rgba(40, 167, 69, 0.16); color: #2e8540; border: 1px solid rgba(40, 167, 69, 0.35); }
    .ssvpn-badge-warn { background: rgba(240, 173, 78, 0.18); color: #b57310; border: 1px solid rgba(240, 173, 78, 0.4); }
    .ssvpn-badge-err { background: rgba(217, 83, 79, 0.16); color: #c9302c; border: 1px solid rgba(217, 83, 79, 0.35); }
    .ssvpn-badge-info { background: rgba(51, 122, 183, 0.16); color: #286090; border: 1px solid rgba(51, 122, 183, 0.35); }

    .ssvpn-qr-box {
        text-align: center; padding: 14px; background: #ffffff; color: #0f172a;
        border: 1px solid rgba(128, 128, 128, 0.3); border-radius: 6px; margin-bottom: 10px;
    }
    .ssvpn-qr-box svg, .ssvpn-qr-box canvas { display: inline-block; max-width: 100%; height: auto; }
    .ssvpn-code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; word-break: break-all; }

    .ssvpn-pbar {
        background: rgba(128, 128, 128, 0.2); border-radius: 999px; height: 6px;
        width: 100%; overflow: hidden; margin-top: 4px;
    }
    .ssvpn-pbar-fill { background: #337ab7; height: 100%; transition: width 0.2s ease; }
    .ssvpn-pbar-fill.warn { background: #f0ad4e; }
    .ssvpn-pbar-fill.err { background: #d9534f; }

    .ssvpn-toolbar {
        display: flex; flex-wrap: wrap; gap: 8px; align-items: center;
        margin-bottom: 12px; padding: 10px 12px;
        background: rgba(128, 128, 128, 0.05);
        border: 1px solid rgba(128, 128, 128, 0.22);
        border-radius: 5px;
    }
    .ssvpn-toolbar-label { font-size: 11px; font-weight: 700; text-transform: uppercase; opacity: 0.7; margin-right: 4px; }
    .ssvpn-adv-toggle {
        display: inline-flex; align-items: center; gap: 6px; margin: 0; padding: 5px 10px;
        border: 1px solid rgba(128, 128, 128, 0.35); border-radius: 4px;
        background: rgba(128, 128, 128, 0.08); font-size: 12px; font-weight: 600;
        cursor: pointer; user-select: none;
    }
    .ssvpn-adv-toggle input { margin: 0; cursor: pointer; }
    body:not(.ssvpn-show-advanced) .ssvpn-advanced-only { display: none !important; }
    body:not(.ssvpn-mesh-enabled) .ssvpn-mesh-only { display: none !important; }
    #ssvpn-alerts { margin-bottom: 12px; }
    #exportClientModal .nav-tabs { display: flex; flex-wrap: wrap; gap: 2px; }
</style>

<script>
$(document).ready(function () {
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

    // --- UI Helpers ---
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

    function showAlert(msg, kind) {
        const cls = kind === 'err' ? 'alert-danger' : (kind === 'warn' ? 'alert-warning' : (kind === 'info' ? 'alert-info' : 'alert-success'));
        const box = $('<div class="alert ' + cls + ' alert-dismissible" role="alert" style="margin-bottom:8px;">' +
            '<button type="button" class="close" data-dismiss="alert" aria-label="Close"><span aria-hidden="true">&times;</span></button>' +
            '<span>' + esc(msg) + '</span></div>');
        $('#ssvpn-alerts').empty().append(box);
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

    // --- Initial Load ---
    function applyAdvancedMode(enabled) {
        $('body').toggleClass('ssvpn-show-advanced', !!enabled);
        $('#toggle-advanced-mode').prop('checked', !!enabled);
        try { localStorage.setItem('ssvpn_advanced_mode', enabled ? '1' : '0'); } catch (_) {}
        if (!enabled) {
            const $activeLi = $('#maintabs li.active');
            if ($activeLi.hasClass('ssvpn-advanced-only')) {
                $('a[href="#tab-clients"]').tab('show');
            }
        }
        // Sync OPNsense native base_form advanced toggle (if present) + fallback row visibility
        const $nativeAdv = $('#frm_general_settings').find('input[type="checkbox"][id*="advanced"], .advanced_mode input[type="checkbox"]').first();
        if ($nativeAdv.length && $nativeAdv.prop('checked') !== !!enabled) {
            $nativeAdv.prop('checked', !!enabled).trigger('change');
        }
        $('#frm_general_settings tr[data-advanced="true"], #frm_general_settings .advanced')
            .toggleClass('hidden', !enabled)
            .toggle(!!enabled);
    }

    function applyMeshTabVisibility(enabled) {
        $('body').toggleClass('ssvpn-mesh-enabled', !!enabled);
        if (!enabled && $('#maintabs li.active a[href="#tab-mesh"]').length) {
            $('a[href="#tab-clients"]').tab('show');
        }
    }

    const savedAdv = (() => {
        try { return localStorage.getItem('ssvpn_advanced_mode') === '1'; } catch (_) { return false; }
    })();

    const data_get_map = { 'frm_general_settings': '/api/selfservicevpn/general/get' };
    mapDataToFormUI(data_get_map).done(function () {
        formatTokenizersUI();
        $('.selectpicker').selectpicker('refresh');
        applyAdvancedMode(savedAdv);
        applyMeshTabVisibility($('#general\\.mesh_enabled').is(':checked'));
    });
    applyAdvancedMode(savedAdv);
    applyMeshTabVisibility(false);
    $('#toggle-advanced-mode').on('change', function () {
        applyAdvancedMode($(this).prop('checked'));
    });
    $(document).on('change', '#general\\.mesh_enabled', function () {
        applyMeshTabVisibility($(this).is(':checked'));
    });
    $(document).ajaxError(function (_evt, xhr, settings) {
        if (!settings || !settings.url || settings.url.indexOf('/api/selfservicevpn/') === -1) return;
        let detail = '';
        try {
            const j = xhr.responseJSON || JSON.parse(xhr.responseText || '{}');
            detail = j.errorMessage || j.message || '';
        } catch (_) {}
        const status = xhr && xhr.status ? ('HTTP ' + xhr.status) : 'Network error';
        showAlert('API error on ' + settings.url + ' (' + status + ')' + (detail ? ': ' + detail : ''), 'err');
    });

    function loadDashboardStats() {
        getApi('/api/selfservicevpn/service/stats', null, function (data) {
            if (!data || data.status === 'error') { return; }
            const svcs = data.services || {};
            $('#stat-xray').html(svcs.xray ? '<span class="ssvpn-badge ssvpn-badge-ok">Running</span>' : '<span class="ssvpn-badge ssvpn-badge-err">Stopped</span>');
            $('#stat-hysteria').html(svcs.hysteria ? '<span class="ssvpn-badge ssvpn-badge-ok">Running</span>' : '<span class="ssvpn-badge ssvpn-badge-err">Stopped</span>');
            $('#stat-awg').html(svcs.awg ? '<span class="ssvpn-badge ssvpn-badge-ok">Running</span>' : '<span class="ssvpn-badge ssvpn-badge-err">Stopped</span>');
            $('#stat-portal').html(svcs.portal ? '<span class="ssvpn-badge ssvpn-badge-ok">Enabled</span>' : '<span class="ssvpn-badge ssvpn-badge-info">Disabled (Admin Only)</span>');
            if (typeof data.healthy_exit_nodes !== 'undefined') {
                $('#stat-exits').text(data.healthy_exit_nodes + ' / ' + (data.total_exit_nodes || 0));
            }
            if (typeof data.online_clients !== 'undefined') {
                const totBytes = Number(data.total_tx_bytes || 0) + Number(data.total_rx_bytes || 0);
                $('#stat-clients').html(data.online_clients + ' / ' + (data.total_clients || 0) + ' <small style="font-size:12px;opacity:0.7;">(' + fmtBytes(totBytes) + ')</small>');
            }
        }, 'Could not load dashboard stats');
    }
    loadDashboardStats();
    $('#btn-refresh-stats').on('click', loadDashboardStats);

    // --- Lazy Grid Registry (prevents OPNsense Tabulator hidden-tab spinner hang) ---
    const INIT_GRIDS = {};
    function reloadGrid(sel) {
        if (INIT_GRIDS[sel]) {
            $(sel).bootgrid('reload');
        }
    }

    // --- Clients Grid (lazy-initialized when tab becomes visible) ---
    function initClientsGrid() {
        if (INIT_GRIDS['#grid-clients']) return;
        INIT_GRIDS['#grid-clients'] = true;
        const gridClients = $('#grid-clients').UIBootgrid({
            search: '/api/selfservicevpn/client/search',
            get: '/api/selfservicevpn/client/get/',
            set: '/api/selfservicevpn/client/set/',
            add: '/api/selfservicevpn/client/add/',
            del: '/api/selfservicevpn/client/del/',
            toggle: '/api/selfservicevpn/client/toggle/',
            options: {
                formatters: {
                    protocols: function (column, row) {
                        let html = '';
                        if (row.enable_vless === '1') html += '<span class="ssvpn-badge ssvpn-badge-info">VLESS</span>';
                        if (row.enable_hysteria === '1') html += '<span class="ssvpn-badge ssvpn-badge-info">Hysteria2</span>';
                        if (row.enable_awg === '1') html += '<span class="ssvpn-badge ssvpn-badge-info">AWG</span>';
                        return html || '<span class="ssvpn-badge ssvpn-badge-warn">None</span>';
                    },
                    exitRoute: function (column, row) {
                        const lbl = row.effective_exit_label || 'Direct (Router)';
                        if (row.effective_mode === 'block') return '<span class="ssvpn-badge ssvpn-badge-err">' + esc(lbl) + '</span>';
                        if (row.failed_over === '1') return '<span class="ssvpn-badge ssvpn-badge-warn">Failover: ' + esc(lbl) + '</span>';
                        if (row.effective_mode === 'exit_node') return '<span class="ssvpn-badge ssvpn-badge-ok">' + esc(lbl) + '</span>';
                        return '<span class="ssvpn-badge ssvpn-badge-info">' + esc(lbl) + '</span>';
                    },
                    traffic: function (column, row) {
                        const used = Number(row.tx_bytes || 0) + Number(row.rx_bytes || 0);
                        const quotaGb = Number(row.quota_gb || 0);
                        const onlineBadge = row.online === '1'
                            ? '<span class="ssvpn-badge ssvpn-badge-ok">Online</span>'
                            : '<span class="ssvpn-badge ssvpn-badge-info">Idle</span>';
                        let html = onlineBadge + ' ' + fmtBytes(used);
                        if (quotaGb > 0) {
                            const pct = Math.min(100, Math.round((used / (quotaGb * 1073741824)) * 100));
                            const cls = pct >= 95 ? 'err' : (pct >= 80 ? 'warn' : '');
                            html += ' / ' + quotaGb + ' GB<div class="ssvpn-pbar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="' + pct + '"><div class="ssvpn-pbar-fill ' + cls + '" style="width:' + pct + '%"></div></div>';
                        }
                        return html;
                    },
                    clientActions: function (column, row) {
                        return '<button type="button" class="btn btn-xs btn-primary command-export" data-row-id="' + row.uuid + '" title="QR / Config Export" aria-label="QR and Config Export"><i class="fa fa-qrcode"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-reset-usage" data-row-id="' + row.uuid + '" title="Reset Traffic Counter" aria-label="Reset Traffic Counter"><i class="fa fa-refresh"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-rotate-token" data-row-id="' + row.uuid + '" title="Rotate Subscription Token" aria-label="Rotate Subscription Token"><i class="fa fa-key"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '" title="Edit Client" aria-label="Edit Client"><span class="fa fa-pencil"></span></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '" title="Delete Client" aria-label="Delete Client"><span class="fa fa-trash-o"></span></button>';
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
                if (!confirm('Reset traffic usage counter for this client?')) { return; }
                postApi('/api/selfservicevpn/client/reset_usage/' + uuid, {}, btn, function () {
                    reloadGrid('#grid-clients');
                    loadDashboardStats();
                    showAlert('Client traffic counter reset.', 'ok');
                }, 'Failed to reset client usage');
            });
            gridClients.find('.command-rotate-token').off('click').on('click', function () {
                const btn = $(this);
                const uuid = btn.data('row-id');
                if (!confirm('Rotate subscription token? Existing /sub/ links for this client will stop working.')) { return; }
                postApi('/api/selfservicevpn/client/rotate_token/' + uuid, {}, btn, function (res) {
                    if (res && res.status === 'ok') {
                        showAlert('Subscription token rotated.', 'ok');
                    } else {
                        showAlert('Could not rotate subscription token.', 'err');
                    }
                }, 'Failed to rotate subscription token');
            });
        });
    }

    // --- Exit Nodes Grid (lazy-initialized when tab becomes visible) ---
    function initExitNodesGrid() {
        if (INIT_GRIDS['#grid-exitnodes']) return;
        INIT_GRIDS['#grid-exitnodes'] = true;
        const gridExitNodes = $('#grid-exitnodes').UIBootgrid({
            search: '/api/selfservicevpn/exit_node/search',
            get: '/api/selfservicevpn/exit_node/get/',
            set: '/api/selfservicevpn/exit_node/set/',
            add: '/api/selfservicevpn/exit_node/add/',
            del: '/api/selfservicevpn/exit_node/del/',
            toggle: '/api/selfservicevpn/exit_node/toggle/',
            options: {
                formatters: {
                    country: function (column, row) {
                        const flag = row.flag || '';
                        const label = [row.country_code, row.city].filter(Boolean).join(' / ');
                        const fam = row.ip_family === 'ipv6_only' ? '<span class="ssvpn-badge ssvpn-badge-info">IPv6</span>'
                                  : (row.ip_family === 'dual_stack' ? '<span class="ssvpn-badge ssvpn-badge-ok">Dual</span>'
                                  : '<span class="ssvpn-badge ssvpn-badge-info">IPv4</span>');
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
                        const badge = row.congested === '1' ? ' <span class="ssvpn-badge ssvpn-badge-warn">Congested</span>' : '';
                        return esc(parts.join(' · ')) + badge;
                    },
                    health: function (column, row) {
                        if (row.healthy === '1') {
                            const ms = row.latency_ms ? ' (' + row.latency_ms + 'ms)' : '';
                            const ips = [row.exit_ip_v4, row.exit_ip_v6].filter(Boolean).join(' / ') || (row.exit_ip || '');
                            const cls = row.congested === '1' ? 'ssvpn-badge-warn' : 'ssvpn-badge-ok';
                            const txt = row.congested === '1' ? 'Congested' : 'Healthy';
                            return '<button type="button" class="btn btn-link btn-xs command-exit-health" style="padding:0;text-decoration:none;" data-row-id="' + row.uuid + '" title="' + esc(ips) + '"><span class="ssvpn-badge ' + cls + '">' + txt + ms + ' <i class="fa fa-info-circle"></i></span></button>';
                        }
                        if (row.healthy === '0') {
                            return '<button type="button" class="btn btn-link btn-xs command-exit-health" style="padding:0;text-decoration:none;" data-row-id="' + row.uuid + '" title="' + esc(row.last_error || '') + '"><span class="ssvpn-badge ssvpn-badge-err">Down <i class="fa fa-info-circle"></i></span></button>';
                        }
                        return '<button type="button" class="btn btn-link btn-xs command-exit-health" style="padding:0;text-decoration:none;" data-row-id="' + row.uuid + '"><span class="ssvpn-badge ssvpn-badge-warn">Unchecked <i class="fa fa-info-circle"></i></span></button>';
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
                postApi('/api/selfservicevpn/exit_node/test/' + uuid, {}, btn, function (res) {
                    reloadGrid('#grid-exitnodes');
                    loadDashboardStats();
                    if (res && res.result) {
                        const r = res.result;
                        showAlert(r.healthy ? ('Exit node healthy — IP: ' + (r.exit_ip || 'n/a') + ' (' + (r.latency_ms || 0) + ' ms)') : ('Exit node probe failed: ' + (r.error || 'unreachable')), r.healthy ? 'ok' : 'err');
                    }
                }, 'Failed to probe exit node');
            });
        });
    }

    // --- Portal Users Grid (lazy-initialized) ---
    function initUsersGrid() {
        if (INIT_GRIDS['#grid-users']) return;
        INIT_GRIDS['#grid-users'] = true;
        const gridUsers = $('#grid-users').UIBootgrid({
            search: '/api/selfservicevpn/user/search',
            get: '/api/selfservicevpn/user/get/',
            set: '/api/selfservicevpn/user/set/',
            add: '/api/selfservicevpn/user/add/',
            del: '/api/selfservicevpn/user/del/',
            toggle: '/api/selfservicevpn/user/toggle/',
            options: {
                formatters: {
                    userActions: function (column, row) {
                        return '<button type="button" class="btn btn-xs btn-primary command-user-export" data-row-id="' + row.uuid + '" title="All-Devices Subscription QR / URL" aria-label="User Subscription QR"><i class="fa fa-qrcode"></i></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '" title="Edit User" aria-label="Edit User"><span class="fa fa-pencil"></span></button> ' +
                               '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '" title="Delete User" aria-label="Delete User"><span class="fa fa-trash-o"></span></button>';
                    }
                }
            }
        });

        gridUsers.on('loaded.rs.jquery.bootgrid', function () {
            gridUsers.find('.command-user-export').off('click').on('click', function () {
                const btn = $(this);
                const uuid = btn.data('row-id');
                getApi('/api/selfservicevpn/user/export/' + uuid, btn, function (res) {
                    if (!res || res.status !== 'ok') {
                        showAlert('Could not load user subscription.', 'err');
                        return;
                    }
                    const url = res.sub_url || res.sub_path || '';
                    $('#user-sub-title').text('All-Devices Subscription: ' + (res.username || uuid));
                    $('#user-sub-url').val(url);
                    $('#userSubModal').data('user-uuid', uuid);
                    renderQr('#qr-user-sub', url);
                    $('#userSubModal').modal('show');
                }, 'Failed to load user subscription');
            });
        });
    }

    // --- Mesh Peers & Backups Grids (lazy-initialized) ---
    function initMeshGrid() {
        if (INIT_GRIDS['#grid-meshpeers']) return;
        INIT_GRIDS['#grid-meshpeers'] = true;
        const gridMesh = $('#grid-meshpeers').UIBootgrid({
            search: '/api/selfservicevpn/mesh/search',
            get: '/api/selfservicevpn/mesh/get/',
            set: '/api/selfservicevpn/mesh/set/',
            add: '/api/selfservicevpn/mesh/add/',
            del: '/api/selfservicevpn/mesh/del/',
            toggle: '/api/selfservicevpn/mesh/toggle/',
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
                postApi('/api/selfservicevpn/mesh/revoke/' + uuid, {}, btn, function (res) {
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
            search: '/api/selfservicevpn/backup_server/search',
            get: '/api/selfservicevpn/backup_server/get/',
            set: '/api/selfservicevpn/backup_server/set/',
            add: '/api/selfservicevpn/backup_server/add/',
            del: '/api/selfservicevpn/backup_server/del/',
            toggle: '/api/selfservicevpn/backup_server/toggle/',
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
                postApi('/api/selfservicevpn/backup_server/test/' + uuid, {}, btn, function (res) {
                    if (res && res.reachable) {
                        showAlert('Backup server reachable (' + (res.tls ? 'TLS' : 'TCP') + ', ' + (res.latency_ms || 0) + ' ms).', 'ok');
                    } else {
                        showAlert('Backup server unreachable: ' + ((res && res.error) || 'timeout'), 'err');
                    }
                }, 'Failed to test backup server');
            });
        });
    }

    $('a[href="#tab-clients"]').one('shown.bs.tab', initClientsGrid);
    $('a[href="#tab-exitnodes"]').one('shown.bs.tab', initExitNodesGrid);
    $('a[href="#tab-mesh"]').one('shown.bs.tab', initMeshGrid);
    $('a[href="#tab-backups"]').one('shown.bs.tab', initBackupsGrid);
    $('a[href="#tab-users"]').one('shown.bs.tab', initUsersGrid);

    $('#btn-mesh-invite').on('click', function () {
        postApi('/api/selfservicevpn/mesh/create_invite', {}, $(this), function (res) {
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
        if (!token) { showAlert('Paste an ssvpn-mesh:// invite token first.', 'warn'); return; }
        postApi('/api/selfservicevpn/mesh/join', { token: token }, $(this), function (res) {
            if (res && res.status === 'ok') {
                $('#mesh-join-token').val('');
                reloadGrid('#grid-exitnodes');
                reloadGrid('#grid-meshpeers');
                loadDashboardStats();
                showAlert('Paired remote mesh router: ' + (res.name || res.peer_id || 'OK'), 'ok');
            } else {
                showAlert((res && res.message) ? res.message : 'Failed to pair remote mesh router', 'err');
            }
        }, 'Failed to join mesh router');
    });

    $('#btn-mesh-sync').on('click', function () {
        postApi('/api/selfservicevpn/mesh/sync', {}, $(this), function (res) {
            reloadGrid('#grid-exitnodes');
            loadDashboardStats();
            showAlert(res && res.status === 'ok' ? 'Mesh sync complete.' : ((res && res.message) || 'Mesh sync finished'), 'info');
        }, 'Failed to sync mesh peers');
    });

    // --- Export Modal ---
    let CURRENT_EXPORT_UUID = '';
    function openExportModal(uuid) {
        CURRENT_EXPORT_UUID = uuid;
        getApi('/api/selfservicevpn/client/export/' + uuid, null, function (data) {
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
            $('#export-sub-url').val(data.sub_url || 'Enable Portal & set Portal Public URL in General Settings to use /sub/ links');
            renderQr('#qr-vless', data.vless_uri);
            renderQr('#qr-hysteria', data.hysteria2_uri);
            renderQr('#qr-awg', data.awg_conf);
            renderQr('#qr-amnezia', data.amnezia_vpn_uri);
            $('#exportClientModal').data('client-name', data.name || uuid).modal('show');
        }, 'Failed to export client config');
    }

    $(document).on('click', '.ssvpn-copy-btn', function () {
        const $btn = $(this);
        const target = $($btn.data('target'));
        if (target.length) copyText(target.val(), $btn);
    });

    $(document).on('click', '.ssvpn-dl-btn', function () {
        const $btn = $(this);
        const target = $($btn.data('target'));
        const ext = $btn.data('ext') || 'txt';
        const cname = ($('#exportClientModal').data('client-name') || 'vpn-client').replace(/[^a-zA-Z0-9._-]/g, '_');
        if (target.length && target.val()) downloadText(cname + '.' + ext, target.val());
    });

    $('#btn-export-rotate').on('click', function () {
        if (!CURRENT_EXPORT_UUID) return;
        if (!confirm('Rotate subscription token for this client? Existing /sub/ links will stop working.')) return;
        postApi('/api/selfservicevpn/client/rotate_token/' + CURRENT_EXPORT_UUID, {}, $(this), function (res) {
            if (res && res.status === 'ok') {
                showAlert('Subscription token rotated.', 'ok');
                openExportModal(CURRENT_EXPORT_UUID);
            }
        }, 'Failed to rotate token');
    });

    // --- Preset Lists Tab (Admin Catalog Browser) ---
    let ADMIN_LISTS = null;
    function loadAdminLists() {
        getApi('/api/selfservicevpn/service/lists', $('#btn-refresh-lists'), function (res) {
            if (!res || !res.lists) {
                $('#admin-lists-body').html('<tr><td colspan="5" class="text-muted">Preset list catalog unavailable (ensure selfservicevpn-daemon is installed).</td></tr>');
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
        const base = (ADMIN_LISTS.github_raw_base || 'https://raw.githubusercontent.com/hongkongkiwi/opnsense-selfservice-vpn/lists').replace(/\/$/, '');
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
            const polCls = it.default_policy === 'DIRECT' ? 'ssvpn-badge-ok' : (it.default_policy === 'REJECT' ? 'ssvpn-badge-err' : 'ssvpn-badge-warn');
            const tr = $('<tr>');
            tr.append('<td><strong>' + esc(it.name) + '</strong><br><small class="text-muted">' + esc(it.description) + '</small></td>');
            tr.append('<td><span class="ssvpn-badge ssvpn-badge-info">' + esc(it.category) + '</span></td>');
            tr.append('<td><span class="ssvpn-badge ' + polCls + '">' + esc(it.default_policy) + '</span></td>');
            tr.append('<td>' + (it.local_available ? (it.entry_count + ' entries') : '<span class="text-muted">GitHub Mirror</span>') + '</td>');
            const tdAct = $('<td>');
            const cpBtn = $('<button type="button" class="btn btn-xs btn-default">Copy Mirror URL</button>').on('click', function () {
                copyText(rawUrl, $(this));
            });
            tdAct.append(cpBtn);
            tr.append(tdAct);
            tbody.append(tr);
        });
    }

    $('a[href="#tab-lists"]').one('shown.bs.tab', loadAdminLists);
    $('#btn-refresh-lists').on('click', loadAdminLists);
    $('#admin-list-cat, #admin-list-fmt').on('change', renderAdminLists);
    $('#admin-list-q').on('input', renderAdminLists);

    // --- General Settings, Keygens & Service Actions ---
    $('#btn-save-general').on('click', function () {
        const btn = $(this).prop('disabled', true);
        saveFormToEndpoint('/api/selfservicevpn/general/set', 'frm_general_settings', function () {
            applyMeshTabVisibility($('#general\\.mesh_enabled').is(':checked'));
            postApi('/api/selfservicevpn/service/reconfigure', {}, btn, function () {
                loadDashboardStats();
                reloadGrid('#grid-clients');
                showAlert('General settings saved and services reconfigured.', 'ok');
            }, 'Settings saved, but reconfigure failed');
        }, function () {
            btn.prop('disabled', false);
            showAlert('Validation error — check highlighted fields.', 'err');
        });
    });

    $('#btn-reconfigure').SimpleActionButton({
        onAction: function () {
            loadDashboardStats();
            reloadGrid('#grid-clients');
            reloadGrid('#grid-exitnodes');
            showAlert('Services reloaded and configurations synchronized.', 'ok');
        }
    });

    $('#btn-check-exits').on('click', function () {
        postApi('/api/selfservicevpn/exit_node/check_all', {}, $(this), function () {
            reloadGrid('#grid-exitnodes');
            reloadGrid('#grid-clients');
            loadDashboardStats();
            showAlert('Exit node health probes completed.', 'ok');
        }, 'Exit node health check failed');
    });

    $('#btn-import-live').on('click', function () {
        if (!confirm('Import existing Xray, Hysteria2, and AmneziaWG settings from /usr/local/etc into Self-Service VPN config?')) return;
        postApi('/api/selfservicevpn/service/import_live', {}, $(this), function (res) {
            mapDataToFormUI(data_get_map).done(function () {
                applyMeshTabVisibility($('#general\\.mesh_enabled').is(':checked'));
            });
            reloadGrid('#grid-clients');
            loadDashboardStats();
            showAlert((res && res.message) ? res.message : 'Imported live router configs into OPNsense config.xml.', 'ok');
        }, 'Live config import failed');
    });

    $('#btn-gen-reality').on('click', function () {
        getApi('/api/selfservicevpn/general/generate_reality_keypair', $(this), function (res) {
            if (res && res.status === 'ok') {
                $('#general\\.xray_reality_private_key').val(res.private_key);
                $('#general\\.xray_reality_public_key').val(res.public_key);
                $('#general\\.xray_reality_short_ids').val(res.short_id);
                showAlert('Generated Reality X25519 keypair and Short ID. Click "Save & Apply" to activate.', 'info');
            }
        }, 'Failed to generate Reality keypair');
    });

    $('#btn-gen-awg').on('click', function () {
        getApi('/api/selfservicevpn/general/generate_keypair', $(this), function (res) {
            if (res && res.status === 'ok') {
                $('#general\\.awg_private_key').val(res.private_key);
                $('#general\\.awg_public_key').val(res.public_key);
                showAlert('Generated AmneziaWG server keypair. Click "Save & Apply" to activate.', 'info');
            }
        }, 'Failed to generate AWG keypair');
    });

    $('#btn-rand-awg').on('click', function () {
        getApi('/api/selfservicevpn/general/randomize_awg_obfs', $(this), function (res) {
            if (res && res.status === 'ok') {
                ['awg_jc', 'awg_jmin', 'awg_jmax', 'awg_s1', 'awg_s2', 'awg_h1', 'awg_h2', 'awg_h3', 'awg_h4'].forEach(function (k) {
                    if (typeof res[k] !== 'undefined') $('#general\\.' + k).val(res[k]);
                });
                showAlert('Randomized AmneziaWG anti-DPI parameters. Click "Save & Apply" to activate.', 'info');
            }
        }, 'Failed to randomize AWG parameters');
    });

    $('#btn-gen-salamander').on('click', function () {
        getApi('/api/selfservicevpn/general/generate_salamander', $(this), function (res) {
            if (res && res.status === 'ok' && res.password) {
                $('#general\\.hysteria_obfs_password').val(res.password);
                showAlert('Generated Hysteria2 Salamander password. Click "Save & Apply" to activate.', 'info');
            }
        }, 'Failed to generate Salamander password');
    });

    $('#btn-bootstrap-cores').on('click', function () {
        if (!confirm('Install or update Xray-core, Hysteria2, and AmneziaWG binaries on this OPNsense router? Existing configs will NOT be overwritten.')) return;
        postApi('/api/selfservicevpn/service/bootstrap_cores', {}, $(this), function (res) {
            loadDashboardStats();
            if (res && res.status === 'ok') {
                showAlert('Core binaries synced — Xray: ' + (res.xray || 'ok') + ', Hysteria2: ' + (res.hysteria || 'ok') + ', AmneziaWG: ' + (res.amneziawg || 'ok'), 'ok');
            } else {
                showAlert((res && res.message) ? res.message : 'Core bootstrap completed.', 'info');
            }
        }, 'Core binary bootstrap failed');
    });

    function runAudit($btn) {
        getApi('/api/selfservicevpn/service/audit', $btn, function (res) {
            const box = $('#audit-results-box').empty().show();
            if (!res || !res.checks) {
                box.html('<div class="alert alert-warning">Audit unavailable (ensure selfservicevpn-daemon is installed).</div>');
                return;
            }
            const s = res.summary || {};
            let html = '<div class="panel panel-default"><div class="panel-heading"><strong>Censorship &amp; Core Audit</strong> — ' +
                '<span class="ssvpn-badge ssvpn-badge-ok">' + (s.pass || 0) + ' Pass</span> ' +
                '<span class="ssvpn-badge ssvpn-badge-warn">' + (s.warn || 0) + ' Warn</span> ' +
                '<span class="ssvpn-badge ssvpn-badge-err">' + (s.fail || 0) + ' Fail</span></div><div class="panel-body"><ul style="margin-bottom:0;">';
            res.checks.forEach(function (c) {
                const cls = c.status === 'pass' ? 'ssvpn-badge-ok' : (c.status === 'warn' ? 'ssvpn-badge-warn' : 'ssvpn-badge-err');
                html += '<li style="margin-bottom:4px;"><span class="ssvpn-badge ' + cls + '">' + esc(c.status.toUpperCase()) + '</span> <strong>' +
                    esc(c.title) + '</strong> — ' + esc(c.detail) + '</li>';
            });
            html += '</ul></div></div>';
            box.html(html);
        }, 'Failed to run censorship audit');
    }

    $('#btn-run-audit').on('click', function () { runAudit($(this)); });

    $('#btn-test-reality').on('click', function () {
        const btn = $(this);
        const box = $('#audit-results-box');
        btn.prop('disabled', true);
        box.html('<div class="text-muted"><i class="fa fa-spinner fa-spin"></i> Probing Reality target over TLS 1.3 + HTTP/2...</div>');
        ajaxGet('/api/selfservicevpn/service/test_reality', {}, function (res) {
            btn.prop('disabled', false);
            if (res && res.ok) {
                box.html('<div class="alert alert-success" style="margin:0;"><strong>Reality target OK:</strong> '
                    + escHtml(res.dest || '') + ' (HTTP ' + escHtml(res.http_code || '')
                    + ' / v' + escHtml(res.http_version || '')
                    + ', connect ' + escHtml(String(res.connect_ms || 0))
                    + 'ms, TLS ' + escHtml(String(res.tls_ms || 0)) + 'ms)</div>');
            } else {
                box.html('<div class="alert alert-warning" style="margin:0;"><strong>Reality target probe failed:</strong> '
                    + escHtml((res && res.error) ? res.error : 'Unknown error') + '</div>');
            }
        });
    });

    $('#btn-test-notify').on('click', function () {
        const btn = $(this);
        const box = $('#audit-results-box');
        btn.prop('disabled', true);
        box.html('<div class="text-muted"><i class="fa fa-spinner fa-spin"></i> Sending test notification...</div>');
        ajaxCall('/api/selfservicevpn/service/test_notify', {}, function (res) {
            btn.prop('disabled', false);
            if (res && res.status === 'ok') {
                box.html('<div class="alert alert-success" style="margin:0;"><strong>Notification sent:</strong> '
                    + escHtml(res.message || 'OK') + '</div>');
            } else {
                box.html('<div class="alert alert-danger" style="margin:0;"><strong>Notification failed:</strong> '
                    + escHtml((res && res.message) ? res.message : 'Check Webhook / Telegram settings') + '</div>');
            }
        });
    });

    // --- First-Run Onboarding Banner ---
    function checkOnboarding() {
        if (sessionStorage.getItem('ssvpn_onb_dismissed') === '1') return;
        const pub = ($('#general\\.public_host').val() || '').trim();
        const rpub = ($('#general\\.xray_reality_public_key').val() || '').trim();
        const awgpub = ($('#general\\.awg_public_key').val() || '').trim();
        const missing = [];
        if (!pub) missing.push('Public Host');
        if (!rpub) missing.push('Reality Keypair');
        if (!awgpub) missing.push('AmneziaWG Keypair');
        if (missing.length) {
            $('#ssvpn-onboarding-text').text('Missing: ' + missing.join(', ') + '.');
            $('#ssvpn-onboarding').show();
        } else {
            $('#ssvpn-onboarding').hide();
        }
    }
    setTimeout(checkOnboarding, 900);
    $('#btn-onb-dismiss').on('click', function () {
        sessionStorage.setItem('ssvpn_onb_dismissed', '1');
        $('#ssvpn-onboarding').hide();
    });
    $('.ssvpn-goto-settings').on('click', function () {
        $('a[href="#tab-general"]').tab('show');
    });
    $('#btn-onb-bootstrap').on('click', function () {
        $('#btn-bootstrap-cores').trigger('click');
    });

    // --- Per-Core Service Controls ---
    $(document).on('click', '.ssvpn-core-ctl', function () {
        const btn = $(this);
        const core = btn.data('core');
        const action = btn.data('action');
        postApi('/api/selfservicevpn/service/core', { core: core, action: action }, btn, function (res) {
            loadDashboardStats();
            if (res && res.status === 'ok') {
                showAlert('Service ' + core + ' ' + action + ' complete.', 'ok');
            } else {
                showAlert((res && res.message) ? res.message : ('Failed to ' + action + ' ' + core), 'err');
            }
        }, 'Core service action failed');
    });

    // --- Live Logs (inline in Status tab) ---
    let logsTimer = null;
    function loadLogs() {
        const src = $('#logs-source').val() || 'all';
        const lines = $('#logs-lines').val() || '120';
        getApi('/api/selfservicevpn/service/logs?source=' + encodeURIComponent(src) + '&lines=' + encodeURIComponent(lines), $('#btn-logs-refresh'), function (res) {
            const clean = ((res && res.text) ? res.text : '(no log output)').replace(/\x1b\[[0-9;]*[A-Za-z]/g, '');
            $('#logs-output').val(clean);
        }, 'Failed to load logs');
    }
    loadLogs();
    $('a[href="#tab-status"]').on('hidden.bs.tab', function () {
        if (logsTimer) { clearInterval(logsTimer); logsTimer = null; }
        $('#logs-auto-refresh').prop('checked', false);
    });
    $('#btn-logs-refresh, #logs-source, #logs-lines').on('click change', function (e) {
        if (e.type === 'click' && this.tagName === 'SELECT') return;
        loadLogs();
    });
    $('#logs-auto-refresh').on('change', function () {
        if (logsTimer) { clearInterval(logsTimer); logsTimer = null; }
        if ($(this).is(':checked')) {
            logsTimer = setInterval(loadLogs, 5000);
        }
    });

    // --- Exit Node Health Detail Modal ---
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
            ['Last Checked', row.checked_at ? new Date(Number(row.checked_at) * 1000).toLocaleString() : '-'],
            ['Last Error', row.last_error || 'None']
        ];
        const html = '<table class="table table-condensed" style="margin:0;">' +
            rows.map(function (kv) { return '<tr><th style="width:40%;">' + esc(kv[0]) + '</th><td class="ssvpn-code">' + esc(String(kv[1])) + '</td></tr>'; }).join('') +
            '</table>';
        $('#exit-health-body').html(html);
        $('#exitHealthModal').modal('show');
    }
    $('#btn-exit-health-probe').on('click', function () {
        if (!currentHealthExitUuid) return;
        postApi('/api/selfservicevpn/exit_node/test/' + currentHealthExitUuid, {}, $(this), function (res) {
            reloadGrid('#grid-exitnodes');
            loadDashboardStats();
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

    // --- Portal User Rotate Token ---
    $('#btn-user-rotate-token').on('click', function () {
        const uuid = $('#userSubModal').data('user-uuid');
        if (!uuid) return;
        if (!confirm('Rotate this user\'s All-Devices subscription token? Existing apps using the old link will stop updating.')) return;
        postApi('/api/selfservicevpn/user/rotate_token/' + uuid, {}, $(this), function (res) {
            if (res && res.status === 'ok') {
                const url = res.sub_url || res.sub_path || '';
                $('#user-sub-url').val(url);
                renderQr('#qr-user-sub', url);
                showAlert('User subscription token rotated.', 'ok');
            }
        }, 'Failed to rotate user token');
    });

    // --- Clients Bulk Actions ---
    $('.ssvpn-bulk-btn').on('click', function () {
        const op = $(this).data('op');
        const sel = $('#grid-clients').bootgrid('getSelectedRows') || [];
        if (!sel.length) {
            showAlert('Select one or more clients first.', 'warn');
            return;
        }
        if (op === 'reset_usage' && !confirm('Reset traffic usage for ' + sel.length + ' selected client(s)?')) return;
        postApi('/api/selfservicevpn/client/bulk', { op: op, uuids: sel }, $(this), function (res) {
            reloadGrid('#grid-clients');
            loadDashboardStats();
            showAlert('Bulk ' + op + ' applied to ' + ((res && res.count) || 0) + ' client(s).', 'ok');
        }, 'Bulk action failed');
    });

    // --- Export / Import Plugin Config JSON ---
    $('#btn-export-plugin-cfg').on('click', function () {
        getApi('/api/selfservicevpn/service/export_config', $(this), function (res) {
            if (res && res.snapshot) {
                downloadText('os-selfservicevpn-backup.json', JSON.stringify(res.snapshot, null, 2));
                showAlert('Plugin config snapshot exported.', 'ok');
            }
        }, 'Failed to export config snapshot');
    });
    $('#input-import-plugin-cfg').on('change', function () {
        const file = this.files && this.files[0];
        if (!file) return;
        const reader = new FileReader();
        reader.onload = function (ev) {
            postApi('/api/selfservicevpn/service/import_config', { snapshot: String(ev.target.result || '') }, null, function (res) {
                if (res && res.status === 'ok') {
                    showAlert(res.message || 'Config imported.', 'ok');
                    mapDataToFormUI({ 'frm_general_settings': '/api/selfservicevpn/general/get' });
                } else {
                    showAlert((res && res.message) || 'Import failed.', 'err');
                }
            }, 'Failed to import config snapshot');
        };
        reader.readAsText(file);
        this.value = '';
    });
});
</script>

<div id="ssvpn-alerts" aria-live="polite"></div>

<div class="ssvpn-header">
    <div class="ssvpn-header-title">
        <h3>{{ lang._('Self-Service VPN') }} <span class="ssvpn-badge ssvpn-badge-info">os-selfservicevpn</span></h3>
        <p>{{ lang._('Unified control plane for VLESS+Reality, Hysteria2, AmneziaWG, Residential Exit Nodes & Smart Subscriptions') }}</p>
    </div>
    <div class="ssvpn-header-actions">
        <label class="ssvpn-adv-toggle" title="Show advanced tabs, obfuscation, mesh, backup & routing options">
            <input type="checkbox" id="toggle-advanced-mode"> {{ lang._('Advanced') }}
        </label>
        <button id="btn-refresh-stats" type="button" class="btn btn-sm btn-default">
            <i class="fa fa-refresh"></i> {{ lang._('Refresh') }}
        </button>
        <button id="btn-reconfigure"
                type="button"
                class="btn btn-sm btn-primary"
                data-endpoint="/api/selfservicevpn/service/reconfigure"
                data-label="{{ lang._('Apply & Reload Services') }}"
                data-error-title="{{ lang._('Error reconfiguring Self-Service VPN') }}">
        </button>
    </div>
</div>

<ul class="nav nav-tabs" data-tabs="tabs" id="maintabs">
    <li class="active"><a data-toggle="tab" href="#tab-status"><i class="fa fa-heartbeat"></i> {{ lang._('Status') }}</a></li>
    <li><a data-toggle="tab" href="#tab-clients"><i class="fa fa-users"></i> {{ lang._('Clients') }}</a></li>
    <li><a data-toggle="tab" href="#tab-exitnodes"><i class="fa fa-globe"></i> {{ lang._('Exit Nodes') }}</a></li>
    <li class="ssvpn-mesh-only"><a data-toggle="tab" href="#tab-mesh"><i class="fa fa-share-alt"></i> {{ lang._('Mesh Network') }}</a></li>
    <li class="ssvpn-advanced-only"><a data-toggle="tab" href="#tab-backups"><i class="fa fa-cloud"></i> {{ lang._('Backup Servers') }}</a></li>
    <li><a data-toggle="tab" href="#tab-users"><i class="fa fa-user-circle"></i> {{ lang._('Portal Users') }}</a></li>
    <li class="ssvpn-advanced-only"><a data-toggle="tab" href="#tab-lists"><i class="fa fa-list-alt"></i> {{ lang._('Preset Rule Lists') }}</a></li>
    <li><a data-toggle="tab" href="#tab-general"><i class="fa fa-cogs"></i> {{ lang._('Settings') }}</a></li>
</ul>

<div class="tab-content content-box">
    <!-- Status & Diagnostics Tab -->
    <div id="tab-status" class="tab-pane fade in active">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div id="ssvpn-onboarding" class="alert alert-warning" style="display:none; margin-bottom:12px;">
                    <div style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;">
                        <div>
                            <strong><i class="fa fa-rocket"></i> First-Run Setup Checklist:</strong>
                            <span id="ssvpn-onboarding-text">Complete basic setup to start serving VPN clients.</span>
                        </div>
                        <div style="display:flex;gap:6px;flex-wrap:wrap;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-goto-settings"><i class="fa fa-cogs"></i> Open Settings</button>
                            <button type="button" class="btn btn-xs btn-success" id="btn-onb-bootstrap"><i class="fa fa-cube"></i> Install Cores</button>
                            <button type="button" class="btn btn-xs btn-default" id="btn-onb-dismiss" aria-label="Dismiss">&times;</button>
                        </div>
                    </div>
                </div>

                <div class="ssvpn-card-grid" style="margin-bottom: 16px;">
                    <div class="ssvpn-stat-card">
                        <h5>VLESS + Reality (Xray)</h5>
                        <div class="ssvpn-stat-val" id="stat-xray"><span class="ssvpn-badge ssvpn-badge-warn">...</span></div>
                        <div class="ssvpn-stat-sub">TCP/443 &amp; non-443 fallback</div>
                        <div style="margin-top:6px;display:flex;gap:4px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="xray" data-action="start" title="Start Xray"><i class="fa fa-play"></i></button>
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="xray" data-action="restart" title="Restart Xray"><i class="fa fa-refresh"></i></button>
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="xray" data-action="stop" title="Stop Xray"><i class="fa fa-stop"></i></button>
                        </div>
                    </div>
                    <div class="ssvpn-stat-card">
                        <h5>Hysteria2 (QUIC)</h5>
                        <div class="ssvpn-stat-val" id="stat-hysteria"><span class="ssvpn-badge ssvpn-badge-warn">...</span></div>
                        <div class="ssvpn-stat-sub">Salamander + UDP mport</div>
                        <div style="margin-top:6px;display:flex;gap:4px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="hysteria" data-action="start" title="Start Hysteria2"><i class="fa fa-play"></i></button>
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="hysteria" data-action="restart" title="Restart Hysteria2"><i class="fa fa-refresh"></i></button>
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="hysteria" data-action="stop" title="Stop Hysteria2"><i class="fa fa-stop"></i></button>
                        </div>
                    </div>
                    <div class="ssvpn-stat-card">
                        <h5>AmneziaWG (UDP)</h5>
                        <div class="ssvpn-stat-val" id="stat-awg"><span class="ssvpn-badge ssvpn-badge-warn">...</span></div>
                        <div class="ssvpn-stat-sub">Anti-DPI randomized headers</div>
                        <div style="margin-top:6px;display:flex;gap:4px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="awg" data-action="start" title="Start AmneziaWG"><i class="fa fa-play"></i></button>
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="awg" data-action="restart" title="Restart AmneziaWG"><i class="fa fa-refresh"></i></button>
                            <button type="button" class="btn btn-xs btn-default ssvpn-core-ctl" data-core="awg" data-action="stop" title="Stop AmneziaWG"><i class="fa fa-stop"></i></button>
                        </div>
                    </div>
                    <div class="ssvpn-stat-card">
                        <h5>Online Clients / Traffic</h5>
                        <div class="ssvpn-stat-val" id="stat-clients">-</div>
                        <div class="ssvpn-stat-sub">Quota &amp; expiry enforced</div>
                    </div>
                    <div class="ssvpn-stat-card">
                        <h5>Healthy Exit Nodes</h5>
                        <div class="ssvpn-stat-val" id="stat-exits">-</div>
                        <div class="ssvpn-stat-sub">Hysteresis &amp; 90% spillover</div>
                    </div>
                    <div class="ssvpn-stat-card">
                        <h5>Self-Service Portal</h5>
                        <div class="ssvpn-stat-val" id="stat-portal"><span class="ssvpn-badge ssvpn-badge-info">...</span></div>
                        <div class="ssvpn-stat-sub">Toggleable end-user UI</div>
                    </div>
                </div>

                <div class="panel panel-default" style="margin-bottom: 16px;">
                    <div class="panel-heading" style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;">
                        <strong><i class="fa fa-shield"></i> {{ lang._('Censorship Audit') }}</strong>
                        <div style="display:flex;gap:6px;flex-wrap:wrap;">
                            <button id="btn-test-reality" type="button" class="btn btn-xs btn-default">
                                <i class="fa fa-lock"></i> {{ lang._('Test Reality Target') }}
                            </button>
                            <button id="btn-test-notify" type="button" class="btn btn-xs btn-default">
                                <i class="fa fa-bell"></i> {{ lang._('Test Notification') }}
                            </button>
                            <button id="btn-run-audit" type="button" class="btn btn-xs btn-info">
                                <i class="fa fa-shield"></i> {{ lang._('Run Censorship Audit') }}
                            </button>
                        </div>
                    </div>
                    <div class="panel-body">
                        <div id="audit-results-box">
                            <span class="text-muted">Click <strong>Run Censorship Audit</strong> to verify obfuscation, fallback ports, QUIC blocking, and listener safety.</span>
                        </div>
                    </div>
                </div>

                <div class="panel panel-default" style="margin-bottom: 0;">
                    <div class="panel-heading" style="display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;">
                        <strong><i class="fa fa-file-text-o"></i> {{ lang._('Live Service Logs') }}</strong>
                        <div class="ssvpn-toolbar" style="margin:0;">
                            <select id="logs-source" class="form-control input-sm" style="width:auto;height:30px;padding:3px 8px;line-height:1.4;">
                                <option value="all">All Sources</option>
                                <option value="daemon">selfservicevpn-daemon</option>
                                <option value="xray">Xray-core</option>
                                <option value="hysteria">Hysteria2</option>
                            </select>
                            <select id="logs-lines" class="form-control input-sm" style="width:auto;height:30px;padding:3px 8px;line-height:1.4;">
                                <option value="80">80 lines</option>
                                <option value="120" selected>120 lines</option>
                                <option value="250">250 lines</option>
                                <option value="500">500 lines</option>
                            </select>
                            <button type="button" class="btn btn-xs btn-primary" id="btn-logs-refresh"><i class="fa fa-refresh"></i> Refresh</button>
                            <label style="margin:0 0 0 6px;font-weight:normal;font-size:12px;">
                                <input type="checkbox" id="logs-auto-refresh"> Auto (5s)
                            </label>
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#logs-output"><i class="fa fa-copy"></i> Copy</button>
                        </div>
                    </div>
                    <div class="panel-body" style="padding:10px;">
                        <textarea id="logs-output" class="form-control ssvpn-code" rows="14" readonly style="width:100%;max-width:100%;font-size:11.5px;white-space:pre;overflow-x:auto;resize:vertical;"></textarea>
                    </div>
                </div>
            </div>
        </div>
    </div>

    <!-- Clients Tab -->
    <div id="tab-clients" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="ssvpn-toolbar" style="margin-bottom:8px;">
                    <span class="ssvpn-toolbar-label">Bulk:</span>
                    <button type="button" class="btn btn-xs btn-default ssvpn-bulk-btn" data-op="enable"><i class="fa fa-check"></i> Enable Selected</button>
                    <button type="button" class="btn btn-xs btn-default ssvpn-bulk-btn" data-op="disable"><i class="fa fa-pause"></i> Disable Selected</button>
                    <button type="button" class="btn btn-xs btn-warning ssvpn-bulk-btn" data-op="reset_usage"><i class="fa fa-undo"></i> Reset Usage</button>
                </div>
                <table id="grid-clients" class="table table-condensed table-hover table-striped" data-editDialog="dialogClient">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                            <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                            <th data-column-id="name" data-type="string">{{ lang._('Client Name') }}</th>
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
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add Client"><span class="fa fa-plus"></span></button>
                                <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Clients"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
            </div>
        </div>
    </div>

    <!-- Exit Nodes Tab -->
    <div id="tab-exitnodes" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="ssvpn-toolbar">
                    <button id="btn-check-exits" type="button" class="btn btn-sm btn-info">
                        <i class="fa fa-heartbeat"></i> {{ lang._('Run Exit Node Health Check Now') }}
                    </button>
                    <span class="text-muted" style="font-size:12px;">Probes SOCKS5/HTTP upstreams with hysteresis and updates 90% spillover status.</span>
                </div>
                <table id="grid-exitnodes" class="table table-condensed table-hover table-striped" data-editDialog="dialogExitNode">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                            <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                            <th data-column-id="name" data-type="string">{{ lang._('Name') }}</th>
                            <th data-column-id="country_code" data-formatter="country">{{ lang._('Country / City') }}</th>
                            <th data-column-id="protocol" data-type="string" data-width="7em">{{ lang._('Proto') }}</th>
                            <th data-column-id="host" data-type="string">{{ lang._('Proxy Host') }}</th>
                            <th data-column-id="port" data-type="string" data-width="6em">{{ lang._('Port') }}</th>
                            <th data-column-id="max_connections" data-formatter="capacity" data-sortable="false">{{ lang._('Limits / Load') }}</th>
                            <th data-column-id="healthy" data-formatter="health" data-sortable="false">{{ lang._('Health') }}</th>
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

    <!-- Mesh Network Tab -->
    <div id="tab-mesh" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="alert alert-info" style="margin-bottom: 12px;">
                    <strong>{{ lang._('Residential Router Mesh:') }}</strong>
                    {{ lang._('Disabled by default to minimize exposure. Enable Mesh REST API under Server & Portal Settings when pairing or syncing with another OPNsense router.') }}
                </div>
                <div class="ssvpn-toolbar">
                    <button id="btn-mesh-invite" type="button" class="btn btn-sm btn-primary">
                        <i class="fa fa-ticket"></i> {{ lang._('1-Click Generate Mesh Invite') }}
                    </button>
                    <button id="btn-mesh-sync" type="button" class="btn btn-sm btn-info">
                        <i class="fa fa-refresh"></i> {{ lang._('Sync Mesh Peers Now') }}
                    </button>
                    <div class="input-group input-group-sm" style="max-width: 460px; flex: 1;">
                        <input id="mesh-join-token" type="text" class="form-control ssvpn-code" placeholder="Paste ssvpn-mesh://... invite token" aria-label="Mesh invite token">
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
                        <div class="ssvpn-qr-box" id="qr-mesh-invite"></div>
                        <div class="input-group input-group-sm">
                            <input id="mesh-invite-token" type="text" class="form-control ssvpn-code" readonly aria-label="Generated mesh invite token">
                            <span class="input-group-btn">
                                <button type="button" class="btn btn-default ssvpn-copy-btn" data-target="#mesh-invite-token">Copy</button>
                            </span>
                        </div>
                    </div>
                </div>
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

    <!-- Emergency Backup Servers Tab -->
    <div id="tab-backups" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="alert alert-info" style="margin-bottom: 12px;">
                    <strong>{{ lang._('Emergency Backup Cloudflare Servers:') }}</strong>
                    {{ lang._('Opt-in fallback tier strictly ordered after primary router nodes in Auto-Failover and excluded from Auto-Fastest.') }}
                </div>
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

    <!-- Portal Users Tab -->
    <div id="tab-users" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <table id="grid-users" class="table table-condensed table-hover table-striped" data-editDialog="dialogUser">
                    <thead>
                        <tr>
                            <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                            <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                            <th data-column-id="username" data-type="string">{{ lang._('Username') }}</th>
                            <th data-column-id="display_name" data-type="string">{{ lang._('Display Name') }}</th>
                            <th data-column-id="opnsense_user" data-type="string">{{ lang._('OPNsense Auth User') }}</th>
                            <th data-column-id="max_clients" data-type="string" data-width="8em">{{ lang._('Max Clients') }}</th>
                            <th data-column-id="quota_display" data-type="string" data-width="10em" data-sortable="false">{{ lang._('Traffic / Quota') }}</th>
                            <th data-column-id="allow_exit_nodes" data-type="string" data-formatter="boolean" data-width="8em">{{ lang._('Exit Nodes') }}</th>
                            <th data-column-id="commands" data-width="9em" data-formatter="userActions" data-sortable="false">{{ lang._('Actions') }}</th>
                        </tr>
                    </thead>
                    <tbody></tbody>
                    <tfoot>
                        <tr>
                            <td></td>
                            <td>
                                <button data-action="add" type="button" class="btn btn-xs btn-primary" aria-label="Add User"><span class="fa fa-plus"></span></button>
                                <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default" aria-label="Delete Selected Users"><span class="fa fa-trash-o"></span></button>
                            </td>
                        </tr>
                    </tfoot>
                </table>
            </div>
        </div>
    </div>

    <!-- Preset Rule Lists Tab -->
    <div id="tab-lists" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="ssvpn-toolbar">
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

    <!-- General Settings Tab -->
    <div id="tab-general" class="tab-pane fade">
        <div class="row" style="margin:0;">
            <div class="col-md-12" style="padding: 14px 15px;">
                <div class="ssvpn-toolbar">
                    <span class="ssvpn-toolbar-label">Setup</span>
                    <button id="btn-bootstrap-cores" type="button" class="btn btn-sm btn-success">
                        <i class="fa fa-cube"></i> {{ lang._('Install / Update Core Binaries') }}
                    </button>
                    <button id="btn-import-live" type="button" class="btn btn-sm btn-warning">
                        <i class="fa fa-download"></i> {{ lang._('Import Live Config (/usr/local/etc)') }}
                    </button>
                </div>
                <div class="ssvpn-toolbar">
                    <span class="ssvpn-toolbar-label">Key &amp; Anti-DPI Generators</span>
                    <button id="btn-gen-reality" type="button" class="btn btn-sm btn-default">
                        <i class="fa fa-key"></i> {{ lang._('Reality Keypair + ShortID') }}
                    </button>
                    <button id="btn-gen-salamander" type="button" class="btn btn-sm btn-default">
                        <i class="fa fa-lock"></i> {{ lang._('Salamander Password') }}
                    </button>
                    <button id="btn-gen-awg" type="button" class="btn btn-sm btn-default">
                        <i class="fa fa-key"></i> {{ lang._('AWG Server Keypair') }}
                    </button>
                    <button id="btn-rand-awg" type="button" class="btn btn-sm btn-default ssvpn-advanced-only">
                        <i class="fa fa-random"></i> {{ lang._('Randomize AWG Obfuscation') }}
                    </button>
                    <button id="btn-export-plugin-cfg" type="button" class="btn btn-sm btn-default ssvpn-advanced-only">
                        <i class="fa fa-upload"></i> {{ lang._('Export Config JSON') }}
                    </button>
                    <label class="btn btn-sm btn-default ssvpn-advanced-only" style="margin:0;">
                        <i class="fa fa-download"></i> {{ lang._('Import Config JSON') }}
                        <input id="input-import-plugin-cfg" type="file" accept=".json,application/json" style="display:none;">
                    </label>
                </div>
                {{ partial("layout_partials/base_form", ['fields': generalForm, 'id': 'frm_general_settings']) }}
                <div style="margin-top: 14px; padding-top: 12px; border-top: 1px solid rgba(128,128,128,0.2);">
                    <button id="btn-save-general" type="button" class="btn btn-primary">
                        <i class="fa fa-save"></i> {{ lang._('Save General Settings & Apply') }}
                    </button>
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
                        <input id="export-sub-url" type="text" class="form-control ssvpn-code" readonly>
                        <span class="input-group-btn">
                            <button type="button" id="btn-export-rotate" class="btn btn-default" title="Rotate Subscription Token">Rotate</button>
                            <button type="button" class="btn btn-primary ssvpn-copy-btn" data-target="#export-sub-url">Copy</button>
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
                        <div class="ssvpn-qr-box" id="qr-vless"></div>
                        <textarea id="export-vless-uri" class="form-control ssvpn-code" rows="3" readonly aria-label="VLESS URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-vless-uri" style="margin-top:6px;">Copy URI</button>
                    </div>
                    <div id="exp-vless-xhttp" class="tab-pane fade">
                        <textarea id="export-vless-xhttp-uri" class="form-control ssvpn-code" rows="3" readonly aria-label="VLESS XHTTP URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-vless-xhttp-uri" style="margin-top:6px;">Copy XHTTP URI</button>
                    </div>
                    <div id="exp-hysteria" class="tab-pane fade">
                        <div class="ssvpn-qr-box" id="qr-hysteria"></div>
                        <textarea id="export-hysteria-uri" class="form-control ssvpn-code" rows="3" readonly aria-label="Hysteria2 URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-hysteria-uri" style="margin-top:6px;">Copy URI</button>
                    </div>
                    <div id="exp-awg" class="tab-pane fade">
                        <div class="ssvpn-qr-box" id="qr-awg"></div>
                        <textarea id="export-awg-conf" class="form-control ssvpn-code" rows="10" readonly aria-label="AmneziaWG config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-awg-conf">Copy .conf</button>
                            <button type="button" class="btn btn-xs btn-primary ssvpn-dl-btn" data-target="#export-awg-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-wg-plain" class="tab-pane fade">
                        <textarea id="export-wg-plain-conf" class="form-control ssvpn-code" rows="10" readonly aria-label="Plain WireGuard config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-wg-plain-conf">Copy .conf</button>
                            <button type="button" class="btn btn-xs btn-primary ssvpn-dl-btn" data-target="#export-wg-plain-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-amnezia" class="tab-pane fade">
                        <div class="ssvpn-qr-box" id="qr-amnezia"></div>
                        <textarea id="export-amnezia-uri" class="form-control ssvpn-code" rows="4" readonly aria-label="AmneziaVPN URI"></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-amnezia-uri" style="margin-top:6px;">Copy vpn:// URI</button>
                    </div>
                    <div id="exp-clash" class="tab-pane fade">
                        <textarea id="export-clash-yaml" class="form-control ssvpn-code" rows="12" readonly aria-label="Clash YAML"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-clash-yaml">Copy Clash YAML</button>
                            <button type="button" class="btn btn-xs btn-primary ssvpn-dl-btn" data-target="#export-clash-yaml" data-ext="yaml">Download .yaml</button>
                        </div>
                    </div>
                    <div id="exp-singbox" class="tab-pane fade">
                        <textarea id="export-singbox-json" class="form-control ssvpn-code" rows="12" readonly aria-label="Sing-Box JSON"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-singbox-json">Copy Sing-Box JSON</button>
                            <button type="button" class="btn btn-xs btn-primary ssvpn-dl-btn" data-target="#export-singbox-json" data-ext="json">Download .json</button>
                        </div>
                    </div>
                    <div id="exp-surge" class="tab-pane fade">
                        <textarea id="export-surge-conf" class="form-control ssvpn-code" rows="12" readonly aria-label="Surge config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-surge-conf">Copy Surge Config</button>
                            <button type="button" class="btn btn-xs btn-primary ssvpn-dl-btn" data-target="#export-surge-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-qx" class="tab-pane fade">
                        <textarea id="export-qx-conf" class="form-control ssvpn-code" rows="12" readonly aria-label="Quantumult X config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-qx-conf">Copy Quantumult X Config</button>
                            <button type="button" class="btn btn-xs btn-primary ssvpn-dl-btn" data-target="#export-qx-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-loon" class="tab-pane fade">
                        <textarea id="export-loon-conf" class="form-control ssvpn-code" rows="12" readonly aria-label="Loon config"></textarea>
                        <div style="margin-top:6px;">
                            <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-loon-conf">Copy Loon Config</button>
                            <button type="button" class="btn btn-xs btn-primary ssvpn-dl-btn" data-target="#export-loon-conf" data-ext="conf">Download .conf</button>
                        </div>
                    </div>
                    <div id="exp-backups" class="tab-pane fade">
                        <textarea id="export-backup-uris" class="form-control ssvpn-code" rows="8" readonly aria-label="Backup URIs"></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-backup-uris" style="margin-top:6px;">Copy Backup URIs</button>
                    </div>
                </div>
            </div>
        </div>
    </div>
</div>

<!-- User All-Devices Subscription Modal -->
<div class="modal fade" id="userSubModal" tabindex="-1" role="dialog" aria-labelledby="user-sub-title">
    <div class="modal-dialog modal-sm" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <button type="button" class="close" data-dismiss="modal" aria-label="Close">&times;</button>
                <h4 class="modal-title" id="user-sub-title">User Subscription</h4>
            </div>
            <div class="modal-body">
                <div class="ssvpn-qr-box" id="qr-user-sub"></div>
                <div class="input-group input-group-sm">
                    <input id="user-sub-url" type="text" class="form-control ssvpn-code" readonly aria-label="User subscription URL">
                    <span class="input-group-btn">
                        <button type="button" class="btn btn-default" id="btn-user-rotate-token" title="Rotate User Subscription Token">Rotate</button>
                        <button type="button" class="btn btn-primary ssvpn-copy-btn" data-target="#user-sub-url">Copy</button>
                    </span>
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

{{ partial("layout_partials/base_dialog", ['fields': formDialogClient, 'id': 'dialogClient', 'label': lang._('Edit VPN Client')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogExitNode, 'id': 'dialogExitNode', 'label': lang._('Edit Upstream Exit Node')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogMeshPeer, 'id': 'dialogMeshPeer', 'label': lang._('Edit Inbound Mesh Peer')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogBackupServer, 'id': 'dialogBackupServer', 'label': lang._('Edit Emergency Backup Server')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogUser, 'id': 'dialogUser', 'label': lang._('Edit Portal User')]) }}
