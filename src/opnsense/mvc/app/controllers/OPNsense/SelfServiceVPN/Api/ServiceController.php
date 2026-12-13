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
        $decoded = json_decode($raw, true);
        if (is_array($decoded) && ($decoded['status'] ?? '') === 'error') {
            return $decoded;
        }
        $model = new \OPNsense\SelfServiceVPN\General();
        if ((string)$model->enabled === '1') {
            $backend->configdRun('selfservicevpn daemon.restart');
        } else {
            $backend->configdRun('selfservicevpn stop');
        }
        if (is_array($decoded)) {
            return $decoded;
        }
        if ($raw === '' || stripos($raw, 'error') !== false || stripos($raw, 'fatal') !== false) {
            return [
                'status' => 'error',
                'message' => $raw !== '' ? $raw : 'Reconfigure failed — check Diagnostics -> Live Logs.',
                'recommendation' => 'Check Diagnostics -> Live Logs and run the Censorship & Core Audit for remediation steps.',
            ];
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
    private static function flattenNodeValues($data)
    {
        if (!is_array($data)) {
            return $data;
        }
        // Detect OPNsense OptionField / ModelRelationField option map:
        // [key => ['value' => ..., 'selected' => 0|1], ...]
        $isOptionMap = !empty($data);
        foreach ($data as $entry) {
            if (!is_array($entry) || !array_key_exists('selected', $entry) || !array_key_exists('value', $entry)) {
                $isOptionMap = false;
                break;
            }
        }
        if ($isOptionMap) {
            $selected = [];
            foreach ($data as $k => $entry) {
                if (!empty($entry['selected'])) {
                    $selected[] = (string)$k;
                }
            }
            return implode(',', $selected);
        }
        $out = [];
        foreach ($data as $k => $v) {
            $out[$k] = self::flattenNodeValues($v);
        }
        return $out;
    }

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
            'version' => '1.0.0',
            'exported_at' => gmdate('c'),
            'data' => [],
        ];
        foreach ($models as $key => $m) {
            $snapshot['data'][$key] = self::flattenNodeValues($m->getNodes());
        }
        return ['status' => 'ok', 'snapshot' => $snapshot];
    }

    /**
     * Restore all plugin models from a previously exported plugin JSON snapshot.
     * Validates every included model before writing to config.xml.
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
        if (!is_array($decoded) || !isset($decoded['data']) || !is_array($decoded['data'])) {
            return ['status' => 'error', 'message' => 'Invalid snapshot format'];
        }
        $ver = (string)($decoded['version'] ?? '1.0.0');
        if (!in_array($ver, ['1.0.0', '1.1.0'], true)) {
            return ['status' => 'error', 'message' => 'Unsupported snapshot version: ' . $ver];
        }

        // Order matters so relation targets (ExitNode, BackupServer, User) exist before Client.
        $modelMap = [
            'general' => [\OPNsense\SelfServiceVPN\General::class, null],
            'exit_nodes' => [\OPNsense\SelfServiceVPN\ExitNode::class, 'exitnodes.exitnode'],
            'backup_servers' => [\OPNsense\SelfServiceVPN\BackupServer::class, 'backupservers.backupserver'],
            'mesh_peers' => [\OPNsense\SelfServiceVPN\MeshPeer::class, 'meshpeers.peer'],
            'routing_lists' => [\OPNsense\SelfServiceVPN\RoutingList::class, 'lists.list'],
            'routing_profiles' => [\OPNsense\SelfServiceVPN\RoutingProfile::class, 'profiles.profile'],
            'users' => [\OPNsense\SelfServiceVPN\User::class, 'users.user'],
            'clients' => [\OPNsense\SelfServiceVPN\Client::class, 'clients.client'],
        ];

        $toSave = [];
        $allValidations = [];
        $importedCounts = [];

        $config = \OPNsense\Core\Config::getInstance();
        foreach ($modelMap as $key => [$cls, $itemsPath]) {
            if (!isset($decoded['data'][$key]) || !is_array($decoded['data'][$key])) {
                continue;
            }
            $model = new $cls();
            $model->setNodes(self::flattenNodeValues($decoded['data'][$key]));
            $valMessages = $model->performValidation();
            if (count($valMessages) > 0) {
                foreach ($valMessages as $msg) {
                    $allValidations[$key . '.' . $msg->getField()] = $msg->getMessage();
                }
            } else {
                // Serialize in dependency order so downstream ModelRelationField checks see imported targets.
                $model->serializeToConfig();
            }
            $toSave[$key] = $model;
            if ($itemsPath === null) {
                $importedCounts[$key] = 1;
            } else {
                $parts = explode('.', $itemsPath);
                $node = $decoded['data'][$key];
                foreach ($parts as $p) {
                    $node = is_array($node) && isset($node[$p]) ? $node[$p] : [];
                }
                $importedCounts[$key] = is_array($node) ? count($node) : 0;
            }
        }

        if (empty($toSave)) {
            return ['status' => 'error', 'message' => 'Snapshot contained no recognized model data'];
        }
        if (!empty($allValidations)) {
            $config->forceReload();
            return [
                'status' => 'error',
                'result' => 'failed',
                'validations' => $allValidations,
                'message' => 'Validation failed; no changes were saved.',
            ];
        }

        $config->save();
        return [
            'status' => 'ok',
            'result' => 'saved',
            'imported' => $importedCounts,
            'message' => 'Configuration snapshot imported. Click Apply & Reload Services to activate.',
        ];
    }

    /**
     * Send a test notification via configured Webhook/Telegram channels.
     */
    public function testNotifyAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn testnotify'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'error', 'message' => $raw !== '' ? $raw : 'Failed to send test notification'];
    }

    /**
     * Trigger immediate sync of custom & active preset lists (or a single list ref).
     */
    public function syncListsAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $listRef = trim((string)$this->request->getPost('list_ref', ''));
        if ($listRef !== '' && preg_match('/^[a-z0-9-]+\/[a-z0-9-]+$/', $listRef)) {
            $raw = trim((string)$backend->configdpRun('selfservicevpn synclist', [$listRef]));
        } else {
            $raw = trim((string)$backend->configdRun('selfservicevpn synclists'));
        }
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['status' => 'error', 'message' => $raw !== '' ? $raw : 'List sync failed'];
    }

    /**
     * Probe the configured Reality dest SNI target for TLS 1.3 + HTTP/2 and handshake latency.
     */
    public function testRealityAction()
    {
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('selfservicevpn testreality'));
        $decoded = json_decode($raw, true);
        if (is_array($decoded)) {
            return $decoded;
        }
        return ['ok' => false, 'error' => $raw !== '' ? $raw : 'Reality probe failed'];
    }
}
