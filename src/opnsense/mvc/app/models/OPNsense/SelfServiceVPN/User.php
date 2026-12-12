<?php

namespace OPNsense\SelfServiceVPN;

use OPNsense\Base\BaseModel;

class User extends BaseModel
{
    public function getUserByUsername($username)
    {
        foreach ($this->users->user->iterateItems() as $uuid => $node) {
            $email = trim((string)$node->email);
            if (
                strcasecmp((string)$node->username, (string)$username) === 0 ||
                strcasecmp((string)$node->opnsense_user, (string)$username) === 0 ||
                ($email !== '' && strcasecmp($email, (string)$username) === 0)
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
