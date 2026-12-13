# Changelog

All notable changes to `os-stealth-tunnels` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.1.0] - 2026-12-13

### Added

- **Advanced Mode Toggle & Mesh Tab Gating**: Non-essential settings, `Backup Servers`, and `Preset Rule Lists` tabs are hidden unless **Advanced** is toggled; `Mesh Network` tab is hidden unless `mesh_enabled` is checked in Settings.
- **Prepopulated Defaults on `+` Add Forms**: Clients, Exit Nodes, Portal Users, Backup Servers, and Mesh Peers prepopulate sensible defaults and generated keys/tokens/IPs when opening the Add dialog.
- **Fully Wired Exit Node & Mesh Fields**:
  - `max_bandwidth_mbps` now measures real throughput (`current_mbps`) via `compute_exit_mbps()` deltas.
  - `overload_action` supports `failover_next`, `block_new`, and `throttle_only` across both Rust daemon and `ExitNodeResolver.php`.
  - `health_check_url` supports custom HTTP health-check probes through SOCKS5/HTTP upstreams.
  - `udp_enabled = false` emits an Xray UDP block rule for that client.
  - `vless_fallback_port` automatically activates when the primary mesh port fails TCP probing.
- **User-Level Traffic Quota Visibility**: `/api/me` exposes `user_quota_gb` and `user_used_bytes`; the Self-Service Portal displays aggregate user traffic quota and per-device `↑ TX / ↓ RX` + `last_seen`; Admin `#grid-users` shows the `Traffic / Quota` column.
- **Admin UI Workflows**: First-run onboarding checklist banner, per-core Start/Restart/Stop buttons (`core_ctl.sh`), Live Service Logs modal (`read_logs.sh`), Mesh Peer Revoke button + `mesh-revoke` CLI, Portal User Token Rotation, Backup Server TCP/TLS reachability test, clickable Exit Node Health detail modal, Clients bulk toolbar (`Enable` / `Disable` / `Reset Usage`), and plugin JSON Config Export/Import.
- **Self-Service Portal Upgrades**: Post-creation Edit Device modal (rename + protocol toggles), All-Devices subscription token rotation, one-tap app import deep-links (`Shadowrocket`, `Clash / Mihomo`, `Sing-Box`, `Hiddify`, `Surge`, `Loon`), collapsible Quick Setup Guide, and Plain WireGuard `.conf` export.
- **VPN Stack & Subscription Upgrades**: Optional XHTTP/SplitHTTP Reality inbound (`xray_xhttp_enabled`), Hysteria2 Brutal bandwidth (`hysteria_up_mbps` / `hysteria_down_mbps`), OPNsense Trust/ACME certificate selector (`hysteria_cert_ref`), AmneziaWG 1.5/2.0 CPS packets (`I1`–`I5`), AWG IPv6 PF `nat` egress rule (ordered before filter rules), attachable Preset Rule Lists (`sub_preset_lists` in Clash `rule-providers` & Sing-Box `route.rule_set`), and Plain WireGuard `.conf` (`?format=wg`).
- **OPNsense Dashboard Widget & Uninstall Script**: Added `StealthTunnels.js` + `Metadata/StealthTunnels.xml` dashboard widget and `scripts/uninstall.sh` (`--purge`).
- **Status Tab & Censorship Audit Rename**: Added a dedicated **Status** tab consolidating the 6 service/traffic cards, first-run checklist, inline **Censorship Audit** (renamed from `GFW 2026 Audit`), and inline **Live Service Logs** viewer; slimmed the header bar to `Advanced`, `Refresh`, and `Apply & Reload Services`.

### Fixed

- Fixed endless loading spinner on empty `Clients` / `Exit Nodes` tabs with lazy Bootgrid init, empty-rows short-circuiting, and a scoped `ajaxError` banner.
- Fixed FreeBSD PF anchor rule ordering (`nat`/`rdr` strictly before `pass`/`block`), `ipv6_only` IPv4 leak blocking, loopback-only `X-Forwarded-*`, and `src/usr/` packaging copy path.
- Fixed `.stealthtunnels-advanced-only` CSS specificity so Bootstrap nav tabs hide properly when Advanced mode is unchecked.

## [1.0.0] - 2026-12-12

### Added

- **Unified OPNsense Plugin & Rust Daemon** (`stealthtunnels-daemon`, ~2–4 MB RSS) with native `VPN → Stealth Tunnels` menu entry, `/conf/config.xml` persistence, RBAC ACLs, 3x-ui style dashboard, and QR export modal.
- **VLESS + Reality (Xray-core)** management with non-443 TCP fallback port (e.g., `2053`) to survive TCP/443 disruptions.
- **Hysteria2** support with Salamander obfuscation, masquerade, and UDP port hopping (`mport`) via PF redirect.
- **AmneziaWG** support with 1-click anti-DPI randomizer (`Jc`/`Jmin`/`Jmax`/`S1`/`S2`/`H1`–`H4`) and zero-downtime `awg syncconf`.
- **Residential / Country Exit Nodes** (SOCKS5/HTTP) with per-client routing, IPv4-only / IPv6-only / Dual-Stack family-aware routing, connection & bandwidth caps with 90% graceful spillover + PF state caps, hysteresis health checks, automatic failover chains, and strict kill-switch + UDP leak guard + router DNS fix.
- **IPv4 + IPv6 Dual-Stack** support with safe IPv4-only default and RFC 3986 IPv6 URI bracketing.
- **Residential Router Mesh** (off by default) with `stealthtunnels-mesh://` invite/pair tokens, HMAC-SHA256 signed heartbeats with anti-replay protection, and strict anti-loop Xray routing.
- **Emergency Backup Cloudflare Servers** (opt-in tier across VLESS+WS+TLS, VLESS+gRPC+TLS, Trojan+WS+TLS, or custom URIs) grouped into `Emergency-Backup`.
- **GFW 2023–2026 Anti-Censorship & Smart Subscriptions** (`/sub/:token` and `/sub` with UA auto-detection and `/clash`, `/singbox`, `/surge`, `/qx`, `/loon`, `/base64`, `?format=` options), `Auto-Failover` + `Auto-Fastest` groups, CN-Whitelist + split-horizon encrypted DoH, direct QUIC (UDP/443) blocking, `Subscription-Userinfo` headers, and a 1-click GFW 2026 Audit panel.
- **Toggleable End-User Self-Service Portal** (disabled by default) using OPNsense Local/TOTP authentication for self-service client creation, exit-node switching, and multi-format export.
- **Quota & Expiry Enforcement + Live Stats** across Xray, Hysteria2, and AmneziaWG with progress bars and 1-click counter reset.
- **1-Line Installer, Core Bootstrapper & `.pkg` Builder** (`scripts/install.sh`, `scripts/install-cores.sh`, `scripts/build-freebsd.sh`, `scripts/build-pkg.sh`).
- **1-Click Import Live Router Config** from `/usr/local/etc`.
- **Open-Source Community Polish**: Hero banner, UI screenshots, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `CHANGELOG.md`, GitHub issue/PR templates, and BSD 2-Clause `LICENSE`.

### Fixed

- Moved OPNsense sidebar menu entry from **Services** to **VPN → Stealth Tunnels**.
