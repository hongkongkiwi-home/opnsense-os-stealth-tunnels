<?php

namespace OPNsense\StealthTunnels;

use OPNsense\Base\BaseModel;

class RoutingList extends BaseModel
{
    public function getListByUuid($uuid)
    {
        return $this->lists->list->$uuid ?? null;
    }

    public function getListByTag($tag)
    {
        foreach ($this->lists->list->iterateItems() as $uuid => $node) {
            if ((string)$node->tag === (string)$tag) {
                return ['uuid' => $uuid, 'node' => $node];
            }
        }
        return null;
    }
}
