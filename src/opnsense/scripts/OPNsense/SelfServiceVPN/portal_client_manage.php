#!/usr/local/bin/php
<?php

/**
 * Portal client management helper: set_exit or delete an owned VPN client.
 * Usage:
 *   portal_client_manage.php set_exit "<username>" "<client_uuid>" "<exit_node_uuid>"
 *   portal_client_manage.php delete "<username>" "<client_uuid>"
 */

require_once 'config.inc';

use OPNsense\Core\Config;
use OPNsense\SelfServiceVPN\Client;
use OPNsense\SelfServiceVPN\ExitNode;
use OPNsense\SelfServiceVPN\ExitNodeResolver;
use OPNsense\SelfServiceVPN\General;
use OPNsense\SelfServiceVPN\User;

$action = $argv[1] ?? '';
$username = trim((string)($argv[2] ?? ''));
$clientUuid = trim((string)($argv[3] ?? ''));
$exitNodeUuid = trim((string)($argv[4] ?? ''));

if ($username === '' || $clientUuid === '') {
    echo json_encode(['status' => 'error', 'message' => 'Missing required parameters']);
    exit(0);
}

$general = new General();
$userModel = new User();
$userEntry = $userModel->getUserByUsername($username);
if ($userEntry === null || (string)$userEntry['node']->enabled !== '1') {
    echo json_encode(['status' => 'error', 'message' => 'Access denied: portal account not active']);
    exit(0);
}
$userUuid = $userEntry['uuid'];

$clientModel = new Client();
$clientNode = $clientModel->clients->client->$clientUuid ?? null;
if ($clientNode === null) {
    echo json_encode(['status' => 'error', 'message' => 'Client not found']);
    exit(0);
}

// Strictly enforce ownership: user must own this client
if ((string)$clientNode->owner_user !== $userUuid) {
    echo json_encode(['status' => 'error', 'message' => 'Access denied: client belongs to another user']);
    exit(0);
}

if ($action === 'set_exit') {
    if ((string)$general->portal_allow_exit_node_pick !== '1') {
        echo json_encode(['status' => 'error', 'message' => 'Exit node switching is disabled by admin']);
        exit(0);
    }
    if ($exitNodeUuid !== '') {
        $exitModel = new ExitNode();
        $exitMap = [];
        foreach ($exitModel->exitnodes->exitnode->iterateItems() as $eUuid => $en) {
            $exitMap[$eUuid] = $en->getNodes();
        }
        if ($userEntry !== null && !ExitNodeResolver::userCanUseExitNode($userEntry['node']->getNodes(), $exitNodeUuid, $exitMap)) {
            echo json_encode(['status' => 'error', 'message' => 'Selected exit node is not permitted for your account']);
            exit(0);
        }
    }
    $clientNode->exit_node = $exitNodeUuid;
    $clientModel->serializeToConfig();
    Config::getInstance()->save();
    echo json_encode(['status' => 'ok', 'uuid' => $clientUuid, 'exit_node' => $exitNodeUuid]);
    exit(0);
}

if ($action === 'set_backup') {
    $enabledFlag = ($exitNodeUuid === '1' || strtolower($exitNodeUuid) === 'true') ? '1' : '0';
    if ($enabledFlag === '1' && $userEntry !== null && (string)$userEntry['node']->allow_backup_servers !== '1') {
        echo json_encode(['status' => 'error', 'message' => 'Emergency backup servers are not enabled for your account']);
        exit(0);
    }
    $clientNode->enable_backup_servers = $enabledFlag;
    $clientModel->serializeToConfig();
    Config::getInstance()->save();
    echo json_encode(['status' => 'ok', 'uuid' => $clientUuid, 'enable_backup_servers' => $enabledFlag]);
    exit(0);
}

if ($action === 'rotate_token') {
    $newTok = \OPNsense\SelfServiceVPN\ConfigExporter::generateToken(24);
    $clientNode->subscription_token = $newTok;
    $clientModel->serializeToConfig();
    Config::getInstance()->save();
    echo json_encode(['status' => 'ok', 'uuid' => $clientUuid, 'subscription_token' => $newTok]);
    exit(0);
}

if ($action === 'delete') {
    $clientModel->clients->client->del($clientUuid);
    $clientModel->serializeToConfig();
    Config::getInstance()->save();
    echo json_encode(['status' => 'ok', 'deleted' => $clientUuid]);
    exit(0);
}

echo json_encode(['status' => 'error', 'message' => 'Unknown action']);
