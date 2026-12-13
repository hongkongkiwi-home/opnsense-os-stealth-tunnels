<?php

namespace OPNsense\StealthTunnels\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;
use OPNsense\StealthTunnels\ConfigExporter;
use OPNsense\StealthTunnels\ExitNodeResolver;
use OPNsense\StealthTunnels\ProxyCheapSync;

class ExitNodeController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'exitnode';
    protected static $internalModelClass = 'OPNsense\StealthTunnels\ExitNode';

    public function searchAction()
    {
        try {
            ProxyCheapSync::reconcileIfChanged();
        } catch (\Throwable $e) {
            // Never block Exit Nodes grid on cross-plugin reconciliation errors
        }

        $result = $this->searchBase('exitnodes.exitnode', [
            'enabled', 'name', 'tag', 'country_code', 'country_name', 'city',
            'provider_type', 'protocol', 'host', 'port', 'ip_family',
            'max_bandwidth_mbps', 'max_connections', 'overload_action',
            'priority', 'allow_self_service', 'via_exit_node', 'tls_sni',
            'tls_insecure', 'external_source', 'external_ref'
        ], 'priority');

        if (empty($result['rows']) || !is_array($result['rows'])) {
            return $result;
        }

        $nameMap = [];
        foreach ($this->getModel()->exitnodes->exitnode->iterateItems() as $eUuid => $en) {
            $nameMap[$eUuid] = (string)$en->name;
        }

        try {
            $health = ExitNodeResolver::loadHealthState();
            foreach ($result['rows'] as &$row) {
                $uuid = $row['uuid'] ?? '';
                $h = $health[$uuid] ?? null;
                $via = trim((string)($row['via_exit_node'] ?? ''));
                $row['via_exit_name'] = ($via !== '' && isset($nameMap[$via])) ? $nameMap[$via] : '';
                $row['flag'] = ExitNodeResolver::countryFlag((string)($row['country_code'] ?? ''));
                $row['healthy'] = $h === null ? 'unknown' : (!empty($h['healthy']) ? '1' : '0');
                $row['congested'] = !empty($h['congested']) ? '1' : '0';
                $row['latency_ms'] = $h['latency_ms'] ?? null;
                $row['exit_ip'] = $h['exit_ip'] ?? '';
                $row['exit_ip_v4'] = $h['exit_ip_v4'] ?? '';
                $row['exit_ip_v6'] = $h['exit_ip_v6'] ?? '';
                $row['active_connections'] = (int)($h['active_connections'] ?? 0);
                $row['current_mbps'] = (float)($h['current_mbps'] ?? 0);
                $row['last_checked'] = $h['checked_at'] ?? '';
                $row['checked_at'] = $h['checked_at'] ?? '';
                $row['last_error'] = $h['error'] ?? '';
            }
            unset($row);
        } catch (\Throwable $e) {
            // Return base search rows even if health state loading fails
        }

        return $result;
    }

    public function getAction($uuid = null)
    {
        $res = $this->getBase('exitnode', 'exitnodes.exitnode', $uuid);
        if (isset($res['exitnode']) && is_array($res['exitnode'])) {
            $selected = is_string($res['exitnode']['fallback_exit_node'] ?? '')
                ? trim($res['exitnode']['fallback_exit_node'])
                : '';
            $opts = [
                '' => [
                    'value' => gettext('None (Use Policy)'),
                    'selected' => $selected === '' ? 1 : 0,
                ],
            ];
            foreach ($this->getModel()->exitnodes->exitnode->iterateItems() as $eUuid => $en) {
                if ($uuid !== null && $eUuid === $uuid) {
                    continue;
                }
                $opts[$eUuid] = [
                    'value' => (string)$en->name,
                    'selected' => ($selected === $eUuid) ? 1 : 0,
                ];
            }
            $res['exitnode']['fallback_exit_node'] = $opts;

            $selectedVia = is_string($res['exitnode']['via_exit_node'] ?? '')
                ? trim($res['exitnode']['via_exit_node'])
                : '';
            $viaOpts = [
                '' => [
                    'value' => gettext('Direct via Router WAN (Standalone)'),
                    'selected' => $selectedVia === '' ? 1 : 0,
                ],
            ];
            foreach ($this->getModel()->exitnodes->exitnode->iterateItems() as $eUuid => $en) {
                if ($uuid !== null && $eUuid === $uuid) {
                    continue;
                }
                // Prevent >2-hop chaining: only offer standalone exit nodes as underlays
                if (trim((string)$en->via_exit_node) !== '') {
                    continue;
                }
                $viaOpts[$eUuid] = [
                    'value' => (string)$en->name . ' (' . strtoupper((string)$en->protocol) . ')',
                    'selected' => ($selectedVia === $eUuid) ? 1 : 0,
                ];
            }
            $res['exitnode']['via_exit_node'] = $viaOpts;

            if ($uuid === null) {
                $res['exitnode']['enabled'] = '1';
                $res['exitnode']['country_code'] = !empty($res['exitnode']['country_code']) ? $res['exitnode']['country_code'] : 'US';
                $res['exitnode']['country_name'] = !empty($res['exitnode']['country_name']) ? $res['exitnode']['country_name'] : 'United States';
                $res['exitnode']['port'] = !empty($res['exitnode']['port']) ? $res['exitnode']['port'] : '1080';
                $res['exitnode']['udp_enabled'] = '1';
                $res['exitnode']['max_bandwidth_mbps'] = '0';
                $res['exitnode']['max_connections'] = '0';
                $res['exitnode']['priority'] = '100';
                $res['exitnode']['allow_self_service'] = '1';
                $res['exitnode']['health_check_url'] = !empty($res['exitnode']['health_check_url'])
                    ? $res['exitnode']['health_check_url']
                    : 'https://1.1.1.1/cdn-cgi/trace';
            }
        }
        return $res;
    }

    public function addAction()
    {
        return $this->addBase('exitnode', 'exitnodes.exitnode');
    }

    public function setAction($uuid = null)
    {
        return $this->setBase('exitnode', 'exitnodes.exitnode', $uuid);
    }

    public function delAction($uuid)
    {
        return $this->delBase('exitnodes.exitnode', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('exitnodes.exitnode', $uuid, $enabled);
    }

    public function checkAllAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = $backend->configdRun('stealthtunnels healthcheck');
        $decoded = json_decode((string)$raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'raw' => trim((string)$raw)];
    }

    public function testAction($uuid = null)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $uuid = preg_replace('/[^a-zA-Z0-9_-]/', '', (string)$uuid);
        if ($uuid === '') {
            return ['status' => 'error', 'message' => 'UUID required'];
        }
        $backend = new Backend();
        $raw = $backend->configdpRun('stealthtunnels testexit', [$uuid]);
        $decoded = json_decode((string)$raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'raw' => trim((string)$raw)];
    }

    public function proxyCheapStatusAction()
    {
        return ProxyCheapSync::status();
    }

    public function syncProxyCheapAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        try {
            $res = ProxyCheapSync::reconcile(true, true);
            if (!empty($res['changed'])) {
                $backend = new Backend();
                $res['reconfigure'] = trim((string)$backend->configdRun('stealthtunnels reconfigure'));
            }
            return $res;
        } catch (\Throwable $e) {
            return ['ok' => false, 'status' => 'error', 'message' => $e->getMessage()];
        }
    }

    public function parseUriAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        $raw = (string)$this->request->getPost('uri', '', '');
        return ExitNodeResolver::parseImportUri($raw);
    }

    public function registerWarpAction()
    {
        if (!$this->request->isPost()) {
            return ['ok' => false, 'error' => 'POST required'];
        }
        try {
            $kp = ConfigExporter::generateWireGuardKeypair();
        } catch (\Throwable $e) {
            return ['ok' => false, 'error' => 'Failed to generate WireGuard keypair: ' . $e->getMessage()];
        }
        $payload = json_encode([
            'key' => $kp['public_key'],
            'install_id' => '',
            'fcm_token' => '',
            'tos' => gmdate('Y-m-d\TH:i:s.000\Z'),
            'type' => 'Android',
            'locale' => 'en_US',
            'model' => 'OPNsense',
        ]);
        $ctx = stream_context_create([
            'http' => [
                'method' => 'POST',
                'header' => "Content-Type: application/json\r\nUser-Agent: okhttp/3.12.1\r\n",
                'content' => (string)$payload,
                'timeout' => 12,
                'ignore_errors' => true,
            ],
        ]);
        $resp = @file_get_contents('https://api.cloudflareclient.com/v0a2158/reg', false, $ctx);
        if ($resp === false || $resp === '') {
            return ['ok' => false, 'error' => 'Cloudflare WARP registration request failed (check WAN connectivity).'];
        }
        $data = json_decode($resp, true);
        $peer = $data['config']['peers'][0] ?? null;
        $addrs = $data['config']['interface']['addresses'] ?? null;
        $clientId = (string)($data['config']['client_id'] ?? '');
        if (!is_array($peer) || empty($peer['public_key']) || !is_array($addrs) || empty($addrs['v4'])) {
            return ['ok' => false, 'error' => 'Unexpected response from Cloudflare WARP API.'];
        }
        $reserved = '0,0,0';
        $rawCid = base64_decode($clientId, true);
        if ($rawCid !== false && strlen($rawCid) >= 3) {
            $reserved = ord($rawCid[0]) . ',' . ord($rawCid[1]) . ',' . ord($rawCid[2]);
        }
        $localAddr = $addrs['v4'] . '/32';
        if (!empty($addrs['v6'])) {
            $localAddr .= ', ' . $addrs['v6'] . '/128';
        }
        return [
            'ok' => true,
            'fields' => [
                'name' => 'Cloudflare WARP',
                'provider_type' => 'warp',
                'protocol' => 'warp',
                'host' => 'engage.cloudflareclient.com',
                'port' => '2408',
                'udp_enabled' => '1',
                'ip_family' => !empty($addrs['v6']) ? 'dual_stack' : 'ipv4_only',
                'warp_private_key' => $kp['private_key'],
                'warp_peer_public_key' => (string)$peer['public_key'],
                'warp_local_address' => $localAddr,
                'warp_reserved' => $reserved,
                'warp_mtu' => '1280',
            ],
        ];
    }
}
