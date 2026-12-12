<div align="center">

<img src="docs/images/banner.png" alt="OPNsense Self-Service VPN" width="100%" />

# OPNsense Self-Service VPN (`os-selfservicevpn`)

**A unified 3x-ui style OPNsense plugin & lightweight Rust daemon for VLESS+Reality, Hysteria2, AmneziaWG, residential exit-node failover, anti-censorship subscriptions, and self-service client management.**

<p>
  <a href="https://github.com/hongkongkiwi/opnsense-selfservice-vpn/actions/workflows/release.yml"><img src="https://github.com/hongkongkiwi/opnsense-selfservice-vpn/actions/workflows/release.yml/badge.svg" alt="CI Status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-BSD--2--Clause-blue.svg" alt="License: BSD-2-Clause" /></a>
  <img src="https://img.shields.io/badge/OPNsense-24%20%2F%2025-D94F00.svg" alt="OPNsense" />
  <img src="https://img.shields.io/badge/FreeBSD-14%20amd64-AB2B28.svg" alt="FreeBSD 14 amd64" />
  <img src="https://img.shields.io/badge/daemon-Rust%20(~2--4%20MB%20RSS)-000000.svg?logo=rust" alt="Rust Daemon" />
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-brightgreen.svg" alt="PRs Welcome" /></a>
</p>

<p>
  <a href="#screenshots">Screenshots</a> ·
  <a href="#features">Features</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#supported-protocols--smart-subscriptions">Subscriptions</a> ·
  <a href="#quick-start--installation">Quick Start</a> ·
  <a href="#contributing">Contributing</a>
</p>

</div>

---

## Why `os-selfservicevpn`?

Running modern anti-censorship VPN stacks on OPNsense usually means juggling scattered config files across Xray, Hysteria2, and AmneziaWG, writing brittle failover scripts, and manually exporting client configs.

**`os-selfservicevpn`** brings them together in a single, native OPNsense plugin backed by a tiny **Rust daemon (~2–4 MB RSS)**:

- **Native OPNsense citizen**: Lives under **VPN → Self-Service VPN**, persists cleanly in `/conf/config.xml` (included in OPNsense backups), and respects RBAC ACLs.
- **One client, three protocols**: Enable VLESS+Reality, Hysteria2, and AmneziaWG on a single client record with shared quotas, expiry dates, and exit-node routing.
- **Built for real-world resilience**: Non-443 Reality fallback, Hysteria2 Salamander + UDP port hopping, AmneziaWG anti-DPI randomization, residential exit-node failover with 90% spillover, and a 1-click GFW 2026 Audit.
- **Safe by default**: Self-Service Portal, Residential Router Mesh, IPv6 Dual-Stack, and Emergency Backup Cloudflare servers are all off or opt-in until you explicitly enable them.

---

## Screenshots

### OPNsense Admin Dashboard
> Native **VPN → Self-Service VPN** control plane with live service cards, 6 management tabs, per-client protocol badges, traffic quota bars, active residential exit routes, and instant QR/Edit/Reset actions.

![OPNsense Admin Dashboard](docs/images/admin-dashboard.png)

### Multi-Protocol Export & QR Modal
> One-click export across 9 formats (`VLESS + Reality`, `Hysteria2`, `AmneziaWG`, `AmneziaVPN`, `Clash / Mihomo`, `Sing-Box`, `Surge`, `Quantumult X`, `Loon`) with QR codes and a User-Agent-aware smart `/sub/<token>` URL.

![Multi-Protocol Export and QR Modal](docs/images/export-modal.png)

### Toggleable End-User Self-Service Portal
> Disabled by default (zero public listener). When enabled behind TLS, users sign in with their OPNsense Local/TOTP account to mint/delete devices, switch allowed country Exit Nodes, and grab QR codes or subscriptions.

![End-User Self-Service Portal](docs/images/self-service-portal.png)

### GFW 2026 Audit, Residential Exit Nodes & Router Mesh
> Real-time anti-censorship checks alongside upstream residential exit-node health/RTT probes, graceful 90% connection-cap spillover, strict kill-switch policy, and optional HMAC-signed Router Mesh pairing.

![GFW 2026 Audit, Exit Nodes and Router Mesh](docs/images/gfw-audit-and-mesh.png)

---

## Features

- **VLESS + Reality (Xray-core)** — XTLS-Vision with a **non-443 TCP fallback port** (e.g., `2053`) to survive TCP/443 disruptions.
- **Hysteria2 (QUIC)** — **Salamander** obfuscation, masquerade, and **UDP port hopping (`mport`)** via FreeBSD PF redirect anchors.
- **AmneziaWG (Anti-DPI WireGuard)** — 1-click randomizer for `Jc/Jmin/Jmax/S1/S2/H1`–`H4` with zero-downtime `awg syncconf`.
- **Residential / Country Exit Nodes** — SOCKS5/HTTP upstreams with per-client routing, IPv4-only / IPv6-only / Dual-Stack family-aware routing, connection & bandwidth caps with **90% graceful spillover + PF state caps**, hysteresis health checks, automatic failover chains, and strict kill-switch + UDP leak guard + router DNS fix (`fallback_then_direct` / `fallback_then_block` / `direct_only`).
- **IPv4 + IPv6 Dual-Stack** — Safe IPv4-only default when a router lacks IPv6, with a 1-checkbox Dual-Stack upgrade and RFC 3986 IPv6 URI bracketing.
- **Residential Router Mesh** *(opt-in)* — Off by default; 1-click invite/pair via `ssvpn-mesh://` tokens, HMAC-SHA256 signed heartbeats with anti-replay protection, and strict anti-loop Xray routing so inbound mesh peers always exit via WAN.
- **Emergency Backup Cloudflare Servers** *(opt-in)* — Fallback tier across VLESS+WS+TLS, VLESS+gRPC+TLS, Trojan+WS+TLS, or custom URIs, isolated in `Emergency-Backup` so they are never preferred over primary nodes in `Auto-Fastest`.
- **GFW 2023–2026 Anti-Censorship & Smart Subscriptions** — `/sub/:token` & `/sub` with User-Agent auto-detection, `Auto-Failover` (`fallback`) + `Auto-Fastest` (`url-test`) groups, **CN-Whitelist + split-horizon encrypted DoH**, **direct QUIC (UDP/443) blocking**, `Subscription-Userinfo` headers, and a **1-click GFW 2026 Audit** panel.
- **Quota & Expiry Enforcement + Live Stats** — Per-client traffic accounting across Xray, Hysteria2, and AmneziaWG with online/idle status, progress bars, automatic enforcement, and 1-click counter reset.
- **1-Line Installer & Core Bootstrapper** — Non-destructively installs the plugin, Rust daemon, Xray-core (`geoip.dat`/`geosite.dat`), Hysteria2, and AmneziaWG (`amnezia-tools`), or emits a native FreeBSD `.pkg`.

<details>
<summary><strong>Deep Dive: GFW 2023–2026 Anti-Censorship Checks</strong></summary>

The built-in **GFW 2026 Audit** (`daemon/src/audit.rs`) verifies:
- Core binary presence & versions (`xray`, `hysteria`, `amneziawg-go` / `awg`).
- **Hysteria2 Salamander obfuscation** enabled with strong password length (recommended 24+ chars).
- **AmneziaWG randomization** ensuring textbook defaults (`S1=0/S2=0` or `H1..H4=1..4`) are replaced.
- **Non-443 VLESS+Reality fallback port** configured alongside TCP/443, plus valid X25519 keypair.
- **Hysteria2 UDP port hopping (`mport`)** range configured via PF redirect.
- **CN-Whitelist + split-horizon DoH + direct QUIC (UDP/443) blocking** active in generated subscriptions.
- **Portal & Mesh bind safety** warnings if either listener is exposed on `0.0.0.0` / `::` without a TLS reverse proxy.

</details>

<details>
<summary><strong>Deep Dive: Residential Exit Nodes & Graceful Spillover</strong></summary>

- Supports upstream **SOCKS5** and **HTTP** proxies per client with optional country labels.
- Optional **connection and bandwidth caps** per node: when utilization hits **90%**, new traffic gracefully spills over to the configured failover target, reinforced by FreeBSD PF state caps.
- **Family-aware routing**: choose IPv4-only, IPv6-only, or Dual-Stack per exit node.
- **Hysteresis health probes** prevent flapping when a residential ISP briefly drops packets.
- **Kill-switch policies**: `fallback_then_block`, `fallback_then_direct`, or `direct_only`.

</details>

---

## Architecture

```mermaid
flowchart LR
  subgraph ClientSide["Clients & Smart Subscriptions"]
    Clients["Apps (Clash / Sing-Box / Surge / QX / Loon / Shadowrocket)"]
    PortalUser["End User Browser (Optional TOTP)"]
  end

  subgraph OPNsense["OPNsense Router (FreeBSD 14 amd64)"]
    GUI["OPNsense Admin UI (PHP / Volt / XML)"]
    ConfigXML["/conf/config.xml"]
    Daemon["selfservicevpn-daemon (Rust, ~2-4 MB RSS)"]
    PF["PF Anchor (mport / state caps / leak guard)"]

    subgraph Cores["VPN Core Engines"]
      Xray["Xray-core (VLESS+Reality)"]
      Hy2["Hysteria2 (Salamander + QUIC)"]
      AWG["AmneziaWG (Anti-DPI)"]
    end
  end

  subgraph Upstream["Upstream Routing (Optional)"]
    Exits["Residential Exit Nodes (SOCKS5 / HTTP)"]
    Mesh["Router Mesh Peers (HMAC-SHA256)"]
    Backup["Emergency Backup (Cloudflare TLS)"]
  end

  GUI --> ConfigXML
  ConfigXML --> Daemon
  Daemon --> Xray
  Daemon --> Hy2
  Daemon --> AWG
  Daemon --> PF
  Clients --> Xray
  Clients --> Hy2
  Clients --> AWG
  Clients -->|"GET /sub/:token"| Daemon
  PortalUser -.->|"Off by default"| Daemon
  Xray --> Exits
  Xray --> Mesh
  Xray --> Backup
```

| Component | Language | Responsibility |
| --- | --- | --- |
| **OPNsense Admin UI & Models** (`src/opnsense/mvc/...`) | PHP / XML / Volt | Native sidebar menu, `/conf/config.xml` persistence (backed up with OPNsense), RBAC ACLs, 3x-ui dashboard, and QR export modal |
| **`selfservicevpn-daemon`** (`daemon/`) | **Rust** (~2–4 MB RSS) | Renders Xray JSON, Hysteria2 YAML, AmneziaWG `.conf`, and PF anchor rules; runs SOCKS5/HTTP health probes & failover; enforces quotas/expiry; serves `/sub/:token`, Mesh API, and the toggleable Self-Service Portal; scans live configs for 1-click import |

---

## Supported Protocols & Smart Subscriptions

Point any supported client to `/sub/<token>` (or `/sub` with token query) and `selfservicevpn-daemon` automatically detects the client's `User-Agent` — or append an explicit suffix or `?format=` parameter:

| Client / Format | Explicit Suffix | Query Param | Notes |
| --- | --- | --- | --- |
| **Clash / Mihomo** | `/clash` | `?format=clash` / `mihomo` | `Auto-Failover` + `Auto-Fastest`, CN-Whitelist, DoH, QUIC block |
| **Sing-Box / Hiddify / Karing** | `/singbox` | `?format=singbox` | Full JSON ruleset & DNS split-horizon config |
| **Surge** | `/surge` | `?format=surge` | Managed profile with proxy groups & rules |
| **Quantumult X** | `/qx` | `?format=qx` | Server & policy configuration |
| **Loon** | `/loon` | `?format=loon` | Optimized Loon subscription output |
| **Shadowrocket / V2RayN / Base64** | `/base64` | `?format=base64` | Standard Base64 URI bundle (`VLESS` + `Hysteria2`) |
| **AmneziaWG / AmneziaVPN** | QR / Modal | — | Native `.conf` and `vpn://` deep-link export |

All subscription responses include `Subscription-Userinfo` headers so clients automatically display used traffic, quota, and expiry.

---

## Quick Start & Installation

### Option A — 1-Line Self-Contained Installer *(run on OPNsense as root)*

```sh
fetch -o - https://raw.githubusercontent.com/hongkongkiwi/opnsense-selfservice-vpn/main/scripts/install.sh | sh
```

Installs the plugin, `selfservicevpn-daemon`, and non-destructively bootstraps `xray`, `hysteria`, and `amneziawg` if missing.

### Option B — Deploy from macOS / Linux over SSH

```sh
./scripts/deploy.sh root@192.168.30.1
```

### Option C — Build Native FreeBSD `.pkg` (`os-selfservicevpn-1.0.0.pkg`)

```sh
./scripts/build-pkg.sh
```

### Post-Install Setup

Open **OPNsense GUI → VPN → Self-Service VPN**:

1. **Import existing configs (optional):** Go to **Server & Portal Settings** and click **1-Click Import Live Router Config (`/usr/local/etc`)** to pull existing Xray, Hysteria2, and AmneziaWG settings into OPNsense `config.xml`.
2. **Add Exit Nodes (optional):** Add upstream residential SOCKS5/HTTP proxies under **Exit Nodes (Residential)** with failover targets and optional connection/bandwidth caps.
3. **Create Clients:** Add a client record — toggle VLESS+Reality, Hysteria2, and AmneziaWG on one entry, auto-generate UUIDs/keys, and assign an optional Exit Node + kill-switch policy.
4. **Export & Connect:** Click **QR** on any client to copy/scan URIs, `.conf`, `vpn://`, Clash/Mihomo YAML, Sing-Box JSON, or the smart `/sub/<token>` link.
5. **Run the Audit:** Trigger the **GFW 2026 Audit** to verify obfuscation, fallback ports, QUIC blocking, and listener safety. Enable the **Self-Service Portal** only if you want end-user self-management (recommended behind Caddy/HAProxy TLS).

---

## Safe-by-Default Security Posture

| Setting | Default | Why |
| --- | --- | --- |
| **Self-Service Portal** | **Disabled** | Zero public HTTP listener until explicitly enabled |
| **Residential Router Mesh** | **Disabled** | Minimal attack surface; uses HMAC-SHA256 + anti-replay when on |
| **IPv6 Dual-Stack** | **Off (IPv4-only)** | Prevents broken IPv6/leak issues on IPv4-only routers |
| **Emergency Backup Servers** | **Opt-in / Isolated** | Never preferred over primary nodes in `Auto-Fastest` |
| **Exit Node Failover** | **Configurable Kill-Switch** | Choose `fallback_then_block`, `fallback_then_direct`, or `direct_only` |

See [SECURITY.md](SECURITY.md) for responsible disclosure instructions.

---

## Development, Testing & Building

```sh
# Rust daemon unit tests
cd daemon && cargo test

# PHP syntax check & unit tests
find src -name '*.php' -print0 | xargs -0 -n1 php -l
php tests/php_unit_test.php

# Cross-compile stripped FreeBSD amd64 daemon (~730 KB ELF, zero Docker / zero Zig)
./scripts/build-freebsd.sh
# Produces: dist/selfservicevpn-daemon-freebsd-amd64
```

---

## Contributing

Contributions are warmly welcomed! Whether you are fixing a FreeBSD `pf` edge case, adding a new subscription format, improving OPNsense UI polish, or tightening docs:

- Read [CONTRIBUTING.md](CONTRIBUTING.md) for dev setup, commit conventions, and our PR checklist.
- Check [good first issues](https://github.com/hongkongkiwi/opnsense-selfservice-vpn/issues) or open a feature request using our issue templates.
- Review our [Code of Conduct](CODE_OF_CONDUCT.md) and [Changelog](CHANGELOG.md).

<p align="center">
  If <code>os-selfservicevpn</code> helps your OPNsense setup, consider giving the repository a ⭐ to help others discover it.
</p>

---

## License

Licensed under the [BSD 2-Clause License](LICENSE) — Copyright © 2026 hongkongkiwi.
