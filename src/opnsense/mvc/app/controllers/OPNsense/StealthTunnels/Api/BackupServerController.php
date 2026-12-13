<?php

namespace OPNsense\StealthTunnels\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\StealthTunnels\ConfigExporter;

class BackupServerController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'backupserver';
    protected static $internalModelClass = 'OPNsense\StealthTunnels\BackupServer';

    public function searchAction()
    {
        return $this->searchBase(
            'backupservers.backupserver',
            ['enabled', 'name', 'provider_type', 'address', 'port', 'host', 'priority', 'allow_self_service', 'notes'],
            'priority'
        );
    }

    public function getAction($uuid = null)
    {
        $res = $this->getBase('backupserver', 'backupservers.backupserver', $uuid);
        if ($uuid === null && isset($res['backupserver']) && is_array($res['backupserver'])) {
            $res['backupserver']['enabled'] = '1';
            $res['backupserver']['port'] = '443';
            $res['backupserver']['path'] = '/?ed=2048';
            $res['backupserver']['tls'] = '1';
            $res['backupserver']['alpn'] = 'h2,http/1.1';
            $res['backupserver']['priority'] = '900';
            $res['backupserver']['allow_self_service'] = '1';
            if (empty($res['backupserver']['uuid'])) {
                $res['backupserver']['uuid'] = ConfigExporter::generateUuidV4();
            }
        }
        return $res;
    }

    public function addAction()
    {
        return $this->addBase('backupserver', 'backupservers.backupserver');
    }

    public function setAction($uuid = null)
    {
        return $this->setBase('backupserver', 'backupservers.backupserver', $uuid);
    }

    public function delAction($uuid = null)
    {
        return $this->delBase('backupservers.backupserver', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('backupservers.backupserver', $uuid, $enabled);
    }

    /**
     * Probe TCP/TLS reachability of an Emergency Backup Server endpoint.
     */
    public function testAction($uuid = null)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $model = $this->getModel();
        $node = $model->backupservers->backupserver->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found', 'message' => 'Backup server not found'];
        }
        $addr = trim((string)$node->address);
        $port = (int)((string)$node->port ?: 443);
        $useTls = (string)$node->tls === '1';
        $sniHost = trim((string)$node->host) ?: $addr;
        if ($addr === '' || $port <= 0 || $port > 65535) {
            return ['status' => 'error', 'reachable' => false, 'error' => 'Invalid address or port'];
        }
        $formattedAddr = str_contains($addr, ':') ? "[{$addr}]" : $addr;
        $target = ($useTls ? 'ssl://' : 'tcp://') . "{$formattedAddr}:{$port}";
        $ctx = stream_context_create([
            'ssl' => [
                'SNI_enabled' => true,
                'peer_name' => $sniHost,
                'verify_peer' => false,
                'verify_peer_name' => false,
            ],
        ]);
        $start = microtime(true);
        $errno = 0;
        $errstr = '';
        $sock = @stream_socket_client($target, $errno, $errstr, 5.0, STREAM_CLIENT_CONNECT, $ctx);
        $latencyMs = (int)round((microtime(true) - $start) * 1000);
        if ($sock === false) {
            return [
                'status' => 'ok',
                'reachable' => false,
                'tls' => $useTls,
                'latency_ms' => null,
                'error' => $errstr !== '' ? $errstr : ("Connect error {$errno}"),
            ];
        }
        fclose($sock);
        return [
            'status' => 'ok',
            'reachable' => true,
            'tls' => $useTls,
            'latency_ms' => $latencyMs,
            'error' => '',
        ];
    }
}
