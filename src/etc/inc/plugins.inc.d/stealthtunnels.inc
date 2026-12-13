<?php

function stealthtunnels_enabled()
{
    $model = new \OPNsense\StealthTunnels\General();
    return (string)$model->enabled === '1';
}

function stealthtunnels_firewall($fw)
{
    if (stealthtunnels_enabled()) {
        $fw->registerAnchor('stealthtunnels', 'nat');
        $fw->registerAnchor('stealthtunnels', 'fw');
    }
}

function stealthtunnels_syslog()
{
    return [
        'stealthtunnels' => [
            'facility' => ['stealthtunnels', 'stealthtunnels-daemon'],
        ],
    ];
}

function stealthtunnels_services()
{
    $services = [];
    if (stealthtunnels_enabled()) {
        $services[] = [
            'description' => gettext('Stealth Tunnels Daemon (Rust)'),
            'configd' => [
                'restart' => ['stealthtunnels restart'],
                'start' => ['stealthtunnels start'],
                'stop' => ['stealthtunnels stop'],
            ],
            'name' => 'stealthtunnels',
            'pidfile' => '/var/run/stealthtunnels-daemon.pid',
        ];
    }
    return $services;
}
