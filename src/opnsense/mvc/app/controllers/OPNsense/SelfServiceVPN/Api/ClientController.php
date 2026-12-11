<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;
use OPNsense\Core\Config;
use OPNsense\SelfServiceVPN\BackupServer;
use OPNsense\SelfServiceVPN\Client;
use OPNsense\SelfServiceVPN\ConfigExporter;
use OPNsense\SelfServiceVPN\ExitNode;
use OPNsense\SelfServiceVPN\ExitNodeResolver;
use OPNsense\SelfServiceVPN\General;
use OPNsense\SelfServiceVPN\User;

class ClientController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'client';
    protected static $internalModelClass = 'OPNsense\SelfServiceVPN\Client';

    private function populateDefaults($node): void
    {
        if (trim((string)$node->vless_uuid) === '') {
            $node->vless_uuid = ConfigExporter::generateUuidV4();
        }
        if (trim((string)$node->hysteria_username) === '') {
            $slug = strtolower(preg_replace('/[^a-zA-Z0-9_-]/', '', (string)$node->name));
            $node->hysteria_username = ($slug !== '' ? $slug : 'client') . '_' . substr(ConfigExporter::generateToken(4), 0, 6);
        }
        if (trim((string)$node->hysteria_password) === '') {
            $node->hysteria_password = ConfigExporter::generatePassword(24);
        }
        if (trim((string)$node->awg_private_key) === '' || trim((string)$node->awg_public_key) === '') {
            try {
                $pair = ConfigExporter::generateWireGuardKeypair();
                $node->awg_private_key = $pair['private_key'];
                $node->awg_public_key = $pair['public_key'];
            } catch (\Throwable $e) {
                // Allow saving even if keygen unavailable in dev environment
            }
        }
        if (trim((string)$node->awg_address) === '' || trim((string)$node->awg_address_v6) === '') {
            $general = new General();
            $clientModel = new Client();
            if (trim((string)$node->awg_address) === '') {
                $subnet = trim((string)$general->awg_subnet) ?: '10.66.66.1/24';
                $nextIp = $clientModel->allocateNextAwgAddress($subnet);
                if ($nextIp !== '') {
                    $node->awg_address = $nextIp;
                }
            }
            if (trim((string)$node->awg_address_v6) === '' && (string)$general->ipv6_enabled === '1') {
                $subnetV6 = trim((string)$general->awg_subnet_v6);
                if ($subnetV6 !== '') {
                    $nextIpV6 = $clientModel->allocateNextAwgAddressV6($subnetV6);
                    if ($nextIpV6 !== '') {
                        $node->awg_address_v6 = $nextIpV6;
                    }
                }
            }
        }
        if (trim((string)$node->subscription_token) === '') {
            $node->subscription_token = ConfigExporter::generateToken(24);
        }
    }

    public function searchAction()
    {
        $result = $this->searchBase('clients.client', [
            'enabled', 'name', 'owner_user', 'enable_vless', 'enable_hysteria', 'enable_awg',
            'awg_address', 'exit_node', 'fallback_exit_node', 'exit_failover_override',
            'quota_gb', 'expiry_date'
        ], 'name');

        $general = new General();
        $exitModel = new ExitNode();
        $exitMap = [];
        foreach ($exitModel->exitnodes->exitnode->iterateItems() as $uuid => $node) {
            $exitMap[$uuid] = $node->getNodes();
        }
        $health = ExitNodeResolver::loadHealthState();
        $globalPolicy = (string)$general->exit_failover_policy ?: 'fallback_then_direct';
        $usageMap = [];
        $usageFile = '/var/db/selfservicevpn_usage.json';
        if (is_file($usageFile)) {
            $decodedUsage = json_decode((string)@file_get_contents($usageFile), true);
            if (is_array($decodedUsage)) {
                $usageMap = $decodedUsage;
            }
        }

        $clientModel = new Client();
        if (!empty($result['rows']) && is_array($result['rows'])) {
            foreach ($result['rows'] as &$row) {
                $uuid = $row['uuid'] ?? '';
                $rawNode = $clientModel->clients->client->$uuid ?? null;
                $clientArr = $rawNode ? $rawNode->getNodes() : $row;
                $route = ExitNodeResolver::resolveForClient($clientArr, $exitMap, $health, $globalPolicy);
                $row['effective_mode'] = $route['mode'];
                $row['effective_outbound'] = $route['outbound_tag'];
                $row['failed_over'] = $route['failed_over'] ? '1' : '0';
                $u = $usageMap[$uuid] ?? null;
                $row['tx_bytes'] = (int)($u['tx_bytes'] ?? 0);
                $row['rx_bytes'] = (int)($u['rx_bytes'] ?? 0);
                $row['online'] = !empty($u['online']) ? '1' : '0';
                $row['last_seen'] = (int)($u['last_seen'] ?? 0);
                if (!empty($route['active_exit_node'])) {
                    $en = $route['active_exit_node'];
                    $flag = ExitNodeResolver::countryFlag((string)($en['country_code'] ?? ''));
                    $row['effective_exit_label'] = trim($flag . ' ' . ($en['name'] ?? $en['tag'] ?? ''));
                } elseif ($route['mode'] === 'block') {
                    $row['effective_exit_label'] = 'BLOCKED (Kill-Switch)';
                } else {
                    $row['effective_exit_label'] = 'Direct (Router)';
                }
            }
            unset($row);
        }

        return $result;
    }

    public function getAction($uuid = null)
    {
        return $this->getBase('client', 'clients.client', $uuid);
    }

    public function addAction()
    {
        return $this->addBase('client', 'clients.client', function ($node) {
            $this->populateDefaults($node);
        });
    }

    public function setAction($uuid)
    {
        return $this->setBase('client', 'clients.client', $uuid, function ($node) {
            $this->populateDefaults($node);
        });
    }

    public function delAction($uuid)
    {
        return $this->delBase('clients.client', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('clients.client', $uuid, $enabled);
    }

    public function exportAction($uuid)
    {
        $clientModel = new Client();
        $node = $clientModel->clients->client->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found'];
        }
        $general = (new General())->getNodes();
        $client = $node->getNodes();

        $exitModel = new ExitNode();
        $exitMap = [];
        foreach ($exitModel->exitnodes->exitnode->iterateItems() as $eUuid => $eNode) {
            $exitMap[$eUuid] = $eNode->getNodes();
        }
        $health = ExitNodeResolver::loadHealthState();
        $route = ExitNodeResolver::resolveForClient(
            $client,
            $exitMap,
            $health,
            (string)($general['exit_failover_policy'] ?? 'fallback_then_direct')
        );

        // Resolve effective enabled backup servers (respecting client.enable_backup_servers & user.allow_backup_servers)
        $effectiveBackups = [];
        if ((string)($client['enable_backup_servers'] ?? '0') === '1') {
            $ownerAllowed = true;
            $userAllowedIds = [];
            $ownerUuid = trim((string)($client['owner_user'] ?? ''));
            if ($ownerUuid !== '') {
                $userModel = new User();
                $uNode = $userModel->users->user->$ownerUuid ?? null;
                if ($uNode !== null) {
                    $ownerAllowed = ((string)$uNode->allow_backup_servers === '1');
                    $rawAllowed = trim((string)$uNode->allowed_backup_servers);
                    if ($rawAllowed !== '') {
                        $userAllowedIds = array_values(array_filter(array_map('trim', explode(',', $rawAllowed))));
                    }
                }
            }
            if ($ownerAllowed) {
                $clientSelectedIds = array_values(array_filter(array_map('trim', explode(',', (string)($client['backup_servers'] ?? '')))));
                $backupModel = new BackupServer();
                foreach ($backupModel->backupservers->backupserver->iterateItems() as $bUuid => $bNode) {
                    $bs = $bNode->getNodes();
                    if ((string)($bs['enabled'] ?? '0') !== '1') {
                        continue;
                    }
                    if (!empty($clientSelectedIds) && !in_array($bUuid, $clientSelectedIds, true)) {
                        continue;
                    }
                    if (!empty($userAllowedIds) && !in_array($bUuid, $userAllowedIds, true)) {
                        continue;
                    }
                    if ($ownerUuid !== '' && empty($clientSelectedIds) && empty($userAllowedIds) && (string)($bs['allow_self_service'] ?? '0') !== '1') {
                        continue;
                    }
                    $effectiveBackups[] = $bs;
                }
            }
        }

        $items = [
            ['client' => $client, 'exit_node' => $route['active_exit_node']],
        ];
        $bundle = ConfigExporter::exportClientBundle($general, $client, $route['active_exit_node'], $effectiveBackups);
        $clashYaml = ConfigExporter::buildClashSubscription($general, $items, $effectiveBackups);
        $singboxJson = ConfigExporter::buildSingboxSubscription($general, $items, $effectiveBackups);
        $surgeConf = ConfigExporter::buildSurgeSubscription($general, $items, $effectiveBackups);
        $qxConf = ConfigExporter::buildQuantumultXSubscription($general, $items, $effectiveBackups);
        $loonConf = ConfigExporter::buildLoonSubscription($general, $items, $effectiveBackups);
        $subUrl = '';
        $pubUrl = rtrim(trim((string)($general['portal_public_url'] ?? '')), '/');
        if ($pubUrl !== '' && !empty($client['subscription_token'])) {
            $subUrl = $pubUrl . '/sub/' . $client['subscription_token'];
        }

        return [
            'status' => 'ok',
            'name' => (string)$client['name'],
            'routing' => [
                'mode' => $route['mode'],
                'outbound_tag' => $route['outbound_tag'],
                'failed_over' => $route['failed_over'],
                'policy' => $route['policy'],
            ],
            'vless_uri' => $bundle['vless_uri'],
            'hysteria2_uri' => $bundle['hysteria2_uri'],
            'awg_conf' => $bundle['awg_conf'],
            'amnezia_vpn_uri' => $bundle['amnezia_vpn_uri'],
            'backup_uris' => $bundle['backup_uris'],
            'subscription_base64' => $bundle['subscription_base64'],
            'clash_yaml' => $clashYaml,
            'singbox_json' => $singboxJson,
            'surge_conf' => $surgeConf,
            'qx_conf' => $qxConf,
            'loon_conf' => $loonConf,
            'sub_url' => $subUrl,
        ];
    }

    public function resetUsageAction($uuid = null)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $uuid = preg_replace('/[^a-zA-Z0-9_-]/', '', (string)$uuid);
        if ($uuid === '') {
            return ['status' => 'error', 'message' => 'UUID required'];
        }
        $backend = new Backend();
        $raw = $backend->configdpRun('selfservicevpn resetusage', [$uuid]);
        $decoded = json_decode((string)$raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'raw' => trim((string)$raw)];
    }

    public function rotateTokenAction($uuid = null)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $clientModel = new Client();
        $node = $clientModel->clients->client->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found'];
        }
        $newTok = ConfigExporter::generateToken(24);
        $node->subscription_token = $newTok;
        $clientModel->serializeToConfig();
        Config::getInstance()->save();
        return ['status' => 'ok', 'subscription_token' => $newTok];
    }
}
