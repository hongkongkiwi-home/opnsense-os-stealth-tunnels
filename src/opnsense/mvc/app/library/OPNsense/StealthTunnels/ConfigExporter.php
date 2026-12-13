<?php

namespace OPNsense\StealthTunnels;

/**
 * Generates client connection artifacts across all supported protocols:
 *  - VLESS + Reality URI (vless://)
 *  - Hysteria2 URI (hysteria2://)
 *  - AmneziaWG .conf (WireGuard + Jc/Jmin/Jmax/S1/S2/H1-H4)
 *  - AmneziaVPN share URI (vpn:// using Qt qCompress + Base64URL)
 *  - Multi-protocol subscription payloads (Base64 URI list, Clash Meta YAML, Sing-box JSON)
 *  - Cryptographic generators (UUIDv4, X25519 keypair, random tokens)
 */
class ConfigExporter
{
    public static function generateUuidV4(): string
    {
        $data = random_bytes(16);
        $data[6] = chr((ord($data[6]) & 0x0f) | 0x40);
        $data[8] = chr((ord($data[8]) & 0x3f) | 0x80);
        return vsprintf('%s%s-%s-%s-%s-%s%s%s', str_split(bin2hex($data), 4));
    }

    public static function generateToken(int $bytes = 24): string
    {
        return rtrim(strtr(base64_encode(random_bytes($bytes)), '+/', '-_'), '=');
    }

    public static function generatePassword(int $length = 24): string
    {
        $alphabet = 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789';
        $max = strlen($alphabet) - 1;
        $out = '';
        for ($i = 0; $i < $length; $i++) {
            $out .= $alphabet[random_int(0, $max)];
        }
        return $out;
    }

    /**
     * Generate Curve25519 keypair compatible with WireGuard & AmneziaWG (base64).
     *
     * @return array{private_key: string, public_key: string}
     */
    public static function generateWireGuardKeypair(): array
    {
        if (function_exists('sodium_crypto_scalarmult_base')) {
            $priv = random_bytes(32);
            // Curve25519 clamping per RFC 7748 / WireGuard
            $priv[0] = chr(ord($priv[0]) & 248);
            $priv[31] = chr((ord($priv[31]) & 127) | 64);
            $pub = sodium_crypto_scalarmult_base($priv);
            return [
                'private_key' => base64_encode($priv),
                'public_key' => base64_encode($pub),
            ];
        }

        // Fallback to wg/awg CLI (OPNsense 26.7 base OS ships /usr/bin/wg without PHP ext-sodium)
        foreach (['/usr/bin/wg', '/usr/local/bin/awg', '/usr/local/bin/wg', 'wg', 'awg'] as $bin) {
            if (strpos($bin, '/') === 0 && !is_executable($bin)) {
                continue;
            }
            $priv = trim((string)@shell_exec(escapeshellcmd($bin) . ' genkey 2>/dev/null'));
            if ($priv !== '') {
                $pub = self::deriveWireGuardPublicKey($priv);
                if ($pub !== '') {
                    return ['private_key' => $priv, 'public_key' => $pub];
                }
            }
        }

        // Secondary fallback to Xray X25519 if wg/awg are absent
        if (is_executable('/usr/local/bin/xray')) {
            $out = (string)@shell_exec('/usr/local/bin/xray x25519 --std-encoding 2>/dev/null');
            if (
                preg_match('/Private\s*Key:\s*([A-Za-z0-9+\/=]+)/i', $out, $mPriv) &&
                preg_match('/(?:Password(?:\s*\(PublicKey\))?|Public\s*key):\s*([A-Za-z0-9+\/=]+)/i', $out, $mPub)
            ) {
                return ['private_key' => trim($mPriv[1]), 'public_key' => trim($mPub[1])];
            }
        }

        throw new \RuntimeException('Unable to generate WireGuard/AmneziaWG X25519 keypair (wg, awg, xray, or sodium required).');
    }

    /**
     * Derive standard Base64 Curve25519 public key from a Base64 private key.
     */
    public static function deriveWireGuardPublicKey(string $privB64): string
    {
        $privB64 = trim($privB64);
        if ($privB64 === '') {
            return '';
        }
        if (function_exists('sodium_crypto_scalarmult_base')) {
            $rawPriv = base64_decode($privB64, true);
            if (is_string($rawPriv) && strlen($rawPriv) === 32) {
                return base64_encode(sodium_crypto_scalarmult_base($rawPriv));
            }
        }
        foreach (['/usr/bin/wg', '/usr/local/bin/awg', '/usr/local/bin/wg', 'wg', 'awg'] as $bin) {
            if (strpos($bin, '/') === 0 && !is_executable($bin)) {
                continue;
            }
            $cmd = 'printf %s ' . escapeshellarg($privB64) . ' | ' . escapeshellcmd($bin) . ' pubkey 2>/dev/null';
            $pub = trim((string)@shell_exec($cmd));
            if ($pub !== '' && strlen($pub) >= 43) {
                return $pub;
            }
        }
        return '';
    }

    /**
     * Derive Base64URL (unpadded) Reality X25519 public key from a Base64URL private key.
     * Supports both Xray v25/v26 ("Password (PublicKey):") and older Xray ("Public key:"),
     * plus RFC 7748 Curve25519 derivation via wg/sodium when xray binary is absent.
     */
    public static function deriveRealityPublicKey(string $privB64Url, string $xrayBin = '/usr/local/bin/xray'): string
    {
        $privB64Url = trim($privB64Url);
        if ($privB64Url === '') {
            return '';
        }
        if ($xrayBin !== '' && is_executable($xrayBin)) {
            $out = (string)@shell_exec(escapeshellarg($xrayBin) . ' x25519 -i ' . escapeshellarg($privB64Url) . ' 2>/dev/null');
            if (preg_match('/(?:Password(?:\s*\(PublicKey\))?|Public\s*key):\s*([A-Za-z0-9_\-]+)/i', $out, $m)) {
                return trim($m[1]);
            }
        }
        $stdB64 = strtr($privB64Url, '-_', '+/');
        $pad = strlen($stdB64) % 4;
        if ($pad > 0) {
            $stdB64 .= str_repeat('=', 4 - $pad);
        }
        $pubStd = self::deriveWireGuardPublicKey($stdB64);
        if ($pubStd !== '') {
            return rtrim(strtr($pubStd, '+/', '-_'), '=');
        }
        return '';
    }

    public static function generatePresharedKey(): string
    {
        return base64_encode(random_bytes(32));
    }

    /**
     * Format host:port, bracketing raw IPv6 literals per RFC 3986.
     */
    public static function formatHostPort(string $host, string $port): string
    {
        $h = trim($host);
        if (strpos($h, ':') !== false && substr($h, 0, 1) !== '[') {
            $h = '[' . $h . ']';
        }
        return $h . ':' . trim($port);
    }

    /**
     * Build VLESS + Reality URI.
     *
     * @param array<string, mixed> $general
     * @param array<string, mixed> $client
     * @param string $labelSuffix Optional label suffix (e.g. " [US]")
     * @return string
     */
    public static function buildVlessUri(array $general, array $client, string $labelSuffix = ''): string
    {
        $uuid = trim((string)($client['vless_uuid'] ?? ''));
        $host = trim((string)($general['public_host'] ?? ''));
        $port = trim((string)($general['xray_port'] ?? '443'));
        if ($uuid === '' || $host === '') {
            return '';
        }

        $shortIds = array_values(array_filter(array_map('trim', explode(',', (string)($general['xray_reality_short_ids'] ?? '')))));
        $sid = $shortIds[0] ?? '';

        $params = [
            'encryption' => 'none',
            'flow' => 'xtls-rprx-vision',
            'security' => 'reality',
            'sni' => (string)($general['xray_reality_sni'] ?? 'www.cloudflare.com'),
            'fp' => (string)($general['xray_fingerprint'] ?? 'chrome'),
            'pbk' => (string)($general['xray_reality_public_key'] ?? ''),
            'sid' => $sid,
            'type' => 'tcp',
        ];

        $name = trim((string)($client['name'] ?? 'vless')) . '-VLESS' . $labelSuffix;
        return sprintf(
            'vless://%s@%s?%s#%s',
            rawurlencode($uuid),
            self::formatHostPort($host, $port),
            http_build_query($params, '', '&', PHP_QUERY_RFC3986),
            rawurlencode($name)
        );
    }

    /**
     * Build VLESS+Reality XHTTP/SplitHTTP URI when `xray_xhttp_enabled` is enabled.
     *
     * @param array<string, mixed> $general
     * @param array<string, mixed> $client
     * @param string $labelSuffix
     * @return string
     */
    public static function buildVlessXhttpUri(array $general, array $client, string $labelSuffix = ''): string
    {
        if ((string)($general['xray_xhttp_enabled'] ?? '0') !== '1' || (string)($general['xray_enabled'] ?? '1') !== '1') {
            return '';
        }
        $uuid = trim((string)($client['vless_uuid'] ?? ''));
        $host = trim((string)($general['public_host'] ?? ''));
        if ($uuid === '' || $host === '') {
            return '';
        }
        $xrayPort = (int)($general['xray_port'] ?? 443);
        $fbPort = (int)($general['xray_fallback_port'] ?? 0);
        $apiPort = (int)($general['xray_api_port'] ?? 10085);
        $xhttpPort = $xrayPort + 1000;
        if ($xhttpPort === $xrayPort || $xhttpPort === $fbPort || $xhttpPort === $apiPort || $xhttpPort > 65535) {
            $xhttpPort = 8444;
        }
        $path = trim((string)($general['xray_xhttp_path'] ?? '/xhttp')) ?: '/xhttp';
        $shortIds = array_values(array_filter(array_map('trim', explode(',', (string)($general['xray_reality_short_ids'] ?? '')))));
        $sid = $shortIds[0] ?? '';
        $params = [
            'encryption' => 'none',
            'security' => 'reality',
            'sni' => (string)($general['xray_reality_sni'] ?? 'www.cloudflare.com'),
            'fp' => (string)($general['xray_fingerprint'] ?? 'chrome'),
            'pbk' => (string)($general['xray_reality_public_key'] ?? ''),
            'sid' => $sid,
            'type' => 'xhttp',
            'path' => $path,
        ];
        $name = trim((string)($client['name'] ?? 'vless')) . '-VLESS-XHTTP' . $labelSuffix;
        return sprintf(
            'vless://%s@%s?%s#%s',
            rawurlencode($uuid),
            self::formatHostPort($host, $xhttpPort),
            http_build_query($params, '', '&', PHP_QUERY_RFC3986),
            rawurlencode($name)
        );
    }

    /**
     * @param array<string, mixed> $general
     * @return string[]
     */
    private static function parsePresetListIds(array $general): array
    {
        $raw = (string)($general['sub_preset_lists'] ?? '');
        $ids = [];
        foreach (explode(',', $raw) as $part) {
            $id = strtolower(trim($part));
            if ($id !== '' && preg_match('/^[a-z0-9_\-]+$/', $id)) {
                $ids[] = $id;
            }
        }
        return array_values(array_unique($ids));
    }

    /**
     * @param array<string, mixed> $general
     * @return string
     */
    private static function presetListBaseUrl(array $general): string
    {
        $pub = rtrim(trim((string)($general['portal_public_url'] ?? '')), '/');
        if ($pub !== '') {
            return $pub . '/lists';
        }
        $host = trim((string)($general['public_host'] ?? ''));
        if ($host !== '') {
            return 'https://' . $host . '/lists';
        }
        return 'https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set';
    }

    /**
     * Build Hysteria2 URI (compatible with Shadowrocket, Sing-box, Nekoray, V2RayN, Hysteria2 CLI).
     *
     * @param array<string, mixed> $general
     * @param array<string, mixed> $client
     * @param string $labelSuffix
     * @return string
     */
    public static function buildHysteria2Uri(array $general, array $client, string $labelSuffix = ''): string
    {
        $user = trim((string)($client['hysteria_username'] ?? ''));
        $pass = trim((string)($client['hysteria_password'] ?? ''));
        $host = trim((string)($general['public_host'] ?? ''));
        $port = trim((string)($general['hysteria_port'] ?? '8443'));
        if ($pass === '' || $host === '') {
            return '';
        }

        $auth = $user !== ''
            ? rawurlencode($user) . ':' . rawurlencode($pass)
            : rawurlencode($pass);

        $params = [
            'sni' => $host,
        ];
        $obfs = trim((string)($general['hysteria_obfs_password'] ?? ''));
        if ($obfs !== '') {
            $params['obfs'] = 'salamander';
            $params['obfs-password'] = $obfs;
        }
        $mport = trim((string)($general['hysteria_port_hopping'] ?? ''));
        if ($mport !== '') {
            $params['mport'] = $mport;
        }

        $name = trim((string)($client['name'] ?? 'hysteria2')) . '-Hysteria2' . $labelSuffix;
        return sprintf(
            'hysteria2://%s@%s/?%s#%s',
            $auth,
            self::formatHostPort($host, $port),
            http_build_query($params, '', '&', PHP_QUERY_RFC3986),
            rawurlencode($name)
        );
    }

    /**
     * Filter enabled backup servers and sort by priority ascending.
     *
     * @param array<int, array<string, mixed>> $backupServers
     * @return array<int, array<string, mixed>>
     */
    public static function sortBackupServers(array $backupServers): array
    {
        $enabled = array_values(array_filter($backupServers, static function (array $bs): bool {
            return !isset($bs['enabled']) || (string)$bs['enabled'] === '1';
        }));
        usort($enabled, static function (array $a, array $b): int {
            $pa = (int)($a['priority'] ?? 900);
            $pb = (int)($b['priority'] ?? 900);
            if ($pa !== $pb) {
                return $pa <=> $pb;
            }
            return strcmp((string)($a['name'] ?? ''), (string)($b['name'] ?? ''));
        });
        return $enabled;
    }

    /**
     * Format backup server display label with [Emergency Backup] suffix.
     *
     * @param array<string, mixed> $bs
     */
    private static function backupServerLabel(array $bs): string
    {
        $name = trim((string)($bs['name'] ?? 'Backup'));
        if ($name === '') {
            $name = 'Backup';
        }
        if (stripos($name, '[Emergency Backup]') === false) {
            $name .= ' [Emergency Backup]';
        }
        return $name;
    }

    /**
     * Build share URI for an Emergency / Backup Cloudflare server.
     * Supports cloudflare_ws, cloudflare_grpc, trojan_ws, and custom_uri.
     *
     * @param array<string, mixed> $bs
     * @return string
     */
    public static function buildBackupServerUri(array $bs): string
    {
        if (isset($bs['enabled']) && (string)$bs['enabled'] !== '1') {
            return '';
        }
        $type = trim((string)($bs['provider_type'] ?? 'cloudflare_ws'));
        if ($type === 'custom_uri') {
            return trim((string)($bs['custom_uri'] ?? ''));
        }

        $address = trim((string)($bs['address'] ?? ''));
        $port = (int)($bs['port'] ?? 443);
        if ($port <= 0) {
            $port = 443;
        }
        $host = trim((string)($bs['host'] ?? ''));
        $path = trim((string)($bs['path'] ?? '/?ed=2048'));
        if ($path === '') {
            $path = '/';
        }
        $uuid = trim((string)($bs['uuid'] ?? ''));
        if ($address === '' || $uuid === '') {
            return '';
        }
        $tls = !isset($bs['tls']) || (string)$bs['tls'] === '1';
        $fp = trim((string)($bs['fingerprint'] ?? 'chrome')) ?: 'chrome';
        $alpn = trim((string)($bs['alpn'] ?? 'h2,http/1.1'));
        $label = self::backupServerLabel($bs);
        $security = $tls ? 'tls' : 'none';

        if ($type === 'cloudflare_grpc') {
            $serviceName = ltrim($path, '/');
            if ($serviceName === '') {
                $serviceName = 'grpc';
            }
            $params = [
                'encryption' => 'none',
                'security' => $security,
                'type' => 'grpc',
                'serviceName' => $serviceName,
                'mode' => 'gun',
            ];
            if ($tls) {
                if ($host !== '') {
                    $params['sni'] = $host;
                }
                $params['fp'] = $fp;
                if ($alpn !== '') {
                    $params['alpn'] = $alpn;
                }
            }
            return sprintf(
                'vless://%s@%s?%s#%s',
                rawurlencode($uuid),
                self::formatHostPort($address, $port),
                http_build_query($params, '', '&', PHP_QUERY_RFC3986),
                rawurlencode($label)
            );
        }

        if ($type === 'trojan_ws') {
            $params = [
                'security' => $security,
                'type' => 'ws',
                'path' => $path,
            ];
            if ($host !== '') {
                $params['host'] = $host;
            }
            if ($tls) {
                if ($host !== '') {
                    $params['sni'] = $host;
                }
                $params['fp'] = $fp;
                if ($alpn !== '') {
                    $params['alpn'] = $alpn;
                }
            }
            return sprintf(
                'trojan://%s@%s?%s#%s',
                rawurlencode($uuid),
                self::formatHostPort($address, $port),
                http_build_query($params, '', '&', PHP_QUERY_RFC3986),
                rawurlencode($label)
            );
        }

        // Default: cloudflare_ws (VLESS + WebSocket + TLS)
        $params = [
            'encryption' => 'none',
            'security' => $security,
            'type' => 'ws',
            'path' => $path,
        ];
        if ($host !== '') {
            $params['host'] = $host;
        }
        if ($tls) {
            if ($host !== '') {
                $params['sni'] = $host;
            }
            $params['fp'] = $fp;
            if ($alpn !== '') {
                $params['alpn'] = $alpn;
            }
        }
        return sprintf(
            'vless://%s@%s?%s#%s',
            rawurlencode($uuid),
            self::formatHostPort($address, $port),
            http_build_query($params, '', '&', PHP_QUERY_RFC3986),
            rawurlencode($label)
        );
    }

    /**
     * Build AmneziaWG client .conf file text.
     *
     * @param array<string, mixed> $general
     * @param array<string, mixed> $client
     * @return string
     */
    public static function detectRouterAdblock(array $general): array
    {
        $mode = strtolower(trim((string)($general['adblock_mode'] ?? 'auto')));
        $customDns = trim((string)($general['adblock_dns_server'] ?? ''));
        $gwIp = trim(explode('/', trim((string)($general['awg_subnet'] ?? '10.66.66.1/24')))[0]) ?: '10.66.66.1';
        $dnsIp = $customDns !== '' ? $customDns : $gwIp;

        if ($mode === 'disabled') {
            return ['available' => false, 'provider' => '', 'dns_ip' => $dnsIp];
        }

        $provider = self::probeRouterAdblockProvider();
        if ($mode === 'enabled') {
            return ['available' => true, 'provider' => $provider ?: 'Custom DNS', 'dns_ip' => $dnsIp];
        }
        return ['available' => $provider !== '', 'provider' => $provider, 'dns_ip' => $dnsIp];
    }

    private static function probeRouterAdblockProvider(): string
    {
        $aghYaml = '/usr/local/AdGuardHome/AdGuardHome.yaml';
        if (is_readable($aghYaml)) {
            $raw = @file_get_contents($aghYaml);
            if (is_string($raw)
                && preg_match('/^\s*filtering_enabled:\s*true\b/m', $raw)
                && preg_match('/^\s*protection_enabled:\s*true\b/m', $raw)
                && self::processRunning('AdGuardHome', '/var/run/adguardhome.pid')) {
                return 'AdGuard Home';
            }
        }
        $cfgXml = '/conf/config.xml';
        if (is_readable($cfgXml)) {
            $raw = @file_get_contents($cfgXml);
            if (is_string($raw)
                && preg_match('/<dnsbl>.*?<enabled>1<\/enabled>.*?<\/dnsbl>/s', $raw)
                && self::processRunning('unbound', '/var/unbound/unbound.pid')) {
                return 'Unbound DNSBL';
            }
        }
        return '';
    }

    private static function processRunning(string $name, string $pidFile): bool
    {
        if (is_readable($pidFile)) {
            $pid = trim((string)@file_get_contents($pidFile));
            if ($pid !== '' && ctype_digit($pid)) {
                if (file_exists("/proc/{$pid}")) {
                    return true;
                }
                if (function_exists('posix_kill') && @posix_kill((int)$pid, 0)) {
                    return true;
                }
            }
        }
        $out = [];
        $rc = 1;
        @exec('pgrep -x ' . escapeshellarg($name) . ' >/dev/null 2>&1', $out, $rc);
        return $rc === 0;
    }

    public static function buildAmneziaWgConf(array $general, array $client): string
    {
        $priv = trim((string)($client['awg_private_key'] ?? ''));
        $addr = trim((string)($client['awg_address'] ?? ''));
        $srvPub = trim((string)($general['awg_public_key'] ?? ''));
        $host = trim((string)($general['public_host'] ?? ''));
        $port = trim((string)($general['awg_port'] ?? '443'));
        if ($priv === '' || $addr === '' || $srvPub === '' || $host === '') {
            return '';
        }

        $ipv6Enabled = ((string)($general['ipv6_enabled'] ?? '0')) === '1';
        $addrV6 = trim((string)($client['awg_address_v6'] ?? ''));
        $dualStack = $ipv6Enabled && $addrV6 !== '';
        $fullAddr = $dualStack ? ($addr . ', ' . $addrV6) : $addr;

        $lines = [
            '[Interface]',
            'PrivateKey = ' . $priv,
            'Address = ' . $fullAddr,
        ];

        $dns = trim((string)($general['awg_dns'] ?? '1.1.1.1, 8.8.8.8'));
        // Exit-node AWG DNS fix: when peer routes through an Exit Node with the UDP leak guard active,
        // point DNS to the OPNsense AWG gateway IP so local DNS queries are not dropped by the UDP leak guard.
        $hasExitNode = trim((string)($client['exit_node'] ?? '')) !== ''
            || trim((string)($client['routing_profile'] ?? '')) !== ''
            || trim((string)($client['custom_routes_json'] ?? '')) !== '';
        $exitBridge = ((string)($general['awg_exit_bridge_enabled'] ?? '1')) === '1';
        if ($hasExitNode && $exitBridge) {
            $gwIp = explode('/', trim((string)($general['awg_subnet'] ?? '10.66.66.1/24')))[0];
            if ($gwIp !== '') {
                $dns = $gwIp;
            }
        } elseif (((string)($client['enable_adblock'] ?? '0')) === '1') {
            $ab = self::detectRouterAdblock($general);
            if ($ab['available'] && $ab['dns_ip'] !== '') {
                $dns = $ab['dns_ip'];
            }
        }
        if ($dns !== '') {
            $lines[] = 'DNS = ' . $dns;
        }
        $mtu = trim((string)($general['awg_mtu'] ?? '1280'));
        if ($mtu !== '') {
            $lines[] = 'MTU = ' . $mtu;
        }

        // AmneziaWG obfuscation parameters
        $lines[] = 'Jc = ' . (int)($general['awg_jc'] ?? 4);
        $lines[] = 'Jmin = ' . (int)($general['awg_jmin'] ?? 40);
        $lines[] = 'Jmax = ' . (int)($general['awg_jmax'] ?? 70);
        $lines[] = 'S1 = ' . (int)($general['awg_s1'] ?? 0);
        $lines[] = 'S2 = ' . (int)($general['awg_s2'] ?? 0);
        $lines[] = 'H1 = ' . (string)($general['awg_h1'] ?? '1');
        $lines[] = 'H2 = ' . (string)($general['awg_h2'] ?? '2');
        $lines[] = 'H3 = ' . (string)($general['awg_h3'] ?? '3');
        $lines[] = 'H4 = ' . (string)($general['awg_h4'] ?? '4');
        foreach (['I1' => 'awg_i1', 'I2' => 'awg_i2', 'I3' => 'awg_i3', 'I4' => 'awg_i4', 'I5' => 'awg_i5'] as $k => $field) {
            $v = trim((string)($general[$field] ?? ''));
            if ($v !== '') {
                $lines[] = $k . ' = ' . $v;
            }
        }

        $lines[] = '';
        $lines[] = '[Peer]';
        $lines[] = 'PublicKey = ' . $srvPub;
        $psk = trim((string)($client['awg_preshared_key'] ?? ''));
        if ($psk !== '') {
            $lines[] = 'PresharedKey = ' . $psk;
        }
        $lines[] = 'AllowedIPs = ' . ($dualStack ? '0.0.0.0/0, ::/0' : '0.0.0.0/0');
        $lines[] = 'Endpoint = ' . self::formatHostPort($host, $port);
        $lines[] = 'PersistentKeepalive = 25';

        return implode("\n", $lines) . "\n";
    }

    /**
     * Build plain WireGuard `.conf` without AmneziaWG Jc/Jmin/Jmax/S1/S2/H1-H4/I1-I5 headers.
     *
     * @param array<string, mixed> $general
     * @param array<string, mixed> $client
     * @return string
     */
    public static function buildWgPlainConf(array $general, array $client): string
    {
        $priv = trim((string)($client['awg_private_key'] ?? ''));
        $srvPub = trim((string)($general['awg_public_key'] ?? ''));
        $addr = trim((string)($client['awg_address'] ?? ''));
        $host = trim((string)($general['public_host'] ?? ''));
        $port = trim((string)($general['awg_port'] ?? '443'));
        if ($priv === '' || $srvPub === '' || $addr === '' || $host === '') {
            return '';
        }
        $dualStack = ((string)($general['ipv6_enabled'] ?? '0') === '1') && trim((string)($client['awg_address_v6'] ?? '')) !== '';
        $fullAddr = $dualStack ? ($addr . ', ' . trim((string)$client['awg_address_v6'])) : $addr;
        $lines = [
            '[Interface]',
            'PrivateKey = ' . $priv,
            'Address = ' . $fullAddr,
        ];
        $dns = trim((string)($general['awg_dns'] ?? '1.1.1.1, 8.8.8.8'));
        $hasExitNode = trim((string)($client['exit_node'] ?? '')) !== ''
            || trim((string)($client['routing_profile'] ?? '')) !== ''
            || trim((string)($client['custom_routes_json'] ?? '')) !== '';
        $exitBridge = ((string)($general['awg_exit_bridge_enabled'] ?? '1')) === '1';
        if ($hasExitNode && $exitBridge) {
            $gwIp = explode('/', trim((string)($general['awg_subnet'] ?? '10.66.66.1/24')))[0];
            if ($gwIp !== '') {
                $dns = $gwIp;
            }
        } elseif (((string)($client['enable_adblock'] ?? '0')) === '1') {
            $ab = self::detectRouterAdblock($general);
            if ($ab['available'] && $ab['dns_ip'] !== '') {
                $dns = $ab['dns_ip'];
            }
        }
        if ($dns !== '') {
            $lines[] = 'DNS = ' . $dns;
        }
        $mtu = trim((string)($general['awg_mtu'] ?? '1280'));
        if ($mtu !== '') {
            $lines[] = 'MTU = ' . $mtu;
        }
        $lines[] = '';
        $lines[] = '[Peer]';
        $lines[] = 'PublicKey = ' . $srvPub;
        $psk = trim((string)($client['awg_preshared_key'] ?? ''));
        if ($psk !== '') {
            $lines[] = 'PresharedKey = ' . $psk;
        }
        $lines[] = 'AllowedIPs = ' . ($dualStack ? '0.0.0.0/0, ::/0' : '0.0.0.0/0');
        $lines[] = 'Endpoint = ' . self::formatHostPort($host, $port);
        $lines[] = 'PersistentKeepalive = 25';
        return implode("\n", $lines) . "\n";
    }

    /**
     * Encode JSON string into AmneziaVPN `vpn://` URI using Qt qCompress + Base64URL (no padding).
     * Matches amnezia-vpn/amnezia-client ExportController::generateVpnUrl().
     */
    public static function encodeAmneziaVpnUri(array $payload): string
    {
        $json = json_encode($payload, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
        if ($json === false) {
            throw new \RuntimeException('Failed to JSON-encode AmneziaVPN payload.');
        }
        $compressed = gzcompress($json, 8);
        if ($compressed === false) {
            throw new \RuntimeException('Failed to zlib-compress AmneziaVPN payload.');
        }
        // Qt qCompress prepends a 4-byte big-endian uncompressed length header
        $qCompressed = pack('N', strlen($json)) . $compressed;
        $b64url = rtrim(strtr(base64_encode($qCompressed), '+/', '-_'), '=');
        return 'vpn://' . $b64url;
    }

    /**
     * Decode an AmneziaVPN `vpn://` URI back into its PHP array (useful for verification & tests).
     *
     * @return array<string, mixed>
     */
    public static function decodeAmneziaVpnUri(string $uri): array
    {
        if (strpos($uri, 'vpn://') !== 0) {
            throw new \InvalidArgumentException('URI must start with vpn://');
        }
        $b64 = strtr(substr($uri, 6), '-_', '+/');
        $pad = strlen($b64) % 4;
        if ($pad > 0) {
            $b64 .= str_repeat('=', 4 - $pad);
        }
        $raw = base64_decode($b64, true);
        if ($raw === false || strlen($raw) < 5) {
            throw new \RuntimeException('Invalid base64url payload in vpn:// URI');
        }
        $expectedLen = unpack('Nlen', substr($raw, 0, 4))['len'];
        $json = @gzuncompress(substr($raw, 4));
        if ($json === false || strlen($json) !== $expectedLen) {
            throw new \RuntimeException('Failed to decompress Qt qCompress payload');
        }
        $decoded = json_decode($json, true);
        if (!is_array($decoded)) {
            throw new \RuntimeException('Invalid JSON inside vpn:// URI');
        }
        return $decoded;
    }

    /**
     * Build AmneziaVPN `vpn://` URI for an AmneziaWG client (importable directly into AmneziaVPN iOS/Android/macOS/Windows).
     *
     * @param array<string, mixed> $general
     * @param array<string, mixed> $client
     * @param string $labelSuffix
     * @return string
     */
    public static function buildAmneziaAwgVpnUri(array $general, array $client, string $labelSuffix = ''): string
    {
        $conf = self::buildAmneziaWgConf($general, $client);
        if ($conf === '') {
            return '';
        }

        if (($general['awg_exit_bridge_enabled'] ?? '1') === '1' && (
            trim((string)($client['exit_node'] ?? '')) !== ''
            || trim((string)($client['routing_profile'] ?? '')) !== ''
            || trim((string)($client['custom_routes_json'] ?? '')) !== ''
        )) {
            $gw = trim(explode('/', trim((string)($general['awg_subnet'] ?? '10.66.66.1/24')))[0]) ?: '10.66.66.1';
            $dns1 = $gw;
            $dns2 = $gw;
        } elseif (((string)($client['enable_adblock'] ?? '0')) === '1' && ($ab = self::detectRouterAdblock($general))['available'] && $ab['dns_ip'] !== '') {
            $dns1 = $ab['dns_ip'];
            $dns2 = $ab['dns_ip'];
        } else {
            $dnsList = array_values(array_filter(array_map('trim', explode(',', (string)($general['awg_dns'] ?? '1.1.1.1, 8.8.8.8')))));
            $dns1 = $dnsList[0] ?? '1.1.1.1';
            $dns2 = $dnsList[1] ?? '8.8.8.8';
        }
        $dualStack = ((string)($general['ipv6_enabled'] ?? '0') === '1') && trim((string)($client['awg_address_v6'] ?? '')) !== '';
        $allowedIps = $dualStack ? ['0.0.0.0/0', '::/0'] : ['0.0.0.0/0'];
        $clientIp = explode('/', trim((string)($client['awg_address'] ?? '')))[0];
        $host = trim((string)($general['public_host'] ?? ''));
        $port = (int)($general['awg_port'] ?? 443);

        $lastConfig = [
            'H1' => (string)($general['awg_h1'] ?? '1'),
            'H2' => (string)($general['awg_h2'] ?? '2'),
            'H3' => (string)($general['awg_h3'] ?? '3'),
            'H4' => (string)($general['awg_h4'] ?? '4'),
            'Jc' => (string)(int)($general['awg_jc'] ?? 4),
            'Jmax' => (string)(int)($general['awg_jmax'] ?? 70),
            'Jmin' => (string)(int)($general['awg_jmin'] ?? 40),
            'S1' => (string)(int)($general['awg_s1'] ?? 0),
            'S2' => (string)(int)($general['awg_s2'] ?? 0),
            'allowed_ips' => $allowedIps,
            'client_ip' => $clientIp,
            'client_priv_key' => (string)($client['awg_private_key'] ?? ''),
            'client_pub_key' => (string)($client['awg_public_key'] ?? ''),
            'config' => $conf,
            'hostName' => $host,
            'mtu' => (string)(int)($general['awg_mtu'] ?? 1280),
            'persistent_keep_alive' => '25',
            'port' => $port,
            'psk_key' => (string)($client['awg_preshared_key'] ?? ''),
            'server_pub_key' => (string)($general['awg_public_key'] ?? ''),
        ];
        foreach (['I1' => 'awg_i1', 'I2' => 'awg_i2', 'I3' => 'awg_i3', 'I4' => 'awg_i4', 'I5' => 'awg_i5'] as $ik => $gk) {
            $iv = trim((string)($general[$gk] ?? ''));
            if ($iv !== '') {
                $lastConfig[$ik] = $iv;
            }
        }

        $payload = [
            'containers' => [
                [
                    'awg' => [
                        'H1' => (string)($general['awg_h1'] ?? '1'),
                        'H2' => (string)($general['awg_h2'] ?? '2'),
                        'H3' => (string)($general['awg_h3'] ?? '3'),
                        'H4' => (string)($general['awg_h4'] ?? '4'),
                        'Jc' => (string)(int)($general['awg_jc'] ?? 4),
                        'Jmax' => (string)(int)($general['awg_jmax'] ?? 70),
                        'Jmin' => (string)(int)($general['awg_jmin'] ?? 40),
                        'S1' => (string)(int)($general['awg_s1'] ?? 0),
                        'S2' => (string)(int)($general['awg_s2'] ?? 0),
                        'last_config' => json_encode($lastConfig, JSON_UNESCAPED_SLASHES),
                        'port' => (string)$port,
                        'transport_proto' => 'udp',
                    ],
                    'container' => 'amnezia-awg',
                ],
            ],
            'defaultContainer' => 'amnezia-awg',
            'description' => trim((string)($client['name'] ?? 'AmneziaWG')) . $labelSuffix,
            'dns1' => $dns1,
            'dns2' => $dns2,
            'hostName' => $host,
        ];

        return self::encodeAmneziaVpnUri($payload);
    }

    /**
     * Export complete bundle for a single client.
     *
     * @param array<string, mixed> $general
     * @param array<string, mixed> $client
     * @param array<string, mixed>|null $exitNode
     * @param array<int, array<string, mixed>> $backupServers
     * @return array<string, mixed>
     */
    public static function exportClientBundle(array $general, array $client, ?array $exitNode = null, array $backupServers = []): array
    {
        $suffix = '';
        if ($exitNode !== null) {
            $flag = ExitNodeResolver::countryFlag((string)($exitNode['country_code'] ?? ''));
            $cc = strtoupper((string)($exitNode['country_code'] ?? ''));
            $suffix = ' ' . trim($flag . ' ' . $cc);
        }

        $vlessUri = ((string)($client['enable_vless'] ?? '0') === '1' && (string)($general['xray_enabled'] ?? '1') === '1')
            ? self::buildVlessUri($general, $client, $suffix)
            : '';

        $hysteriaUri = ((string)($client['enable_hysteria'] ?? '0') === '1' && (string)($general['hysteria_enabled'] ?? '1') === '1')
            ? self::buildHysteria2Uri($general, $client, $suffix)
            : '';

        $awgConf = ((string)($client['enable_awg'] ?? '0') === '1' && (string)($general['awg_enabled'] ?? '1') === '1')
            ? self::buildAmneziaWgConf($general, $client)
            : '';

        $amneziaVpnUri = $awgConf !== ''
            ? self::buildAmneziaAwgVpnUri($general, $client, $suffix)
            : '';

        $backupUris = [];
        foreach (self::sortBackupServers($backupServers) as $bs) {
            $uri = self::buildBackupServerUri($bs);
            if ($uri !== '') {
                $backupUris[] = $uri;
            }
        }

        $vlessXhttpUri = ((string)($client['enable_vless'] ?? '0') === '1')
            ? self::buildVlessXhttpUri($general, $client, $suffix)
            : '';

        $wgPlainConf = ((string)($client['enable_awg'] ?? '0') === '1' && (string)($general['awg_enabled'] ?? '1') === '1')
            ? self::buildWgPlainConf($general, $client)
            : '';

        $uris = array_values(array_filter(array_merge([$vlessUri, $vlessXhttpUri, $hysteriaUri], $backupUris)));

        return [
            'vless_uri' => $vlessUri,
            'vless_xhttp_uri' => $vlessXhttpUri,
            'hysteria2_uri' => $hysteriaUri,
            'awg_conf' => $awgConf,
            'wg_plain_conf' => $wgPlainConf,
            'amnezia_vpn_uri' => $amneziaVpnUri,
            'backup_uris' => $backupUris,
            'subscription_base64' => base64_encode(implode("\n", $uris)),
        ];
    }

    /**
     * Build Clash Meta / Mihomo YAML subscription for a list of clients + optional backup servers.
     *
     * @param array<string, mixed> $general
     * @param array<int, array{client: array<string, mixed>, exit_node?: array<string, mixed>|null}> $items
     * @param array<int, array<string, mixed>> $backupServers
     * @return string
     */
    public static function buildClashSubscription(array $general, array $items, array $backupServers = []): string
    {
        $host = trim((string)($general['public_host'] ?? ''));
        $shortIds = array_values(array_filter(array_map('trim', explode(',', (string)($general['xray_reality_short_ids'] ?? '')))));
        $sid = $shortIds[0] ?? '';

        $proxies = [];
        $names = [];
        $xrayPort = (int)($general['xray_port'] ?? 443);
        $xrayFallbackPort = (int)($general['xray_fallback_port'] ?? 0);
        $mport = trim((string)($general['hysteria_port_hopping'] ?? ''));
        $routingProfile = trim((string)($general['sub_routing_profile'] ?? 'cn_whitelist'));
        $blockQuic = ((string)($general['sub_block_quic'] ?? '1')) === '1';

        foreach ($items as $item) {
            $c = $item['client'];
            $ex = $item['exit_node'] ?? null;
            $suffix = $ex ? (' [' . strtoupper((string)($ex['country_code'] ?? '')) . ']') : '';

            if ((string)($c['enable_vless'] ?? '0') === '1' && (string)($general['xray_enabled'] ?? '1') === '1' && !empty($c['vless_uuid'])) {
                $pName = $c['name'] . '-VLESS' . $suffix;
                $names[] = $pName;
                $proxies[] = [
                    '  - name: ' . json_encode($pName),
                    '    type: vless',
                    '    server: ' . json_encode((string)$host),
                    '    port: ' . $xrayPort,
                    '    uuid: ' . json_encode((string)$c['vless_uuid']),
                    '    network: tcp',
                    '    tls: true',
                    '    udp: true',
                    '    flow: xtls-rprx-vision',
                    '    servername: ' . json_encode((string)($general['xray_reality_sni'] ?? 'www.cloudflare.com')),
                    '    client-fingerprint: ' . json_encode((string)($general['xray_fingerprint'] ?? 'chrome')),
                    '    reality-opts:',
                    '      public-key: ' . json_encode((string)($general['xray_reality_public_key'] ?? '')),
                    '      short-id: ' . json_encode($sid),
                ];

                if ($xrayFallbackPort > 0 && $xrayFallbackPort !== $xrayPort) {
                    $fbName = $c['name'] . '-VLESS-' . $xrayFallbackPort . $suffix;
                    $names[] = $fbName;
                    $proxies[] = [
                        '  - name: ' . json_encode($fbName),
                        '    type: vless',
                        '    server: ' . json_encode((string)$host),
                        '    port: ' . $xrayFallbackPort,
                        '    uuid: ' . json_encode((string)$c['vless_uuid']),
                        '    network: tcp',
                        '    tls: true',
                        '    udp: true',
                        '    flow: xtls-rprx-vision',
                        '    servername: ' . json_encode((string)($general['xray_reality_sni'] ?? 'www.cloudflare.com')),
                        '    client-fingerprint: ' . json_encode((string)($general['xray_fingerprint'] ?? 'chrome')),
                        '    reality-opts:',
                        '      public-key: ' . json_encode((string)($general['xray_reality_public_key'] ?? '')),
                        '      short-id: ' . json_encode($sid),
                    ];
                }
            }

            if ((string)($c['enable_hysteria'] ?? '0') === '1' && (string)($general['hysteria_enabled'] ?? '1') === '1' && !empty($c['hysteria_password'])) {
                $pName = $c['name'] . '-Hysteria2' . $suffix;
                $names[] = $pName;
                $auth = !empty($c['hysteria_username'])
                    ? ($c['hysteria_username'] . ':' . $c['hysteria_password'])
                    : $c['hysteria_password'];
                $block = [
                    '  - name: ' . json_encode($pName),
                    '    type: hysteria2',
                    '    server: ' . json_encode((string)$host),
                    '    port: ' . (int)($general['hysteria_port'] ?? 8443),
                    '    password: ' . json_encode($auth),
                    '    sni: ' . json_encode((string)$host),
                ];
                if ($mport !== '') {
                    $block[] = '    ports: ' . json_encode($mport);
                }
                if (!empty($general['hysteria_obfs_password'])) {
                    $block[] = '    obfs: salamander';
                    $block[] = '    obfs-password: ' . json_encode((string)$general['hysteria_obfs_password']);
                }
                $proxies[] = $block;
            }
        }

        $backupNames = [];
        foreach (self::sortBackupServers($backupServers) as $bs) {
            $bType = trim((string)($bs['provider_type'] ?? 'cloudflare_ws'));
            $bAddr = trim((string)($bs['address'] ?? ''));
            $bPort = (int)($bs['port'] ?? 443);
            if ($bPort <= 0) {
                $bPort = 443;
            }
            $bHost = trim((string)($bs['host'] ?? ''));
            $bPath = trim((string)($bs['path'] ?? '/?ed=2048')) ?: '/';
            $bUuid = trim((string)($bs['uuid'] ?? ''));
            $bTls = !isset($bs['tls']) || (string)$bs['tls'] === '1';
            $bFp = trim((string)($bs['fingerprint'] ?? 'chrome')) ?: 'chrome';
            $bAlpnRaw = trim((string)($bs['alpn'] ?? 'h2,http/1.1'));
            $bAlpn = array_values(array_filter(array_map('trim', explode(',', $bAlpnRaw))));
            $bName = self::backupServerLabel($bs);

            if ($bType === 'custom_uri' || $bAddr === '' || $bUuid === '') {
                continue;
            }

            if ($bType === 'cloudflare_grpc') {
                $svc = ltrim(trim((string)($bs['path'] ?? '')), '/') ?: 'grpc';
                $backupNames[] = $bName;
                $block = [
                    '  - name: ' . json_encode($bName),
                    '    type: vless',
                    '    server: ' . json_encode((string)$bAddr),
                    '    port: ' . $bPort,
                    '    uuid: ' . json_encode((string)$bUuid),
                    '    network: grpc',
                    '    tls: ' . ($bTls ? 'true' : 'false'),
                    '    udp: true',
                    '    client-fingerprint: ' . json_encode((string)$bFp),
                ];
                if ($bHost !== '') {
                    $block[] = '    servername: ' . json_encode((string)$bHost);
                }
                if ($bTls && !empty($bAlpn)) {
                    $block[] = '    alpn: ' . json_encode($bAlpn);
                }
                $block[] = '    grpc-opts:';
                $block[] = '      grpc-service-name: ' . json_encode($svc);
                $proxies[] = $block;
            } elseif ($bType === 'trojan_ws') {
                $backupNames[] = $bName;
                $block = [
                    '  - name: ' . json_encode($bName),
                    '    type: trojan',
                    '    server: ' . json_encode((string)$bAddr),
                    '    port: ' . $bPort,
                    '    password: ' . json_encode($bUuid),
                    '    network: ws',
                    '    udp: true',
                    '    client-fingerprint: ' . json_encode((string)$bFp),
                ];
                if ($bHost !== '') {
                    $block[] = '    sni: ' . json_encode((string)$bHost);
                }
                if ($bTls && !empty($bAlpn)) {
                    $block[] = '    alpn: ' . json_encode($bAlpn);
                }
                $block[] = '    ws-opts:';
                $block[] = '      path: ' . json_encode($bPath);
                if ($bHost !== '') {
                    $block[] = '      headers:';
                    $block[] = '        Host: ' . json_encode($bHost);
                }
                $proxies[] = $block;
            } else {
                $backupNames[] = $bName;
                $block = [
                    '  - name: ' . json_encode($bName),
                    '    type: vless',
                    '    server: ' . json_encode((string)$bAddr),
                    '    port: ' . $bPort,
                    '    uuid: ' . json_encode((string)$bUuid),
                    '    network: ws',
                    '    tls: ' . ($bTls ? 'true' : 'false'),
                    '    udp: true',
                    '    client-fingerprint: ' . json_encode((string)$bFp),
                ];
                if ($bHost !== '') {
                    $block[] = '    servername: ' . json_encode((string)$bHost);
                }
                if ($bTls && !empty($bAlpn)) {
                    $block[] = '    alpn: ' . json_encode($bAlpn);
                }
                $block[] = '    ws-opts:';
                $block[] = '      path: ' . json_encode($bPath);
                if ($bHost !== '') {
                    $block[] = '      headers:';
                    $block[] = '        Host: ' . json_encode($bHost);
                }
                $proxies[] = $block;
            }
        }

        $allNames = array_merge($names, $backupNames);

        $yaml = [];
        if ($routingProfile === 'cn_whitelist') {
            $yaml[] = 'dns:';
            $yaml[] = '  enable: true';
            $yaml[] = '  enhanced-mode: fake-ip';
            $yaml[] = '  fake-ip-range: 198.18.0.1/16';
            $yaml[] = '  default-nameserver:';
            $yaml[] = '    - 223.5.5.5';
            $yaml[] = '    - 119.29.29.29';
            $yaml[] = '  nameserver:';
            $yaml[] = '    - https://cloudflare-dns.com/dns-query';
            $yaml[] = '    - https://dns.google/dns-query';
            $yaml[] = '  nameserver-policy:';
            $yaml[] = '    "geosite:cn,private":';
            $yaml[] = '      - https://dns.alidns.com/dns-query';
            $yaml[] = '      - 223.5.5.5';
            $yaml[] = '';
        }
        $yaml[] = 'proxies:';
        foreach ($proxies as $block) {
            foreach ($block as $line) {
                $yaml[] = $line;
            }
        }
        $yaml[] = '';
        $yaml[] = 'proxy-groups:';
        $yaml[] = '  - name: "Stealth-Tunnels"';
        $yaml[] = '    type: select';
        $yaml[] = '    proxies:';
        if (!empty($allNames)) {
            $yaml[] = '      - "Auto-Failover"';
        }
        if (!empty($names)) {
            $yaml[] = '      - "Auto-Fastest"';
        }
        if (!empty($backupNames)) {
            $yaml[] = '      - "Emergency-Backup"';
        }
        foreach ($allNames as $n) {
            $yaml[] = '      - ' . json_encode($n);
        }
        $yaml[] = '      - DIRECT';
        if (!empty($allNames)) {
            $yaml[] = '  - name: "Auto-Failover"';
            $yaml[] = '    type: fallback';
            $yaml[] = '    url: "https://www.gstatic.com/generate_204"';
            $yaml[] = '    interval: 120';
            $yaml[] = '    proxies:';
            foreach ($names as $n) {
                $yaml[] = '      - ' . json_encode($n);
            }
            foreach ($backupNames as $n) {
                $yaml[] = '      - ' . json_encode($n);
            }
        }
        if (!empty($names)) {
            $yaml[] = '  - name: "Auto-Fastest"';
            $yaml[] = '    type: url-test';
            $yaml[] = '    url: "https://www.gstatic.com/generate_204"';
            $yaml[] = '    interval: 180';
            $yaml[] = '    tolerance: 50';
            $yaml[] = '    proxies:';
            foreach ($names as $n) {
                $yaml[] = '      - ' . json_encode($n);
            }
        }
        if (!empty($backupNames)) {
            $yaml[] = '  - name: "Emergency-Backup"';
            $yaml[] = '    type: fallback';
            $yaml[] = '    url: "https://www.gstatic.com/generate_204"';
            $yaml[] = '    interval: 180';
            $yaml[] = '    proxies:';
            foreach ($backupNames as $n) {
                $yaml[] = '      - ' . json_encode($n);
            }
        }
        $presetIds = self::parsePresetListIds($general);
        if (!empty($presetIds)) {
            $baseUrl = self::presetListBaseUrl($general);
            $yaml[] = '';
            $yaml[] = 'rule-providers:';
            foreach ($presetIds as $pid) {
                $yaml[] = "  {$pid}:";
                $yaml[] = '    type: http';
                $yaml[] = '    behavior: classical';
                $yaml[] = '    format: yaml';
                $yaml[] = "    url: '{$baseUrl}/{$pid}.yaml'";
                $yaml[] = "    path: ./ruleset/{$pid}.yaml";
                $yaml[] = '    interval: 86400';
            }
        }
        $yaml[] = '';
        $yaml[] = 'rules:';
        if ($blockQuic) {
            $yaml[] = '  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT';
        }
        foreach ($presetIds as $pid) {
            $target = (str_contains($pid, 'adblock') || $pid === 'ads' || str_contains($pid, 'reject')) ? 'REJECT' : 'Stealth-Tunnels';
            $yaml[] = "  - RULE-SET,{$pid},{$target}";
        }
        if ($routingProfile === 'cn_whitelist') {
            $yaml[] = '  - GEOIP,PRIVATE,DIRECT,no-resolve';
            $yaml[] = '  - GEOSITE,CN,DIRECT';
            $yaml[] = '  - GEOIP,CN,DIRECT,no-resolve';
        }
        $yaml[] = '  - MATCH,Stealth-Tunnels';

        return implode("\n", $yaml) . "\n";
    }

    /**
     * Build Sing-Box 1.10+ JSON outbound subscription profile for a list of clients + optional backup servers.
     *
     * @param array<string, mixed> $general
     * @param array<int, array{client: array<string, mixed>, exit_node?: array<string, mixed>|null}> $items
     * @param array<int, array<string, mixed>> $backupServers
     * @return string
     */
    public static function buildSingboxSubscription(array $general, array $items, array $backupServers = []): string
    {
        $host = trim((string)($general['public_host'] ?? ''));
        $shortIds = array_values(array_filter(array_map('trim', explode(',', (string)($general['xray_reality_short_ids'] ?? '')))));
        $sid = $shortIds[0] ?? '';
        $xrayPort = (int)($general['xray_port'] ?? 443);
        $xrayFallbackPort = (int)($general['xray_fallback_port'] ?? 0);
        $mport = trim((string)($general['hysteria_port_hopping'] ?? ''));
        $routingProfile = trim((string)($general['sub_routing_profile'] ?? 'cn_whitelist'));
        $blockQuic = ((string)($general['sub_block_quic'] ?? '1')) === '1';

        $outbounds = [];
        $tags = [];

        foreach ($items as $item) {
            $c = $item['client'];
            $en = $item['exit_node'] ?? null;
            $suffix = $en !== null && !empty($en['country_code']) ? (' [' . strtoupper((string)$en['country_code']) . ']') : '';

            if ((string)($c['enable_vless'] ?? '0') === '1' && (string)($general['xray_enabled'] ?? '1') === '1' && !empty($c['vless_uuid'])) {
                $tag = $c['name'] . '-VLESS' . $suffix;
                $tags[] = $tag;
                $vlessBase = [
                    'type' => 'vless',
                    'tag' => $tag,
                    'server' => $host,
                    'server_port' => $xrayPort,
                    'uuid' => (string)$c['vless_uuid'],
                    'flow' => 'xtls-rprx-vision',
                    'tls' => [
                        'enabled' => true,
                        'server_name' => (string)($general['xray_reality_sni'] ?? 'www.cloudflare.com'),
                        'utls' => [
                            'enabled' => true,
                            'fingerprint' => (string)($general['xray_fingerprint'] ?? 'chrome'),
                        ],
                        'reality' => [
                            'enabled' => true,
                            'public_key' => (string)($general['xray_reality_public_key'] ?? ''),
                            'short_id' => $sid,
                        ],
                    ],
                ];
                $outbounds[] = $vlessBase;

                if ($xrayFallbackPort > 0 && $xrayFallbackPort !== $xrayPort) {
                    $fbTag = $c['name'] . '-VLESS-' . $xrayFallbackPort . $suffix;
                    $tags[] = $fbTag;
                    $fb = $vlessBase;
                    $fb['tag'] = $fbTag;
                    $fb['server_port'] = $xrayFallbackPort;
                    $outbounds[] = $fb;
                }
            }

            if ((string)($c['enable_hysteria'] ?? '0') === '1' && (string)($general['hysteria_enabled'] ?? '1') === '1' && !empty($c['hysteria_password'])) {
                $tag = $c['name'] . '-Hysteria2' . $suffix;
                $tags[] = $tag;
                $password = !empty($c['hysteria_username'])
                    ? ($c['hysteria_username'] . ':' . $c['hysteria_password'])
                    : (string)$c['hysteria_password'];
                $ob = [
                    'type' => 'hysteria2',
                    'tag' => $tag,
                    'server' => $host,
                    'server_port' => (int)($general['hysteria_port'] ?? 8443),
                    'password' => $password,
                    'tls' => [
                        'enabled' => true,
                        'server_name' => $host,
                    ],
                ];
                if ($mport !== '') {
                    $ob['server_ports'] = [str_replace('-', ':', $mport)];
                    $ob['hop_interval'] = '30s';
                }
                if (!empty($general['hysteria_obfs_password'])) {
                    $ob['obfs'] = [
                        'type' => 'salamander',
                        'password' => (string)$general['hysteria_obfs_password'],
                    ];
                }
                $outbounds[] = $ob;
            }
        }

        $backupTags = [];
        foreach (self::sortBackupServers($backupServers) as $bs) {
            $bType = trim((string)($bs['provider_type'] ?? 'cloudflare_ws'));
            $bAddr = trim((string)($bs['address'] ?? ''));
            $bPort = (int)($bs['port'] ?? 443);
            if ($bPort <= 0) {
                $bPort = 443;
            }
            $bHost = trim((string)($bs['host'] ?? ''));
            $bPath = trim((string)($bs['path'] ?? '/?ed=2048')) ?: '/';
            $bUuid = trim((string)($bs['uuid'] ?? ''));
            $bTls = !isset($bs['tls']) || (string)$bs['tls'] === '1';
            $bFp = trim((string)($bs['fingerprint'] ?? 'chrome')) ?: 'chrome';
            $bAlpnRaw = trim((string)($bs['alpn'] ?? 'h2,http/1.1'));
            $bAlpn = array_values(array_filter(array_map('trim', explode(',', $bAlpnRaw))));
            $bTag = self::backupServerLabel($bs);

            if ($bType === 'custom_uri' || $bAddr === '' || $bUuid === '') {
                continue;
            }

            $tlsObj = [
                'enabled' => $bTls,
            ];
            if ($bTls) {
                if ($bHost !== '') {
                    $tlsObj['server_name'] = $bHost;
                }
                if (!empty($bAlpn)) {
                    $tlsObj['alpn'] = $bAlpn;
                }
                $tlsObj['utls'] = [
                    'enabled' => true,
                    'fingerprint' => $bFp,
                ];
            }

            if ($bType === 'cloudflare_grpc') {
                $backupTags[] = $bTag;
                $outbounds[] = [
                    'type' => 'vless',
                    'tag' => $bTag,
                    'server' => $bAddr,
                    'server_port' => $bPort,
                    'uuid' => $bUuid,
                    'tls' => $tlsObj,
                    'transport' => [
                        'type' => 'grpc',
                        'service_name' => ltrim($bPath, '/') ?: 'grpc',
                    ],
                ];
            } elseif ($bType === 'trojan_ws') {
                $backupTags[] = $bTag;
                $wsTransport = [
                    'type' => 'ws',
                    'path' => $bPath,
                ];
                if ($bHost !== '') {
                    $wsTransport['headers'] = ['Host' => $bHost];
                }
                $outbounds[] = [
                    'type' => 'trojan',
                    'tag' => $bTag,
                    'server' => $bAddr,
                    'server_port' => $bPort,
                    'password' => $bUuid,
                    'tls' => $tlsObj,
                    'transport' => $wsTransport,
                ];
            } else {
                $backupTags[] = $bTag;
                $wsTransport = [
                    'type' => 'ws',
                    'path' => $bPath,
                ];
                if ($bHost !== '') {
                    $wsTransport['headers'] = ['Host' => $bHost];
                }
                $outbounds[] = [
                    'type' => 'vless',
                    'tag' => $bTag,
                    'server' => $bAddr,
                    'server_port' => $bPort,
                    'uuid' => $bUuid,
                    'tls' => $tlsObj,
                    'transport' => $wsTransport,
                ];
            }
        }

        $allTags = array_merge($tags, $backupTags);
        $selectorOutbounds = [];
        if (!empty($allTags)) {
            $selectorOutbounds[] = 'Auto-Failover';
        }
        if (!empty($tags)) {
            $selectorOutbounds[] = 'Auto-Fastest';
        }
        if (!empty($backupTags)) {
            $selectorOutbounds[] = 'Emergency-Backup';
        }
        $selectorOutbounds = array_merge($selectorOutbounds, $allTags, ['direct']);

        $groupOutbounds = [
            ['type' => 'selector', 'tag' => 'Stealth-Tunnels', 'outbounds' => $selectorOutbounds],
        ];
        if (!empty($allTags)) {
            $groupOutbounds[] = [
                'type' => 'urltest',
                'tag' => 'Auto-Failover',
                'outbounds' => $allTags,
                'url' => 'https://www.gstatic.com/generate_204',
                'interval' => '2m',
                'tolerance' => 50,
            ];
        }
        if (!empty($tags)) {
            $groupOutbounds[] = [
                'type' => 'urltest',
                'tag' => 'Auto-Fastest',
                'outbounds' => $tags,
                'url' => 'https://www.gstatic.com/generate_204',
                'interval' => '3m',
                'tolerance' => 50,
            ];
        }
        if (!empty($backupTags)) {
            $groupOutbounds[] = [
                'type' => 'urltest',
                'tag' => 'Emergency-Backup',
                'outbounds' => $backupTags,
                'url' => 'https://www.gstatic.com/generate_204',
                'interval' => '3m',
                'tolerance' => 50,
            ];
        }
        $allOutbounds = array_merge(
            $groupOutbounds,
            $outbounds,
            [
                ['type' => 'direct', 'tag' => 'direct'],
            ]
        );

        $presetIds = self::parsePresetListIds($general);
        $rules = [];
        if ($blockQuic) {
            $rules[] = ['protocol' => 'quic', 'action' => 'reject'];
        }
        foreach ($presetIds as $pid) {
            if (str_contains($pid, 'adblock') || $pid === 'ads' || str_contains($pid, 'reject')) {
                $rules[] = ['rule_set' => [$pid], 'action' => 'reject'];
            } else {
                $rules[] = ['rule_set' => [$pid], 'outbound' => 'Stealth-Tunnels'];
            }
        }
        if ($routingProfile === 'cn_whitelist') {
            $rules[] = ['ip_is_private' => true, 'outbound' => 'direct'];
            $rules[] = ['rule_set' => ['geosite-cn', 'geoip-cn'], 'outbound' => 'direct'];
        }

        $doc = [
            'outbounds' => $allOutbounds,
            'route' => [
                'rules' => $rules,
                'final' => 'Stealth-Tunnels',
            ],
        ];
        $ruleSets = [];
        if (!empty($presetIds)) {
            $baseUrl = self::presetListBaseUrl($general);
            foreach ($presetIds as $pid) {
                $ruleSets[] = [
                    'tag' => $pid,
                    'type' => 'remote',
                    'format' => 'source',
                    'url' => "{$baseUrl}/{$pid}.json",
                    'download_detour' => 'Stealth-Tunnels',
                ];
            }
        }
        if ($routingProfile === 'cn_whitelist') {
            $doc['dns'] = [
                'servers' => [
                    ['tag' => 'dns-remote', 'address' => 'https://cloudflare-dns.com/dns-query', 'detour' => 'Stealth-Tunnels'],
                    ['tag' => 'dns-cn', 'address' => 'https://223.5.5.5/dns-query', 'detour' => 'direct'],
                ],
                'rules' => [
                    ['rule_set' => 'geosite-cn', 'server' => 'dns-cn'],
                ],
                'final' => 'dns-remote',
            ];
            $ruleSets[] = [
                'tag' => 'geosite-cn',
                'type' => 'remote',
                'format' => 'binary',
                'url' => 'https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs',
                'download_detour' => 'Stealth-Tunnels',
            ];
            $ruleSets[] = [
                'tag' => 'geoip-cn',
                'type' => 'remote',
                'format' => 'binary',
                'url' => 'https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs',
                'download_detour' => 'Stealth-Tunnels',
            ];
        }
        if (!empty($ruleSets)) {
            $doc['route']['rule_set'] = $ruleSets;
        }

        return (string)json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES);
    }

    /**
     * Build Surge (iOS/macOS) subscription profile.
     *
     * @param array<string, mixed> $general
     * @param array<int, array{client: array<string, mixed>, exit_node?: array<string, mixed>|null}> $items
     * @param array<int, array<string, mixed>> $backupServers
     * @return string
     */
    public static function buildSurgeSubscription(array $general, array $items, array $backupServers = []): string
    {
        $host = trim((string)($general['public_host'] ?? ''));
        $routingProfile = trim((string)($general['sub_routing_profile'] ?? 'cn_whitelist'));
        $blockQuic = ((string)($general['sub_block_quic'] ?? '1') === '1');
        $proxyLines = [];
        $primaryNames = [];
        $backupNames = [];

        foreach ($items as $item) {
            $c = $item['client'];
            $en = $item['exit_node'] ?? null;
            $suffix = $en !== null && !empty($en['country_code']) ? (' ' . strtoupper((string)$en['country_code'])) : '';
            if ((string)($c['enable_hysteria'] ?? '0') === '1' && (string)($general['hysteria_enabled'] ?? '1') === '1' && !empty($c['hysteria_password'])) {
                $pName = $c['name'] . '-Hysteria2' . $suffix;
                $primaryNames[] = $pName;
                $auth = !empty($c['hysteria_username'])
                    ? ($c['hysteria_username'] . ':' . $c['hysteria_password'])
                    : $c['hysteria_password'];
                $line = sprintf(
                    '%s = hysteria2, %s, %d, password=%s, sni=%s, download-bandwidth=100',
                    $pName,
                    $host,
                    (int)($general['hysteria_port'] ?? 8443),
                    $auth,
                    $host
                );
                if (!empty($general['hysteria_obfs_password'])) {
                    $line .= ', obfs=salamander, obfs-password=' . (string)$general['hysteria_obfs_password'];
                }
                $proxyLines[] = $line;
            }
        }

        foreach (self::sortBackupServers($backupServers) as $bs) {
            $bType = trim((string)($bs['provider_type'] ?? 'cloudflare_ws'));
            $bAddr = trim((string)($bs['address'] ?? ''));
            $bPort = (int)($bs['port'] ?? 443) ?: 443;
            $bHost = trim((string)($bs['host'] ?? ''));
            $bPath = trim((string)($bs['path'] ?? '/?ed=2048')) ?: '/';
            $bUuid = trim((string)($bs['uuid'] ?? ''));
            $bName = self::backupServerLabel($bs);
            if ($bAddr === '' || $bUuid === '') {
                continue;
            }
            if ($bType === 'trojan_ws') {
                $backupNames[] = $bName;
                $parts = [
                    sprintf('%s = trojan, %s, %d, password=%s', $bName, $bAddr, $bPort, $bUuid),
                    'ws=true',
                    'ws-path=' . $bPath,
                ];
                if ($bHost !== '') {
                    $parts[] = 'sni=' . $bHost;
                    $parts[] = 'ws-headers=Host:' . $bHost;
                }
                $proxyLines[] = implode(', ', $parts);
            }
        }

        $allNames = array_merge($primaryNames, $backupNames);
        $lines = [
            '[Proxy]',
        ];
        foreach ($proxyLines as $pl) {
            $lines[] = $pl;
        }
        $lines[] = '';
        $lines[] = '[Proxy Group]';
        $selectMembers = [];
        if (!empty($allNames)) {
            $selectMembers[] = 'Auto-Failover';
        }
        if (!empty($primaryNames)) {
            $selectMembers[] = 'Auto-Fastest';
        }
        if (!empty($backupNames)) {
            $selectMembers[] = 'Emergency-Backup';
        }
        $selectMembers = array_merge($selectMembers, $allNames, ['DIRECT']);
        $lines[] = 'Stealth-Tunnels = select, ' . implode(', ', $selectMembers);
        if (!empty($allNames)) {
            $lines[] = 'Auto-Failover = fallback, ' . implode(', ', $allNames) . ', url=http://www.gstatic.com/generate_204, interval=180';
        }
        if (!empty($primaryNames)) {
            $lines[] = 'Auto-Fastest = url-test, ' . implode(', ', $primaryNames) . ', url=http://www.gstatic.com/generate_204, interval=180, tolerance=50';
        }
        if (!empty($backupNames)) {
            $lines[] = 'Emergency-Backup = fallback, ' . implode(', ', $backupNames) . ', url=http://www.gstatic.com/generate_204, interval=180';
        }
        $lines[] = '';
        $lines[] = '[Rule]';
        if ($blockQuic) {
            $lines[] = 'AND,((PROTOCOL,UDP),(DEST-PORT,443)),REJECT';
        }
        if ($routingProfile === 'cn_whitelist') {
            $lines[] = 'GEOIP,LAN,DIRECT';
            $lines[] = 'GEOIP,CN,DIRECT';
        }
        $lines[] = 'FINAL,Stealth-Tunnels';
        return implode("\n", $lines) . "\n";
    }

    /**
     * Build Quantumult X (iOS/macOS) [server_local] subscription lines.
     *
     * @param array<string, mixed> $general
     * @param array<int, array{client: array<string, mixed>, exit_node?: array<string, mixed>|null}> $items
     * @param array<int, array<string, mixed>> $backupServers
     * @return string
     */
    public static function buildQuantumultXSubscription(array $general, array $items, array $backupServers = []): string
    {
        $host = trim((string)($general['public_host'] ?? ''));
        $shortIds = array_values(array_filter(array_map('trim', explode(',', (string)($general['xray_reality_short_ids'] ?? '')))));
        $sid = $shortIds[0] ?? '';
        $xrayPort = (int)($general['xray_port'] ?? 443);
        $sni = (string)($general['xray_reality_sni'] ?? 'www.cloudflare.com');
        $pbk = (string)($general['xray_reality_public_key'] ?? '');
        $lines = [];

        foreach ($items as $item) {
            $c = $item['client'];
            $en = $item['exit_node'] ?? null;
            $suffix = $en !== null && !empty($en['country_code']) ? (' ' . strtoupper((string)$en['country_code'])) : '';
            if ((string)($c['enable_vless'] ?? '0') === '1' && (string)($general['xray_enabled'] ?? '1') === '1' && !empty($c['vless_uuid'])) {
                $tag = $c['name'] . '-VLESS' . $suffix;
                $lines[] = sprintf(
                    'vless=%s, method=none, password=%s, obfs=over-tls, obfs-host=%s, reality-base64-pubkey=%s, reality-hex-shortid=%s, vless-flow=xtls-rprx-vision, udp-relay=true, tag=%s',
                    self::formatHostPort($host, $xrayPort),
                    (string)$c['vless_uuid'],
                    $sni,
                    $pbk,
                    $sid,
                    $tag
                );
            }
            if ((string)($c['enable_hysteria'] ?? '0') === '1' && (string)($general['hysteria_enabled'] ?? '1') === '1' && !empty($c['hysteria_password'])) {
                $tag = $c['name'] . '-Hysteria2' . $suffix;
                $auth = !empty($c['hysteria_username'])
                    ? ($c['hysteria_username'] . ':' . $c['hysteria_password'])
                    : $c['hysteria_password'];
                $line = sprintf(
                    'hysteria2=%s, password=%s, obfs-host=%s, udp-relay=true',
                    self::formatHostPort($host, (int)($general['hysteria_port'] ?? 8443)),
                    $auth,
                    $host
                );
                if (!empty($general['hysteria_obfs_password'])) {
                    $line .= ', obfs=salamander, obfs-password=' . (string)$general['hysteria_obfs_password'];
                }
                $line .= ', tag=' . $tag;
                $lines[] = $line;
            }
        }

        foreach (self::sortBackupServers($backupServers) as $bs) {
            $bType = trim((string)($bs['provider_type'] ?? 'cloudflare_ws'));
            $bAddr = trim((string)($bs['address'] ?? ''));
            $bPort = (int)($bs['port'] ?? 443) ?: 443;
            $bHost = trim((string)($bs['host'] ?? ''));
            $bPath = trim((string)($bs['path'] ?? '/?ed=2048')) ?: '/';
            $bUuid = trim((string)($bs['uuid'] ?? ''));
            $bTls = !isset($bs['tls']) || (string)$bs['tls'] === '1';
            $bTag = self::backupServerLabel($bs);
            if ($bType === 'custom_uri' || $bAddr === '' || $bUuid === '') {
                continue;
            }
            if ($bType === 'trojan_ws') {
                $lines[] = sprintf(
                    'trojan=%s, password=%s, obfs=%s, obfs-host=%s, obfs-uri=%s, tls-verification=true, udp-relay=true, tag=%s',
                    self::formatHostPort($bAddr, $bPort),
                    $bUuid,
                    $bTls ? 'wss' : 'ws',
                    $bHost !== '' ? $bHost : $bAddr,
                    $bPath,
                    $bTag
                );
            } else {
                $lines[] = sprintf(
                    'vless=%s, method=none, password=%s, obfs=%s, obfs-host=%s, obfs-uri=%s, tls-verification=true, udp-relay=true, tag=%s',
                    self::formatHostPort($bAddr, $bPort),
                    $bUuid,
                    $bTls ? 'wss' : 'ws',
                    $bHost !== '' ? $bHost : $bAddr,
                    $bPath,
                    $bTag
                );
            }
        }

        return implode("\n", $lines) . (empty($lines) ? '' : "\n");
    }

    /**
     * Build Loon (iOS/macOS) [Proxy] subscription lines.
     *
     * @param array<string, mixed> $general
     * @param array<int, array{client: array<string, mixed>, exit_node?: array<string, mixed>|null}> $items
     * @param array<int, array<string, mixed>> $backupServers
     * @return string
     */
    public static function buildLoonSubscription(array $general, array $items, array $backupServers = []): string
    {
        $host = trim((string)($general['public_host'] ?? ''));
        $shortIds = array_values(array_filter(array_map('trim', explode(',', (string)($general['xray_reality_short_ids'] ?? '')))));
        $sid = $shortIds[0] ?? '';
        $xrayPort = (int)($general['xray_port'] ?? 443);
        $sni = (string)($general['xray_reality_sni'] ?? 'www.cloudflare.com');
        $pbk = (string)($general['xray_reality_public_key'] ?? '');
        $lines = [];

        foreach ($items as $item) {
            $c = $item['client'];
            $en = $item['exit_node'] ?? null;
            $suffix = $en !== null && !empty($en['country_code']) ? (' ' . strtoupper((string)$en['country_code'])) : '';
            if ((string)($c['enable_vless'] ?? '0') === '1' && (string)($general['xray_enabled'] ?? '1') === '1' && !empty($c['vless_uuid'])) {
                $tag = $c['name'] . '-VLESS' . $suffix;
                $lines[] = sprintf(
                    '%s = VLESS, %s, %d, "%s", transport=tcp, over-tls=true, sni=%s, public-key="%s", short-id="%s", flow=xtls-rprx-vision, udp=true',
                    $tag,
                    $host,
                    $xrayPort,
                    (string)$c['vless_uuid'],
                    $sni,
                    $pbk,
                    $sid
                );
            }
            if ((string)($c['enable_hysteria'] ?? '0') === '1' && (string)($general['hysteria_enabled'] ?? '1') === '1' && !empty($c['hysteria_password'])) {
                $tag = $c['name'] . '-Hysteria2' . $suffix;
                $auth = !empty($c['hysteria_username'])
                    ? ($c['hysteria_username'] . ':' . $c['hysteria_password'])
                    : $c['hysteria_password'];
                $line = sprintf(
                    '%s = Hysteria2, %s, %d, "%s", sni=%s, udp=true',
                    $tag,
                    $host,
                    (int)($general['hysteria_port'] ?? 8443),
                    $auth,
                    $host
                );
                if (!empty($general['hysteria_obfs_password'])) {
                    $line .= ', salamander-password="' . (string)$general['hysteria_obfs_password'] . '"';
                }
                $lines[] = $line;
            }
        }

        foreach (self::sortBackupServers($backupServers) as $bs) {
            $bType = trim((string)($bs['provider_type'] ?? 'cloudflare_ws'));
            $bAddr = trim((string)($bs['address'] ?? ''));
            $bPort = (int)($bs['port'] ?? 443) ?: 443;
            $bHost = trim((string)($bs['host'] ?? ''));
            $bPath = trim((string)($bs['path'] ?? '/?ed=2048')) ?: '/';
            $bUuid = trim((string)($bs['uuid'] ?? ''));
            $bTls = !isset($bs['tls']) || (string)$bs['tls'] === '1';
            $bTag = self::backupServerLabel($bs);
            if ($bType === 'custom_uri' || $bAddr === '' || $bUuid === '') {
                continue;
            }
            $sniVal = $bHost !== '' ? $bHost : $bAddr;
            if ($bType === 'cloudflare_grpc') {
                $lines[] = sprintf(
                    '%s = VLESS, %s, %d, "%s", transport=grpc, grpc-service-name="%s", over-tls=%s, sni=%s, udp=true',
                    $bTag,
                    $bAddr,
                    $bPort,
                    $bUuid,
                    ltrim($bPath, '/') ?: 'grpc',
                    $bTls ? 'true' : 'false',
                    $sniVal
                );
            } elseif ($bType === 'trojan_ws') {
                $lines[] = sprintf(
                    '%s = Trojan, %s, %d, "%s", transport=ws, path="%s", host="%s", over-tls=%s, sni=%s, udp=true',
                    $bTag,
                    $bAddr,
                    $bPort,
                    $bUuid,
                    $bPath,
                    $sniVal,
                    $bTls ? 'true' : 'false',
                    $sniVal
                );
            } else {
                $lines[] = sprintf(
                    '%s = VLESS, %s, %d, "%s", transport=ws, path="%s", host="%s", over-tls=%s, sni=%s, udp=true',
                    $bTag,
                    $bAddr,
                    $bPort,
                    $bUuid,
                    $bPath,
                    $sniVal,
                    $bTls ? 'true' : 'false',
                    $sniVal
                );
            }
        }

        return implode("\n", $lines) . (empty($lines) ? '' : "\n");
    }

    /**
     * Generate randomized anti-DPI AmneziaWG obfuscation parameters (non-textbook S1/S2 & 32-bit H1-H4).
     * Guarantees S1 + 56 != S2 and distinct H1..H4 values per AmneziaWG spec.
     *
     * @return array<string, int>
     */
    public static function generateAwgObfuscation(): array
    {
        $jc = random_int(4, 8);
        $jmin = random_int(40, 80);
        $jmax = random_int(max($jmin + 40, 120), 260);
        $s1 = random_int(15, 150);
        do {
            $s2 = random_int(15, 150);
        } while ($s1 + 56 === $s2);

        $headers = [];
        while (count($headers) < 4) {
            $h = random_int(100000000, 2147483000);
            if (!in_array($h, $headers, true)) {
                $headers[] = $h;
            }
        }

        return [
            'awg_jc' => $jc,
            'awg_jmin' => $jmin,
            'awg_jmax' => $jmax,
            'awg_s1' => $s1,
            'awg_s2' => $s2,
            'awg_h1' => $headers[0],
            'awg_h2' => $headers[1],
            'awg_h3' => $headers[2],
            'awg_h4' => $headers[3],
        ];
    }

    /**
     * Generate Xray Reality X25519 keypair (base64url unpadded) + random 8-byte hex shortId.
     *
     * @return array{private_key: string, public_key: string, short_id: string}
     */
    public static function generateRealityKeypair(): array
    {
        $pair = self::generateWireGuardKeypair();
        $privRaw = base64_decode($pair['private_key'], true);
        $pubRaw = base64_decode($pair['public_key'], true);
        return [
            'private_key' => rtrim(strtr(base64_encode((string)$privRaw), '+/', '-_'), '='),
            'public_key' => rtrim(strtr(base64_encode((string)$pubRaw), '+/', '-_'), '='),
            'short_id' => bin2hex(random_bytes(8)),
        ];
    }
}
