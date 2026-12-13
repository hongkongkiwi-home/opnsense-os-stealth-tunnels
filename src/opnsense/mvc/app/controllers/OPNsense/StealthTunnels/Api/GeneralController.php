<?php

namespace OPNsense\StealthTunnels\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\StealthTunnels\ConfigExporter;

class GeneralController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'general';
    protected static $internalModelClass = 'OPNsense\StealthTunnels\General';

    public function generateKeypairAction()
    {
        try {
            $pair = ConfigExporter::generateWireGuardKeypair();
            return ['status' => 'ok', 'private_key' => $pair['private_key'], 'public_key' => $pair['public_key']];
        } catch (\Throwable $e) {
            return ['status' => 'error', 'message' => $e->getMessage()];
        }
    }

    public function generateRealityKeypairAction()
    {
        try {
            $pair = ConfigExporter::generateRealityKeypair();
            return [
                'status' => 'ok',
                'private_key' => $pair['private_key'],
                'public_key' => $pair['public_key'],
                'short_id' => $pair['short_id'],
            ];
        } catch (\Throwable $e) {
            return ['status' => 'error', 'message' => $e->getMessage()];
        }
    }

    public function randomizeAwgObfsAction()
    {
        return array_merge(['status' => 'ok'], ConfigExporter::generateAwgObfuscation());
    }

    public function generateSalamanderAction()
    {
        return ['status' => 'ok', 'password' => ConfigExporter::generatePassword(32)];
    }
}
