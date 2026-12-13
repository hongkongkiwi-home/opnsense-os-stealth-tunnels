#!/usr/local/bin/php
<?php

/**
 * OPNsense config.xml helper for Residential Router Mesh operations invoked by stealthtunnels-daemon.
 * Reads JSON payload from STDIN so secrets never appear in process arguments.
 *
 * Actions (argv[1]):
 *   add_peer       - Add an inbound authorized MeshPeer record (returns uuid + peer_id + vless_uuid + shared_secret)
 *   revoke_peer    - Delete an inbound authorized MeshPeer by peer_id
 *   add_exit_node  - Register a paired remote router as a `mesh_peer` (`vless_reality`) ExitNode
 *   update_exit_node - Update a paired `mesh_peer` ExitNode's host/ports/limits after a heartbeat IP change
 */

require_once 'config.inc';

use OPNsense\Core\Config;
use OPNsense\StealthTunnels\ExitNode;
use OPNsense\StealthTunnels\MeshPeer;

$action = $argv[1] ?? '';
$rawIn = stream_get_contents(STDIN);
$data = json_decode((string)$rawIn, true);
if (!is_array($data)) {
    $data = [];
}

if ($action === 'add_peer') {
    $peerId = trim((string)($data['peer_id'] ?? ''));
    $peerName = trim((string)($data['peer_name'] ?? 'Remote Router'));
    $vlessUuid = trim((string)($data['vless_uuid'] ?? ''));
    $sharedSecret = trim((string)($data['shared_secret'] ?? ''));
    if ($peerId === '' || $vlessUuid === '' || $sharedSecret === '') {
        echo json_encode(['status' => 'error', 'message' => 'Missing required peer fields']);
        exit(1);
    }
    $model = new MeshPeer();
    $existing = $model->getPeerByPeerId($peerId);
    if ($existing !== null) {
        $node = $existing['node'];
        $uuid = $existing['uuid'];
    } else {
        $node = $model->meshpeers->peer->Add();
        $uuid = (string)$node->getAttributes()['uuid'];
    }
    $node->enabled = '1';
    $node->peer_id = $peerId;
    $node->peer_name = preg_replace('/[^a-zA-Z0-9._\-\s]/', '', $peerName) ?: 'Remote Router';
    $node->peer_api_url = trim((string)($data['peer_api_url'] ?? ''));
    $node->vless_uuid = $vlessUuid;
    $node->shared_secret = $sharedSecret;
    $node->max_connections = (string)max(0, (int)($data['max_connections'] ?? 0));
    $node->max_bandwidth_mbps = (string)max(0, (int)($data['max_bandwidth_mbps'] ?? 0));
    $node->notes = trim((string)($data['notes'] ?? 'Paired via Mesh API'));
    $valMsgs = $model->performValidation();
    if (count($valMsgs) > 0) {
        $errs = [];
        foreach ($valMsgs as $m) {
            $errs[] = $m->getField() . ': ' . $m->getMessage();
        }
        echo json_encode(['status' => 'error', 'message' => implode('; ', $errs)]);
        exit(1);
    }
    $model->serializeToConfig();
    Config::getInstance()->save();
    echo json_encode(['status' => 'ok', 'uuid' => $uuid, 'peer_id' => $peerId]);
    exit(0);
}

if ($action === 'revoke_peer') {
    $peerId = trim((string)($data['peer_id'] ?? ''));
    $model = new MeshPeer();
    $existing = $model->getPeerByPeerId($peerId);
    if ($existing === null) {
        echo json_encode(['status' => 'not_found', 'peer_id' => $peerId]);
        exit(0);
    }
    $model->meshpeers->peer->del($existing['uuid']);
    $model->serializeToConfig();
    Config::getInstance()->save();
    echo json_encode(['status' => 'ok', 'revoked' => $peerId]);
    exit(0);
}

if ($action === 'add_exit_node') {
    $peerId = trim((string)($data['mesh_peer_id'] ?? ''));
    $host = trim((string)($data['host'] ?? ''));
    if ($peerId === '' || $host === '') {
        echo json_encode(['status' => 'error', 'message' => 'Missing mesh_peer_id or host']);
        exit(1);
    }
    $model = new ExitNode();
    $existingUuid = null;
    foreach ($model->exitnodes->exitnode->iterateItems() as $u => $en) {
        if ((string)$en->mesh_peer_id === $peerId) {
            $existingUuid = $u;
            break;
        }
    }
    $node = $existingUuid !== null ? $model->exitnodes->exitnode->$existingUuid : $model->exitnodes->exitnode->Add();
    $uuid = $existingUuid ?? (string)$node->getAttributes()['uuid'];
    $name = preg_replace('/[^a-zA-Z0-9._\-\s]/', '', (string)($data['name'] ?? 'Mesh Router')) ?: 'Mesh Router';
    $tag = strtolower(preg_replace('/[^a-z0-9\-]/', '-', (string)($data['tag'] ?? ('mesh-' . $peerId))));
    $tag = trim(substr(preg_replace('/-+/', '-', $tag), 0, 32), '-') ?: 'mesh-peer';
    $cc = strtoupper(preg_replace('/[^A-Za-z]/', '', (string)($data['country_code'] ?? 'US')));
    if (strlen($cc) !== 2) {
        $cc = 'US';
    }
    $node->enabled = '1';
    $node->name = $name;
    $node->tag = $tag;
    $node->country_code = $cc;
    $node->country_name = trim((string)($data['country_name'] ?? $cc));
    $node->city = trim((string)($data['city'] ?? ''));
    $node->provider_type = 'mesh_peer';
    $node->protocol = 'vless_reality';
    $node->host = $host;
    $node->port = (string)max(1, (int)($data['port'] ?? 443));
    $node->udp_enabled = '1';
    $ipFam = (string)($data['ip_family'] ?? 'ipv4_only');
    $node->ip_family = in_array($ipFam, ['ipv4_only', 'ipv6_only', 'dual_stack'], true) ? $ipFam : 'ipv4_only';
    $node->max_bandwidth_mbps = (string)max(0, (int)($data['max_bandwidth_mbps'] ?? 0));
    $node->max_connections = (string)max(0, (int)($data['max_connections'] ?? 0));
    $node->overload_action = 'failover_next';
    $node->priority = '50';
    $node->allow_self_service = '1';
    $node->mesh_peer_id = $peerId;
    $node->mesh_api_url = trim((string)($data['mesh_api_url'] ?? ''));
    $node->mesh_api_secret = trim((string)($data['mesh_api_secret'] ?? ''));
    $node->vless_uuid = trim((string)($data['vless_uuid'] ?? ''));
    $node->vless_reality_public_key = trim((string)($data['vless_reality_public_key'] ?? ''));
    $node->vless_reality_sni = trim((string)($data['vless_reality_sni'] ?? 'www.cloudflare.com'));
    $node->vless_reality_short_id = trim((string)($data['vless_reality_short_id'] ?? ''));
    $node->vless_fingerprint = trim((string)($data['vless_fingerprint'] ?? 'chrome'));
    $node->vless_fallback_port = (string)max(0, (int)($data['vless_fallback_port'] ?? 0));
    $node->notes = trim((string)($data['notes'] ?? 'Paired OPNsense Mesh Router'));
    $valMsgs = $model->performValidation();
    if (count($valMsgs) > 0) {
        $errs = [];
        foreach ($valMsgs as $m) {
            $errs[] = $m->getField() . ': ' . $m->getMessage();
        }
        echo json_encode(['status' => 'error', 'message' => implode('; ', $errs)]);
        exit(1);
    }
    $model->serializeToConfig();
    Config::getInstance()->save();
    echo json_encode(['status' => 'ok', 'uuid' => $uuid, 'tag' => $tag, 'name' => $name]);
    exit(0);
}

if ($action === 'update_exit_node') {
    $uuid = trim((string)($data['uuid'] ?? ''));
    $model = new ExitNode();
    $node = $uuid !== '' ? ($model->exitnodes->exitnode->$uuid ?? null) : null;
    if ($node === null) {
        echo json_encode(['status' => 'not_found']);
        exit(0);
    }
    $changed = false;
    foreach (['host', 'port', 'vless_fallback_port', 'ip_family', 'max_connections', 'max_bandwidth_mbps', 'vless_reality_public_key', 'vless_reality_sni', 'vless_reality_short_id'] as $f) {
        if (!isset($data[$f]) || (string)$data[$f] === '') {
            continue;
        }
        $val = trim((string)$data[$f]);
        if ($f === 'port' || $f === 'vless_fallback_port') {
            $iv = (int)$val;
            $min = $f === 'port' ? 1 : 0;
            if (!ctype_digit($val) || $iv < $min || $iv > 65535) {
                continue;
            }
            $val = (string)$iv;
        } elseif ($f === 'max_connections' || $f === 'max_bandwidth_mbps') {
            if (!ctype_digit($val)) {
                continue;
            }
            $val = (string)max(0, (int)$val);
        } elseif ($f === 'ip_family' && !in_array($val, ['ipv4_only', 'ipv6_only', 'dual_stack'], true)) {
            continue;
        } elseif ($f === 'host' && (preg_match('/[\s\x00-\x1f]/', $val) || strcasecmp($val, 'localhost') === 0)) {
            continue;
        }
        if ((string)$node->$f !== $val) {
            $node->$f = $val;
            $changed = true;
        }
    }
    if ($changed) {
        $valMsgs = $model->performValidation();
        if (count($valMsgs) > 0) {
            $errs = [];
            foreach ($valMsgs as $m) {
                $errs[] = $m->getField() . ': ' . $m->getMessage();
            }
            echo json_encode(['status' => 'error', 'message' => implode('; ', $errs)]);
            exit(1);
        }
        $model->serializeToConfig();
        Config::getInstance()->save();
    }
    echo json_encode(['status' => 'ok', 'changed' => $changed]);
    exit(0);
}

echo json_encode(['status' => 'error', 'message' => 'Unknown action']);
exit(1);
