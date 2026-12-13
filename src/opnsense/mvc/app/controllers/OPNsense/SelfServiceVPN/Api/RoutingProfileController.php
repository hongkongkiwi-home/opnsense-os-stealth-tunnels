<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\SelfServiceVPN\ExitNode;

class RoutingProfileController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'routingprofile';
    protected static $internalModelClass = 'OPNsense\SelfServiceVPN\RoutingProfile';

    private function validateRulesJson(string $raw): ?string
    {
        $trimmed = trim($raw);
        if ($trimmed === '' || $trimmed === '[]') {
            return null;
        }
        $decoded = json_decode($trimmed, true);
        if (!is_array($decoded) || array_keys($decoded) !== range(0, count($decoded) - 1)) {
            return 'rules_json must be a JSON array of rule objects.';
        }
        $validActions = ['exit_node', 'direct', 'block', 'client_direct'];
        $exitModel = new ExitNode();
        $exitUuids = [];
        foreach ($exitModel->exitnodes->exitnode->iterateItems() as $eu => $en) {
            $exitUuids[$eu] = true;
        }
        foreach ($decoded as $idx => $rule) {
            if (!is_array($rule)) {
                return "Rule #{$idx} must be an object.";
            }
            $list = trim((string)($rule['list'] ?? ''));
            if ($list === 'manual') {
                $entries = $rule['entries'] ?? null;
                if (!is_array($entries) || count($entries) < 1) {
                    return "Rule #{$idx} with list 'manual' must include at least one entry.";
                }
                if (count($entries) > 500) {
                    return "Rule #{$idx} with list 'manual' exceeds the 500-entry limit (use Custom & Subscribed Lists for larger lists).";
                }
                foreach ($entries as $eidx => $entry) {
                    if (!is_string($entry) || trim($entry) === '') {
                        return "Rule #{$idx} manual entry #{$eidx} must be a non-empty string.";
                    }
                }
            } elseif (!preg_match('/^[a-z0-9-]+\/[a-z0-9-]+$/', $list)) {
                return "Rule #{$idx} list '{$list}' must be in format <category>/<id>, custom/<tag>, or manual.";
            }
            $action = trim((string)($rule['action'] ?? ''));
            if (!in_array($action, $validActions, true)) {
                return "Rule #{$idx} has invalid action '{$action}'.";
            }
            if ($action === 'exit_node') {
                $eu = trim((string)($rule['exit_node'] ?? ''));
                if ($eu === '' || !isset($exitUuids[$eu])) {
                    return "Rule #{$idx} references an unknown exit node.";
                }
            }
        }
        return null;
    }

    public function searchAction()
    {
        $res = $this->searchBase(
            'profiles.profile',
            ['enabled', 'name', 'description', 'rules_json', 'default_action', 'default_exit_node', 'allow_self_service'],
            'name'
        );
        if (isset($res['rows']) && is_array($res['rows'])) {
            foreach ($res['rows'] as &$row) {
                $rules = json_decode((string)($row['rules_json'] ?? '[]'), true);
                $row['rule_count'] = is_array($rules) ? count($rules) : 0;
            }
            unset($row);
        }
        return $res;
    }

    public function getAction($uuid = null)
    {
        $res = $this->getBase('routingprofile', 'profiles.profile', $uuid);
        if ($uuid === null && isset($res['routingprofile']) && is_array($res['routingprofile'])) {
            $res['routingprofile']['enabled'] = '1';
            $res['routingprofile']['allow_self_service'] = '1';
            $res['routingprofile']['rules_json'] = '[]';
        }
        return $res;
    }

    public function addAction()
    {
        if ($this->request->isPost()) {
            $data = $this->request->getPost('routingprofile');
            if (is_array($data) && isset($data['rules_json'])) {
                $err = $this->validateRulesJson((string)$data['rules_json']);
                if ($err !== null) {
                    return ['result' => 'failed', 'validations' => ['routingprofile.rules_json' => $err]];
                }
            }
        }
        return $this->addBase('routingprofile', 'profiles.profile');
    }

    public function setAction($uuid = null)
    {
        if ($this->request->isPost()) {
            $data = $this->request->getPost('routingprofile');
            if (is_array($data) && isset($data['rules_json'])) {
                $err = $this->validateRulesJson((string)$data['rules_json']);
                if ($err !== null) {
                    return ['result' => 'failed', 'validations' => ['routingprofile.rules_json' => $err]];
                }
            }
        }
        return $this->setBase('routingprofile', 'profiles.profile', $uuid);
    }

    public function delAction($uuid = null)
    {
        return $this->delBase('profiles.profile', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('profiles.profile', $uuid, $enabled);
    }
}
