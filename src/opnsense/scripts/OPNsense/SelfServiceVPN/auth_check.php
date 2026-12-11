#!/usr/local/bin/php
<?php
/**
 * Verify OPNsense Local / TOTP credentials using OPNsense's native AuthenticationFactory.
 * Usage: php auth_check.php "<AuthServerName>" "<Username>"  (password read from STDIN)
 */
require_once 'config.inc';
require_once 'auth.inc';

$authServer = $argv[1] ?? 'Local Database';
$username = trim((string)($argv[2] ?? ''));
$password = (string)stream_get_contents(STDIN);

if ($username === '' || $password === '') {
    exit(1);
}

$authFactory = new \OPNsense\Auth\AuthenticationFactory();
$authenticator = $authFactory->get($authServer);
if ($authenticator === null) {
    $authenticator = $authFactory->get('Local Database');
}
if ($authenticator !== null && $authenticator->authenticate($username, $password)) {
    exit(0);
}
exit(1);
