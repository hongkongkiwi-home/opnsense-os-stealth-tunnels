<?php

namespace OPNsense\StealthTunnels;

use OPNsense\Core\Config;

/**
 * Reconciles configured proxies from os-proxycheap (both API-synced and manual)
 * into StealthTunnels ExitNode records while preserving local StealthTunnels
 * overrides (allow_self_service, via_exit_node, fallback_exit_node, priority,
 * overload_action, and manual local disable).
 */
class ProxyCheapSync
{
    public const HASH_FILE = '/var/db/stealthtunnels_pc_sync.hash';

    public static function isInstalled(): bool
    {
        return class_exists('\OPNsense\ProxyCheap\UpstreamProxy');
    }

    /**
     * Pure reconciliation core (unit-testable without OPNsense runtime).
     *
     * @param array<string, array<string, mixed>> $pcProxies  Map of pc_uuid => fields
     * @param array<string, array<string, mixed>> $existingExits Map of exit_uuid => fields
     * @return array{
     *   upserts: array<int, array{match_uuid: ?string, is_new: bool, fields: array<string, string>}>,
     *   disable_uuids: string[],
     *   added: int,
     *   updated: int,
     *   disabled: int
     * }
     */
    public static function reconcileData(array $pcProxies, array $existingExits): array
    {
        $byRef = [];
        $byTag = [];
        foreach ($existingExits as $eu => $en) {
            $extSrc = trim((string)($en['external_source'] ?? ''));
            $extRef = trim((string)($en['external_ref'] ?? ''));
            $tag = trim((string)($en['tag'] ?? ''));
            if ($extSrc === 'proxycheap' && $extRef !== '') {
                $byRef[$extRef] = $eu;
            }
            if ($tag !== '' && str_starts_with($tag, 'pc-')) {
                $byTag[$tag] = $eu;
            }
        }

        $seenExitUuids = [];
        $upserts = [];
        $added = 0;
        $updated = 0;

        foreach ($pcProxies as $pcUuid => $p) {
            $host = trim((string)($p['host'] ?? ''));
            if ($host === '') {
                continue;
            }
            $rawTag = strtolower(trim((string)($p['tag'] ?? '')));
            $rawTag = (string)preg_replace('/[^a-z0-9\-]/', '-', $rawTag);
            $rawTag = trim((string)preg_replace('/-+/', '-', $rawTag), '-');
            if ($rawTag === '') {
                $rawTag = 'pc-' . substr((string)preg_replace('/[^a-z0-9]/', '', strtolower($pcUuid)), 0, 8);
            }
            if (!str_starts_with($rawTag, 'pc-')) {
                $rawTag = 'pc-' . $rawTag;
            }
            $tag = substr($rawTag, 0, 32);

            $matchUuid = $byRef[$pcUuid] ?? ($byTag[$tag] ?? null);
            $isNew = ($matchUuid === null);
            if ($matchUuid !== null) {
                $seenExitUuids[$matchUuid] = true;
            }

            $cc = strtoupper(trim((string)($p['country_code'] ?? 'US')));
            if (strlen($cc) !== 2 || !ctype_alpha($cc)) {
                $cc = 'US';
            }
            $proto = strtolower(trim((string)($p['protocol'] ?? 'socks5')));
            if (!in_array($proto, ['socks5', 'socks5_tls', 'http', 'https'], true)) {
                $proto = 'socks5';
            }
            $netType = strtoupper(trim((string)($p['network_type'] ?? 'RESIDENTIAL_STATIC')));
            $providerType = 'residential';
            if (str_contains($netType, 'MOBILE')) {
                $providerType = 'mobile';
            } elseif (str_contains($netType, 'DATACENTER')) {
                $providerType = 'datacenter';
            } elseif (str_contains($netType, 'ISP')) {
                $providerType = 'isp';
            }
            $ipFam = trim((string)($p['ip_family'] ?? 'ipv4_only'));
            if (!in_array($ipFam, ['ipv4_only', 'ipv6_only', 'dual_stack'], true)) {
                $ipFam = 'ipv4_only';
            }
            $status = strtoupper(trim((string)($p['status'] ?? 'ACTIVE')));
            $upstreamEnabled = ((string)($p['enabled'] ?? '1') === '1') && ($status === '' || $status === 'ACTIVE');

            $name = trim((string)($p['name'] ?? ''));
            $name = trim((string)preg_replace('/[^a-zA-Z0-9._\-\s]/', ' ', $name));
            if ($name === '') {
                $name = 'Proxy-Cheap ' . strtoupper($cc);
            }
            $name = substr($name, 0, 64);

            $sourceLabel = trim((string)($p['source'] ?? 'proxycheap'));
            $pcId = trim((string)($p['proxycheap_id'] ?? ''));
            $notes = $pcId !== ''
                ? "Linked from os-proxycheap (ID: {$pcId})"
                : "Linked from os-proxycheap ({$sourceLabel})";

            $fields = [
                'name' => $name,
                'country_code' => $cc,
                'country_name' => $cc,
                'provider_type' => $providerType,
                'protocol' => $proto,
                'host' => $host,
                'port' => (string)max(1, (int)($p['port'] ?? 1080)),
                'username' => (string)($p['username'] ?? ''),
                'password' => (string)($p['password'] ?? ''),
                'udp_enabled' => ((string)($p['udp_enabled'] ?? '1') === '1') ? '1' : '0',
                'ip_family' => $ipFam,
                'max_connections' => (string)max(0, (int)($p['max_connections'] ?? 0)),
                'max_bandwidth_mbps' => (string)max(0, (int)($p['max_bandwidth_mbps'] ?? 0)),
                'health_check_url' => trim((string)($p['health_check_url'] ?? 'https://1.1.1.1/cdn-cgi/trace')),
                'external_source' => 'proxycheap',
                'external_ref' => (string)$pcUuid,
                'notes' => $notes,
            ];

            if ($isNew) {
                $fields['tag'] = $tag;
                $fields['enabled'] = $upstreamEnabled ? '1' : '0';
                $fields['allow_self_service'] = '1';
                $fields['priority'] = (string)max(1, min(999, (int)($p['priority'] ?? 100)));
                $added++;
            } else {
                // Preserve local manual disable; only force-disable if upstream became inactive/expired.
                if (!$upstreamEnabled) {
                    $fields['enabled'] = '0';
                }
                $updated++;
            }

            $upserts[] = [
                'match_uuid' => $matchUuid,
                'is_new' => $isNew,
                'fields' => $fields,
            ];
        }

        // Disable (never hard-delete) previously linked nodes removed from os-proxycheap
        $disableUuids = [];
        foreach ($existingExits as $eu => $en) {
            if (isset($seenExitUuids[$eu])) {
                continue;
            }
            $extSrc = trim((string)($en['external_source'] ?? ''));
            $tag = trim((string)($en['tag'] ?? ''));
            $isLinked = ($extSrc === 'proxycheap') || ($extSrc === '' && str_starts_with($tag, 'pc-'));
            if ($isLinked && (string)($en['enabled'] ?? '0') === '1') {
                $disableUuids[] = $eu;
            }
        }

        return [
            'upserts' => $upserts,
            'disable_uuids' => $disableUuids,
            'added' => $added,
            'updated' => $updated,
            'disabled' => count($disableUuids),
        ];
    }

    /**
     * Quick status summary for the Exit Nodes toolbar badge.
     *
     * @return array{installed: bool, proxy_count: int, synced_count: int}
     */
    public static function status(): array
    {
        if (!self::isInstalled()) {
            return ['installed' => false, 'proxy_count' => 0, 'synced_count' => 0];
        }
        $pcCount = 0;
        try {
            $pcModel = new \OPNsense\ProxyCheap\UpstreamProxy();
            foreach ($pcModel->proxies->proxy->iterateItems() as $_u => $p) {
                if (trim((string)$p->host) !== '') {
                    $pcCount++;
                }
            }
        } catch (\Throwable $e) {
            $pcCount = 0;
        }
        $syncedCount = 0;
        try {
            $exitModel = new ExitNode();
            foreach ($exitModel->exitnodes->exitnode->iterateItems() as $_u => $en) {
                if ((string)$en->external_source === 'proxycheap') {
                    $syncedCount++;
                }
            }
        } catch (\Throwable $e) {
            $syncedCount = 0;
        }
        return ['installed' => true, 'proxy_count' => $pcCount, 'synced_count' => $syncedCount];
    }

    /**
     * Fast no-op wrapper called from ExitNodeController::searchAction().
     */
    public static function reconcileIfChanged(): array
    {
        return self::reconcile(true, false);
    }

    /**
     * Reconcile live OPNsense models.
     *
     * @return array<string, mixed>
     */
    public static function reconcile(bool $save = true, bool $force = false): array
    {
        if (!self::isInstalled()) {
            return [
                'ok' => false,
                'installed' => false,
                'added' => 0,
                'updated' => 0,
                'disabled' => 0,
                'changed' => false,
                'message' => 'os-proxycheap is not installed on this router.',
            ];
        }

        $pcModel = new \OPNsense\ProxyCheap\UpstreamProxy();
        $pcProxies = [];
        foreach ($pcModel->proxies->proxy->iterateItems() as $uuid => $p) {
            $pcProxies[$uuid] = [
                'enabled' => (string)$p->enabled,
                'source' => (string)$p->source,
                'proxycheap_id' => (string)$p->proxycheap_id,
                'name' => (string)$p->name,
                'tag' => (string)$p->tag,
                'network_type' => (string)$p->network_type,
                'country_code' => (string)$p->country_code,
                'protocol' => (string)$p->protocol,
                'host' => (string)$p->host,
                'port' => (string)$p->port,
                'username' => (string)$p->username,
                'password' => (string)$p->password,
                'udp_enabled' => (string)$p->udp_enabled,
                'ip_family' => (string)$p->ip_family,
                'max_connections' => (string)$p->max_connections,
                'max_bandwidth_mbps' => (string)$p->max_bandwidth_mbps,
                'health_check_url' => (string)$p->health_check_url,
                'priority' => (string)$p->priority,
                'status' => (string)$p->status,
            ];
        }

        $hash = hash('sha256', (string)json_encode($pcProxies));
        if (!$force && is_file(self::HASH_FILE) && trim((string)@file_get_contents(self::HASH_FILE)) === $hash) {
            return [
                'ok' => true,
                'installed' => true,
                'skipped' => true,
                'changed' => false,
                'added' => 0,
                'updated' => 0,
                'disabled' => 0,
            ];
        }

        $exitModel = new ExitNode();
        $existingExits = [];
        foreach ($exitModel->exitnodes->exitnode->iterateItems() as $eu => $en) {
            $existingExits[$eu] = [
                'enabled' => (string)$en->enabled,
                'tag' => (string)$en->tag,
                'external_source' => (string)$en->external_source,
                'external_ref' => (string)$en->external_ref,
            ];
        }

        $plan = self::reconcileData($pcProxies, $existingExits);
        $changed = false;

        foreach ($plan['upserts'] as $item) {
            if ($item['is_new']) {
                $en = $exitModel->exitnodes->exitnode->Add();
                foreach ($item['fields'] as $k => $v) {
                    $en->$k = $v;
                }
                $changed = true;
            } else {
                $uuid = $item['match_uuid'];
                $en = $exitModel->exitnodes->exitnode->$uuid;
                foreach ($item['fields'] as $k => $v) {
                    if ((string)$en->$k !== (string)$v) {
                        $en->$k = $v;
                        $changed = true;
                    }
                }
            }
        }

        foreach ($plan['disable_uuids'] as $eu) {
            $en = $exitModel->exitnodes->exitnode->$eu;
            if ((string)$en->enabled !== '0') {
                $en->enabled = '0';
                $changed = true;
            }
        }

        if ($save && $changed) {
            $exitModel->serializeToConfig();
            Config::getInstance()->save();
        }
        $dir = dirname(self::HASH_FILE);
        if (!is_dir($dir)) {
            @mkdir($dir, 0750, true);
        }
        @file_put_contents(self::HASH_FILE, $hash);

        return [
            'ok' => true,
            'installed' => true,
            'changed' => $changed,
            'added' => $plan['added'],
            'updated' => $plan['updated'],
            'disabled' => $plan['disabled'],
        ];
    }
}
