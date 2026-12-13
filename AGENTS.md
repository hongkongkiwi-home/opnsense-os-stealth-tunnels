# AGENTS.md — OPNsense Stealth Tunnels (`os-stealth-tunnels`)

## Architecture
- **OPNsense MVC Plugin (`src/opnsense/mvc/`):** PHP 8 + Volt + XML models under `OPNsense\StealthTunnels`. Persists state in `/conf/config.xml` (`<OPNsense><StealthTunnels>`).
- **Rust Daemon (`daemon/`):** Single static-ish FreeBSD amd64 binary (`stealthtunnels-daemon`, ~2–4 MB RSS). Renders Xray JSON, Hysteria2 YAML, AmneziaWG `.conf`, and PF anchor rules; runs health/failover loops; serves `/sub/<token>`, Mesh API, and the opt-in Self-Service Portal (`daemon/src/portal.html` embedded via `include_str!`).
- **Configd & Templates (`src/opnsense/service/`):** `actions_stealthtunnels.conf`, templates under `OPNsense/StealthTunnels/`, and native syslog config under `OPNsense/Syslog/local/stealthtunnels.conf`.

## Commands
```sh
# PHP syntax & unit tests
find src -name '*.php' -print0 | xargs -0 -n1 php -l
php tests/php_unit_test.php

# Rust unit tests
cd daemon && cargo test

# Cross-compile FreeBSD 14 amd64 daemon (from macOS/Linux)
./scripts/build-freebsd.sh

# Deploy to OPNsense over SSH
./scripts/deploy.sh root@192.168.30.1

# Stage or build FreeBSD .pkg
./scripts/build-pkg.sh
```

## Non-Obvious Invariants
- **PF rule order:** FreeBSD `pf` requires all `nat`/`rdr` rules strictly before `pass`/`block` rules inside the `stealthtunnels` anchor.
- **Safe-by-default:** Self-Service Portal, Router Mesh, IPv6 Dual-Stack, and Emergency Backup servers must default to disabled/opt-in.
- **OPNsense cache & migrations:** After deploying MVC/Menu/ACL/Model changes, run `configd restart`, `run_migrations.php OPNsense/StealthTunnels`, `configctl template reload OPNsense/StealthTunnels`, and `/usr/local/etc/rc.configure_plugins POST_INSTALL`.
- **Coexistence:** Keep Xray API on `10085` and tproxy on `12345` (`os-proxycheap` uses `10086`/`12346` and PF anchor `proxycheap`).
- **Offline portal:** `daemon/src/portal.html` must stay self-contained with zero external CDN dependencies (inline SVG logo/QR).
