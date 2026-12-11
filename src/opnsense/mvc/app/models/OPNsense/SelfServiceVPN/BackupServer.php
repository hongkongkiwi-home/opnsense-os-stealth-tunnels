<?php

namespace OPNsense\SelfServiceVPN;

use OPNsense\Base\BaseModel;

class BackupServer extends BaseModel
{
    public function getBackupByUuid(string $uuid)
    {
        return $this->backupservers->backupserver->$uuid ?? null;
    }
}
