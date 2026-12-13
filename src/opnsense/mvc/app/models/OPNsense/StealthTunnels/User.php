<?php

namespace OPNsense\StealthTunnels;

use OPNsense\Base\BaseModel;

class User extends BaseModel
{
    public function getUserByUsername($username)
    {
        $needle = trim((string)$username);
        if ($needle === '') {
            return null;
        }
        foreach ($this->users->user->iterateItems() as $uuid => $node) {
            $opnUser = trim((string)$node->opnsense_user);
            $email = trim((string)$node->email);
            if (
                strcasecmp((string)$node->username, $needle) === 0 ||
                ($opnUser !== '' && strcasecmp($opnUser, $needle) === 0) ||
                ($email !== '' && strcasecmp($email, $needle) === 0)
            ) {
                return ['uuid' => $uuid, 'node' => $node];
            }
        }
        return null;
    }

    public function getUserByToken($token)
    {
        if (empty($token)) {
            return null;
        }
        foreach ($this->users->user->iterateItems() as $uuid => $node) {
            if (hash_equals((string)$node->subscription_token, (string)$token)) {
                return ['uuid' => $uuid, 'node' => $node];
            }
        }
        return null;
    }
}
