<?php

namespace OPNsense\StealthTunnels;

use OPNsense\Base\BaseModel;

class ExitNode extends BaseModel
{
    public function getExitNodeByUuid($uuid)
    {
        return $this->exitnodes->exitnode->$uuid ?? null;
    }

    public function getExitNodeByTag($tag)
    {
        foreach ($this->exitnodes->exitnode->iterateItems() as $uuid => $node) {
            if ((string)$node->tag === (string)$tag) {
                return ['uuid' => $uuid, 'node' => $node];
            }
        }
        return null;
    }
}
