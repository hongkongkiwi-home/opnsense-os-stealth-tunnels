#!/usr/local/bin/php
<?php
/**
 * Create a VPN client on behalf of an authenticated portal user, enforcing max_clients and allowed_exit_nodes.
 * Usage: php portal_client_create.php "<username>" "<client_name>" "<exit_node_uuid>"
 */
require_once 'config.inc';

use OPNsense\Core\Backend;
use OPNsense\Core\Config;
use OPNsense\SelfServiceVPN\Client;
use OPNsense\SelfServiceVPN\ConfigExporter;
use OPNsense\SelfServiceVPN\ExitNode;
use OPNsense\SelfServiceVPN\ExitNodeResolver;
use OPNsense\SelfServiceVPN\General;
use OPNsense\SelfServiceVPN\RoutingProfile;
use OPNsense\SelfServiceVPN\User;

$username = trim((string)($argv[1] ?? ''));
$clientName = trim((string)($argv[2] ?? ''));
$exitNodeUuid = trim((string)($argv[3] ?? ''));
$protocolsCsv = strtolower(trim((string)($argv[4] ?? '')));
$routingProfileUuid = trim((string)($argv[5] ?? ''));

if ($username === '' || $clientName === '' || !preg_match('/^[a-zA-Z0-9._-]{1,64}$/', $clientName)) {
    echo json_encode(['status' => 'error', 'message' => 'Invalid client name (use 1-64 letters, numbers, ., _, -)']);
    exit(0);
}

$general = new General();
if ((string)$general->portal_allow_client_create !== '1') {
    echo json_encode(['status' => 'error', 'message' => 'Self-service client creation is disabled']);
    exit(0);
}

$enableVless = '1';
$enableHy2 = '1';
$enableAwg = '1';
if ($protocolsCsv !== '') {
    $picked = array_filter(array_map('trim', explode(',', $protocolsCsv)));
    $enableVless = in_array('vless', $picked, true) ? '1' : '0';
    $enableHy2 = in_array('hysteria', $picked, true) ? '1' : '0';
    $enableAwg = in_array('awg', $picked, true) ? '1' : '0';
    if ($enableVless === '0' && $enableHy2 === '0' && $enableAwg === '0') {
        echo json_encode(['status' => 'error', 'message' => 'Select at least one VPN protocol']);
        exit(0);
    }
}

$userModel = new User();
$userEntry = $userModel->getUserByUsername($username);
if ($userEntry !== null && (string)$userEntry['node']->enabled !== '1') {
    echo json_encode(['status' => 'error', 'message' => 'Your portal account is disabled']);
    exit(0);
}
if ($userEntry !== null) {
    $userExp = trim((string)$userEntry['node']->expiry_date);
    if ($userExp !== '' && preg_match('/^\d{4}-\d{2}-\d{2}$/', $userExp) && $userExp < gmdate('Y-m-d')) {
        echo json_encode(['status' => 'error', 'message' => 'Your account has expired']);
        exit(0);
    }
}
$rawDefaultMax = trim((string)$general->portal_default_max_clients);
$defaultMaxClients = ($rawDefaultMax !== '' && is_numeric($rawDefaultMax)) ? max(0, (int)$rawDefaultMax) : 5;
if ($userEntry === null) {
    $safeUsername = substr(preg_replace('/[^a-zA-Z0-9._\-]/', '_', $username), 0, 64);
    if ($safeUsername === '') {
        echo json_encode(['status' => 'error', 'message' => 'Invalid username']);
        exit(0);
    }
    $newUser = $userModel->users->user->Add();
    $newUser->enabled = '1';
    $newUser->username = $safeUsername;
    $newUser->opnsense_user = $username;
    $newUser->max_clients = (string)$defaultMaxClients;
    $newUser->allow_exit_nodes = (string)$general->portal_allow_exit_node_pick === '1' ? '1' : '0';
    $newUser->allow_backup_servers = '0';
    $newUser->subscription_token = ConfigExporter::generateToken(24);
    $uVal = $userModel->performValidation();
    if (count($uVal) > 0) {
        echo json_encode(['status' => 'error', 'message' => 'Failed to validate auto-created user profile']);
        exit(0);
    }
    $userModel->serializeToConfig();
    Config::getInstance()->save();
    $userEntry = $userModel->getUserByUsername($username);
}
$userUuid = $userEntry['uuid'] ?? '';
$maxClients = $defaultMaxClients;
$exitFromDefault = false;
$allowExitPick = (string)$general->portal_allow_exit_node_pick === '1';
if ($userEntry !== null) {
    $rawUserMax = trim((string)$userEntry['node']->max_clients);
    if ($rawUserMax !== '' && is_numeric($rawUserMax)) {
        $maxClients = max(0, (int)$rawUserMax);
    }
    $exitModel = new ExitNode();
    $exitMap = [];
    foreach ($exitModel->exitnodes->exitnode->iterateItems() as $eUuid => $en) {
        $exitMap[$eUuid] = $en->getNodes();
    }
    if ($exitNodeUuid !== '' && !$allowExitPick) {
        echo json_encode(['status' => 'error', 'message' => 'Exit node selection is disabled by admin']);
        exit(0);
    }
    if ($exitNodeUuid === '') {
        $defaultExit = trim((string)$userEntry['node']->default_exit_node);
        if ($defaultExit !== '' && ExitNodeResolver::userCanUseExitNode($userEntry['node']->getNodes(), $defaultExit, $exitMap)) {
            $exitNodeUuid = $defaultExit;
            $exitFromDefault = true;
        }
    }
    if ($exitNodeUuid !== '' && !ExitNodeResolver::userCanUseExitNode($userEntry['node']->getNodes(), $exitNodeUuid, $exitMap)) {
        echo json_encode(['status' => 'error', 'message' => 'Selected exit node is not permitted for your account']);
        exit(0);
    }
}

$clientModel = new Client();
$ownedCount = 0;
foreach ($clientModel->clients->client->iterateItems() as $c) {
    if ($userUuid !== '' && (string)$c->owner_user === $userUuid) {
        $ownedCount++;
    }
}
if ($maxClients > 0 && $ownedCount >= $maxClients) {
    echo json_encode(['status' => 'error', 'message' => "Client limit reached ({$maxClients})"]);
    exit(0);
}

$node = $clientModel->clients->client->Add();
$node->enabled = '1';
$node->name = $clientName;
if ($userUuid !== '') {
    $node->owner_user = $userUuid;
}
$node->enable_vless = $enableVless;
$node->enable_hysteria = $enableHy2;
$node->enable_awg = $enableAwg;
$abStatus = ConfigExporter::detectRouterAdblock($general->getNodes());
if ($abStatus['available'] && (string)$general->adblock_default_enabled === '1') {
    $node->enable_adblock = '1';
}
$node->vless_uuid = ConfigExporter::generateUuidV4();
$node->hysteria_username = strtolower(preg_replace('/[^a-zA-Z0-9_-]/', '', $clientName)) . '-' . substr(ConfigExporter::generateToken(4), 0, 6);
$node->hysteria_password = ConfigExporter::generatePassword(24);
$node->subscription_token = ConfigExporter::generateToken(24);
if ($exitNodeUuid !== '' && ($exitFromDefault || $allowExitPick)) {
    $node->exit_node = $exitNodeUuid;
}
if ((string)$general->portal_allow_routing_profile_pick === '1' && $userEntry !== null) {
    $rpModel = new RoutingProfile();
    $rpMap = [];
    foreach ($rpModel->profiles->profile->iterateItems() as $pu => $pn) {
        $rpMap[$pu] = $pn->getNodes();
    }
    if ($routingProfileUuid === '') {
        $defaultRp = trim((string)$userEntry['node']->default_routing_profile);
        if ($defaultRp !== '' && ExitNodeResolver::userCanUseRoutingProfile($userEntry['node']->getNodes(), $defaultRp, $rpMap)) {
            $routingProfileUuid = $defaultRp;
        }
    }
    if ($routingProfileUuid !== '') {
        if (!ExitNodeResolver::userCanUseRoutingProfile($userEntry['node']->getNodes(), $routingProfileUuid, $rpMap)) {
            echo json_encode(['status' => 'error', 'message' => 'Selected routing profile is not permitted for your account']);
            exit(0);
        }
        $node->routing_profile = $routingProfileUuid;
    }
}
try {
    $kp = ConfigExporter::generateWireGuardKeypair();
    $node->awg_private_key = $kp['private_key'];
    $node->awg_public_key = $kp['public_key'];
} catch (\Throwable $e) {
}
$subnet = trim((string)$general->awg_subnet) ?: '10.66.66.1/24';
$nextIp = $clientModel->allocateNextAwgAddress($subnet);
if ($nextIp !== '') {
    $node->awg_address = $nextIp;
}
if ((string)$general->ipv6_enabled === '1') {
    $subnetV6 = trim((string)$general->awg_subnet_v6);
    if ($subnetV6 !== '') {
        $nextIpV6 = $clientModel->allocateNextAwgAddressV6($subnetV6);
        if ($nextIpV6 !== '') {
            $node->awg_address_v6 = $nextIpV6;
        }
    }
}

$valMsgs = $clientModel->performValidation();
if (count($valMsgs) > 0) {
    echo json_encode(['status' => 'error', 'message' => 'Validation failed']);
    exit(0);
}

$clientModel->serializeToConfig();
Config::getInstance()->save();

echo json_encode(['status' => 'ok', 'uuid' => $node->getAttributes()['uuid'] ?? '']);
