<?php

namespace OPNsense\SelfServiceVPN;

use OPNsense\Base\BaseModel;

class Client extends BaseModel
{
    public function getClientByToken($token)
    {
        if (empty($token)) {
            return null;
        }
        foreach ($this->clients->client->iterateItems() as $uuid => $node) {
            if (hash_equals((string)$node->subscription_token, (string)$token)) {
                return ['uuid' => $uuid, 'node' => $node];
            }
        }
        return null;
    }

    /**
     * Allocate next unused IPv4 host address inside the configured AmneziaWG subnet.
     */
    public function allocateNextAwgAddress($subnetCidr = '10.66.66.1/24')
    {
        $parts = explode('/', $subnetCidr);
        $baseIp = $parts[0] ?? '10.66.66.1';
        $prefix = isset($parts[1]) ? (int)$parts[1] : 24;
        $baseLong = ip2long($baseIp);
        if ($baseLong === false) {
            $baseLong = ip2long('10.66.66.1');
        }
        $mask = $prefix === 0 ? 0 : (~((1 << (32 - $prefix)) - 1));
        $network = $baseLong & $mask;
        $broadcast = $network | (~$mask & 0xFFFFFFFF);

        $used = [$baseLong => true];
        foreach ($this->clients->client->iterateItems() as $node) {
            $addr = trim((string)$node->awg_address);
            if ($addr !== '') {
                $ip = explode('/', $addr)[0];
                $l = ip2long($ip);
                if ($l !== false) {
                    $used[$l] = true;
                }
            }
        }

        for ($ipLong = $network + 2; $ipLong < $broadcast; $ipLong++) {
            if (!isset($used[$ipLong])) {
                return long2ip($ipLong) . '/32';
            }
        }
        return '';
    }

    /**
     * Allocate next unused IPv6 /128 host address inside the configured AmneziaWG IPv6 subnet.
     * Returns empty string when no valid IPv6 subnet is configured.
     */
    public function allocateNextAwgAddressV6($subnetCidr = '')
    {
        $subnetCidr = trim((string)$subnetCidr);
        if ($subnetCidr === '') {
            return '';
        }
        $parts = explode('/', $subnetCidr);
        $baseIp = trim($parts[0] ?? '');
        $prefix = isset($parts[1]) ? (int)$parts[1] : 64;
        if ($prefix < 64 || $prefix > 120) {
            $prefix = 64;
        }
        $packed = @inet_pton($baseIp);
        if ($packed === false || strlen($packed) !== 16) {
            return '';
        }

        $used = [strtolower(inet_ntop($packed)) => true];
        foreach ($this->clients->client->iterateItems() as $node) {
            $addr = trim((string)$node->awg_address_v6);
            if ($addr !== '') {
                $ip = trim(explode('/', $addr)[0]);
                $p = @inet_pton($ip);
                if ($p !== false && strlen($p) === 16) {
                    $used[strtolower(inet_ntop($p))] = true;
                }
            }
        }

        // Preserve first 12 bytes (96 bits) and increment last 32-bit host ID starting at 2
        $prefixBytes = substr($packed, 0, 12);
        for ($hostId = 2; $hostId <= 65534; $hostId++) {
            $candidate = $prefixBytes . pack('N', $hostId);
            $ipStr = strtolower((string)inet_ntop($candidate));
            if ($ipStr !== '' && !isset($used[$ipStr])) {
                return $ipStr . '/128';
            }
        }
        return '';
    }
}
