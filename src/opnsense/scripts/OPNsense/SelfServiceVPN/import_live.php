#!/usr/local/bin/php
<?php

/**
 * 1-Click Live Import: calls `selfservicevpn-daemon import-live` to inspect existing
 * /usr/local/etc/{xray,hysteria,amnezia} files and merges them into OPNsense config.xml,
 * including Reality/AmneziaWG public key derivation, Xray clients, Hysteria2 users, and AWG peers.
 */

require_once 'config.inc';

use OPNsense\Core\Config;
use OPNsense\SelfServiceVPN\Client;
use OPNsense\SelfServiceVPN\ConfigExporter;
use OPNsense\SelfServiceVPN\General;

$raw = shell_exec('/usr/local/bin/selfservicevpn-daemon import-live 2>/dev/null');
$data = json_decode((string)$raw, true);
if (!is_array($data)) {
    echo json_encode(['status' => 'error', 'message' => 'Failed to scan live configs']);
    exit(1);
}

function deriveRealityPublicKey(string $privB64Url, string $xrayBin): string
{
    if ($privB64Url === '') {
        return '';
    }
    // Try `xray x25519 -i <priv>` first
    if ($xrayBin !== '' && is_executable($xrayBin)) {
        $out = shell_exec(escapeshellcmd($xrayBin) . ' x25519 -i ' . escapeshellarg($privB64Url) . ' 2>/dev/null');
        if (is_string($out) && preg_match('/Public\s*key:\s*([A-Za-z0-9_\-]+)/i', $out, $m)) {
            return trim($m[1]);
        }
    }
    // Fallback to PHP libsodium (base64url -> 32-byte scalar -> scalarmult_base -> base64url)
    if (function_exists('sodium_crypto_scalarmult_base')) {
        $b64 = strtr($privB64Url, '-_', '+/');
        $pad = strlen($b64) % 4;
        if ($pad > 0) {
            $b64 .= str_repeat('=', 4 - $pad);
        }
        $rawPriv = base64_decode($b64, true);
        if (is_string($rawPriv) && strlen($rawPriv) === 32) {
            $rawPub = sodium_crypto_scalarmult_base($rawPriv);
            return rtrim(strtr(base64_encode($rawPub), '+/', '-_'), '=');
        }
    }
    return '';
}

function deriveAwgPublicKey(string $privB64): string
{
    if ($privB64 === '') {
        return '';
    }
    if (function_exists('sodium_crypto_scalarmult_base')) {
        $rawPriv = base64_decode($privB64, true);
        if (is_string($rawPriv) && strlen($rawPriv) === 32) {
            return base64_encode(sodium_crypto_scalarmult_base($rawPriv));
        }
    }
    return '';
}

$general = new General();
$imported = ['xray' => false, 'hysteria' => false, 'awg' => false, 'clients_added' => 0];

if (!empty($data['xray']['found'])) {
    $x = $data['xray'];
    if (!empty($x['port'])) {
        $general->xray_port = (string)$x['port'];
    }
    if (!empty($x['reality_dest'])) {
        $general->xray_reality_dest = (string)$x['reality_dest'];
    }
    if (!empty($x['reality_sni'])) {
        $general->xray_reality_sni = (string)$x['reality_sni'];
    }
    if (!empty($x['reality_private_key'])) {
        $general->xray_reality_private_key = (string)$x['reality_private_key'];
        $pub = deriveRealityPublicKey((string)$x['reality_private_key'], (string)$general->xray_binary);
        if ($pub !== '') {
            $general->xray_reality_public_key = $pub;
        }
    }
    if (!empty($x['reality_short_ids'])) {
        $general->xray_reality_short_ids = (string)$x['reality_short_ids'];
    }
    $imported['xray'] = true;
}

if (!empty($data['hysteria']['found'])) {
    $h = $data['hysteria'];
    if (!empty($h['port'])) {
        $general->hysteria_port = (string)$h['port'];
    }
    if (!empty($h['cert_path'])) {
        $general->hysteria_cert_path = (string)$h['cert_path'];
    }
    if (!empty($h['key_path'])) {
        $general->hysteria_key_path = (string)$h['key_path'];
    }
    if (!empty($h['obfs_password'])) {
        $general->hysteria_obfs_password = (string)$h['obfs_password'];
    }
    if (!empty($h['masquerade_url'])) {
        $general->hysteria_masquerade_url = (string)$h['masquerade_url'];
    }
    $imported['hysteria'] = true;
}

if (!empty($data['awg']['found'])) {
    $if = $data['awg']['interface'] ?? [];
    if (!empty($if['PrivateKey'])) {
        $general->awg_private_key = (string)$if['PrivateKey'];
        $pub = deriveAwgPublicKey((string)$if['PrivateKey']);
        if ($pub !== '') {
            $general->awg_public_key = $pub;
        }
    }
    if (!empty($if['Address'])) {
        $parts = array_filter(array_map('trim', explode(',', (string)$if['Address'])));
        foreach ($parts as $p) {
            if (strpos($p, ':') !== false) {
                $general->awg_subnet_v6 = $p;
            } else {
                $general->awg_subnet = $p;
            }
        }
    }
    if (!empty($if['ListenPort'])) {
        $general->awg_port = (string)$if['ListenPort'];
    }
    foreach (['Jc' => 'awg_jc', 'Jmin' => 'awg_jmin', 'Jmax' => 'awg_jmax', 'S1' => 'awg_s1', 'S2' => 'awg_s2', 'H1' => 'awg_h1', 'H2' => 'awg_h2', 'H3' => 'awg_h3', 'H4' => 'awg_h4'] as $k => $field) {
        if (isset($if[$k])) {
            $general->$field = (string)$if[$k];
        }
    }
    $imported['awg'] = true;
}

$general->serializeToConfig();

// Import discovered Xray clients, Hysteria2 users, and AmneziaWG peers if not already present
$clientModel = new Client();
$existingUuids = [];
$existingHyUsers = [];
$existingAwgPubs = [];
foreach ($clientModel->clients->client->iterateItems() as $c) {
    if ((string)$c->vless_uuid !== '') {
        $existingUuids[(string)$c->vless_uuid] = true;
    }
    if ((string)$c->hysteria_username !== '') {
        $existingHyUsers[(string)$c->hysteria_username] = true;
    }
    if ((string)$c->awg_public_key !== '') {
        $existingAwgPubs[(string)$c->awg_public_key] = true;
    }
}

foreach ($data['xray']['clients'] ?? [] as $xc) {
    $id = (string)($xc['id'] ?? '');
    if ($id === '' || isset($existingUuids[$id])) {
        continue;
    }
    $rawName = (string)($xc['email'] ?? '');
    if (strpos($rawName, 'mesh:') === 0) {
        continue;
    }
    if (strpos($rawName, 'client:') === 0) {
        $rawName = substr($rawName, 7);
    }
    $name = preg_replace('/[^a-zA-Z0-9._-]/', '-', $rawName !== '' ? $rawName : ('xray-' . substr($id, 0, 8)));
    $node = $clientModel->clients->client->Add();
    $node->enabled = '1';
    $node->name = $name;
    $node->enable_vless = '1';
    $node->enable_hysteria = '0';
    $node->enable_awg = '0';
    $node->vless_uuid = $id;
    $node->subscription_token = ConfigExporter::generateToken(24);
    $existingUuids[$id] = true;
    $imported['clients_added']++;
}

foreach ($data['hysteria']['users'] ?? [] as $hu) {
    $uname = (string)($hu['username'] ?? '');
    $upass = (string)($hu['password'] ?? '');
    if ($uname === '' || $upass === '' || isset($existingHyUsers[$uname])) {
        continue;
    }
    $name = preg_replace('/[^a-zA-Z0-9._-]/', '-', 'hy2-' . $uname);
    $node = $clientModel->clients->client->Add();
    $node->enabled = '1';
    $node->name = $name;
    $node->enable_vless = '0';
    $node->enable_hysteria = '1';
    $node->enable_awg = '0';
    $node->hysteria_username = $uname;
    $node->hysteria_password = $upass;
    $node->subscription_token = ConfigExporter::generateToken(24);
    $existingHyUsers[$uname] = true;
    $imported['clients_added']++;
}

foreach ($data['awg']['peers'] ?? [] as $idx => $ap) {
    $pub = (string)($ap['PublicKey'] ?? '');
    $addr = (string)($ap['AllowedIPs'] ?? '');
    if ($pub === '' || isset($existingAwgPubs[$pub])) {
        continue;
    }
    $name = 'awg-peer-' . ($idx + 1);
    $node = $clientModel->clients->client->Add();
    $node->enabled = '1';
    $node->name = $name;
    $node->enable_vless = '0';
    $node->enable_hysteria = '0';
    $node->enable_awg = '1';
    $node->awg_public_key = $pub;
    $addrParts = array_filter(array_map('trim', explode(',', $addr)));
    foreach ($addrParts as $apPart) {
        if (strpos($apPart, ':') !== false) {
            $node->awg_address_v6 = $apPart;
        } else {
            $node->awg_address = $apPart;
        }
    }
    if (!empty($ap['PresharedKey'])) {
        $node->awg_preshared_key = (string)$ap['PresharedKey'];
    }
    $node->subscription_token = ConfigExporter::generateToken(24);
    $existingAwgPubs[$pub] = true;
    $imported['clients_added']++;
}

$clientModel->serializeToConfig();
Config::getInstance()->save();

echo json_encode(['status' => 'ok', 'imported' => $imported]);
