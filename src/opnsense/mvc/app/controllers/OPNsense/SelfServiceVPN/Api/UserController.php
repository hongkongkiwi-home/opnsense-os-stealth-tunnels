<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableModelControllerBase;
use OPNsense\SelfServiceVPN\ConfigExporter;

class UserController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'user';
    protected static $internalModelClass = 'OPNsense\SelfServiceVPN\User';

    public function searchAction()
    {
        return $this->searchBase('users.user', [
            'enabled', 'username', 'display_name', 'email', 'opnsense_user',
            'max_clients', 'quota_gb', 'allow_exit_nodes', 'subscription_token'
        ], 'username');
    }

    public function getAction($uuid = null)
    {
        return $this->getBase('user', 'users.user', $uuid);
    }

    public function addAction()
    {
        return $this->addBase('user', 'users.user', function ($node) {
            if (trim((string)$node->subscription_token) === '') {
                $node->subscription_token = ConfigExporter::generateToken(24);
            }
            if (trim((string)$node->opnsense_user) === '') {
                $node->opnsense_user = (string)$node->username;
            }
        });
    }

    public function setAction($uuid)
    {
        return $this->setBase('user', 'users.user', $uuid, function ($node) {
            if (trim((string)$node->subscription_token) === '') {
                $node->subscription_token = ConfigExporter::generateToken(24);
            }
        });
    }

    public function delAction($uuid)
    {
        return $this->delBase('users.user', $uuid);
    }

    public function toggleAction($uuid, $enabled = null)
    {
        return $this->toggleBase('users.user', $uuid, $enabled);
    }
}
