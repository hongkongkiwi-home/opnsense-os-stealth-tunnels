<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;
use OPNsense\SelfServiceVPN\ExitNodeResolver;

class ExitNodeController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'exitnode';
    protected static $internalModelClass = 'OPNsense\SelfServiceVPN\ExitNode';

    public function searchAction()
    {
        $result = $this->searchBase('exitnodes.exitnode', [
            'enabled', 'name', 'tag', 'country_code', 'country_name', 'city',
            'provider_type', 'protocol', 'host', 'port', 'ip_family',
            'max_bandwidth_mbps', 'max_connections', 'overload_action',
            'priority', 'allow_self_service'
        ], 'priority');

        $health = ExitNodeResolver::loadHealthState();
        if (!empty($result['rows']) && is_array($result['rows'])) {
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
                $row['last_error'] = $h['error'] ?? '';
            }
            unset($row);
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
        }
        return $res;
    }

    public function addAction()
    {
        return $this->addBase('exitnode', 'exitnodes.exitnode');
    }

    public function setAction($uuid)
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
        $raw = $backend->configdRun('selfservicevpn healthcheck');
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
        $raw = $backend->configdpRun('selfservicevpn testexit', [$uuid]);
        $decoded = json_decode((string)$raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'raw' => trim((string)$raw)];
    }
}
