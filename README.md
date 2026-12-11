# OPNsense Self-Service VPN (`os-selfservicevpn`)

Unified **3x-ui style OPNsense plugin** + **lightweight Rust daemon** (`selfservicevpn-daemon`) for managing:

- **VLESS + Reality** (Xray-core)
- **Hysteria2** (UDP + Salamander obfuscation + masquerade)
- **AmneziaWG** (WireGuard obfuscation `Jc/Jmin/Jmax/S1/S2/H1-H4`)
- **Upstream Residential / Country Exit Nodes** (SOCKS5 / HTTP proxies) with **per-client exit routing**, **hysteresis health checks**, **automatic failover chains**, and **strict kill-switch + UDP leak guard** (`fallback_then_direct` / `fallback_then_block` / `direct_only`)
- **Quota & Expiry Enforcement + Live Stats**: Per-client traffic accounting across Xray, Hysteria2, and AmneziaWG with automatic enforcement, online/idle status, progress bars, and 1-click counter reset
- **Smart Subscriptions (`/sub/:token`)**: User-Agent auto-detection for Clash/Mihomo YAML, Sing-Box JSON, and Base64 URI lists, with `Subscription-Userinfo` headers (upload/download/total/expire)
- **Toggleable End-User Self-Service Portal** (disabled by default — zero public HTTP listener when off; when enabled, authenticates against OPNsense Local/TOTP via `AuthenticationFactory`, lets users mint/delete clients, switch allowed country Exit Nodes, and export QR/URIs/`.conf`/`vpn://`/Clash YAML/Sing-Box JSON)

## Architecture

| Component | Language | Purpose |
|---|---|---|
| OPNsense Admin UI & Config Models (`src/opnsense/mvc/...`) | Thin PHP/XML/Volt | Native OPNsense sidebar menu, `/conf/config.xml` persistence (included in OPNsense backups), RBAC ACLs, 3x-ui dashboard & QR modal |
| `selfservicevpn-daemon` (`daemon/`) | **Rust** (~2–4 MB RSS) | Renders Xray JSON, Hysteria2 YAML, AmneziaWG `.conf`, and PF anchor rules; runs SOCKS5/HTTP Exit Node health probes & automatic failover; serves the toggleable Self-Service Portal & `/sub/:token` endpoints; scans live configs for 1-click import |

## Quick Start

### 1. Run Tests Locally
```sh
# Rust daemon unit tests
cd daemon && cargo test

# PHP syntax + unit tests
find src -name '*.php' -print0 | xargs -0 -n1 php -l
php tests/php_unit_test.php
```

### 2. Build FreeBSD `amd64` Binary (Zero Docker / Zero Zig)
```sh
# macOS / Linux (uses rustup + bundled rust-lld + cached minimal FreeBSD 14.4 sysroot)
./scripts/build-freebsd.sh
# Produces: dist/selfservicevpn-daemon-freebsd-amd64 (~730 KB stripped ELF)
```

### 3. Deploy to OPNsense
```sh
./scripts/deploy.sh root@192.168.30.1
```

Then open **OPNsense GUI → VPN → Self-Service VPN**:
1. Go to **Server & Portal Settings** and click **1-Click Import Live Router Config (`/usr/local/etc`)** to pull existing Xray, Hysteria2, and AmneziaWG settings into OPNsense `config.xml`.
2. Add upstream residential proxies under **Exit Nodes (Residential)** with optional failover targets.
3. Add or edit **Clients** (1 client record toggles VLESS+Reality, Hysteria2, AmneziaWG, auto-generates UUIDs/keys, and assigns an optional Exit Node + failover policy).
4. Click the QR button on any client to copy/scan **VLESS URI**, **Hysteria2 URI**, **AmneziaWG `.conf`**, **AmneziaVPN `vpn://`**, or **Clash/Mihomo YAML**.
5. Optionally enable the **Self-Service User Portal** under **Server & Portal Settings** (keep it disabled for Admin-GUI-only mode).
