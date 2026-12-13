<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\Core\Backend;

class RoutingListController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'routinglist';
    protected static $internalModelClass = 'OPNsense\SelfServiceVPN\RoutingList';

    private function loadSyncMeta(): array
    {
        $path = '/var/db/selfservicevpn/lists_meta.json';
        if (!is_file($path)) {
            return [];
        }
        $data = json_decode((string)@file_get_contents($path), true);
        return is_array($data) ? $data : [];
    }

    public function searchAction()
    {
        $res = $this->searchBase(
            'lists.list',
            ['enabled', 'name', 'tag', 'source_type', 'source_url', 'format_parser', 'refresh_interval_hours', 'notes'],
            'name'
        );
        $meta = $this->loadSyncMeta();
        if (isset($res['rows']) && is_array($res['rows'])) {
            foreach ($res['rows'] as &$row) {
                $key = 'custom/' . ($row['tag'] ?? '');
                $m = $meta[$key] ?? [];
                $row['entry_count'] = (int)($m['entry_count'] ?? 0);
                $row['last_sync_ts'] = (int)($m['last_sync_ts'] ?? 0);
                $row['last_error'] = (string)($m['last_error'] ?? '');
            }
            unset($row);
        }
        return $res;
    }

    public function getAction($uuid = null)
    {
        $res = $this->getBase('routinglist', 'lists.list', $uuid);
        if ($uuid === null && isset($res['routinglist']) && is_array($res['routinglist'])) {
            $res['routinglist']['enabled'] = '1';
            $res['routinglist']['refresh_interval_hours'] = '24';
        }
        return $res;
    }

    public function addAction()
    {
        return $this->addBase('routinglist', 'lists.list');
    }

    public function setAction($uuid = null)
    {
        return $this->setBase('routinglist', 'lists.list', $uuid);
    }

    public function delAction($uuid = null)
    {
        return $this->delBase('lists.list', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('lists.list', $uuid, $enabled);
    }

    public function syncAction($uuid = null)
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $model = $this->getModel();
        $node = $model->lists->list->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found', 'message' => 'Routing list not found'];
        }
        $tag = trim((string)$node->tag);
        if (!preg_match('/^[a-z0-9][a-z0-9-]{0,47}$/', $tag)) {
            return ['status' => 'error', 'message' => 'Invalid tag'];
        }
        $backend = new Backend();
        $raw = $backend->configdpRun('selfservicevpn synclist', ['custom/' . $tag]);
        $decoded = json_decode(trim((string)$raw), true);
        return is_array($decoded) ? $decoded : ['status' => 'error', 'raw' => trim((string)$raw)];
    }

    public function syncAllAction()
    {
        if (!$this->request->isPost()) {
            return ['status' => 'error', 'message' => 'POST required'];
        }
        $backend = new Backend();
        $raw = $backend->configdRun('selfservicevpn synclists');
        $decoded = json_decode(trim((string)$raw), true);
        return is_array($decoded) ? $decoded : ['status' => 'error', 'raw' => trim((string)$raw)];
    }

    public function previewAction($uuid = null)
    {
        $model = $this->getModel();
        $node = $model->lists->list->$uuid ?? null;
        if ($node === null) {
            return ['status' => 'not_found', 'entries' => []];
        }
        $tag = trim((string)$node->tag);
        $file = '/var/db/selfservicevpn/lists/custom/' . $tag . '.txt';
        $entries = [];
        if (preg_match('/^[a-z0-9][a-z0-9-]{0,47}$/', $tag) && is_file($file)) {
            $lines = @file($file, FILE_IGNORE_NEW_LINES | FILE_SKIP_EMPTY_LINES) ?: [];
            $entries = array_slice($lines, 0, 200);
            $total = count($lines);
        } else {
            $inline = preg_split('/[\r\n,]+/', (string)$node->inline_entries) ?: [];
            $inline = array_values(array_filter(array_map('trim', $inline), fn($s) => $s !== '' && $s[0] !== '#'));
            $entries = array_slice($inline, 0, 200);
            $total = count($inline);
        }
        return ['status' => 'ok', 'tag' => $tag, 'total' => $total, 'entries' => $entries];
    }
}
