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
}
