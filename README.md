# OPNsense Self-Service VPN (`os-selfservicevpn`)

Unified **3x-ui style OPNsense plugin** + **lightweight Rust daemon** (`selfservicevpn-daemon`) for managing:

- **VLESS + Reality** (Xray-core) with **non-443 TCP fallback port** (e.g. `2053`) to survive GFW TCP/443 disruptions
- **Hysteria2** (UDP + **Salamander** obfuscation + masquerade + **UDP port hopping `mport`** via PF redirect)
- **AmneziaWG** (WireGuard obfuscation with **1-click anti-DPI randomizer** for `Jc/Jmin/Jmax/S1/S2/H1-H4`, zero-downtime `awg syncconf`)
- **Upstream Residential / Country Exit Nodes** (SOCKS5 / HTTP proxies) with **per-client exit routing**, **IPv4-only / IPv6-only / Dual-Stack family-aware routing**, **optional connection & bandwidth caps with 90% graceful spillover + PF state caps**, **hysteresis health checks**, **automatic failover chains**, and **strict kill-switch + UDP leak guard + router DNS fix** (`fallback_then_direct` / `fallback_then_block` / `direct_only`)
- **IPv4 + IPv6 Dual-Stack** (safe IPv4-only default when router lacks IPv6; 1-checkbox Dual-Stack upgrade with RFC 3986 IPv6 URI bracketing)
- **Residential Router Mesh** (off by default — low exposure; 1-click invite/pair via `ssvpn-mesh://` tokens, HMAC-SHA256 signed heartbeats with anti-replay, strict anti-loop Xray routing so inbound mesh peers always exit via WAN)
- **Emergency Backup Cloudflare Servers** (opt-in fallback tier across VLESS+WS+TLS, VLESS+gRPC+TLS, Trojan+WS+TLS, or custom URIs; never preferred over primary nodes in `Auto-Fastest`, grouped into `Emergency-Backup`)
- **GFW 2023–2026 Anti-Censorship Subscriptions & Audit**: Smart `/sub/:token` & `/sub` (User-Agent auto-detect + explicit `/clash`, `/singbox`, `/surge`, `/qx`, `/loon`, `/base64` suffixes and `?format=` query param) supporting **Clash/Mihomo**, **Sing-Box/Hiddify/Karing**, **Surge**, **Quantumult X**, **Loon**, and **Shadowrocket/V2RayN/Base64** with `Auto-Failover` (`fallback`) + `Auto-Fastest` (`url-test`), **CN-Whitelist + split-horizon encrypted DoH**, **direct QUIC (UDP/443) blocking**, `Subscription-Userinfo` headers, and a **1-click GFW 2026 Audit** panel in Admin UI
- **Self-Contained 1-Line Installer & Core Bootstrapper**: Installs the plugin + Rust daemon + Xray-core (`geoip.dat`/`geosite.dat`), Hysteria2, and AmneziaWG (`amnezia-tools`) non-destructively, or builds a native FreeBSD `.pkg` (`os-selfservicevpn-1.0.0.pkg`)
- **Quota & Expiry Enforcement + Live Stats**: Per-client traffic accounting across Xray, Hysteria2, and AmneziaWG with automatic enforcement, online/idle status, progress bars, and 1-click counter reset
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

### 3. Install / Deploy to OPNsense

**Option A — 1-Line Self-Contained Installer (run on OPNsense as root):**
```sh
fetch -o - https://raw.githubusercontent.com/hongkongkiwi/opnsense-selfservice-vpn/main/scripts/install.sh | sh
```
Installs the plugin, `selfservicevpn-daemon`, and non-destructively bootstraps `xray`, `hysteria`, and `amneziawg` if missing.

**Option B — Deploy from macOS/Linux over SSH:**
```sh
./scripts/deploy.sh root@192.168.30.1
```

**Option C — Build Native FreeBSD `.pkg` (`os-selfservicevpn-1.0.0.pkg`):**
```sh
./scripts/build-pkg.sh
```

Then open **OPNsense GUI → VPN → Self-Service VPN**:
1. Go to **Server & Portal Settings** and click **1-Click Import Live Router Config (`/usr/local/etc`)** to pull existing Xray, Hysteria2, and AmneziaWG settings into OPNsense `config.xml`.
2. Add upstream residential proxies under **Exit Nodes (Residential)** with optional failover targets.
3. Add or edit **Clients** (1 client record toggles VLESS+Reality, Hysteria2, AmneziaWG, auto-generates UUIDs/keys, and assigns an optional Exit Node + failover policy).
4. Click the QR button on any client to copy/scan **VLESS URI**, **Hysteria2 URI**, **AmneziaWG `.conf`**, **AmneziaVPN `vpn://`**, or **Clash/Mihomo YAML**.
5. Optionally enable the **Self-Service User Portal** under **Server & Portal Settings** (keep it disabled for Admin-GUI-only mode).
