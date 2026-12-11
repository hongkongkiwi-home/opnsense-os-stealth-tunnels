<?php

namespace OPNsense\SelfServiceVPN;

use OPNsense\Base\BaseModel;

class MeshPeer extends BaseModel
{
    public function getPeerByPeerId(string $peerId): ?array
    {
        if (empty($peerId)) {
            return null;
        }
        foreach ($this->meshpeers->peer->iterateItems() as $uuid => $node) {
            if (strcasecmp((string)$node->peer_id, $peerId) === 0) {
                return ['uuid' => $uuid, 'node' => $node];
            }
        }
        return null;
    }
}
