<?php
declare(strict_types=1);

require_once __DIR__ . '/../src/opnsense/mvc/app/library/OPNsense/StealthTunnels/ExitNodeResolver.php';
require_once __DIR__ . '/../src/opnsense/mvc/app/library/OPNsense/StealthTunnels/ConfigExporter.php';
require_once __DIR__ . '/../src/opnsense/mvc/app/library/OPNsense/StealthTunnels/ProxyCheapSync.php';

use OPNsense\StealthTunnels\ConfigExporter;
use OPNsense\StealthTunnels\ExitNodeResolver;
use OPNsense\StealthTunnels\ProxyCheapSync;

function assertTrue(bool $cond, string $msg): void
{
    if (!$cond) {
        fwrite(STDERR, "FAIL: {$msg}\n");
        exit(1);
    }
}

// 1. Test ExitNodeResolver failover chain + cycle protection + kill-switch
$exitNodes = [
    'en-us' => ['enabled' => '1', 'name' => 'US Res', 'tag' => 'us-res', 'country_code' => 'US', 'fallback_exit_node' => 'en-uk', 'allow_self_service' => '1'],
    'en-uk' => ['enabled' => '1', 'name' => 'UK Res', 'tag' => 'uk-res', 'country_code' => 'GB', 'fallback_exit_node' => 'en-us', 'allow_self_service' => '1'], // intentional cycle
];
$client = ['exit_node' => 'en-us', 'fallback_exit_node' => '', 'exit_failover_override' => 'inherit'];

$health = [
    'en-us' => ['healthy' => true],
    'en-uk' => ['healthy' => true],
];
$r1 = ExitNodeResolver::resolveForClient($client, $exitNodes, $health, 'fallback_then_direct');
assertTrue($r1['outbound_tag'] === 'exit-us-res' && $r1['failed_over'] === false, 'primary healthy route');

$health['en-us']['healthy'] = false;
$r2 = ExitNodeResolver::resolveForClient($client, $exitNodes, $health, 'fallback_then_direct');
assertTrue($r2['outbound_tag'] === 'exit-uk-res' && $r2['failed_over'] === true, 'failover to secondary');

$health['en-uk']['healthy'] = false;
$r3 = ExitNodeResolver::resolveForClient($client, $exitNodes, $health, 'fallback_then_block');
assertTrue($r3['mode'] === 'block' && $r3['outbound_tag'] === 'block', 'kill-switch block when all down');

$r4 = ExitNodeResolver::resolveForClient($client, $exitNodes, $health, 'fallback_then_direct');
assertTrue($r4['mode'] === 'direct' && $r4['failed_over'] === true, 'fallback to direct when all down');

// 2. Test user permission check
$user = ['allow_exit_nodes' => '1', 'allowed_exit_nodes' => 'en-uk'];
assertTrue(ExitNodeResolver::userCanUseExitNode($user, 'en-uk', $exitNodes) === true, 'allowed exit node');
assertTrue(ExitNodeResolver::userCanUseExitNode($user, 'en-us', $exitNodes) === false, 'disallowed exit node');
assertTrue(ExitNodeResolver::userCanUseExitNode($user, '', $exitNodes) === true, 'direct always allowed');

// 3. Test ConfigExporter URIs + AmneziaVPN vpn:// qCompress roundtrip + Clash YAML
$general = [
    'public_host' => 'home.starship.nexus',
    'xray_enabled' => '1', 'xray_port' => '443', 'xray_reality_sni' => 'www.cloudflare.com',
    'xray_reality_public_key' => 'PUBKEY_XRAY', 'xray_reality_short_ids' => 'a1b2c3d4', 'xray_fingerprint' => 'chrome',
    'hysteria_enabled' => '1', 'hysteria_port' => '8443', 'hysteria_obfs_password' => 'SALAMANDER',
    'awg_enabled' => '1', 'awg_port' => '443', 'awg_public_key' => 'AWG_SRV_PUB', 'awg_dns' => '1.1.1.1, 8.8.8.8', 'awg_mtu' => '1280',
    'awg_jc' => '4', 'awg_jmin' => '40', 'awg_jmax' => '70', 'awg_s1' => '0', 'awg_s2' => '0',
    'awg_h1' => '1', 'awg_h2' => '2', 'awg_h3' => '3', 'awg_h4' => '4',
];
$c = [
    'name' => 'alice-phone', 'enable_vless' => '1', 'enable_hysteria' => '1', 'enable_awg' => '1',
    'vless_uuid' => ConfigExporter::generateUuidV4(),
    'hysteria_username' => 'alice', 'hysteria_password' => 'pw123456',
    'awg_private_key' => 'ALICE_PRIV', 'awg_public_key' => 'ALICE_PUB', 'awg_preshared_key' => '', 'awg_address' => '10.66.66.2/32',
];
$bundle = ConfigExporter::exportClientBundle($general, $c, $exitNodes['en-us']);
assertTrue(str_starts_with((string)$bundle['vless_uri'], 'vless://'), 'vless uri generated');
assertTrue(str_starts_with((string)$bundle['hysteria2_uri'], 'hysteria2://alice:pw123456@home.starship.nexus:8443/?'), 'hysteria2 uri generated');
assertTrue(str_starts_with((string)$bundle['amnezia_vpn_uri'], 'vpn://'), 'amnezia vpn:// generated');

$decoded = ConfigExporter::decodeAmneziaVpnUri((string)$bundle['amnezia_vpn_uri']);
assertTrue(($decoded['defaultContainer'] ?? '') === 'amnezia-awg', 'amnezia vpn:// roundtrip');

$clash = ConfigExporter::buildClashSubscription($general, [['client' => $c, 'exit_node' => $exitNodes['en-us']]]);
assertTrue(str_contains($clash, 'type: vless') && str_contains($clash, 'type: hysteria2'), 'clash yaml contains vless and hysteria2');

$sb = ConfigExporter::buildSingboxSubscription($general, [['client' => $c, 'exit_node' => $exitNodes['en-us']]]);
$sbDecoded = json_decode($sb, true);
assertTrue(is_array($sbDecoded) && count($sbDecoded['outbounds'] ?? []) >= 4, 'sing-box json valid with outbounds');

$rk = ConfigExporter::generateRealityKeypair();
assertTrue(strlen($rk['private_key']) > 30 && strlen($rk['public_key']) > 30 && strlen($rk['short_id']) === 16, 'reality keypair + short_id generated');

// 6. Test Emergency Backup Cloudflare Servers & Multi-Client Subscriptions (Surge / QX / Loon)
$backups = [
    [
        'enabled' => '1',
        'name' => 'CF-Second',
        'provider_type' => 'trojan_ws',
        'address' => 'cf2.example.com',
        'port' => '443',
        'host' => 'cf2.example.com',
        'path' => '/trojan',
        'tls' => '1',
        'uuid' => 'trojan-pass',
        'fingerprint' => 'chrome',
        'alpn' => 'http/1.1',
        'priority' => '200',
    ],
    [
        'enabled' => '1',
        'name' => 'CF-First',
        'provider_type' => 'cloudflare_ws',
        'address' => 'cf1.example.com',
        'port' => '443',
        'host' => 'cf1.example.com',
        'path' => '/ws',
        'tls' => '1',
        'uuid' => 'aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee',
        'fingerprint' => 'chrome',
        'alpn' => 'http/1.1',
        'priority' => '100',
    ],
    [
        'enabled' => '0',
        'name' => 'CF-Disabled',
        'provider_type' => 'cloudflare_ws',
        'address' => 'cf0.example.com',
        'port' => '443',
        'uuid' => 'bbbbbbbb-bbbb-4ccc-8ddd-eeeeeeeeeeee',
        'priority' => '10',
    ],
];
$sortedBackups = ConfigExporter::sortBackupServers($backups);
assertTrue(count($sortedBackups) === 2 && $sortedBackups[0]['name'] === 'CF-First' && $sortedBackups[1]['name'] === 'CF-Second', 'sortBackupServers filters disabled & sorts by priority');

$bundleWithBackups = ConfigExporter::exportClientBundle($general, $c, $exitNodes['en-us'], $backups);
assertTrue(count($bundleWithBackups['backup_uris']) === 2, 'exportClientBundle includes 2 backup URIs');

$clashWithBackups = ConfigExporter::buildClashSubscription($general, [['client' => $c, 'exit_node' => $exitNodes['en-us']]], $backups);
$posPrimary = strpos($clashWithBackups, 'alice-phone-VLESS');
$posBackup = strpos($clashWithBackups, 'CF-First [Emergency Backup]');
assertTrue($posPrimary !== false && $posBackup !== false && $posPrimary < $posBackup, 'Clash places primary nodes before emergency backup servers');
assertTrue(str_contains($clashWithBackups, 'Emergency-Backup'), 'Clash includes Emergency-Backup group');

$sbWithBackups = ConfigExporter::buildSingboxSubscription($general, [['client' => $c, 'exit_node' => $exitNodes['en-us']]], $backups);
assertTrue(str_contains($sbWithBackups, '"Emergency-Backup"') && str_contains($sbWithBackups, 'CF-First [Emergency Backup]'), 'Sing-Box includes Emergency-Backup group and backup outbound');

$surge = ConfigExporter::buildSurgeSubscription($general, [['client' => $c, 'exit_node' => $exitNodes['en-us']]], $backups);
assertTrue(str_contains($surge, 'Stealth-Tunnels = select') && str_contains($surge, 'Auto-Fastest = url-test') && str_contains($surge, 'Emergency-Backup = fallback'), 'Surge has select/url-test/fallback groups');

$qx = ConfigExporter::buildQuantumultXSubscription($general, [['client' => $c, 'exit_node' => $exitNodes['en-us']]], $backups);
assertTrue(str_contains($qx, 'vless=') && str_contains($qx, 'trojan='), 'Quantumult X exports VLESS & Trojan lines');

$loon = ConfigExporter::buildLoonSubscription($general, [['client' => $c, 'exit_node' => $exitNodes['en-us']]], $backups);
assertTrue(str_contains($loon, 'VLESS,') && str_contains($loon, 'Trojan,'), 'Loon exports VLESS & Trojan lines');

// 4. Test IPv4-only safe default vs Dual-Stack IPv6 + RFC 3986 bracketing
assertTrue(str_contains((string)$bundle['awg_conf'], "AllowedIPs = 0.0.0.0/0\n") && !str_contains((string)$bundle['awg_conf'], '::/0'), 'ipv4-only default omits ::/0');
$genV6 = array_merge($general, ['ipv6_enabled' => '1', 'public_host' => '2001:db8::1']);
$cV6 = array_merge($c, ['awg_address_v6' => 'fd66:66:66::2/128']);
$bV6 = ConfigExporter::exportClientBundle($genV6, $cV6, $exitNodes['en-us']);
assertTrue(str_contains((string)$bV6['vless_uri'], '@[2001:db8::1]:443?'), 'vless brackets raw ipv6');
assertTrue(str_contains((string)$bV6['hysteria2_uri'], '@[2001:db8::1]:8443/?'), 'hysteria2 brackets raw ipv6');
assertTrue(str_contains((string)$bV6['awg_conf'], 'Address = 10.66.66.2/32, fd66:66:66::2/128'), 'awg dual-stack address');
assertTrue(str_contains((string)$bV6['awg_conf'], 'AllowedIPs = 0.0.0.0/0, ::/0'), 'awg dual-stack allowedips');
assertTrue(str_contains((string)$bV6['awg_conf'], 'Endpoint = [2001:db8::1]:443'), 'awg brackets raw ipv6 endpoint');

// 5. Test GFW 2026 anti-censorship features (non-443 fallback, mport, CN-whitelist + Auto-Failover, AWG obfs randomizer, exit-node DNS)
$genGfw = array_merge($general, [
    'xray_fallback_port' => '2053',
    'hysteria_port_hopping' => '20000-50000',
    'sub_routing_profile' => 'cn_whitelist',
    'sub_block_quic' => '1',
    'awg_exit_bridge_enabled' => '1',
]);
$cExit = array_merge($c, ['exit_node' => 'en-us']);
$bGfw = ConfigExporter::exportClientBundle($genGfw, $cExit, $exitNodes['en-us']);
assertTrue(str_contains((string)$bGfw['hysteria2_uri'], 'mport=20000-50000'), 'hysteria2 uri includes mport');
assertTrue(str_contains((string)$bGfw['awg_conf'], "DNS = 10.66.66.1\n"), 'awg exit-node client uses router gateway DNS');

$clashGfw = ConfigExporter::buildClashSubscription($genGfw, [['client' => $cExit, 'exit_node' => $exitNodes['en-us']]]);
assertTrue(str_contains($clashGfw, 'Auto-Failover') && str_contains($clashGfw, 'GEOSITE,CN,DIRECT') && str_contains($clashGfw, 'DST-PORT,443)),REJECT') && str_contains($clashGfw, 'port: 2053'), 'clash gfw 2026 rules + fallback port');

$sbGfw = ConfigExporter::buildSingboxSubscription($genGfw, [['client' => $cExit, 'exit_node' => $exitNodes['en-us']]]);
assertTrue(str_contains($sbGfw, 'Auto-Failover') && str_contains($sbGfw, 'geosite-cn') && str_contains($sbGfw, '"protocol": "quic"') && str_contains($sbGfw, '20000:50000'), 'sing-box gfw 2026 rules + mport');

$obfs = ConfigExporter::generateAwgObfuscation();
assertTrue(((int)$obfs['awg_s1'] + 56) !== (int)$obfs['awg_s2'], 'awg obfs S1+56 != S2');
assertTrue(count(array_unique([$obfs['awg_h1'], $obfs['awg_h2'], $obfs['awg_h3'], $obfs['awg_h4']])) === 4, 'awg obfs H1..H4 distinct');

// 6. Test congested exit-node graceful spillover in PHP ExitNodeResolver
$healthCongested = [
    'en-us' => ['healthy' => true, 'congested' => true],
    'en-uk' => ['healthy' => true, 'congested' => false],
];
$exitNodesCap = $exitNodes;
$exitNodesCap['en-us']['overload_action'] = 'failover_next';
$rSpill = ExitNodeResolver::resolveForClient($client, $exitNodesCap, $healthCongested, 'fallback_then_direct');
assertTrue($rSpill['outbound_tag'] === 'exit-uk-res' && $rSpill['failed_over'] === true, 'php resolver spills over from congested primary');

// 7. Test OPNsense MVC API route resolution (case-sensitive + snake_case)
$voltPath = __DIR__ . '/../src/opnsense/mvc/app/views/OPNsense/StealthTunnels/index.volt';
$apiDir = __DIR__ . '/../src/opnsense/mvc/app/controllers/OPNsense/StealthTunnels/Api';
$volt = file_get_contents($voltPath);
assertTrue($volt !== false, 'read index.volt');
$apiFiles = scandir($apiDir);
assertTrue(is_array($apiFiles), 'scan Api controllers dir');
preg_match_all('#/api/stealthtunnels/([a-zA-Z0-9_]+)/([a-zA-Z0-9_]+)#', $volt, $matches, PREG_SET_ORDER);
assertTrue(count($matches) > 0, 'found api routes in index.volt');
foreach ($matches as $m) {
    $controllerSeg = $m[1];
    $actionSeg = $m[2];
    assertTrue(preg_match('/^[a-z0-9_]+$/', $controllerSeg) === 1, "controller segment is snake_case: {$controllerSeg}");
    assertTrue(preg_match('/^[a-z0-9_]+$/', $actionSeg) === 1, "action segment is snake_case: {$actionSeg}");
    $controllerFile = str_replace('_', '', ucwords($controllerSeg, '_')) . 'Controller.php';
    assertTrue(in_array($controllerFile, $apiFiles, true), "controller file matches exact case: {$controllerFile}");
    $actionMethod = lcfirst(str_replace('_', '', ucwords($actionSeg, '_'))) . 'Action';
    $controllerSrc = (string)file_get_contents($apiDir . '/' . $controllerFile);
    $inheritedGeneral = ($controllerFile === 'GeneralController.php' && in_array($actionMethod, ['getAction', 'setAction'], true));
    assertTrue(
        $inheritedGeneral || preg_match('/function\s+' . preg_quote($actionMethod, '/') . '\s*\(/', $controllerSrc) === 1,
        "action method exists: {$controllerFile}::{$actionMethod}"
    );
}

// 8. Test outboundTag parity and global protocol flags in ConfigExporter
assertTrue(ExitNodeResolver::outboundTag('us_east 1') === 'exit-us_east-1', 'outboundTag matches Rust sanitization');
assertTrue(ExitNodeResolver::outboundTag('---') === 'direct', 'outboundTag returns direct when empty');
$genOff = array_merge($general, ['xray_enabled' => '0', 'hysteria_enabled' => '0']);
$clashOff = ConfigExporter::buildClashSubscription($genOff, [['client' => $c, 'exit_node' => $exitNodes['en-us']]]);
assertTrue(!str_contains($clashOff, 'type: vless') && !str_contains($clashOff, 'type: hysteria2'), 'clash omits globally disabled protocols');
$sbOff = ConfigExporter::buildSingboxSubscription($genOff, [['client' => $c, 'exit_node' => $exitNodes['en-us']]]);
assertTrue(!str_contains($sbOff, '"type": "vless"') && !str_contains($sbOff, '"type": "hysteria2"'), 'sing-box omits globally disabled protocols');

// 9. Test P0/P1 additions: overload_action (block_new / throttle_only), plain WG, XHTTP URI, AWG I1, preset lists
$exitBlock = $exitNodes;
$exitBlock['en-us']['overload_action'] = 'block_new';
$healthCong = ['en-us' => ['healthy' => true, 'congested' => true], 'en-uk' => ['healthy' => true]];
$rBlock = ExitNodeResolver::resolveForClient($client, $exitBlock, $healthCong, 'fallback_then_direct');
assertTrue($rBlock['mode'] === 'block' && $rBlock['failed_over'] === true, 'overload_action block_new blocks when congested');

$exitThr = $exitNodes;
$exitThr['en-us']['overload_action'] = 'throttle_only';
$rThr = ExitNodeResolver::resolveForClient($client, $exitThr, $healthCong, 'fallback_then_direct');
assertTrue($rThr['outbound_tag'] === 'exit-us-res' && !empty($rThr['throttled']), 'overload_action throttle_only keeps route and marks throttled');

$genExt = array_merge($general, [
    'xray_xhttp_enabled' => '1',
    'xray_xhttp_path' => '/xhttp',
    'awg_i1' => '<b 0xc0ffee>',
    'sub_preset_lists' => 'openai,adblock',
]);
$wgPlain = ConfigExporter::buildWgPlainConf($genExt, $c);
assertTrue(str_contains($wgPlain, '[Interface]') && !str_contains($wgPlain, 'Jc =') && !str_contains($wgPlain, 'I1 ='), 'plain WG omits AWG headers');
$awgCps = ConfigExporter::buildAmneziaWgConf($genExt, $c);
assertTrue(str_contains($awgCps, 'I1 = <b 0xc0ffee>'), 'AWG conf emits I1');
$xhttpUri = ConfigExporter::buildVlessXhttpUri($genExt, $c);
assertTrue(str_contains($xhttpUri, 'type=xhttp') && str_contains($xhttpUri, 'path=%2Fxhttp'), 'VLESS XHTTP URI generated');
$clashPreset = ConfigExporter::buildClashSubscription($genExt, [['client' => $c, 'exit_node' => null]]);
assertTrue(str_contains($clashPreset, 'rule-providers:') && str_contains($clashPreset, 'RULE-SET,openai,Stealth-Tunnels') && str_contains($clashPreset, 'RULE-SET,adblock,REJECT'), 'clash attaches preset rule lists');
$sbPreset = ConfigExporter::buildSingboxSubscription($genExt, [['client' => $c, 'exit_node' => null]]);
assertTrue(str_contains($sbPreset, 'openai.json') && str_contains($sbPreset, 'adblock.json'), 'sing-box attaches preset rule sets');

$exitMapTest = [
    'en-jp' => ['enabled' => '1', 'tag' => 'jp', 'fallback_exit_node' => ''],
    'en-us' => ['enabled' => '1', 'tag' => 'us', 'fallback_exit_node' => ''],
];
$targetRoute = ExitNodeResolver::resolveForExitTarget('en-jp', 'en-us', $exitMapTest, ['en-jp' => ['healthy' => false], 'en-us' => ['healthy' => true]], 'fallback_then_direct');
assertTrue($targetRoute['mode'] === 'exit_node' && $targetRoute['active_exit_uuid'] === 'en-us' && $targetRoute['failed_over'] === true, 'resolveForExitTarget fails over to fallback exit');

$profilesTest = [
    'rp-1' => ['enabled' => '1', 'allow_self_service' => '1'],
    'rp-2' => ['enabled' => '1', 'allow_self_service' => '0'],
];
assertTrue(ExitNodeResolver::userCanUseRoutingProfile(['allow_routing_profiles' => '1', 'allowed_routing_profiles' => ''], 'rp-1', $profilesTest) === true, 'user can use public routing profile');
assertTrue(ExitNodeResolver::userCanUseRoutingProfile(['allow_routing_profiles' => '1', 'allowed_routing_profiles' => ''], 'rp-2', $profilesTest) === false, 'user blocked from admin-only routing profile');
assertTrue(ExitNodeResolver::userCanUseRoutingProfile(['allow_routing_profiles' => '1', 'allowed_routing_profiles' => 'rp-9'], 'rp-1', $profilesTest) === false, 'user blocked by allowlist');
assertTrue(ExitNodeResolver::userCanUseRoutingProfile(['allow_routing_profiles' => '0', 'allowed_routing_profiles' => ''], 'rp-1', $profilesTest) === false, 'user blocked when allow_routing_profiles=0');

// 8. Validate User & Client XML schema additions for Users -> Devices & Unattached Devices
$userXml = simplexml_load_file(__DIR__ . '/../src/opnsense/mvc/app/models/OPNsense/StealthTunnels/User.xml');
assertTrue($userXml !== false && isset($userXml->items->users->user->expiry_date), 'User.xml defines expiry_date');
assertTrue(isset($userXml->items->users->user->default_exit_node), 'User.xml defines default_exit_node');
assertTrue((string)$userXml->items->users->user->default_exit_node['type'] === 'ModelRelationField', 'User.xml default_exit_node is ModelRelationField');
$clientXml = simplexml_load_file(__DIR__ . '/../src/opnsense/mvc/app/models/OPNsense/StealthTunnels/Client.xml');
assertTrue($clientXml !== false && isset($clientXml->items->clients->client->owner_user), 'Client.xml defines owner_user');
assertTrue((string)$clientXml->items->clients->client->owner_user->Required === 'N', 'Client.xml owner_user is optional for unattached devices');
$dialogUserXml = simplexml_load_file(__DIR__ . '/../src/opnsense/mvc/app/controllers/OPNsense/StealthTunnels/forms/dialogUser.xml');
assertTrue($dialogUserXml !== false, 'dialogUser.xml is well-formed XML');
$dialogUserIds = [];
foreach ($dialogUserXml->field as $f) {
    if (isset($f->id)) {
        $dialogUserIds[] = (string)$f->id;
    }
}
assertTrue(in_array('user.expiry_date', $dialogUserIds, true), 'dialogUser.xml exposes user.expiry_date');
assertTrue(in_array('user.default_exit_node', $dialogUserIds, true), 'dialogUser.xml exposes user.default_exit_node');
$dialogClientXml = simplexml_load_file(__DIR__ . '/../src/opnsense/mvc/app/controllers/OPNsense/StealthTunnels/forms/dialogClient.xml');
assertTrue($dialogClientXml !== false, 'dialogClient.xml is well-formed XML');

// Regression: overlapping client fallback must not truncate downstream node fallbacks
$chainOverlap = ExitNodeResolver::buildChain(
    ['exit_node' => 'a', 'fallback_exit_node' => 'b'],
    [
        'a' => ['uuid' => 'a', 'fallback_exit_node' => 'b'],
        'b' => ['uuid' => 'b', 'fallback_exit_node' => 'c'],
        'c' => ['uuid' => 'c', 'fallback_exit_node' => ''],
    ]
);
assertTrue($chainOverlap === ['a', 'b', 'c'], 'overlapping fallback preserves downstream chain');

// Regression: Clash YAML quotes IPv6 server and handles omitted exit_node key
$clashV6 = ConfigExporter::buildClashSubscription(
    ['public_host' => '2001:db8::1', 'xray_enabled' => '1', 'xray_port' => '443'],
    [['client' => ['name' => 'alice', 'enable_vless' => '1', 'vless_uuid' => '11111111-1111-1111-1111-111111111111']]],
    []
);
assertTrue(strpos($clashV6, 'server: "2001:db8::1"') !== false, 'Clash quotes IPv6 server scalar');

// Regression: Sing-Box Auto-Failover includes Emergency Backup servers
$sbFailover = json_decode(ConfigExporter::buildSingboxSubscription(
    ['public_host' => 'vpn.example.com', 'xray_enabled' => '1', 'xray_port' => '443'],
    [['client' => ['name' => 'alice', 'enable_vless' => '1', 'vless_uuid' => '11111111-1111-1111-1111-111111111111']]],
    [['enabled' => '1', 'name' => 'CF', 'provider_type' => 'cloudflare_ws', 'address' => 'cf.example.com', 'uuid' => '22222222-2222-2222-2222-222222222222']]
), true);
$failoverOb = null;
foreach ($sbFailover['outbounds'] ?? [] as $ob) {
    if (($ob['tag'] ?? '') === 'Auto-Failover') {
        $failoverOb = $ob;
    }
}
assertTrue($failoverOb !== null && count($failoverOb['outbounds']) >= 2, 'Sing-Box Auto-Failover includes backup server');

// Dashboard widget metadata & file sanity check
$widgetMetaPath = __DIR__ . '/../src/opnsense/www/js/widgets/Metadata/StealthTunnels.xml';
$widgetMetaRaw = (string)file_get_contents($widgetMetaPath);
$widgetMeta = @simplexml_load_string($widgetMetaRaw);
assertTrue($widgetMeta !== false, 'valid widget metadata XML');
assertTrue(preg_match('/<translations>.*?<!--.*?<\/translations>/s', $widgetMetaRaw) === 0, 'no XML comments inside <translations>');
foreach ($widgetMeta->children() as $wid => $entry) {
    $jsFile = __DIR__ . '/../src/opnsense/www/js/widgets/' . (string)$entry->filename;
    assertTrue(is_file($jsFile), "widget JS exists: {$wid}");
    assertTrue(str_starts_with((string)$entry->link, '/ui/'), "widget link starts with /ui/: {$wid}");
    assertTrue(count($entry->endpoints->endpoint) > 0, "widget declares endpoints: {$wid}");
    foreach ($entry->endpoints->endpoint as $ep) {
        assertTrue(str_starts_with((string)$ep, '/api/'), "widget endpoint starts with /api/: {$ep}");
    }
}

// 10. Test underlay health failover, URI / WireGuard .conf import parser, and ProxyCheapSync reconciliation
$chainNodes = [
    'u-mesh' => ['enabled' => '1', 'name' => 'Mesh UK', 'tag' => 'mesh-uk', 'via_exit_node' => '', 'fallback_exit_node' => ''],
    'u-pc' => ['enabled' => '1', 'name' => 'PC US', 'tag' => 'pc-us', 'via_exit_node' => 'u-mesh', 'fallback_exit_node' => 'u-bk'],
    'u-bk' => ['enabled' => '1', 'name' => 'BK SG', 'tag' => 'bk-sg', 'via_exit_node' => '', 'fallback_exit_node' => ''],
];
$chainHealth = [
    'u-mesh' => ['healthy' => false],
    'u-pc' => ['healthy' => true],
    'u-bk' => ['healthy' => true],
];
$rChain = ExitNodeResolver::resolveForClient(['exit_node' => 'u-pc'], $chainNodes, $chainHealth, 'fallback_then_direct');
assertTrue($rChain['outbound_tag'] === 'exit-bk-sg' && $rChain['failed_over'] === true, 'chained node fails over when underlay down');

$pHttps = ExitNodeResolver::parseImportUri('https://alice:s3cr3t@proxy.example.com:8443?sni=edge.example.com&insecure=1#My%20HTTPS');
assertTrue($pHttps['ok'] === true && $pHttps['fields']['protocol'] === 'https' && $pHttps['fields']['username'] === 'alice' && $pHttps['fields']['tls_sni'] === 'edge.example.com' && $pHttps['fields']['tls_insecure'] === '1', 'parseImportUri https');

$pS5s = ExitNodeResolver::parseImportUri('socks5s://bob:pw@s5.example.com:1081');
assertTrue($pS5s['ok'] === true && $pS5s['fields']['protocol'] === 'socks5_tls' && $pS5s['fields']['port'] === '1081', 'parseImportUri socks5s');

$pVless = ExitNodeResolver::parseImportUri('vless://11111111-1111-4111-8111-111111111111@v.example.com:443?sni=www.cloudflare.com&pbk=PUBKEY&sid=abcd&fp=chrome#ExtNode');
assertTrue($pVless['ok'] === true && $pVless['fields']['protocol'] === 'vless_reality' && $pVless['fields']['vless_reality_public_key'] === 'PUBKEY', 'parseImportUri vless');

$wgConf = "[Interface]\nPrivateKey = PRIV123\nAddress = 10.0.0.2/32\nMTU = 1380\n[Peer]\nPublicKey = PUB456\nPresharedKey = PSK789\nEndpoint = [2001:db8::1]:51820\n";
$pWg = ExitNodeResolver::parseImportUri($wgConf);
assertTrue($pWg['ok'] === true && $pWg['fields']['protocol'] === 'warp' && $pWg['fields']['warp_preshared_key'] === 'PSK789' && $pWg['fields']['host'] === '2001:db8::1' && $pWg['fields']['port'] === '51820', 'parseImportUri wireguard conf');

$pcProxies = [
    'pc-uuid-1' => [
        'enabled' => '1', 'source' => 'proxycheap', 'proxycheap_id' => '999',
        'name' => 'US Residential', 'tag' => 'pc-999', 'network_type' => 'RESIDENTIAL_STATIC',
        'country_code' => 'US', 'protocol' => 'https', 'host' => '1.2.3.4', 'port' => '8443',
        'username' => 'u1', 'password' => 'p1', 'udp_enabled' => '1', 'ip_family' => 'ipv4_only',
        'max_connections' => '100', 'max_bandwidth_mbps' => '50', 'status' => 'ACTIVE',
    ],
    'pc-uuid-2' => [
        'enabled' => '1', 'source' => 'manual', 'proxycheap_id' => '',
        'name' => 'Manual Proxy', 'tag' => 'custom-jp', 'network_type' => 'ISP',
        'country_code' => 'JP', 'protocol' => 'socks5', 'host' => '5.6.7.8', 'port' => '1080',
        'status' => 'ACTIVE',
    ],
];
$existingExits = [
    'ex-1' => ['enabled' => '0', 'tag' => 'pc-999', 'external_source' => '', 'external_ref' => ''],
    'ex-stale' => ['enabled' => '1', 'tag' => 'pc-old', 'external_source' => 'proxycheap', 'external_ref' => 'gone-uuid'],
];
$plan = ProxyCheapSync::reconcileData($pcProxies, $existingExits);
assertTrue($plan['added'] === 1 && $plan['updated'] === 1 && $plan['disabled'] === 1, 'ProxyCheapSync adds manual, updates legacy pc-*, disables stale');
$upd1 = $plan['upserts'][0];
assertTrue($upd1['match_uuid'] === 'ex-1' && !array_key_exists('enabled', $upd1['fields']) && !array_key_exists('allow_self_service', $upd1['fields']) && $upd1['fields']['external_source'] === 'proxycheap', 'ProxyCheapSync preserves local overrides');

echo "ALL PHP UNIT TESTS PASSED\n";
