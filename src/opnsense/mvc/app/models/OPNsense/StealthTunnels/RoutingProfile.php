<?php

namespace OPNsense\StealthTunnels;

use OPNsense\Base\BaseModel;

class RoutingProfile extends BaseModel
{
    public function getProfileByUuid($uuid)
    {
        return $this->profiles->profile->$uuid ?? null;
    }
}
