<?php

namespace OPNsense\SelfServiceVPN\Migrations;

use OPNsense\Base\BaseModelMigration;
use OPNsense\SelfServiceVPN\ConfigExporter;
use OPNsense\SelfServiceVPN\General;

/**
 * OPNsense model migration M1_0_1:
 * Ensures server cryptographic defaults (VLESS Reality X25519 keypair + ShortID,
 * AmneziaWG server X25519 keypair, and Hysteria2 Salamander password) are populated
 * automatically — adopting existing live router keys non-destructively when present,
 * or generating fresh cryptographic keys on clean OPNsense installs.
 */
class M1_0_1 extends BaseModelMigration
{
    public function run($model)
    {
        parent::run($model);

        if (!($model instanceof General)) {
            return;
        }

        $needReality = trim((string)$model->xray_reality_private_key) === ''
            || trim((string)$model->xray_reality_public_key) === '';
        $needAwg = trim((string)$model->awg_private_key) === ''
            || trim((string)$model->awg_public_key) === '';
        $needSalamander = trim((string)$model->hysteria_obfs_password) === '';

        if (!$needReality && !$needAwg && !$needSalamander) {
            return;
        }

        // 1. Adopt live keys non-destructively if an existing router config already has them
        $live = null;
        if (is_executable('/usr/local/bin/selfservicevpn-daemon')) {
            $raw = @shell_exec('/usr/local/bin/selfservicevpn-daemon import-live 2>/dev/null');
            $decoded = is_string($raw) ? json_decode($raw, true) : null;
            if (is_array($decoded)) {
                $live = $decoded;
            }
        }

        if ($needReality && !empty($live['xray']['reality_private_key'])) {
            $priv = trim((string)$live['xray']['reality_private_key']);
            $pub = ConfigExporter::deriveRealityPublicKey($priv, (string)$model->xray_binary);
            if ($priv !== '' && $pub !== '') {
                $model->xray_reality_private_key = $priv;
                $model->xray_reality_public_key = $pub;
                if (!empty($live['xray']['reality_dest'])) {
                    $model->xray_reality_dest = (string)$live['xray']['reality_dest'];
                }
                if (!empty($live['xray']['reality_sni'])) {
                    $model->xray_reality_sni = (string)$live['xray']['reality_sni'];
                }
                if (!empty($live['xray']['reality_short_ids'])) {
                    $model->xray_reality_short_ids = (string)$live['xray']['reality_short_ids'];
                }
                $needReality = false;
            }
        } elseif ($needReality && trim((string)$model->xray_reality_private_key) !== '') {
            $pub = ConfigExporter::deriveRealityPublicKey((string)$model->xray_reality_private_key, (string)$model->xray_binary);
            if ($pub !== '') {
                $model->xray_reality_public_key = $pub;
                $needReality = false;
            }
        }

        if ($needAwg && !empty($live['awg']['interface']['PrivateKey'])) {
            $priv = trim((string)$live['awg']['interface']['PrivateKey']);
            $pub = ConfigExporter::deriveWireGuardPublicKey($priv);
            if ($priv !== '' && $pub !== '') {
                $model->awg_private_key = $priv;
                $model->awg_public_key = $pub;
                $needAwg = false;
            }
        } elseif ($needAwg && trim((string)$model->awg_private_key) !== '') {
            $pub = ConfigExporter::deriveWireGuardPublicKey((string)$model->awg_private_key);
            if ($pub !== '') {
                $model->awg_public_key = $pub;
                $needAwg = false;
            }
        }

        if ($needSalamander && !empty($live['hysteria']['obfs_password'])) {
            $model->hysteria_obfs_password = trim((string)$live['hysteria']['obfs_password']);
            $needSalamander = false;
        }

        // 2. Generate fresh keys for any protocol still missing keys (clean first-time install)
        if ($needReality) {
            try {
                $pair = ConfigExporter::generateRealityKeypair();
                $model->xray_reality_private_key = $pair['private_key'];
                $model->xray_reality_public_key = $pair['public_key'];
                if (trim((string)$model->xray_reality_short_ids) === '' || (string)$model->xray_reality_short_ids === 'a1b2c3d4') {
                    $model->xray_reality_short_ids = $pair['short_id'];
                }
            } catch (\Throwable $e) {
                // Leave empty if no crypto backend is available yet
            }
        }

        if ($needAwg) {
            try {
                $pair = ConfigExporter::generateWireGuardKeypair();
                $model->awg_private_key = $pair['private_key'];
                $model->awg_public_key = $pair['public_key'];
            } catch (\Throwable $e) {
                // Leave empty if no crypto backend is available yet
            }
        }

        if ($needSalamander) {
            $model->hysteria_obfs_password = ConfigExporter::generatePassword(32);
        }
    }
}
