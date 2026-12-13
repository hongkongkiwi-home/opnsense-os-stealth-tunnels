<?php

namespace OPNsense\StealthTunnels\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;
use OPNsense\StealthTunnels\ConfigExporter;

class MeshController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'peer';
    protected static $internalModelClass = 'OPNsense\StealthTunnels\MeshPeer';

    public function searchAction()
    {
        return $this->searchBase(
            'meshpeers.peer',
            ['enabled', 'peer_id', 'peer_name', 'peer_api_url', 'max_connections', 'max_bandwidth_mbps', 'notes'],
            'peer_name'
        );
    }

    public function getAction($uuid = null)
    {
        $res = $this->getBase('peer', 'meshpeers.peer', $uuid);
        if ($uuid === null && isset($res['peer']) && is_array($res['peer'])) {
            $res['peer']['enabled'] = '1';
            $res['peer']['max_connections'] = '0';
            $res['peer']['max_bandwidth_mbps'] = '0';
            if (empty($res['peer']['peer_id'])) {
                $res['peer']['peer_id'] = 'peer-' . strtolower(substr(ConfigExporter::generateToken(8), 0, 8));
            }
            if (empty($res['peer']['vless_uuid'])) {
                $res['peer']['vless_uuid'] = ConfigExporter::generateUuidV4();
            }
            if (empty($res['peer']['shared_secret'])) {
                $res['peer']['shared_secret'] = ConfigExporter::generateToken(32);
            }
        }
        return $res;
    }

    public function addAction()
    {
        return $this->addBase('peer', 'meshpeers.peer', function ($node) {
            if (trim((string)$node->peer_id) === '') {
                $node->peer_id = 'peer-' . strtolower(substr(ConfigExporter::generateToken(8), 0, 8));
            }
            if (trim((string)$node->vless_uuid) === '') {
                $node->vless_uuid = ConfigExporter::generateUuidV4();
            }
            if (trim((string)$node->shared_secret) === '') {
                $node->shared_secret = ConfigExporter::generateToken(32);
            }
        });
    }

    public function setAction($uuid = null)
    {
        return $this->setBase('peer', 'meshpeers.peer', $uuid);
    }

    public function delAction($uuid = null)
    {
        return $this->delBase('meshpeers.peer', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('meshpeers.peer', $uuid, $enabled);
    }

    /**
     * Generate a short-lived, single-use `stealthtunnels-mesh://...` invite token for another OPNsense router to pair.
     */
    public function createInviteAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('stealthtunnels meshinvite'));
        $decoded = json_decode($raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'error', 'raw' => $raw];
    }

    /**
     * Pair with a remote OPNsense router using its `stealthtunnels-mesh://...` invite token.
     */
    public function joinAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $token = trim((string)$this->request->getPost('token', 'string', ''));
        if ($token === '' || strpos($token, 'stealthtunnels-mesh://') !== 0) {
            return ['status' => 'error', 'message' => 'Valid stealthtunnels-mesh:// invite token is required'];
        }
        // Only allow safe base64url + scheme chars to pass through configd
        if (!preg_match('/^stealthtunnels-mesh:\/\/[A-Za-z0-9_\-]+$/', $token)) {
            return ['status' => 'error', 'message' => 'Invalid invite token format'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdpRun('stealthtunnels meshpair', [$token]));
        $decoded = json_decode($raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'error', 'raw' => $raw];
    }

    /**
     * Trigger an immediate mesh heartbeat sync across all paired mesh_peer ExitNodes.
     */
    public function syncAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdRun('stealthtunnels meshsync'));
        $decoded = json_decode($raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'raw' => $raw];
    }

    /**
     * Revoke a paired mesh peer by UUID (best-effort remote notify + local removal + reconfigure).
     */
    public function revokeAction($uuid = null)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $id = trim((string)$uuid);
        if ($id === '' || !preg_match('/^[A-Za-z0-9\-]+$/', $id)) {
            return ['status' => 'error', 'message' => 'Invalid peer UUID'];
        }
        $backend = new Backend();
        $raw = trim((string)$backend->configdpRun('stealthtunnels meshrevoke', [$id]));
        $decoded = json_decode($raw, true);
        return is_array($decoded) ? $decoded : ['status' => 'ok', 'raw' => $raw];
    }
}
