<?php

namespace OPNsense\StealthTunnels\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;
use OPNsense\StealthTunnels\ExitNodeResolver;

class ExitNodeController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'exitnode';
    protected static $internalModelClass = 'OPNsense\StealthTunnels\ExitNode';

    public function searchAction()
    {
        $result = $this->searchBase('exitnodes.exitnode', [
            'enabled', 'name', 'tag', 'country_code', 'country_name', 'city',
            'provider_type', 'protocol', 'host', 'port', 'ip_family',
            'max_bandwidth_mbps', 'max_connections', 'overload_action',
            'priority', 'allow_self_service'
        ], 'priority');

        if (empty($result['rows']) || !is_array($result['rows'])) {
            return $result;
        }

        try {
            $health = ExitNodeResolver::loadHealthState();
            foreach ($result['rows'] as &$row) {
                $uuid = $row['uuid'] ?? '';
                $h = $health[$uuid] ?? null;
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
}
