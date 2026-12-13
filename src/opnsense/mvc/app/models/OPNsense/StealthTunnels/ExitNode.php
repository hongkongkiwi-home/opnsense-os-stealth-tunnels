<?php

namespace OPNsense\StealthTunnels;

use OPNsense\Base\BaseModel;
use OPNsense\Base\Messages\Message;

class ExitNode extends BaseModel
{
    public function performValidation($validateFullModel = false)
    {
        $messages = parent::performValidation($validateFullModel);
        $nodes = [];
        foreach ($this->exitnodes->exitnode->iterateItems() as $uuid => $node) {
            $nodes[$uuid] = $node;
        }
        foreach ($nodes as $uuid => $node) {
            $via = trim((string)$node->via_exit_node);
            if ($via === '') {
                continue;
            }
            $ref = 'exitnodes.exitnode.' . $uuid . '.via_exit_node';
            if ($via === $uuid) {
                $messages->appendMessage(new Message(gettext('An exit node cannot chain to itself.'), $ref));
            } elseif (!isset($nodes[$via])) {
                $messages->appendMessage(new Message(gettext('Selected underlay exit node does not exist.'), $ref));
            } elseif (trim((string)$nodes[$via]->via_exit_node) !== '') {
                $messages->appendMessage(new Message(gettext('Maximum 2-hop chaining: underlay exit node cannot itself be chained.'), $ref));
            }
        }
        return $messages;
    }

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
