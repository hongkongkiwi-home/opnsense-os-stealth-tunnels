<div align="center">

<img src="docs/images/banner.png" alt="OPNsense Stealth Tunnels" width="100%" />

# OPNsense Stealth Tunnels (`os-stealth-tunnels`)

**Unified OPNsense plugin & lightweight Rust daemon for VLESS+Reality, Hysteria2, AmneziaWG, residential exit-node failover, anti-censorship subscriptions, and self-service client management.**

<p>
  <a href="https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/actions/workflows/release.yml"><img src="https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/actions/workflows/release.yml/badge.svg" alt="CI Status" /></a>
  <a href="https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/releases/latest"><img src="https://img.shields.io/github/v/release/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels?label=release" alt="Latest Release" /></a>
  <a href="https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/actions/workflows/update-lists.yml"><img src="https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/actions/workflows/update-lists.yml/badge.svg" alt="Update Preset Lists" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-BSD--2--Clause-blue.svg" alt="License: BSD-2-Clause" /></a>
  <img src="https://img.shields.io/badge/OPNsense-24%20%2F%2025%20%2F%2026-D94F00.svg" alt="OPNsense 24 / 25 / 26" />
  <img src="https://img.shields.io/badge/FreeBSD-14%20amd64-AB2B28.svg" alt="FreeBSD 14 amd64" />
  <img src="https://img.shields.io/badge/daemon-Rust%20(~2--4%20MB%20RSS)-000000.svg?logo=rust" alt="Rust Daemon" />
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/PRs-welcome-brightgreen.svg" alt="PRs Welcome" /></a>
</p>

<p>
  <a href="#screenshots">Screenshots</a> ·
  <a href="#features">Features</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#supported-protocols--smart-subscriptions">Subscriptions</a> ·
  <a href="#preset-rule--geoip-lists">Preset Lists</a> ·
  <a href="#quick-start--installation">Quick Start</a> ·
  <a href="#self-service-portal--tls-setup">Portal &amp; TLS</a> ·
  <a href="#troubleshooting">Troubleshooting</a>
</p>

</div>

---

## Why `os-stealth-tunnels`?

Running modern anti-censorship VPN stacks on OPNsense usually means juggling scattered config files across Xray, Hysteria2, and AmneziaWG, writing brittle failover scripts, and manually exporting client configs.

**`os-stealth-tunnels`** unifies everything inside a native OPNsense plugin backed by a compact **Rust daemon (~2–4 MB RSS)**:

- **Native OPNsense citizen**: Lives under **VPN → Stealth Tunnels**, persists cleanly in `/conf/config.xml` (automatically included in OPNsense backups), and respects OPNsense RBAC ACLs.
- **One client, three protocols**: Enable VLESS+Reality, Hysteria2, and AmneziaWG on a single client record with shared quotas, expiry dates, and exit-node routing.
- **Resilient anti-censorship defaults**: Non-443 Reality fallback (`2053`), Hysteria2 Salamander + UDP port hopping (`mport`), AmneziaWG anti-DPI randomization, residential exit-node failover with 90% spillover, and a 1-click **Censorship Audit**.
- **Safe by default**: The End-User Self-Service Portal, Residential Router Mesh, IPv6 Dual-Stack, and Emergency Backup Cloudflare servers are all disabled or opt-in until explicitly enabled.

---

## Screenshots

> The showcase visuals below illustrate the control plane, export modal, and self-service portal layout.

### OPNsense Admin Dashboard
Native **VPN → Stealth Tunnels** control plane organized into five sidebar pages (**Overview**, **Clients & Users**, **Routing & Exits**, **Settings**, and **Diagnostics & Logs**), featuring service/traffic cards with per-core Start/Restart/Stop controls, First-Run Setup Checklist, inline **Censorship Audit** and **Live Logs**, an **Advanced** toggle (showing `Backup Servers`, `Preset Rule Lists`, and advanced tuning fields on demand), **Mesh Network** tab gating (visible only when `mesh_enabled` is enabled), protocol badges, traffic quota bars, active residential exit routes with clickable health detail modal, bulk client actions, and instant QR/Reset/Token-Rotate actions. Two **OPNsense Dashboard Widgets** (`StealthTunnels` and `StealthTunnelsExits`) are also included.

![OPNsense Admin Dashboard](docs/images/admin-dashboard.png)

### Multi-Protocol Export & QR Modal
One-click export across **12 formats** (`VLESS + Reality`, `VLESS XHTTP`, `Hysteria2`, `AmneziaWG (.conf)`, `Plain WG (.conf)`, `AmneziaVPN (vpn://)`, `Clash / Mihomo`, `Sing-Box JSON`, `Surge`, `Quantumult X`, `Loon`, `Backup URIs`) with built-in offline SVG QR codes, direct config file downloads, token rotation, and a User-Agent-aware smart `/sub/<token>` URL.

![Multi-Protocol Export and QR Modal](docs/images/export-modal.png)

### Toggleable End-User Self-Service Portal
Disabled by default (zero public listener). When enabled behind TLS, users sign in with their OPNsense Local/TOTP account to mint/delete their own devices, pick allowed protocols and country Exit Nodes, toggle emergency backups (if permitted), browse/preview Preset Rule Lists, and grab offline SVG QR codes or smart subscriptions.

![End-User Self-Service Portal](docs/images/self-service-portal.png)

### Censorship Audit, Residential Exit Nodes & Router Mesh
Real-time anti-censorship posture checks alongside upstream residential exit-node health/RTT probes, graceful 90% connection/bandwidth spillover, strict kill-switch policy, and optional HMAC-SHA256 signed Router Mesh pairing.

![Censorship Audit, Exit Nodes and Router Mesh](docs/images/gfw-audit-and-mesh.png)

---

## Features

- **VLESS + Reality (Xray-core)** — XTLS-Vision with a **non-443 TCP fallback port** (default `2053`) and optional **XHTTP / SplitHTTP Reality** inbound (`xray_xhttp_enabled`).
- **Hysteria2 (QUIC)** — **Salamander** obfuscation, masquerade, **UDP port hopping (`mport`)** via FreeBSD PF redirect anchors, **Brutal bandwidth shaping**, and **OPNsense Trust / ACME certificate picker**.
- **AmneziaWG (Anti-DPI WireGuard)** — 1-click randomizer for `Jc/Jmin/Jmax/S1/S2/H1`–`H4`, optional **AWG 1.5/2.0 CPS packets (`I1`–`I5`)**, plain WireGuard `.conf` export (`?format=wg`), zero-downtime `awg syncconf`, and optional Xray transparent exit-node bridge.
- **Preset Rule Lists Attachment** — Inject selected catalog IDs (`sub_preset_lists`, e.g., `openai,netflix,adblock`) into generated Clash `rule-providers` and Sing-Box `route.rule_set` profiles.
- **Self-Service Portal UX** — Aggregate user quota & per-device TX/RX + `last_seen`, post-creation Edit Device modal, All-Devices token rotation, one-tap app deep-links (`Shadowrocket`, `Clash`, `Sing-Box`, `Hiddify`, `Surge`, `Loon`), and collapsible Quick Setup Guide.
- **Clean Uninstall** — Run `sh scripts/uninstall.sh` (or `--purge` to remove `/var/db/stealthtunnels_*`).
- **Residential / Country Exit Nodes** — SOCKS5/HTTP upstreams with per-client routing, IPv4-only / IPv6-only / Dual-Stack family-aware routing, connection & bandwidth caps with **90% graceful spillover + PF state caps**, hysteresis health checks, automatic failover chains, and strict kill-switch + UDP leak guard (`fallback_then_block` / `fallback_then_direct` / `direct_only`).
- **IPv4 + IPv6 Dual-Stack** — Safe IPv4-only default when a router lacks IPv6, with a 1-checkbox Dual-Stack upgrade and RFC 3986 IPv6 URI bracketing.
- **Residential Router Mesh** *(opt-in)* — Off by default; 1-click invite/pair via `stealthtunnels-mesh://` tokens, HMAC-SHA256 signed heartbeats with anti-replay protection, and strict anti-loop Xray routing so inbound mesh peers always exit via WAN.
- **Emergency Backup Cloudflare Servers** *(opt-in)* — Fallback tier across VLESS+WS+TLS, VLESS+gRPC+TLS, Trojan+WS+TLS, or custom URIs, isolated in `Emergency-Backup` so they are never preferred over primary nodes in `Auto-Fastest`.
- **Anti-Censorship & Smart Subscriptions** — `/sub/<token>` & `/sub?token=<token>` with User-Agent auto-detection, `Auto-Failover` (`fallback`) + `Auto-Fastest` (`url-test`) groups, **CN-Whitelist + split-horizon encrypted DoH**, **direct QUIC (UDP/443) blocking**, `Subscription-Userinfo` headers, and a **1-click Censorship Audit** panel under **Diagnostics & Logs → Audit & Probes**.
- **Quota & Expiry Enforcement + Live Stats** — Per-client traffic accounting across Xray, Hysteria2, and AmneziaWG with online/idle status, progress bars, automatic enforcement, and 1-click counter reset.
- **Self-Service Portal** *(opt-in)* — Dark/light theme toggle, strict per-user client ownership isolation, per-user device limits & exit-node allowlists, all-devices subscription URL + QR, offline SVG QR codes (zero external CDN), and built-in Preset Rule List browser.

<details>
<summary><strong>Deep Dive: Anti-Censorship Checks</strong></summary>

The built-in **Censorship Audit** (`daemon/src/audit.rs`) verifies:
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

- Supports upstream **SOCKS5** and **HTTP** proxies per client with optional country/city labels.
- Optional **connection and bandwidth caps** per node: when utilization hits **90%**, new traffic gracefully spills over to the configured failover target (clearing below 75% via hysteresis), reinforced by FreeBSD PF state caps.
- **Family-aware routing**: choose `ipv4_only`, `ipv6_only`, or `dual_stack` per exit node.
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
    Daemon["stealthtunnels-daemon (Rust, ~2-4 MB RSS)"]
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
| **OPNsense Admin UI & Models** (`src/opnsense/mvc/...`) | PHP / XML / Volt | Native sidebar menu, `/conf/config.xml` persistence (backed up with OPNsense), RBAC ACLs, 5-page dashboard, preset catalog browser, and 12-format QR export modal |
| **`stealthtunnels-daemon`** (`daemon/`) | **Rust** (~2–4 MB RSS) | Renders Xray JSON, Hysteria2 YAML, AmneziaWG `.conf`, and PF anchor rules; runs SOCKS5/HTTP health probes & failover; enforces quotas/expiry; serves `/sub/:token`, Mesh API, Preset Lists, and the toggleable Self-Service Portal; scans live configs for 1-click import |

---

## Supported Protocols & Smart Subscriptions

Point any supported client to `/sub/<token>` or `/sub?token=<token>`, and `stealthtunnels-daemon` automatically detects the client's `User-Agent` — or append an explicit suffix or `?format=` parameter:

| Client / Format | Explicit Suffix | Query Param | Notes |
| --- | --- | --- | --- |
| **Clash / Mihomo / Stash** | `/clash` | `?format=clash` / `mihomo` | `Auto-Failover` + `Auto-Fastest`, CN-Whitelist, DoH, QUIC block |
| **Sing-Box / Hiddify / Karing** | `/singbox` | `?format=singbox` | Full JSON ruleset & DNS split-horizon config |
| **Surge** | `/surge` | `?format=surge` | Managed profile with proxy groups & rules |
| **Quantumult X** | `/qx` | `?format=qx` | Server & policy configuration |
| **Loon** | `/loon` | `?format=loon` | Optimized Loon subscription output |
| **Shadowrocket / V2RayN / Base64** | `/base64` | `?format=base64` | Standard Base64 URI bundle (`VLESS` + `Hysteria2` + backups) |
| **Plain WireGuard** | `/wg` | `?format=wg` / `wireguard` | Standard WireGuard `.conf` without AmneziaWG obfuscation keys |
| **AmneziaWG / AmneziaVPN** | QR / Modal / Portal | — | Native `.conf` download and `vpn://` deep-link export |

All subscription responses include `Subscription-Userinfo`, `Profile-Update-Interval`, and `Profile-Title` headers so clients automatically display used traffic, quota, and expiry.

- **Per-device subscription**: uses the Client's `subscription_token`.
- **All-devices user subscription**: uses the Portal User's `subscription_token` to bundle all enabled devices owned by that user.

---

## Preset Rule & GeoIP Lists

Download or subscribe to curated GeoIP and split-tunnel rule lists aggregated from upstream sources (`MetaCubeX/meta-rules-dat`, `blackmatrix7/ios_rule_script`, `ipverse/rir-ip`, `felixonmars/dnsmasq-china-list`, `Loyalsoldier/v2ray-rules-dat`, `hagezi/dns-blocklists`, `oisd.nl`) across **9 categories (89 lists)** and **10 formats** (`plain`, `clash`, `singbox`, `surge`, `qx`, `loon`, `shadowrocket`, `amnezia`, `wireguard`, `xray`).

| Category | Highlights |
| --- | --- |
| **Major Countries (`countries`)** | 32 countries IPv4/IPv6 collapsed (`cn`, `us`, `hk`, `tw`, `jp`, `sg`, `kr`, `gb`, `de`, `fr`, `au`, `ru`, `ir`, ...) + `eu`, `asia-east` |
| **China & GFW Split-Tunnel (`split-tunnel`)** | `lan-private`, `china-direct-ip`, `china-direct-domains`, `gfw-proxy-domains`, `china-apple-direct` |
| **AI & Dev Services (`ai`)** | `ai-all`, `openai`, `anthropic`, `google-ai`, `github-copilot`, `cursor-codeium`, `perplexity-xai`, `deepseek-cn-ai`, `ai-media-hubs` |
| **Streaming & Media (`streaming`)** | `streaming-all`, `netflix`, `youtube`, `disney-plus`, `spotify`, `tiktok`, `twitch`, `bbc-iplayer`, `hbo-max`, `bilibili` |
| **Social & Gaming (`social-gaming`)** | `telegram` (CIDRs + domains), `discord`, `whatsapp`, `x-twitter`, `meta-instagram`, `reddit`, `steam`, `gaming-consoles`, `line-kakao`, `signal` |
| **Ad-Blocking & Privacy (`adblock-privacy`)** | `ads-hagezi-light`, `ads-oisd-small`, `ads-adguard`, `malware-phishing`, `trackers-telemetry` |
| **Cloud & Tech Giants (`cloud-dev`)** | `github`, `google`, `apple`, `microsoft`, `cloudflare` (CIDRs + domains), `aws`, `package-registries`, `vps-clouds` |
| **Regional Streaming & Media (`regional-media`)** | `jp-media`, `uk-media`, `us-media`, `tw-hk-media`, `kr-media` |
| **Finance, Crypto & Shopping (`finance-shopping`)** | `crypto-exchanges`, `jp-shopping` |

- **GitHub Raw Mirror** (updated weekly via GitHub Actions on the `lists` branch):
  `https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/<format>/<category>/<id>.<ext>`
- **Self-Service Portal / Daemon API**:
  `GET /api/lists` and `GET /lists/<category>/<id>?format=<fmt>&policy=<POL>&download=1`

See **[docs/PRESET_LISTS.md](docs/PRESET_LISTS.md)** for full URLs and copy-pasteable configs for OPNsense Aliases, Clash/Mihomo, sing-box, Surge, Quantumult X, Loon, Shadowrocket, AmneziaVPN, and WireGuard.

---

## Quick Start & Installation

Choose the method that matches your workflow:

### Package Repository (`opnsense-packages`) *(upcoming once first `v*` release is tagged)*

`os-stealth-tunnels` is registered in the unified [`hongkongkiwi-selfhosted/opnsense-packages`](https://github.com/hongkongkiwi-selfhosted/opnsense-packages) signed FreeBSD package repository (`Makefile` version `1.0.1`). No `v*` release tag has been published yet; once the first tagged `.pkg` release is live in the catalog, you will be able to install and update directly via `pkg` on OPNsense:

```sh
fetch -o /tmp/bootstrap.sh https://github.com/hongkongkiwi-selfhosted/opnsense-packages/releases/latest/download/bootstrap.sh && sh /tmp/bootstrap.sh
pkg install os-stealth-tunnels
```

Until a tagged release is published, use Option A, B, or C below.

### Option A — Deploy from macOS / Linux over SSH *(recommended today; zero Rust toolchain needed on router)*

Cross-compiles `stealthtunnels-daemon` for FreeBSD 14 amd64 (using `rustup` + `rust-lld` + a cached minimal FreeBSD sysroot), syncs `src/` to `/usr/local/`, restarts `configd`, runs migrations/templates, and starts the daemon:

```sh
./scripts/deploy.sh root@192.168.30.1
```

Then bootstrap core VPN binaries on the router (non-destructive; preserves existing `/usr/local/etc` configs):

```sh
ssh root@192.168.30.1 'sh -s' < scripts/install-cores.sh
```

*(You can also trigger core installation from **Diagnostics & Logs → Maintenance & Backup → Install / Update Core Binaries** in the OPNsense GUI.)*

### Option B — 1-Line Installer *(run directly on OPNsense as root)*

```sh
fetch -o - https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/main/scripts/install.sh | sh
```

> **Note:** `dist/` is gitignored, so GitHub's `main.tar.gz` source archive does not contain a prebuilt binary. If `dist/stealthtunnels-daemon-freebsd-amd64` is absent, `install.sh` falls back to `cargo build --release` on the OPNsense host (requires `pkg install -y rust`), or you can copy the `stealthtunnels-daemon-freebsd-amd64` artifact from [GitHub Actions](https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/actions/workflows/release.yml) into `/usr/local/bin/stealthtunnels-daemon`.

### Option C — Build a Native FreeBSD `.pkg` (`os-stealth-tunnels-1.0.1.pkg`)

First build the FreeBSD binary (`./scripts/build-freebsd.sh`), then run `build-pkg.sh`:

```sh
./scripts/build-freebsd.sh
./scripts/build-pkg.sh
```

Running `build-pkg.sh` on FreeBSD emits `dist/os-stealth-tunnels-1.0.1.pkg`; running it on macOS/Linux stages the manifest and file tree under `dist/pkg-stage`.

### Post-Install Setup

Open **OPNsense GUI → VPN → Stealth Tunnels**:

1. **Bootstrap or import existing configs:** Under **Diagnostics & Logs → Maintenance & Backup**, click **Install / Update Core Binaries** if Xray/Hysteria2/AmneziaWG aren't installed yet, or **Import Live Config (`/usr/local/etc`)** to pull existing configs into OPNsense `config.xml`.
2. **Generate keys & obfuscation:** Under **Settings** (`VLESS + Reality`, `Hysteria2`, `AmneziaWG`, and `General & Portal`), use the generator toolbars (`Generate Reality Keypair + ShortID`, `Generate Salamander Password`, `Generate AWG Server Keypair`, `Randomize AWG Obfuscation`), enter your **Public Hostname / Domain**, and click **Save Settings & Apply**.
3. **Add Exit Nodes (optional):** Under **Routing & Exits → Exit Nodes**, add upstream residential SOCKS5/HTTP proxies with failover targets and optional connection/bandwidth caps.
4. **Create Clients:** Under **Clients & Users**, add a client record — toggle VLESS+Reality, Hysteria2, and AmneziaWG on one entry, set optional quotas/expiry, and assign an Exit Node + kill-switch policy.
5. **Export & Connect:** Click the **QR** button on any client to scan offline QR codes, download `.conf`/`.yaml`/`.json`, or copy the smart `/sub/<token>` link.
6. **Run the Audit:** Open **Diagnostics & Logs → Audit & Probes** and click **Run Censorship Audit** to verify obfuscation, fallback ports, QUIC blocking, and listener safety.

---

## Self-Service Portal & TLS Setup

The Self-Service Portal is **disabled by default**. To let end users sign in and manage their own devices safely:

1. In **Settings → General & Portal**:
   - Check **Enable Public Self-Service Portal**.
   - Keep **Portal Listen Host** set to `127.0.0.1` and **Portal Listen Port** to `8444` (or another unused local port).
   - Set **Portal Public Base URL** to your external HTTPS URL (e.g., `https://vpn.example.com`) so generated `/sub/<token>` links resolve externally.
   - Set **OPNsense Auth Server** to `Local Database` (or your configured Local + TOTP server name).
2. Configure **Caddy** (OPNsense `os-caddy` plugin) or **HAProxy** to terminate TLS and forward to `127.0.0.1:8444` with `X-Forwarded-Proto` and `X-Forwarded-For`:

```caddyfile
vpn.example.com {
    reverse_proxy 127.0.0.1:8444 {
        header_up X-Forwarded-Proto https
        header_up X-Forwarded-For {remote_host}
    }
}
```

3. Optionally pre-create accounts under **Clients & Users → Manage Users** to customize per-user device limits (`max_clients`), allowed exit nodes, and emergency backup permissions. OPNsense Local/TOTP users without a pre-created record are automatically bound to their own isolated user profile on first device creation.

---

## Safe-by-Default Security Posture

| Setting | Default | Why |
| --- | --- | --- |
| **Self-Service Portal** | **Disabled** | Zero public HTTP listener until explicitly enabled |
| **Portal Client Isolation** | **Strict Owner Match** | Users can only view, export, modify, or delete clients bound to their own UUID; disabled accounts are blocked |
| **Residential Router Mesh** | **Disabled** | Minimal attack surface; uses HMAC-SHA256 + anti-replay when enabled |
| **IPv6 Dual-Stack** | **Off (IPv4-only)** | Prevents broken IPv6/leak issues on IPv4-only routers |
| **Emergency Backup Servers** | **Opt-in / Isolated** | Never preferred over primary nodes in `Auto-Fastest` |
| **Exit Node Failover** | **Configurable Kill-Switch** | Choose `fallback_then_block`, `fallback_then_direct`, or `direct_only` |

See [SECURITY.md](SECURITY.md) for responsible disclosure instructions.

---

## Troubleshooting

Run these diagnostics directly on the OPNsense host over SSH:

```sh
# Run the full censorship & core binary audit
stealthtunnels-daemon audit

# Check live daemon stats (running cores, online clients, exit node health)
stealthtunnels-daemon stats

# Probe all configured upstream exit nodes immediately
stealthtunnels-daemon healthcheck

# Dry-run config rendering without writing /usr/local/etc files
stealthtunnels-daemon reconfigure --dry-run

# Inspect PF anchor rules (Hysteria2 mport redirects, state caps, leak guards)
pfctl -a stealthtunnels -sr
pfctl -a stealthtunnels -sn

# Check daemon process & syslog messages
pgrep -fl stealthtunnels-daemon
grep stealthtunnels /var/log/system/latest.log
```

---

## Development, Testing & Building

```sh
# Rust daemon unit tests
cd daemon && cargo test

# PHP syntax check & unit tests (including MVC route resolution)
find src -name '*.php' -print0 | xargs -0 -n1 php -l
php tests/php_unit_test.php

# Cross-compile stripped FreeBSD amd64 daemon (~930 KB ELF, zero Docker / zero Zig)
./scripts/build-freebsd.sh
# Produces: dist/stealthtunnels-daemon-freebsd-amd64
```

---

## Contributing

Contributions are warmly welcomed! Whether you are fixing a FreeBSD `pf` edge case, adding a new subscription format, improving OPNsense UI polish, or tightening docs:

- Read [CONTRIBUTING.md](CONTRIBUTING.md) for dev setup, commit conventions, and our PR checklist.
- Check [open issues](https://github.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/issues) or open a bug report / feature request.
- Review our [Code of Conduct](CODE_OF_CONDUCT.md) and [Changelog](CHANGELOG.md).

<p align="center">
  If <code>os-stealth-tunnels</code> helps your OPNsense setup, consider giving the repository a ⭐ to help others discover it.
</p>

---

## Related OPNsense Plugins

Part of the [`hongkongkiwi-selfhosted`](https://github.com/hongkongkiwi-selfhosted) OPNsense plugin collection:

- **[`opnsense-packages`](https://github.com/hongkongkiwi-selfhosted/opnsense-packages)** — Unified signed FreeBSD `pkg` repository hosting `hongkongkiwi-selfhosted` OPNsense plugins with 1-line `bootstrap.sh` setup.
- **[`os-proxycheap`](https://github.com/hongkongkiwi-selfhosted/opnsense-os-proxycheap)** — Native OPNsense plugin & Rust daemon for Proxy-Cheap account sync, WAN IP whitelisting, and FreeBSD PF + Xray-core policy routing.
- **[`os-rustdesk-server`](https://github.com/hongkongkiwi-selfhosted/opnsense-os-rustdesk-server)** — Native OPNsense plugin for managing a self-hosted RustDesk ID/rendezvous (`hbbs`) and relay (`hbbr`) server.

---

## License

Licensed under the [BSD 2-Clause License](LICENSE) — Copyright © 2026 hongkongkiwi.
