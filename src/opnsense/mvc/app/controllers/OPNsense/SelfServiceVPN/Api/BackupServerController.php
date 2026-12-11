<?php

namespace OPNsense\SelfServiceVPN\Api;

use OPNsense\Base\ApiMutableModelControllerBase;

class BackupServerController extends ApiMutableModelControllerBase
{
    protected static $internalModelName = 'backupserver';
    protected static $internalModelClass = 'OPNsense\SelfServiceVPN\BackupServer';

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
        return $this->getBase('backupserver', 'backupservers.backupserver', $uuid);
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
}
