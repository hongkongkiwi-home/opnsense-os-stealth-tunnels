<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableServiceControllerBase;
use OPNsense\Core\Backend;

class ServiceController extends ApiMutableServiceControllerBase
{
    protected static $internalServiceClass = '\OPNsense\SelfServiceVPN\General';
    protected static $internalServiceTemplate = 'OPNsense/SelfServiceVPN';
    protected static $internalServiceEnabled = 'enabled';
    protected static $internalServiceName = 'selfservicevpn';

    public function reconfigureAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn reconfigure'));
        $model = new \OPNsense\SelfServiceVPN\General();
        if ((string)$model->enabled === '1') {
            $backend->configdRun('selfservicevpn daemon.restart');
        } else {
            $backend->configdRun('selfservicevpn stop');
        }
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'ok', 'output' => $raw];
    }

    public function statsAction()
    {
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn stats'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'error', 'raw' => $raw];
    }

    public function importLiveAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn importlive'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'ok', 'output' => $raw];
    }

    public function healthcheckAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn healthcheck'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'ok', 'output' => $raw];
    }

    public function auditAction()
    {
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn audit'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'error', 'raw' => $raw];
    }

    public function bootstrapCoresAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn bootstrap'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'ok', 'output' => $raw];
    }

    public function listsAction()
    {
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn listpresets'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'error', 'raw' => $raw];
    }

    /**
     * Per-core service control (xray, hysteria, awg, daemon).
     */
    public function coreAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $core = strtolower(trim((string)$this->request->getPost('core', 'string', '')));
        $action = strtolower(trim((string)$this->request->getPost('action', 'string', '')));
        if (!in_array($core, ['xray', 'hysteria', 'awg', 'daemon'], true)) {
            return ['status' => 'error', 'message' => 'Invalid core'];
        }
        if (!in_array($action, ['start', 'stop', 'restart'], true)) {
            return ['status' => 'error', 'message' => 'Invalid action'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdpRun('selfservicevpn corectl', [$core, $action]));
        $decoded = json_decode($raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'output' => $raw];
    }

    /**
     * Tail recent Self-Service VPN / core service logs.
     */
    public function logsAction()
    {
        $source = strtolower(trim((string)$this->request->get('source', 'string', 'all')));
        if (!in_array($source, ['all', 'daemon', 'xray', 'hysteria'], true)) {
            $source = 'all';
        }
        $lines = (int)$this->request->get('lines', 'int', 120);
        if ($lines < 20) {
            $lines = 20;
        } elseif ($lines > 500) {
            $lines = 500;
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdpRun('selfservicevpn logs', [$source, (string)$lines]));
        $decoded = json_decode($raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'source' => $source, 'text' => $raw];
    }

    /**
     * Export a JSON snapshot of the SelfServiceVPN plugin configuration.
     */
    public function exportConfigAction()
    {
        $models = [
            'general' => new \OPNsense\SelfServiceVPN\General(),
            'exit_nodes' => new \OPNsense\SelfServiceVPN\ExitNode(),
            'users' => new \OPNsense\SelfServiceVPN\User(),
            'clients' => new \OPNsense\SelfServiceVPN\Client(),
            'mesh_peers' => new \OPNsense\SelfServiceVPN\MeshPeer(),
            'backup_servers' => new \OPNsense\SelfServiceVPN\BackupServer(),
        ];
        $snapshot = [
            'plugin' => 'os-selfservicevpn',
            'version' => '1.1.0',
            'exported_at' => gmdate('c'),
            'data' => [],
        ];
        foreach ($models as $key => $m) {
            $snapshot['data'][$key] = $m->getNodes();
        }
        return ['status' => 'ok', 'snapshot' => $snapshot];
    }

    /**
     * Restore General settings from a previously exported plugin JSON snapshot.
     */
    public function importConfigAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $rawJson = (string)$this->request->getPost('snapshot', '', '');
        if ($rawJson === '') {
            return ['status' => 'error', 'message' => 'Missing snapshot payload'];
        }
        $decoded = json_decode($rawJson, true);
        if (!is_array($decoded) || !isset($decoded['data']['general']) || !is_array($decoded['data']['general'])) {
            return ['status' => 'error', 'message' => 'Invalid snapshot format'];
        }
        $general = new \OPNsense\SelfServiceVPN\General();
        $general->setNodes($decoded['data']['general']);
        $valMessages = $general->performValidation();
        if (count($valMessages) > 0) {
            $errs = [];
            foreach ($valMessages as $msg) {
                $errs[] = $msg->getField() . ': ' . $msg->getMessage();
            }
            return ['status' => 'error', 'message' => implode('; ', $errs)];
        }
        $general->serializeToConfig();
        \OPNsense\Core\Config::getInstance()->save();
        return ['status' => 'ok', 'message' => 'General settings imported. Click Apply & Reload Services to activate.'];
    }
}
