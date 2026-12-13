<?php

namespace OPNsense\StealthTunnels\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;
use OPNsense\Core\Config;
use OPNsense\StealthTunnels\BackupServer;
use OPNsense\StealthTunnels\Client;
use OPNsense\StealthTunnels\ConfigExporter;
use OPNsense\StealthTunnels\ExitNode;
use OPNsense\StealthTunnels\ExitNodeResolver;
use OPNsense\StealthTunnels\General;
use OPNsense\StealthTunnels\User;

class ClientController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'client';
    protected static $internalModelClass = 'OPNsense\StealthTunnels\Client';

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

    private function loadUsageMap(): array
    {
        $usageFile = '/var/db/stealthtunnels_usage.json';
        if (!is_file($usageFile)) {
            return [];
        }
        $decoded = json_decode((string)@file_get_contents($usageFile), true);
        return is_array($decoded) ? $decoded : [];
    }

    private function enrichClientRow(
        array $row,
        array $clientArr,
        array $exitMap,
        array $health,
        string $globalPolicy,
        array $usageMap,
        array $userMap
    ): array {
        $uuid = (string)($row['uuid'] ?? '');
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
        $ownerUuid = trim((string)($clientArr['owner_user'] ?? ''));
        $row['owner_user_uuid'] = $ownerUuid;
        if ($ownerUuid !== '' && isset($userMap[$ownerUuid])) {
            $uArr = $userMap[$ownerUuid];
            $disp = trim((string)($uArr['display_name'] ?? ''));
            $uname = trim((string)($uArr['username'] ?? ''));
            $row['owner_user_label'] = $disp !== '' ? $disp : $uname;
        } else {
            $row['owner_user_label'] = '';
        }
        $rpUuid = trim((string)($clientArr['routing_profile'] ?? ''));
        $row['routing_profile_uuid'] = $rpUuid;
        $row['routing_profile_name'] = '';
        $splitCount = 0;
        if ($rpUuid !== '') {
            static $rpCache = null;
            if ($rpCache === null) {
                $rpCache = [];
                try {
                    $rpModel = new \OPNsense\StealthTunnels\RoutingProfile();
                    foreach ($rpModel->profiles->profile->iterateItems() as $pu => $pn) {
                        $rArr = json_decode((string)$pn->rules_json, true);
                        $rpCache[$pu] = [
                            'name' => (string)$pn->name,
                            'enabled' => (string)$pn->enabled === '1',
                            'count' => is_array($rArr) ? count($rArr) : 0,
                        ];
                    }
                } catch (\Throwable $e) {
                }
            }
            if (isset($rpCache[$rpUuid]) && $rpCache[$rpUuid]['enabled']) {
                $row['routing_profile_name'] = $rpCache[$rpUuid]['name'];
                $splitCount += $rpCache[$rpUuid]['count'];
            }
        }
        $customArr = json_decode((string)($clientArr['custom_routes_json'] ?? ''), true);
        if (is_array($customArr)) {
            $splitCount += count($customArr);
        }
        $row['split_rule_count'] = $splitCount;
        return $row;
    }

    public function searchAction()
    {
        $result = $this->searchBase('clients.client', [
            'enabled', 'name', 'owner_user', 'enable_vless', 'enable_hysteria', 'enable_awg',
            'awg_address', 'exit_node', 'fallback_exit_node', 'exit_failover_override',
            'quota_gb', 'expiry_date'
        ], 'name');

        if (empty($result['rows']) || !is_array($result['rows'])) {
            return $result;
        }

        try {
            $general = new General();
            $exitModel = new ExitNode();
            $exitMap = [];
            foreach ($exitModel->exitnodes->exitnode->iterateItems() as $uuid => $node) {
                $exitMap[$uuid] = $node->getNodes();
            }
            $health = ExitNodeResolver::loadHealthState();
            $globalPolicy = (string)$general->exit_failover_policy ?: 'fallback_then_direct';
            $usageMap = $this->loadUsageMap();
            $userModel = new User();
            $userMap = [];
            foreach ($userModel->users->user->iterateItems() as $uUuid => $uNode) {
                $userMap[$uUuid] = $uNode->getNodes();
            }

            $clientModel = new Client();
            foreach ($result['rows'] as &$row) {
                $uuid = $row['uuid'] ?? '';
                $rawNode = $clientModel->clients->client->$uuid ?? null;
                $clientArr = $rawNode ? $rawNode->getNodes() : $row;
                $row = $this->enrichClientRow($row, $clientArr, $exitMap, $health, $globalPolicy, $usageMap, $userMap);
            }
            unset($row);
        } catch (\Throwable $e) {
            // Return base search rows even if optional stats/exit enrichment fails
        }

        return $result;
    }

    public function groupedAction()
    {
        $general = new General();
        $exitModel = new ExitNode();
        $exitMap = [];
        foreach ($exitModel->exitnodes->exitnode->iterateItems() as $eUuid => $eNode) {
            $exitMap[$eUuid] = $eNode->getNodes();
        }
        $health = ExitNodeResolver::loadHealthState();
        $globalPolicy = (string)$general->exit_failover_policy ?: 'fallback_then_direct';
        $usageMap = $this->loadUsageMap();

        $userModel = new User();
        $userMap = [];
        $usersOut = [];
        foreach ($userModel->users->user->iterateItems() as $uUuid => $uNode) {
            $uArr = $uNode->getNodes();
            $userMap[$uUuid] = $uArr;
            $usersOut[$uUuid] = [
                'uuid' => (string)$uUuid,
                'enabled' => (string)($uArr['enabled'] ?? '0'),
                'username' => (string)($uArr['username'] ?? ''),
                'display_name' => (string)($uArr['display_name'] ?? ''),
                'email' => (string)($uArr['email'] ?? ''),
                'opnsense_user' => (string)($uArr['opnsense_user'] ?? ''),
                'max_clients' => (int)($uArr['max_clients'] ?? 0),
                'quota_gb' => (int)($uArr['quota_gb'] ?? 0),
                'expiry_date' => (string)($uArr['expiry_date'] ?? ''),
                'default_exit_node' => (string)($uArr['default_exit_node'] ?? ''),
                'used_bytes' => 0,
                'online_count' => 0,
                'device_count' => 0,
                'devices' => [],
            ];
        }

        $clientModel = new Client();
        $unattached = [];
        foreach ($clientModel->clients->client->iterateItems() as $cUuid => $cNode) {
            $cArr = $cNode->getNodes();
            $baseRow = [
                'uuid' => (string)$cUuid,
                'enabled' => (string)($cArr['enabled'] ?? '0'),
                'name' => (string)($cArr['name'] ?? ''),
                'owner_user' => (string)($cArr['owner_user'] ?? ''),
                'enable_vless' => (string)($cArr['enable_vless'] ?? '0'),
                'enable_hysteria' => (string)($cArr['enable_hysteria'] ?? '0'),
                'enable_awg' => (string)($cArr['enable_awg'] ?? '0'),
                'awg_address' => (string)($cArr['awg_address'] ?? ''),
                'exit_node' => (string)($cArr['exit_node'] ?? ''),
                'fallback_exit_node' => (string)($cArr['fallback_exit_node'] ?? ''),
                'exit_failover_override' => (string)($cArr['exit_failover_override'] ?? 'inherit'),
                'quota_gb' => (int)($cArr['quota_gb'] ?? 0),
                'expiry_date' => (string)($cArr['expiry_date'] ?? ''),
            ];
            $row = $this->enrichClientRow($baseRow, $cArr, $exitMap, $health, $globalPolicy, $usageMap, $userMap);
            $ownerUuid = $row['owner_user_uuid'];
            if ($ownerUuid !== '' && isset($usersOut[$ownerUuid])) {
                $usersOut[$ownerUuid]['devices'][] = $row;
                $usersOut[$ownerUuid]['device_count']++;
                $usersOut[$ownerUuid]['used_bytes'] += ($row['tx_bytes'] + $row['rx_bytes']);
                if ($row['online'] === '1') {
                    $usersOut[$ownerUuid]['online_count']++;
                }
            } else {
                $unattached[] = $row;
            }
        }

        foreach ($usersOut as &$u) {
            usort($u['devices'], fn($a, $b) => strcasecmp($a['name'], $b['name']));
        }
        unset($u);
        $usersList = array_values($usersOut);
        usort($usersList, fn($a, $b) => strcasecmp($a['username'], $b['username']));
        usort($unattached, fn($a, $b) => strcasecmp($a['name'], $b['name']));

        return [
            'status' => 'ok',
            'users' => $usersList,
            'unattached' => $unattached,
        ];
    }

    public function assignAction($uuid = null)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $uuid = trim((string)$uuid);
        $clientModel = new Client();
        $node = $clientModel->clients->client->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found', 'message' => 'Device not found'];
        }
        $ownerUser = trim((string)$this->request->getPost('owner_user', 'string', ''));
        if ($ownerUser !== '') {
            $userModel = new User();
            if (($userModel->users->user->$ownerUser ?? null) === null) {
                return ['status' => 'error', 'message' => 'Target user not found'];
            }
        }
        $node->owner_user = $ownerUser;
        $clientModel->serializeToConfig();
        Config::getInstance()->save();
        return ['status' => 'ok', 'uuid' => $uuid, 'owner_user' => $ownerUser];
    }

    public function getAction($uuid = null)
    {
        $res = $this->getBase('client', 'clients.client', $uuid);
        if ($uuid === null && isset($res['client']) && is_array($res['client'])) {
            $general = new General();
            $clientModel = new Client();
            $res['client']['enabled'] = '1';
            $anyGlobal = (string)$general->xray_enabled === '1'
                || (string)$general->hysteria_enabled === '1'
                || (string)$general->awg_enabled === '1';
            $res['client']['enable_vless'] = (!$anyGlobal || (string)$general->xray_enabled === '1') ? '1' : '0';
            $res['client']['enable_hysteria'] = (!$anyGlobal || (string)$general->hysteria_enabled === '1') ? '1' : '0';
            $res['client']['enable_awg'] = (!$anyGlobal || (string)$general->awg_enabled === '1') ? '1' : '0';
            $res['client']['quota_gb'] = '0';
            $res['client']['enable_backup_servers'] = '0';
            if (empty($res['client']['vless_uuid'])) {
                $res['client']['vless_uuid'] = ConfigExporter::generateUuidV4();
            }
            if (empty($res['client']['hysteria_password'])) {
                $res['client']['hysteria_password'] = ConfigExporter::generatePassword(24);
            }
            if (empty($res['client']['awg_private_key']) || empty($res['client']['awg_public_key'])) {
                try {
                    $pair = ConfigExporter::generateWireGuardKeypair();
                    $res['client']['awg_private_key'] = $pair['private_key'];
                    $res['client']['awg_public_key'] = $pair['public_key'];
                } catch (\Throwable $e) {
                    // Leave blank if WireGuard keygen unavailable
                }
            }
            if (empty($res['client']['awg_address'])) {
                $subnet = trim((string)$general->awg_subnet) ?: '10.66.66.1/24';
                $res['client']['awg_address'] = $clientModel->allocateNextAwgAddress($subnet);
            }
            if (empty($res['client']['awg_address_v6']) && (string)$general->ipv6_enabled === '1') {
                $subnetV6 = trim((string)$general->awg_subnet_v6);
                if ($subnetV6 !== '') {
                    $res['client']['awg_address_v6'] = $clientModel->allocateNextAwgAddressV6($subnetV6);
                }
            }
            $prefillOwner = trim((string)$this->request->getQuery('owner_user', 'string', ''));
            if ($prefillOwner !== '') {
                $userModel = new User();
                $uNode = $userModel->users->user->$prefillOwner ?? null;
                if ($uNode !== null) {
                    if (is_array($res['client']['owner_user'] ?? null)) {
                        foreach ($res['client']['owner_user'] as $k => &$opt) {
                            if (is_array($opt)) {
                                $opt['selected'] = ((string)$k === $prefillOwner) ? 1 : 0;
                            }
                        }
                        unset($opt);
                    } else {
                        $res['client']['owner_user'] = $prefillOwner;
                    }
                    $defaultExit = trim((string)$uNode->default_exit_node);
                    if ($defaultExit !== '') {
                        if (is_array($res['client']['exit_node'] ?? null)) {
                            foreach ($res['client']['exit_node'] as $k => &$opt) {
                                if (is_array($opt)) {
                                    $opt['selected'] = ((string)$k === $defaultExit) ? 1 : 0;
                                }
                            }
                            unset($opt);
                        } else {
                            $res['client']['exit_node'] = $defaultExit;
                        }
                    }
                    if (empty($res['client']['name'])) {
                        $res['client']['name'] = (string)$uNode->username . '-';
                    }
                }
            }
        }
        return $res;
    }

    public function addAction()
    {
        return $this->addBase('client', 'clients.client', function ($node) {
            $this->populateDefaults($node);
        });
    }

    public function setAction($uuid = null)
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
            'vless_xhttp_uri' => $bundle['vless_xhttp_uri'] ?? '',
            'hysteria2_uri' => $bundle['hysteria2_uri'],
            'awg_conf' => $bundle['awg_conf'],
            'wg_plain_conf' => $bundle['wg_plain_conf'] ?? '',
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
        $raw = $backend->configdpRun('stealthtunnels resetusage', [$uuid]);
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

    /**
     * Bulk action across selected client UUIDs (enable, disable, reset_usage).
     */
    public function bulkAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $op = strtolower(trim((string)$this->request->getPost('op', 'string', '')));
        if (!in_array($op, ['enable', 'disable', 'reset_usage'], true)) {
            return ['status' => 'error', 'message' => 'Invalid bulk operation'];
        }
        $rawUuids = $this->request->getPost('uuids');
        if (is_string($rawUuids)) {
            $rawUuids = array_filter(array_map('trim', explode(',', $rawUuids)));
        }
        if (!is_array($rawUuids) || empty($rawUuids)) {
            return ['status' => 'error', 'message' => 'No clients selected'];
        }
        $count = 0;
        if ($op === 'reset_usage') {
            $backend = new Backend();
            foreach ($rawUuids as $u) {
                $clean = preg_replace('/[^a-zA-Z0-9_-]/', '', (string)$u);
                if ($clean !== '') {
                    $backend->configdpRun('stealthtunnels resetusage', [$clean]);
                    $count++;
                }
            }
            return ['status' => 'ok', 'op' => $op, 'count' => $count];
        }
        $clientModel = new Client();
        $flag = ($op === 'enable') ? '1' : '0';
        foreach ($rawUuids as $u) {
            $clean = (string)$u;
            $node = $clientModel->clients->client->$clean ?? null;
            if ($node !== null) {
                $node->enabled = $flag;
                $count++;
            }
        }
        if ($count > 0) {
            $clientModel->serializeToConfig();
            Config::getInstance()->save();
        }
        return ['status' => 'ok', 'op' => $op, 'count' => $count];
    }
}
