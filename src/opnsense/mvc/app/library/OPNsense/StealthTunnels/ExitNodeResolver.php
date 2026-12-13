<?php

namespace OPNsense\StealthTunnels;

/**
 * Resolves effective upstream Exit Node + failover chain for a client,
 * combining ExitNode definitions, Client overrides, and live health state.
 */
class ExitNodeResolver
{
    public const HEALTH_STATE_FILE = '/var/db/stealthtunnels_exit_health.json';

    /**
     * Load cached exit-node health map from disk.
     *
     * @param string $path
     * @return array<string, array<string, mixed>>
     */
    public static function loadHealthState(string $path = self::HEALTH_STATE_FILE): array
    {
        if (!is_file($path)) {
            return [];
        }
        $raw = @file_get_contents($path);
        if ($raw === false || $raw === '') {
            return [];
        }
        $decoded = json_decode($raw, true);
        return is_array($decoded) ? $decoded : [];
    }

    /**
     * Save exit-node health map atomically.
     *
     * @param array<string, array<string, mixed>> $state
     * @param string $path
     * @return bool
     */
    public static function saveHealthState(array $state, string $path = self::HEALTH_STATE_FILE): bool
    {
        $dir = dirname($path);
        if (!is_dir($dir)) {
            @mkdir($dir, 0750, true);
        }
        $tmp = $path . '.tmp.' . getmypid();
        $json = json_encode($state, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES);
        if (@file_put_contents($tmp, $json) === false) {
            return false;
        }
        return @rename($tmp, $path);
    }

    /**
     * Build ordered failover chain of exit node UUIDs for a client (cycle-safe).
     *
     * @param array<string, mixed> $client
     * @param array<string, array<string, mixed>> $exitNodes Map of uuid => exitNode array
     * @return string[] Ordered list of candidate exit node UUIDs
     */
    public static function buildChain(array $client, array $exitNodes): array
    {
        $chain = [];
        $visited = [];

        $primary = trim((string)($client['exit_node'] ?? ''));
        if ($primary === '') {
            return [];
        }

        $append = function (string $uuid) use (&$chain, &$visited, $exitNodes): void {
            if ($uuid === '' || isset($visited[$uuid]) || !isset($exitNodes[$uuid])) {
                return;
            }
            $visited[$uuid] = true;
            $chain[] = $uuid;
        };

        $append($primary);

        // Client-level fallback override takes precedence over node's default fallback
        $clientFallback = trim((string)($client['fallback_exit_node'] ?? ''));
        if ($clientFallback !== '') {
            $append($clientFallback);
        }

        // Walk node-level fallback chain from primary (cycle-protected via separate cursor set
        // so overlapping with clientFallback does not truncate downstream node fallbacks).
        $cursorVisited = [$primary => true];
        $cursor = $primary;
        $hops = 0;
        while ($cursor !== '' && isset($exitNodes[$cursor]) && $hops < 8) {
            $next = trim((string)($exitNodes[$cursor]['fallback_exit_node'] ?? ''));
            if ($next === '' || !isset($exitNodes[$next]) || isset($cursorVisited[$next])) {
                break;
            }
            $cursorVisited[$next] = true;
            $append($next);
            $cursor = $next;
            $hops++;
        }

        // Also walk clientFallback's own fallback chain if present.
        if ($clientFallback !== '' && isset($exitNodes[$clientFallback])) {
            $fbVisited = [$clientFallback => true];
            $fbCursor = $clientFallback;
            $fbHops = 0;
            while ($fbCursor !== '' && isset($exitNodes[$fbCursor]) && $fbHops < 8) {
                $next = trim((string)($exitNodes[$fbCursor]['fallback_exit_node'] ?? ''));
                if ($next === '' || !isset($exitNodes[$next]) || isset($fbVisited[$next])) {
                    break;
                }
                $fbVisited[$next] = true;
                $append($next);
                $fbCursor = $next;
                $fbHops++;
            }
        }

        return $chain;
    }

    /**
     * Resolve effective routing target for a client.
     *
     * Returns:
     *  - mode: 'direct' | 'exit_node' | 'block'
     *  - outbound_tag: 'direct' | 'block' | 'exit-<tag>'
     *  - active_exit_uuid: string|null
     *  - active_exit_node: array|null
     *  - failed_over: bool
     *  - primary_exit_uuid: string|null
     *  - chain: string[]
     *  - policy: string
     *
     * @param array<string, mixed> $client
     * @param array<string, array<string, mixed>> $exitNodes
     * @param array<string, array<string, mixed>> $healthState
     * @param string $globalPolicy
     * @return array<string, mixed>
     */
    public static function resolveForClient(
        array $client,
        array $exitNodes,
        array $healthState,
        string $globalPolicy = 'fallback_then_direct'
    ): array {
        $primary = trim((string)($client['exit_node'] ?? ''));
        if ($primary === '' || !isset($exitNodes[$primary])) {
            return [
                'mode' => 'direct',
                'outbound_tag' => 'direct',
                'active_exit_uuid' => null,
                'active_exit_node' => null,
                'failed_over' => false,
                'primary_exit_uuid' => null,
                'chain' => [],
                'policy' => $globalPolicy,
            ];
        }

        $override = trim((string)($client['exit_failover_override'] ?? 'inherit'));
        $policy = ($override === '' || $override === 'inherit') ? $globalPolicy : $override;
        $chain = self::buildChain($client, $exitNodes);

        if ($policy === 'direct_only') {
            $chain = [$primary];
        }

        $congestedFallback = null;
        foreach ($chain as $idx => $uuid) {
            $node = $exitNodes[$uuid];
            $enabled = (string)($node['enabled'] ?? '1') === '1';
            if (!$enabled) {
                continue;
            }
            // If never probed yet, treat as healthy (optimistic until first failed probe)
            $isHealthy = !isset($healthState[$uuid]) || !empty($healthState[$uuid]['healthy']);
            if (!$isHealthy) {
                continue;
            }
            if (!self::isUnderlayHealthy($uuid, $node, $exitNodes, $healthState)) {
                continue;
            }
            $isCongested = !empty($healthState[$uuid]['congested']);
            $overloadAction = trim((string)($node['overload_action'] ?? 'failover_next'));
            if ($isCongested && $overloadAction === 'failover_next') {
                if ($congestedFallback === null) {
                    $congestedFallback = ['idx' => $idx, 'uuid' => $uuid, 'node' => $node];
                }
                continue;
            }
            if ($isCongested && $overloadAction === 'block_new') {
                return [
                    'mode' => 'block',
                    'outbound_tag' => 'block',
                    'active_exit_uuid' => null,
                    'active_exit_node' => null,
                    'failed_over' => true,
                    'throttled' => false,
                    'primary_exit_uuid' => $primary,
                    'chain' => $chain,
                    'policy' => $policy,
                ];
            }
            return [
                'mode' => 'exit_node',
                'outbound_tag' => self::outboundTag((string)$node['tag']),
                'active_exit_uuid' => $uuid,
                'active_exit_node' => $node,
                'failed_over' => ($idx > 0),
                'throttled' => ($isCongested && $overloadAction === 'throttle_only'),
                'primary_exit_uuid' => $primary,
                'chain' => $chain,
                'policy' => $policy,
            ];
        }

        // If every non-congested candidate was down, use the first healthy congested node rather than dropping traffic
        if ($congestedFallback !== null) {
            return [
                'mode' => 'exit_node',
                'outbound_tag' => self::outboundTag((string)$congestedFallback['node']['tag']),
                'active_exit_uuid' => $congestedFallback['uuid'],
                'active_exit_node' => $congestedFallback['node'],
                'failed_over' => ($congestedFallback['idx'] > 0),
                'throttled' => true,
                'primary_exit_uuid' => $primary,
                'chain' => $chain,
                'policy' => $policy,
            ];
        }

        // All candidates in chain are disabled or unhealthy
        if ($policy === 'fallback_then_block') {
            return [
                'mode' => 'block',
                'outbound_tag' => 'block',
                'active_exit_uuid' => null,
                'active_exit_node' => null,
                'failed_over' => true,
                'primary_exit_uuid' => $primary,
                'chain' => $chain,
                'policy' => $policy,
            ];
        }

        return [
            'mode' => 'direct',
            'outbound_tag' => 'direct',
            'active_exit_uuid' => null,
            'active_exit_node' => null,
            'failed_over' => true,
            'primary_exit_uuid' => $primary,
            'chain' => $chain,
            'policy' => $policy,
        ];
    }

    public static function outboundTag(string $tag): string
    {
        $clean = trim((string)preg_replace('/[^a-z0-9_\-]/', '-', strtolower($tag)), '-');
        return $clean === '' ? 'direct' : ('exit-' . $clean);
    }

    /**
     * Check whether a given user is permitted to use a specific exit node UUID.
     *
     * @param array<string, mixed> $user
     * @param string $exitNodeUuid
     * @param array<string, array<string, mixed>> $exitNodes
     * @return bool
     */
    public static function userCanUseExitNode(array $user, string $exitNodeUuid, array $exitNodes): bool
    {
        if ($exitNodeUuid === '') {
            return true; // Direct routing is always allowed
        }
        if ((string)($user['allow_exit_nodes'] ?? '0') !== '1') {
            return false;
        }
        if (!isset($exitNodes[$exitNodeUuid])) {
            return false;
        }
        $node = $exitNodes[$exitNodeUuid];
        if ((string)($node['enabled'] ?? '0') !== '1' || (string)($node['allow_self_service'] ?? '0') !== '1') {
            return false;
        }
        $allowedRaw = trim((string)($user['allowed_exit_nodes'] ?? ''));
        if ($allowedRaw === '') {
            return true; // Empty allowlist => all self-service-enabled exit nodes
        }
        $allowedList = array_filter(array_map('trim', explode(',', $allowedRaw)));
        return in_array($exitNodeUuid, $allowedList, true);
    }

    /**
     * Resolve a single exit target UUID (used for per-rule routing targets and client defaults).
     */
    public static function resolveForExitTarget(
        string $primaryUuid,
        string $fallbackUuid,
        array $exitNodes,
        array $healthState,
        string $policy = 'fallback_then_direct'
    ): array {
        return self::resolveForClient(
            [
                'exit_node' => $primaryUuid,
                'fallback_exit_node' => $fallbackUuid,
                'exit_failover_override' => $policy,
            ],
            $exitNodes,
            $healthState,
            $policy
        );
    }

    /**
     * Check whether a given user is permitted to use a specific RoutingProfile UUID.
     *
     * @param array<string, mixed> $user
     * @param string $profileUuid
     * @param array<string, array<string, mixed>> $profiles
     * @return bool
     */
    public static function userCanUseRoutingProfile(array $user, string $profileUuid, array $profiles): bool
    {
        if ($profileUuid === '') {
            return true; // Clearing routing profile is always allowed
        }
        if ((string)($user['allow_routing_profiles'] ?? '1') !== '1') {
            return false;
        }
        if (!isset($profiles[$profileUuid])) {
            return false;
        }
        $p = $profiles[$profileUuid];
        if ((string)($p['enabled'] ?? '0') !== '1' || (string)($p['allow_self_service'] ?? '0') !== '1') {
            return false;
        }
        $allowedRaw = trim((string)($user['allowed_routing_profiles'] ?? ''));
        if ($allowedRaw === '') {
            return true;
        }
        $allowedList = array_filter(array_map('trim', explode(',', $allowedRaw)));
        return in_array($profileUuid, $allowedList, true);
    }

    /**
     * Check whether a chained exit node's underlay (`via_exit_node`) is enabled and healthy.
     * Enforces max 2-hop chaining and cycle safety.
     *
     * @param string $uuid
     * @param array<string, mixed> $node
     * @param array<string, array<string, mixed>> $exitNodes
     * @param array<string, array<string, mixed>> $healthState
     * @return bool
     */
    public static function isUnderlayHealthy(string $uuid, array $node, array $exitNodes, array $healthState): bool
    {
        $via = trim((string)($node['via_exit_node'] ?? ''));
        if ($via === '') {
            return true;
        }
        if ($via === $uuid || !isset($exitNodes[$via])) {
            return false;
        }
        $underlay = $exitNodes[$via];
        if ((string)($underlay['enabled'] ?? '1') !== '1') {
            return false;
        }
        if (trim((string)($underlay['via_exit_node'] ?? '')) !== '') {
            return false;
        }
        return !isset($healthState[$via]) || !empty($healthState[$via]['healthy']);
    }

    /**
     * Parse a proxy URI (`socks5://`, `socks5h://`, `socks5s://`, `http://`, `https://`),
     * a `vless://` Reality URI, or a WireGuard `.conf` block into ExitNode fields.
     *
     * @param string $raw
     * @return array{ok: bool, fields?: array<string, string>, error?: string}
     */
    public static function parseImportUri(string $raw): array
    {
        $input = trim($raw);
        if ($input === '') {
            return ['ok' => false, 'error' => 'Input is empty.'];
        }

        // 1. WireGuard .conf block
        if (stripos($input, '[Interface]') !== false || stripos($input, '[Peer]') !== false) {
            $section = '';
            $fields = [
                'provider_type' => 'warp',
                'protocol' => 'warp',
                'udp_enabled' => '1',
                'host' => '',
                'port' => '51820',
                'warp_private_key' => '',
                'warp_peer_public_key' => '',
                'warp_preshared_key' => '',
                'warp_local_address' => '',
                'warp_mtu' => '1280',
            ];
            foreach (preg_split('/\r?\n/', $input) ?: [] as $line) {
                $t = trim($line);
                if ($t === '' || str_starts_with($t, '#') || str_starts_with($t, ';')) {
                    continue;
                }
                if (preg_match('/^\[([A-Za-z]+)\]$/', $t, $sm)) {
                    $section = strtolower($sm[1]);
                    continue;
                }
                $eq = strpos($t, '=');
                if ($eq === false) {
                    continue;
                }
                $k = strtolower(trim(substr($t, 0, $eq)));
                $v = trim(substr($t, $eq + 1));
                if ($section === 'interface') {
                    if ($k === 'privatekey') {
                        $fields['warp_private_key'] = $v;
                    } elseif ($k === 'address') {
                        $fields['warp_local_address'] = $v;
                    } elseif ($k === 'mtu' && ctype_digit($v)) {
                        $fields['warp_mtu'] = $v;
                    }
                } elseif ($section === 'peer') {
                    if ($k === 'publickey') {
                        $fields['warp_peer_public_key'] = $v;
                    } elseif ($k === 'presharedkey') {
                        $fields['warp_preshared_key'] = $v;
                    } elseif ($k === 'endpoint') {
                        if (preg_match('/^\[([^\]]+)\]:(\d+)$/', $v, $em)) {
                            $fields['host'] = $em[1];
                            $fields['port'] = $em[2];
                        } elseif (preg_match('/^([^:]+):(\d+)$/', $v, $em)) {
                            $fields['host'] = $em[1];
                            $fields['port'] = $em[2];
                        } else {
                            $fields['host'] = $v;
                        }
                    }
                }
            }
            if ($fields['warp_private_key'] === '' || $fields['warp_peer_public_key'] === '' || $fields['host'] === '') {
                return ['ok' => false, 'error' => 'WireGuard config must include PrivateKey, Peer PublicKey, and Endpoint.'];
            }
            return ['ok' => true, 'fields' => $fields];
        }

        $parts = @parse_url($input);
        if (!is_array($parts) || empty($parts['scheme']) || empty($parts['host'])) {
            return ['ok' => false, 'error' => 'Unsupported or invalid URI format.'];
        }
        $scheme = strtolower((string)$parts['scheme']);
        $host = trim((string)$parts['host'], '[]');
        $port = isset($parts['port']) ? (int)$parts['port'] : 0;
        $query = [];
        if (!empty($parts['query'])) {
            parse_str((string)$parts['query'], $query);
        }
        $fragment = isset($parts['fragment']) ? rawurldecode((string)$parts['fragment']) : '';

        // 2. VLESS + Reality URI
        if ($scheme === 'vless') {
            $uuid = isset($parts['user']) ? rawurldecode((string)$parts['user']) : '';
            if ($uuid === '') {
                return ['ok' => false, 'error' => 'VLESS URI is missing UUID.'];
            }
            $fields = [
                'provider_type' => 'mesh_peer',
                'protocol' => 'vless_reality',
                'host' => $host,
                'port' => (string)($port > 0 ? $port : 443),
                'vless_uuid' => $uuid,
                'vless_reality_sni' => trim((string)($query['sni'] ?? 'www.cloudflare.com')),
                'vless_reality_public_key' => trim((string)($query['pbk'] ?? '')),
                'vless_reality_short_id' => trim((string)($query['sid'] ?? '')),
                'vless_fingerprint' => trim((string)($query['fp'] ?? 'chrome')),
            ];
            if ($fragment !== '') {
                $fields['name'] = substr(preg_replace('/[^a-zA-Z0-9._\-\s]/', ' ', $fragment) ?: '', 0, 64);
                $fields['name'] = trim($fields['name']);
            }
            return ['ok' => true, 'fields' => $fields];
        }

        // 3. Proxy URIs (socks5, socks5h, socks5s, http, https)
        $protoMap = [
            'socks5' => ['socks5', 1080],
            'socks5h' => ['socks5', 1080],
            'socks5s' => ['socks5_tls', 1080],
            'http' => ['http', 8080],
            'https' => ['https', 443],
        ];
        if (!isset($protoMap[$scheme])) {
            return ['ok' => false, 'error' => "Unsupported URI scheme: {$scheme}"];
        }
        [$proto, $defaultPort] = $protoMap[$scheme];
        $fields = [
            'protocol' => $proto,
            'host' => $host,
            'port' => (string)($port > 0 ? $port : $defaultPort),
            'username' => isset($parts['user']) ? rawurldecode((string)$parts['user']) : '',
            'password' => isset($parts['pass']) ? rawurldecode((string)$parts['pass']) : '',
            'tls_sni' => trim((string)($query['sni'] ?? '')),
            'tls_insecure' => (!empty($query['insecure']) && (string)$query['insecure'] !== '0') ? '1' : '0',
        ];
        if ($fragment !== '') {
            $name = trim(substr(preg_replace('/[^a-zA-Z0-9._\-\s]/', ' ', $fragment) ?: '', 0, 64));
            if ($name !== '') {
                $fields['name'] = $name;
            }
        }
        return ['ok' => true, 'fields' => $fields];
    }

    /**
     * Convert ISO-3166-1 alpha-2 country code to regional indicator emoji flag.
     */
    public static function countryFlag(string $code): string
    {
        $code = strtoupper(trim($code));
        if (strlen($code) !== 2 || !ctype_alpha($code)) {
            return '';
        }
        $first = mb_chr(0x1F1E6 + ord($code[0]) - ord('A'), 'UTF-8');
        $second = mb_chr(0x1F1E6 + ord($code[1]) - ord('A'), 'UTF-8');
        return $first . $second;
    }
}
