<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;
use OPNsense\Core\Config;
use OPNsense\SelfServiceVPN\ConfigExporter;
use OPNsense\SelfServiceVPN\General;

class UserController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'user';
    protected static $internalModelClass = 'OPNsense\SelfServiceVPN\User';

    public function searchAction()
    {
        $res = $this->searchBase('users.user', [
            'enabled', 'username', 'display_name', 'email', 'opnsense_user',
            'max_clients', 'quota_gb', 'expiry_date', 'default_exit_node',
            'allow_exit_nodes', 'subscription_token'
        ], 'username');
        if (empty($res['rows']) || !is_array($res['rows'])) {
            return $res;
        }
        try {
            $usagePath = '/var/db/selfservicevpn_usage.json';
            $usage = [];
            if (is_file($usagePath)) {
                $raw = @file_get_contents($usagePath);
                $dec = is_string($raw) ? json_decode($raw, true) : null;
                if (is_array($dec)) {
                    $usage = $dec;
                }
            }
            $clientModel = new \OPNsense\SelfServiceVPN\Client();
            $usedByUser = [];
            $countByUser = [];
            $onlineByUser = [];
            foreach ($clientModel->clients->client->iterateItems() as $cUuid => $cNode) {
                $owner = (string)$cNode->owner_user;
                if ($owner === '') {
                    continue;
                }
                $countByUser[$owner] = ($countByUser[$owner] ?? 0) + 1;
                $u = $usage[$cUuid] ?? null;
                if (is_array($u)) {
                    $tot = (int)($u['tx_bytes'] ?? 0) + (int)($u['rx_bytes'] ?? 0);
                    $usedByUser[$owner] = ($usedByUser[$owner] ?? 0) + $tot;
                    if (!empty($u['online'])) {
                        $onlineByUser[$owner] = ($onlineByUser[$owner] ?? 0) + 1;
                    }
                }
            }
            foreach ($res['rows'] as &$row) {
                $uUuid = (string)($row['uuid'] ?? '');
                $used = (int)($usedByUser[$uUuid] ?? 0);
                $devCount = (int)($countByUser[$uUuid] ?? 0);
                $onlineCount = (int)($onlineByUser[$uUuid] ?? 0);
                $maxClients = (int)($row['max_clients'] ?? 0);
                $qgb = (int)($row['quota_gb'] ?? 0);
                $usedGb = round($used / 1073741824, 2);
                $row['used_bytes'] = $used;
                $row['device_count'] = $devCount;
                $row['online_count'] = $onlineCount;
                $row['devices_display'] = $onlineCount . ' online / ' . $devCount . ($maxClients > 0 ? ' (max ' . $maxClients . ')' : ' (∞)');
                $row['quota_display'] = $qgb > 0 ? ($usedGb . ' / ' . $qgb . ' GB') : ($usedGb . ' GB / ∞');
            }
            unset($row);
        } catch (\Throwable $e) {
            // Keep grid usable even if usage enrichment fails
        }
        return $res;
    }

    public function getAction($uuid = null)
    {
        $res = $this->getBase('user', 'users.user', $uuid);
        if (isset($res['user']) && is_array($res['user'])) {
            $res['user']['send_invite'] = '0';
        }
        if ($uuid === null && isset($res['user']) && is_array($res['user'])) {
            $general = new General();
            $res['user']['enabled'] = '1';
            $rawDefaultMax = trim((string)$general->portal_default_max_clients);
            $res['user']['max_clients'] = ($rawDefaultMax !== '' && is_numeric($rawDefaultMax)) ? (string)max(0, (int)$rawDefaultMax) : '5';
            $res['user']['quota_gb'] = '0';
            $res['user']['allow_exit_nodes'] = ((string)$general->portal_allow_exit_node_pick === '0') ? '0' : '1';
            $res['user']['allow_backup_servers'] = '0';
            if (empty($res['user']['subscription_token'])) {
                $res['user']['subscription_token'] = ConfigExporter::generateToken(24);
            }
        }
        return $res;
    }

    private function dispatchInvite(string $uuid): array
    {
        if (!preg_match('/^[0-9a-fA-F-]{8,64}$/', $uuid)) {
            return ['status' => 'error', 'message' => 'Invalid user UUID'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdpRun('selfservicevpn sendinvite', [$uuid]));
        $dec = $raw !== '' ? json_decode($raw, true) : null;
        if (is_array($dec) && isset($dec['status'])) {
            return [
                'status' => $dec['status'] === 'ok' ? 'ok' : 'error',
                'message' => (string)($dec['message'] ?? ($dec['status'] === 'ok' ? 'Invitation email sent.' : 'Failed to send invitation email.')),
            ];
        }
        return [
            'status' => 'error',
            'message' => $raw !== '' ? $raw : 'Failed to invoke sendinvite action.',
        ];
    }

    public function addAction()
    {
        $wantsInvite = false;
        $hasEmail = false;
        $res = $this->addBase('user', 'users.user', function ($node) use (&$wantsInvite, &$hasEmail) {
            if (trim((string)$node->subscription_token) === '') {
                $node->subscription_token = ConfigExporter::generateToken(24);
            }
            if ((string)$node->send_invite === '1') {
                $wantsInvite = true;
                $hasEmail = trim((string)$node->email) !== '';
                $node->send_invite = '0';
            }
        });
        if (is_array($res) && ($res['result'] ?? '') === 'saved' && $wantsInvite) {
            if (!$hasEmail) {
                $res['invite_status'] = 'skipped';
                $res['invite_message'] = 'Skipped invitation: user has no email address set.';
            } else {
                $savedUuid = (string)($res['uuid'] ?? '');
                $inv = $this->dispatchInvite($savedUuid);
                $res['invite_status'] = $inv['status'];
                $res['invite_message'] = $inv['message'];
            }
        }
        return $res;
    }

    public function setAction($uuid = null)
    {
        $wantsInvite = false;
        $hasEmail = false;
        $res = $this->setBase('user', 'users.user', $uuid, function ($node) use (&$wantsInvite, &$hasEmail) {
            if (trim((string)$node->subscription_token) === '') {
                $node->subscription_token = ConfigExporter::generateToken(24);
            }
            if ((string)$node->send_invite === '1') {
                $wantsInvite = true;
                $hasEmail = trim((string)$node->email) !== '';
                $node->send_invite = '0';
            }
        });
        if (is_array($res) && ($res['result'] ?? '') === 'saved' && $wantsInvite) {
            if (!$hasEmail) {
                $res['invite_status'] = 'skipped';
                $res['invite_message'] = 'Skipped invitation: user has no email address set.';
            } else {
                $savedUuid = (string)($res['uuid'] ?? $uuid ?? '');
                $inv = $this->dispatchInvite($savedUuid);
                $res['invite_status'] = $inv['status'];
                $res['invite_message'] = $inv['message'];
            }
        }
        return $res;
    }

    public function sendInviteAction($uuid)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $model = $this->getModel();
        $node = $model->users->user->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'error', 'message' => 'User not found'];
        }
        if (trim((string)$node->email) === '') {
            return ['status' => 'error', 'message' => 'User has no email address set'];
        }
        return $this->dispatchInvite((string)$uuid);
    }

    public function delAction($uuid)
    {
        if (!$this->request->isPost()) {
            return ['result' => 'failed'];
        }
        $cascade = ($this->request->getQuery('cascade') === '1' || $this->request->getPost('cascade') === '1');
        $clientModel = new \OPNsense\SelfServiceVPN\Client();
        $toDelete = [];
        $changed = false;
        foreach ($clientModel->clients->client->iterateItems() as $cUuid => $cNode) {
            if ((string)$cNode->owner_user === (string)$uuid) {
                if ($cascade) {
                    $toDelete[] = $cUuid;
                } else {
                    $cNode->owner_user = '';
                    $changed = true;
                }
            }
        }
        foreach ($toDelete as $cUuid) {
            $clientModel->clients->client->del($cUuid);
            $changed = true;
        }
        if ($changed) {
            $clientModel->serializeToConfig();
            Config::getInstance()->save();
        }
        return $this->delBase('users.user', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('users.user', $uuid, $enabled);
    }

    public function exportAction($uuid)
    {
        $model = $this->getModel();
        $node = $model->users->user->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found'];
        }
        $tok = trim((string)$node->subscription_token);
        if ($tok === '') {
            $tok = ConfigExporter::generateToken(24);
            $node->subscription_token = $tok;
            $model->serializeToConfig();
            Config::getInstance()->save();
        }
        $general = (new General())->getNodes();
        $pubUrl = rtrim(trim((string)($general['portal_public_url'] ?? '')), '/');
        return [
            'status' => 'ok',
            'username' => (string)$node->username,
            'subscription_token' => $tok,
            'sub_path' => '/sub/' . $tok,
            'sub_url' => $pubUrl !== '' ? ($pubUrl . '/sub/' . $tok) : '',
        ];
    }

    public function rotateTokenAction($uuid)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $model = $this->getModel();
        $node = $model->users->user->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found'];
        }
        $tok = ConfigExporter::generateToken(24);
        $node->subscription_token = $tok;
        $model->serializeToConfig();
        Config::getInstance()->save();
        $general = (new General())->getNodes();
        $pubUrl = rtrim(trim((string)($general['portal_public_url'] ?? '')), '/');
        return [
            'status' => 'ok',
            'username' => (string)$node->username,
            'subscription_token' => $tok,
            'sub_path' => '/sub/' . $tok,
            'sub_url' => $pubUrl !== '' ? ($pubUrl . '/sub/' . $tok) : '',
        ];
    }
}
