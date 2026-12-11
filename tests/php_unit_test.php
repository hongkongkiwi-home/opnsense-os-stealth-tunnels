<?php
declare(strict_types=1);

require_once __DIR__ . '/../src/opnsense/mvc/app/library/OPNsense/SelfServiceVPN/ExitNodeResolver.php';
require_once __DIR__ . '/../src/opnsense/mvc/app/library/OPNsense/SelfServiceVPN/ConfigExporter.php';

use OPNsense\SelfServiceVPN\ConfigExporter;
use OPNsense\SelfServiceVPN\ExitNodeResolver;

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

echo "ALL PHP UNIT TESTS PASSED\n";
