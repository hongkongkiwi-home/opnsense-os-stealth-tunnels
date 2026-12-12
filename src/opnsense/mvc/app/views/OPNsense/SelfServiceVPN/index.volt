{#
 # OPNsense Self-Service VPN — 3x-ui style Unified Admin Dashboard
 # Supports: VLESS+Reality (Xray), Hysteria2, AmneziaWG + Upstream Residential Exit Nodes & Failover
 #}
<style>
    .ssvpn-card-grid { display: flex; flex-wrap: wrap; gap: 12px; margin-bottom: 16px; }
    .ssvpn-stat-card {
        flex: 1 1 180px; background: #fff; border: 1px solid #ddd; border-radius: 4px;
        padding: 12px 14px; box-shadow: 0 1px 2px rgba(0,0,0,.04);
    }
    .ssvpn-stat-card h5 { margin: 0 0 6px; font-size: 12px; text-transform: uppercase; color: #777; }
    .ssvpn-stat-val { font-size: 20px; font-weight: 600; }
    .ssvpn-badge { display: inline-block; padding: 2px 7px; border-radius: 3px; font-size: 11px; font-weight: 600; margin-right: 3px; }
    .ssvpn-badge-ok { background: #dff0d8; color: #3c763d; }
    .ssvpn-badge-warn { background: #fcf8e3; color: #8a6d3b; }
    .ssvpn-badge-err { background: #f2dede; color: #a94442; }
    .ssvpn-badge-info { background: #d9edf7; color: #31708f; }
    .ssvpn-qr-box { text-align: center; padding: 12px; background: #fff; border: 1px solid #eee; border-radius: 4px; margin-bottom: 10px; }
    .ssvpn-code { font-family: monospace; font-size: 12px; word-break: break-all; }
    .ssvpn-pbar { background: #e9ecef; border-radius: 3px; height: 6px; width: 100%; overflow: hidden; margin-top: 3px; }
    .ssvpn-pbar-fill { background: #337ab7; height: 100%; }
    .ssvpn-pbar-fill.warn { background: #f0ad4e; }
    .ssvpn-pbar-fill.err { background: #d9534f; }
</style>

<script>
$(document).ready(function () {
    function fmtBytes(b) {
        b = Number(b || 0);
        if (b < 1024) return b + ' B';
        if (b < 1048576) return (b / 1024).toFixed(1) + ' KB';
        if (b < 1073741824) return (b / 1048576).toFixed(1) + ' MB';
        return (b / 1073741824).toFixed(2) + ' GB';
    }

    const data_get_map = { 'frm_general_settings': '/api/selfservicevpn/general/get' };
    mapDataToFormUI(data_get_map).done(function () {
        formatTokenizersUI();
        $('.selectpicker').selectpicker('refresh');
    });

    function loadDashboardStats() {
        ajaxGet('/api/selfservicevpn/service/stats', {}, function (data) {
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
                $('#stat-clients').html(data.online_clients + ' / ' + (data.total_clients || 0) + ' <small style="font-size:12px;color:#777;">(' + fmtBytes(totBytes) + ')</small>');
            }
        });
    }
    loadDashboardStats();

    // Clients Grid (3x-ui unified view)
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
                    if (row.effective_mode === 'block') {
                        return '<span class="ssvpn-badge ssvpn-badge-err">' + $('<div>').text(lbl).html() + '</span>';
                    }
                    if (row.failed_over === '1') {
                        return '<span class="ssvpn-badge ssvpn-badge-warn">Failover: ' + $('<div>').text(lbl).html() + '</span>';
                    }
                    if (row.effective_mode === 'exit_node') {
                        return '<span class="ssvpn-badge ssvpn-badge-ok">' + $('<div>').text(lbl).html() + '</span>';
                    }
                    return '<span class="ssvpn-badge ssvpn-badge-info">' + $('<div>').text(lbl).html() + '</span>';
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
                        html += ' / ' + quotaGb + ' GB<div class="ssvpn-pbar"><div class="ssvpn-pbar-fill ' + cls + '" style="width:' + pct + '%"></div></div>';
                    }
                    return html;
                },
                clientActions: function (column, row) {
                    return '<button type="button" class="btn btn-xs btn-primary command-export" data-row-id="' + row.uuid + '" title="QR / Config Export"><i class="fa fa-qrcode"></i></button> ' +
                           '<button type="button" class="btn btn-xs btn-default command-reset-usage" data-row-id="' + row.uuid + '" title="Reset Traffic Counter"><i class="fa fa-refresh"></i></button> ' +
                           '<button type="button" class="btn btn-xs btn-default command-rotate-token" data-row-id="' + row.uuid + '" title="Rotate Subscription Token"><i class="fa fa-key"></i></button> ' +
                           '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '"><span class="fa fa-pencil"></span></button> ' +
                           '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '"><span class="fa fa-trash-o"></span></button>';
                }
            }
        }
    });

    gridClients.on('loaded.rs.jquery.bootgrid', function () {
        gridClients.find('.command-export').off('click').on('click', function () {
            openExportModal($(this).data('row-id'));
        });
        gridClients.find('.command-reset-usage').off('click').on('click', function () {
            const uuid = $(this).data('row-id');
            if (!confirm('Reset traffic usage counter for this client?')) { return; }
            ajaxCall('/api/selfservicevpn/client/reset_usage/' + uuid, {}, function () {
                $('#grid-clients').bootgrid('reload');
                loadDashboardStats();
            });
        });
        gridClients.find('.command-rotate-token').off('click').on('click', function () {
            const uuid = $(this).data('row-id');
            if (!confirm('Rotate subscription token? Existing /sub/ links for this client will stop working.')) { return; }
            ajaxCall('/api/selfservicevpn/client/rotate_token/' + uuid, {}, function (res) {
                if (res && res.status === 'ok') {
                    alert('Subscription token rotated.');
                }
            });
        });
    });

    // Exit Nodes Grid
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
                    return $('<div>').text(flag + ' ' + label + ' ').html() + fam;
                },
                capacity: function (column, row) {
                    const maxC = Number(row.max_connections || 0);
                    const curC = Number(row.active_connections || 0);
                    const maxB = Number(row.max_bandwidth_mbps || 0);
                    const parts = [];
                    if (maxC > 0) { parts.push(curC + '/' + maxC + ' conn'); }
                    if (maxB > 0) { parts.push(maxB + ' Mbps'); }
                    if (!parts.length) { return '<span class="text-muted">Unlimited</span>'; }
                    const badge = row.congested === '1' ? ' <span class="ssvpn-badge ssvpn-badge-warn">Congested</span>' : '';
                    return $('<div>').text(parts.join(' · ')).html() + badge;
                },
                health: function (column, row) {
                    if (row.healthy === '1') {
                        const ms = row.latency_ms ? ' (' + row.latency_ms + 'ms)' : '';
                        const ips = [row.exit_ip_v4, row.exit_ip_v6].filter(Boolean).join(' / ') || (row.exit_ip || '');
                        const cls = row.congested === '1' ? 'ssvpn-badge-warn' : 'ssvpn-badge-ok';
                        const txt = row.congested === '1' ? 'Congested' : 'Healthy';
                        return '<span class="ssvpn-badge ' + cls + '" title="' + $('<div>').text(ips).html() + '">' + txt + ms + '</span>';
                    }
                    if (row.healthy === '0') {
                        return '<span class="ssvpn-badge ssvpn-badge-err" title="' + $('<div>').text(row.last_error || '').html() + '">Down</span>';
                    }
                    return '<span class="ssvpn-badge ssvpn-badge-warn">Unchecked</span>';
                },
                exitActions: function (column, row) {
                    return '<button type="button" class="btn btn-xs btn-info command-test-exit" data-row-id="' + row.uuid + '" title="Test Exit Node Now"><i class="fa fa-bolt"></i></button> ' +
                           '<button type="button" class="btn btn-xs btn-default command-edit" data-row-id="' + row.uuid + '"><span class="fa fa-pencil"></span></button> ' +
                           '<button type="button" class="btn btn-xs btn-default command-delete" data-row-id="' + row.uuid + '"><span class="fa fa-trash-o"></span></button>';
                }
            }
        }
    });

    gridExitNodes.on('loaded.rs.jquery.bootgrid', function () {
        gridExitNodes.find('.command-test-exit').off('click').on('click', function () {
            const btn = $(this).prop('disabled', true);
            const uuid = btn.data('row-id');
            ajaxCall('/api/selfservicevpn/exit_node/test/' + uuid, {}, function (res) {
                btn.prop('disabled', false);
                $('#grid-exitnodes').bootgrid('reload');
                loadDashboardStats();
                if (res && res.result) {
                    const r = res.result;
                    alert(r.healthy ? ('Healthy! Exit IP: ' + (r.exit_ip || 'n/a') + ' (' + (r.latency_ms || 0) + ' ms)') : ('Failed: ' + (r.error || 'unreachable')));
                }
            });
        });
    });

    // Users Grid
    $('#grid-users').UIBootgrid({
        search: '/api/selfservicevpn/user/search',
        get: '/api/selfservicevpn/user/get/',
        set: '/api/selfservicevpn/user/set/',
        add: '/api/selfservicevpn/user/add/',
        del: '/api/selfservicevpn/user/del/',
        toggle: '/api/selfservicevpn/user/toggle/'
    });

    // Mesh Peers Grid (Inbound Authorized Routers)
    $('#grid-meshpeers').UIBootgrid({
        search: '/api/selfservicevpn/mesh/search',
        get: '/api/selfservicevpn/mesh/get/',
        set: '/api/selfservicevpn/mesh/set/',
        add: '/api/selfservicevpn/mesh/add/',
        del: '/api/selfservicevpn/mesh/del/',
        toggle: '/api/selfservicevpn/mesh/toggle/'
    });

    // Emergency Backup Servers Grid (Cloudflare / Fallback Tier)
    $('#grid-backups').UIBootgrid({
        search: '/api/selfservicevpn/backup_server/search',
        get: '/api/selfservicevpn/backup_server/get/',
        set: '/api/selfservicevpn/backup_server/set/',
        add: '/api/selfservicevpn/backup_server/add/',
        del: '/api/selfservicevpn/backup_server/del/',
        toggle: '/api/selfservicevpn/backup_server/toggle/'
    });

    $('#btn-mesh-invite').on('click', function () {
        const btn = $(this).prop('disabled', true);
        ajaxCall('/api/selfservicevpn/mesh/create_invite', {}, function (res) {
            btn.prop('disabled', false);
            if (res && res.status === 'ok' && res.token) {
                $('#mesh-invite-box').show();
                $('#mesh-invite-token').val(res.token);
                renderQr('#qr-mesh-invite', res.token);
            } else {
                alert((res && res.message) ? res.message : 'Failed to generate mesh invite (check Portal Public URL and Mesh Settings)');
            }
        });
    });

    $('#btn-mesh-join').on('click', function () {
        const token = ($('#mesh-join-token').val() || '').trim();
        if (!token) { alert('Paste an ssvpn-mesh:// invite token first.'); return; }
        const btn = $(this).prop('disabled', true);
        ajaxCall('/api/selfservicevpn/mesh/join', { token: token }, function (res) {
            btn.prop('disabled', false);
            if (res && res.status === 'ok') {
                $('#mesh-join-token').val('');
                $('#grid-exitnodes').bootgrid('reload');
                $('#grid-meshpeers').bootgrid('reload');
                loadDashboardStats();
                alert('Paired remote mesh router: ' + (res.name || res.peer_id || 'OK'));
            } else {
                alert((res && res.message) ? res.message : 'Failed to pair remote mesh router');
            }
        });
    });

    $('#btn-mesh-sync').on('click', function () {
        const btn = $(this).prop('disabled', true);
        ajaxCall('/api/selfservicevpn/mesh/sync', {}, function (res) {
            btn.prop('disabled', false);
            $('#grid-exitnodes').bootgrid('reload');
            loadDashboardStats();
            if (res && res.status === 'ok') {
                alert('Mesh sync complete.');
            } else {
                alert((res && res.message) ? res.message : 'Mesh sync finished');
            }
        });
    });

    // Export Modal (QR + URIs + .conf + Amnezia vpn:// + Clash YAML)
    function renderQr(containerId, text) {
        const el = $(containerId).empty();
        if (!text) {
            el.html('<span class="text-muted">Not enabled for this client</span>');
            return;
        }
        if (typeof $.fn.qrcode === 'function') {
            el.qrcode({ text: text, width: 200, height: 200 });
        } else {
            el.html('<span class="text-muted">QR library unavailable — copy URI below</span>');
        }
    }

    function openExportModal(uuid) {
        ajaxGet('/api/selfservicevpn/client/export/' + uuid, {}, function (data) {
            if (!data || data.status !== 'ok') { return; }
            $('#export-modal-title').text('Export Config: ' + (data.name || uuid));
            $('#export-vless-uri').val(data.vless_uri || '');
            $('#export-hysteria-uri').val(data.hysteria2_uri || '');
            $('#export-awg-conf').val(data.awg_conf || '');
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
            $('#exportClientModal').modal('show');
        });
    }

    $('.ssvpn-copy-btn').on('click', function () {
        const target = $($(this).data('target'));
        if (target.length && target.val()) {
            navigator.clipboard.writeText(target.val());
        }
    });

    // Save General + Reconfigure
    $('#btn-save-general').on('click', function () {
        saveFormToEndpoint('/api/selfservicevpn/general/set', 'frm_general_settings', function () {
            ajaxCall('/api/selfservicevpn/service/reconfigure', {}, function () {
                loadDashboardStats();
                $('#grid-clients').bootgrid('reload');
            });
        });
    });

    $('#btn-reconfigure').SimpleActionButton({
        onAction: function () {
            loadDashboardStats();
            $('#grid-clients').bootgrid('reload');
            $('#grid-exitnodes').bootgrid('reload');
        }
    });

    $('#btn-check-exits').on('click', function () {
        const btn = $(this).prop('disabled', true);
        ajaxCall('/api/selfservicevpn/exit_node/check_all', {}, function () {
            btn.prop('disabled', false);
            $('#grid-exitnodes').bootgrid('reload');
            $('#grid-clients').bootgrid('reload');
            loadDashboardStats();
        });
    });

    $('#btn-import-live').on('click', function () {
        if (!confirm('Import existing Xray, Hysteria2, and AmneziaWG settings from /usr/local/etc into Self-Service VPN config?')) {
            return;
        }
        const btn = $(this).prop('disabled', true);
        ajaxCall('/api/selfservicevpn/service/import_live', {}, function () {
            btn.prop('disabled', false);
            mapDataToFormUI(data_get_map);
            $('#grid-clients').bootgrid('reload');
            loadDashboardStats();
        });
    });

    $('#btn-gen-reality').on('click', function () {
        ajaxGet('/api/selfservicevpn/general/generate_reality_keypair', {}, function (res) {
            if (res && res.status === 'ok') {
                $('#general\\.xray_reality_private_key').val(res.private_key);
                $('#general\\.xray_reality_public_key').val(res.public_key);
                $('#general\\.xray_reality_short_ids').val(res.short_id);
            }
        });
    });

    $('#btn-gen-awg').on('click', function () {
        ajaxGet('/api/selfservicevpn/general/generate_keypair', {}, function (res) {
            if (res && res.status === 'ok') {
                $('#general\\.awg_private_key').val(res.private_key);
                $('#general\\.awg_public_key').val(res.public_key);
            }
        });
    });

    $('#btn-rand-awg').on('click', function () {
        ajaxGet('/api/selfservicevpn/general/randomize_awg_obfs', {}, function (res) {
            if (res && res.status === 'ok') {
                ['awg_jc', 'awg_jmin', 'awg_jmax', 'awg_s1', 'awg_s2', 'awg_h1', 'awg_h2', 'awg_h3', 'awg_h4'].forEach(function (k) {
                    if (typeof res[k] !== 'undefined') { $('#general\\.' + k).val(res[k]); }
                });
            }
        });
    });

    $('#btn-gen-salamander').on('click', function () {
        ajaxGet('/api/selfservicevpn/general/generate_salamander', {}, function (res) {
            if (res && res.status === 'ok' && res.password) {
                $('#general\\.hysteria_obfs_password').val(res.password);
            }
        });
    });

    $('#btn-bootstrap-cores').on('click', function () {
        if (!confirm('Install or update Xray-core, Hysteria2, and AmneziaWG binaries on this OPNsense router? Existing configs will NOT be overwritten.')) {
            return;
        }
        const btn = $(this).prop('disabled', true);
        ajaxCall('/api/selfservicevpn/service/bootstrap_cores', {}, function (res) {
            btn.prop('disabled', false);
            loadDashboardStats();
            alert('Core Bootstrap result: ' + JSON.stringify(res));
        });
    });

    $('#btn-run-audit').on('click', function () {
        const btn = $(this).prop('disabled', true);
        ajaxGet('/api/selfservicevpn/service/audit', {}, function (res) {
            btn.prop('disabled', false);
            const box = $('#audit-results-box').empty().show();
            if (!res || !res.checks) {
                box.html('<div class="alert alert-warning">Audit unavailable (ensure selfservicevpn-daemon is installed).</div>');
                return;
            }
            const s = res.summary || {};
            let html = '<div class="panel panel-default"><div class="panel-heading"><strong>GFW 2026 Anti-Censorship &amp; Core Audit</strong> — ' +
                '<span class="ssvpn-badge ssvpn-badge-ok">' + (s.pass || 0) + ' Pass</span> ' +
                '<span class="ssvpn-badge ssvpn-badge-warn">' + (s.warn || 0) + ' Warn</span> ' +
                '<span class="ssvpn-badge ssvpn-badge-err">' + (s.fail || 0) + ' Fail</span></div><div class="panel-body"><ul style="margin-bottom:0;">';
            res.checks.forEach(function (c) {
                const cls = c.status === 'pass' ? 'ssvpn-badge-ok' : (c.status === 'warn' ? 'ssvpn-badge-warn' : 'ssvpn-badge-err');
                html += '<li style="margin-bottom:4px;"><span class="ssvpn-badge ' + cls + '">' + c.status.toUpperCase() + '</span> <strong>' +
                    $('<div>').text(c.title).html() + '</strong> — ' + $('<div>').text(c.detail).html() + '</li>';
            });
            html += '</ul></div></div>';
            box.html(html);
        });
    });
});
</script>

<div class="ssvpn-card-grid">
    <div class="ssvpn-stat-card">
        <h5>VLESS + Reality (Xray)</h5>
        <div class="ssvpn-stat-val" id="stat-xray"><span class="ssvpn-badge ssvpn-badge-warn">...</span></div>
    </div>
    <div class="ssvpn-stat-card">
        <h5>Hysteria2 (UDP)</h5>
        <div class="ssvpn-stat-val" id="stat-hysteria"><span class="ssvpn-badge ssvpn-badge-warn">...</span></div>
    </div>
    <div class="ssvpn-stat-card">
        <h5>AmneziaWG (UDP)</h5>
        <div class="ssvpn-stat-val" id="stat-awg"><span class="ssvpn-badge ssvpn-badge-warn">...</span></div>
    </div>
    <div class="ssvpn-stat-card">
        <h5>Online Clients / Traffic</h5>
        <div class="ssvpn-stat-val" id="stat-clients">-</div>
    </div>
    <div class="ssvpn-stat-card">
        <h5>Healthy Exit Nodes</h5>
        <div class="ssvpn-stat-val" id="stat-exits">-</div>
    </div>
    <div class="ssvpn-stat-card">
        <h5>Self-Service Portal</h5>
        <div class="ssvpn-stat-val" id="stat-portal"><span class="ssvpn-badge ssvpn-badge-info">...</span></div>
    </div>
</div>

<ul class="nav nav-tabs" data-tabs="tabs" id="maintabs">
    <li class="active"><a data-toggle="tab" href="#tab-clients"><i class="fa fa-users"></i> {{ lang._('Clients') }}</a></li>
    <li><a data-toggle="tab" href="#tab-exitnodes"><i class="fa fa-globe"></i> {{ lang._('Exit Nodes (Residential)') }}</a></li>
    <li><a data-toggle="tab" href="#tab-mesh"><i class="fa fa-share-alt"></i> {{ lang._('Mesh Network') }}</a></li>
    <li><a data-toggle="tab" href="#tab-backups"><i class="fa fa-cloud"></i> {{ lang._('Emergency Backup Servers') }}</a></li>
    <li><a data-toggle="tab" href="#tab-users"><i class="fa fa-user-circle"></i> {{ lang._('Portal Users') }}</a></li>
    <li><a data-toggle="tab" href="#tab-general"><i class="fa fa-cogs"></i> {{ lang._('Server & Portal Settings') }}</a></li>
</ul>

<div class="tab-content content-box">
    <!-- Clients Tab -->
    <div id="tab-clients" class="tab-pane fade in active">
        <div class="col-md-12" style="padding: 12px 15px;">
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
                        <th data-column-id="commands" data-width="12em" data-formatter="clientActions" data-sortable="false">{{ lang._('Actions') }}</th>
                    </tr>
                </thead>
                <tbody></tbody>
                <tfoot>
                    <tr>
                        <td></td>
                        <td>
                            <button data-action="add" type="button" class="btn btn-xs btn-primary"><span class="fa fa-plus"></span></button>
                            <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default"><span class="fa fa-trash-o"></span></button>
                        </td>
                    </tr>
                </tfoot>
            </table>
        </div>
    </div>

    <!-- Exit Nodes Tab -->
    <div id="tab-exitnodes" class="tab-pane fade">
        <div class="col-md-12" style="padding: 12px 15px;">
            <div style="margin-bottom: 10px;">
                <button id="btn-check-exits" type="button" class="btn btn-sm btn-info">
                    <i class="fa fa-heartbeat"></i> {{ lang._('Run Exit Node Health Check Now') }}
                </button>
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
                            <button data-action="add" type="button" class="btn btn-xs btn-primary"><span class="fa fa-plus"></span></button>
                            <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default"><span class="fa fa-trash-o"></span></button>
                        </td>
                    </tr>
                </tfoot>
            </table>
        </div>
    </div>

    <!-- Mesh Network Tab -->
    <div id="tab-mesh" class="tab-pane fade">
        <div class="col-md-12" style="padding: 12px 15px;">
            <div class="alert alert-info" style="margin-bottom: 12px;">
                <strong>{{ lang._('Residential Router Mesh:') }}</strong>
                {{ lang._('Disabled by default to minimize exposure. Enable Mesh REST API under Server & Portal Settings when pairing or syncing with another OPNsense router.') }}
            </div>
            <div style="margin-bottom: 12px; display: flex; gap: 8px; flex-wrap: wrap; align-items: center;">
                <button id="btn-mesh-invite" type="button" class="btn btn-sm btn-primary">
                    <i class="fa fa-ticket"></i> {{ lang._('1-Click Generate Mesh Invite') }}
                </button>
                <button id="btn-mesh-sync" type="button" class="btn btn-sm btn-info">
                    <i class="fa fa-refresh"></i> {{ lang._('Sync Mesh Peers Now') }}
                </button>
                <div class="input-group input-group-sm" style="max-width: 460px;">
                    <input id="mesh-join-token" type="text" class="form-control ssvpn-code" placeholder="Paste ssvpn-mesh://... invite token">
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
                        <input id="mesh-invite-token" type="text" class="form-control ssvpn-code" readonly>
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
                        <th data-column-id="commands" data-width="7em" data-formatter="commands" data-sortable="false">{{ lang._('Actions') }}</th>
                    </tr>
                </thead>
                <tbody></tbody>
                <tfoot>
                    <tr>
                        <td></td>
                        <td>
                            <button data-action="add" type="button" class="btn btn-xs btn-primary"><span class="fa fa-plus"></span></button>
                            <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default"><span class="fa fa-trash-o"></span></button>
                        </td>
                    </tr>
                </tfoot>
            </table>
        </div>
    </div>

    <!-- Emergency Backup Servers Tab -->
    <div id="tab-backups" class="tab-pane fade">
        <div class="col-md-12" style="padding: 12px 15px;">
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
                        <th data-column-id="commands" data-width="7em" data-formatter="commands" data-sortable="false">{{ lang._('Actions') }}</th>
                    </tr>
                </thead>
                <tbody></tbody>
                <tfoot>
                    <tr>
                        <td></td>
                        <td>
                            <button data-action="add" type="button" class="btn btn-xs btn-primary"><span class="fa fa-plus"></span></button>
                            <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default"><span class="fa fa-trash-o"></span></button>
                        </td>
                    </tr>
                </tfoot>
            </table>
        </div>
    </div>

    <!-- Portal Users Tab -->
    <div id="tab-users" class="tab-pane fade">
        <div class="col-md-12" style="padding: 12px 15px;">
            <table id="grid-users" class="table table-condensed table-hover table-striped" data-editDialog="dialogUser">
                <thead>
                    <tr>
                        <th data-column-id="uuid" data-type="string" data-identifier="true" data-visible="false">ID</th>
                        <th data-column-id="enabled" data-width="6em" data-type="string" data-formatter="rowtoggle">{{ lang._('Enabled') }}</th>
                        <th data-column-id="username" data-type="string">{{ lang._('Username') }}</th>
                        <th data-column-id="display_name" data-type="string">{{ lang._('Display Name') }}</th>
                        <th data-column-id="opnsense_user" data-type="string">{{ lang._('OPNsense Auth User') }}</th>
                        <th data-column-id="max_clients" data-type="string" data-width="8em">{{ lang._('Max Clients') }}</th>
                        <th data-column-id="allow_exit_nodes" data-type="string" data-formatter="boolean" data-width="8em">{{ lang._('Exit Nodes') }}</th>
                        <th data-column-id="commands" data-width="7em" data-formatter="commands" data-sortable="false">{{ lang._('Actions') }}</th>
                    </tr>
                </thead>
                <tbody></tbody>
                <tfoot>
                    <tr>
                        <td></td>
                        <td>
                            <button data-action="add" type="button" class="btn btn-xs btn-primary"><span class="fa fa-plus"></span></button>
                            <button data-action="deleteSelected" type="button" class="btn btn-xs btn-default"><span class="fa fa-trash-o"></span></button>
                        </td>
                    </tr>
                </tfoot>
            </table>
        </div>
    </div>

    <!-- General Settings Tab -->
    <div id="tab-general" class="tab-pane fade">
        <div class="col-md-12" style="padding: 12px 15px;">
            <div style="margin-bottom: 12px; display: flex; gap: 8px; flex-wrap: wrap;">
                <button id="btn-bootstrap-cores" type="button" class="btn btn-sm btn-success">
                    <i class="fa fa-cube"></i> {{ lang._('Install / Update Core Binaries (Xray, Hysteria2, AWG)') }}
                </button>
                <button id="btn-import-live" type="button" class="btn btn-sm btn-warning">
                    <i class="fa fa-download"></i> {{ lang._('1-Click Import Live Router Config (/usr/local/etc)') }}
                </button>
                <button id="btn-run-audit" type="button" class="btn btn-sm btn-info">
                    <i class="fa fa-shield"></i> {{ lang._('Run GFW 2026 Anti-DPI Audit') }}
                </button>
                <button id="btn-gen-reality" type="button" class="btn btn-sm btn-default">
                    <i class="fa fa-key"></i> {{ lang._('Generate Reality Keypair + ShortID') }}
                </button>
                <button id="btn-gen-salamander" type="button" class="btn btn-sm btn-default">
                    <i class="fa fa-lock"></i> {{ lang._('Generate Salamander Password') }}
                </button>
                <button id="btn-gen-awg" type="button" class="btn btn-sm btn-default">
                    <i class="fa fa-key"></i> {{ lang._('Generate AWG Server Keypair') }}
                </button>
                <button id="btn-rand-awg" type="button" class="btn btn-sm btn-default">
                    <i class="fa fa-random"></i> {{ lang._('Randomize AWG Anti-DPI Obfuscation') }}
                </button>
            </div>
            <div id="audit-results-box" style="display:none; margin-bottom:12px;"></div>
            {{ partial("layout_partials/base_form", ['fields': generalForm, 'id': 'frm_general_settings']) }}
            <div style="margin-top: 12px;">
                <button id="btn-save-general" type="button" class="btn btn-primary">
                    <i class="fa fa-save"></i> {{ lang._('Save & Apply') }}
                </button>
            </div>
        </div>
    </div>
</div>

<div class="col-md-12" style="margin-top: 12px;">
    <button id="btn-reconfigure"
            type="button"
            class="btn btn-primary"
            data-endpoint="/api/selfservicevpn/service/reconfigure"
            data-label="{{ lang._('Apply Changes & Reload VPN Services') }}"
            data-error-title="{{ lang._('Error reconfiguring Self-Service VPN') }}">
    </button>
</div>

<!-- Export QR / Config Modal -->
<div class="modal fade" id="exportClientModal" tabindex="-1" role="dialog">
    <div class="modal-dialog modal-lg" role="document">
        <div class="modal-content">
            <div class="modal-header">
                <button type="button" class="close" data-dismiss="modal">&times;</button>
                <h4 class="modal-title" id="export-modal-title">Export Client Config</h4>
            </div>
            <div class="modal-body">
                <div style="margin-bottom: 10px;">
                    <label style="font-size:12px;">Smart Subscription URL (auto-detects Shadowrocket / Clash / Mihomo / Sing-Box / Hiddify / Karing / Surge / Quantumult X / Loon / V2RayN)</label>
                    <div class="input-group input-group-sm">
                        <input id="export-sub-url" type="text" class="form-control ssvpn-code" readonly>
                        <span class="input-group-btn">
                            <button type="button" class="btn btn-default ssvpn-copy-btn" data-target="#export-sub-url">Copy</button>
                        </span>
                    </div>
                </div>
                <ul class="nav nav-tabs">
                    <li class="active"><a data-toggle="tab" href="#exp-vless">VLESS + Reality</a></li>
                    <li><a data-toggle="tab" href="#exp-hysteria">Hysteria2</a></li>
                    <li><a data-toggle="tab" href="#exp-awg">AmneziaWG (.conf)</a></li>
                    <li><a data-toggle="tab" href="#exp-amnezia">AmneziaVPN (vpn://)</a></li>
                    <li><a data-toggle="tab" href="#exp-clash">Clash / Mihomo YAML</a></li>
                    <li><a data-toggle="tab" href="#exp-singbox">Sing-Box JSON</a></li>
                    <li><a data-toggle="tab" href="#exp-surge">Surge</a></li>
                    <li><a data-toggle="tab" href="#exp-qx">Quantumult X</a></li>
                    <li><a data-toggle="tab" href="#exp-loon">Loon</a></li>
                    <li><a data-toggle="tab" href="#exp-backups">Backup URIs</a></li>
                </ul>
                <div class="tab-content" style="padding-top: 12px;">
                    <div id="exp-vless" class="tab-pane fade in active">
                        <div class="ssvpn-qr-box" id="qr-vless"></div>
                        <textarea id="export-vless-uri" class="form-control ssvpn-code" rows="3" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-vless-uri" style="margin-top:6px;">Copy URI</button>
                    </div>
                    <div id="exp-hysteria" class="tab-pane fade">
                        <div class="ssvpn-qr-box" id="qr-hysteria"></div>
                        <textarea id="export-hysteria-uri" class="form-control ssvpn-code" rows="3" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-hysteria-uri" style="margin-top:6px;">Copy URI</button>
                    </div>
                    <div id="exp-awg" class="tab-pane fade">
                        <div class="ssvpn-qr-box" id="qr-awg"></div>
                        <textarea id="export-awg-conf" class="form-control ssvpn-code" rows="10" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-awg-conf" style="margin-top:6px;">Copy .conf</button>
                    </div>
                    <div id="exp-amnezia" class="tab-pane fade">
                        <div class="ssvpn-qr-box" id="qr-amnezia"></div>
                        <textarea id="export-amnezia-uri" class="form-control ssvpn-code" rows="4" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-amnezia-uri" style="margin-top:6px;">Copy vpn:// URI</button>
                    </div>
                    <div id="exp-clash" class="tab-pane fade">
                        <textarea id="export-clash-yaml" class="form-control ssvpn-code" rows="12" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-clash-yaml" style="margin-top:6px;">Copy Clash YAML</button>
                    </div>
                    <div id="exp-singbox" class="tab-pane fade">
                        <textarea id="export-singbox-json" class="form-control ssvpn-code" rows="12" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-singbox-json" style="margin-top:6px;">Copy Sing-Box JSON</button>
                    </div>
                    <div id="exp-surge" class="tab-pane fade">
                        <textarea id="export-surge-conf" class="form-control ssvpn-code" rows="12" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-surge-conf" style="margin-top:6px;">Copy Surge Config</button>
                    </div>
                    <div id="exp-qx" class="tab-pane fade">
                        <textarea id="export-qx-conf" class="form-control ssvpn-code" rows="12" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-qx-conf" style="margin-top:6px;">Copy Quantumult X Config</button>
                    </div>
                    <div id="exp-loon" class="tab-pane fade">
                        <textarea id="export-loon-conf" class="form-control ssvpn-code" rows="12" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-loon-conf" style="margin-top:6px;">Copy Loon Config</button>
                    </div>
                    <div id="exp-backups" class="tab-pane fade">
                        <textarea id="export-backup-uris" class="form-control ssvpn-code" rows="8" readonly></textarea>
                        <button type="button" class="btn btn-xs btn-default ssvpn-copy-btn" data-target="#export-backup-uris" style="margin-top:6px;">Copy Backup URIs</button>
                    </div>
                </div>
            </div>
        </div>
    </div>
</div>

{{ partial("layout_partials/base_dialog", ['fields': formDialogClient, 'id': 'dialogClient', 'label': lang._('Edit VPN Client')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogExitNode, 'id': 'dialogExitNode', 'label': lang._('Edit Upstream Exit Node')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogMeshPeer, 'id': 'dialogMeshPeer', 'label': lang._('Edit Inbound Mesh Peer')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogBackupServer, 'id': 'dialogBackupServer', 'label': lang._('Edit Emergency Backup Server')]) }}
{{ partial("layout_partials/base_dialog", ['fields': formDialogUser, 'id': 'dialogUser', 'label': lang._('Edit Portal User')]) }}
