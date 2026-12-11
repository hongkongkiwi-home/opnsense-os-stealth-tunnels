<?php

function selfservicevpn_enabled()
{
    $model = new \OPNsense\SelfServiceVPN\General();
    return (string)$model->enabled === '1';
}

function selfservicevpn_firewall($fw)
{
    if (selfservicevpn_enabled()) {
        $fw->registerAnchor('selfservicevpn', 'nat');
        $fw->registerAnchor('selfservicevpn', 'fw');
    }
}

function selfservicevpn_services()
{
    $services = [];
    if (selfservicevpn_enabled()) {
        $services[] = [
            'description' => gettext('Self-Service VPN Daemon (Rust)'),
            'configd' => [
                'restart' => ['selfservicevpn portal.restart'],
                'start' => ['selfservicevpn portal.restart'],
                'stop' => ['selfservicevpn reconfigure'],
            ],
            'name' => 'selfservicevpn',
            'pidfile' => '/var/run/selfservicevpn-daemon.pid',
        ];
    }
    return $services;
}
