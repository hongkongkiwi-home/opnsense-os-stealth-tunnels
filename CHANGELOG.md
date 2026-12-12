# Changelog

All notable changes to `os-selfservicevpn` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-12

### Added

- **Unified OPNsense Plugin & Rust Daemon** (`selfservicevpn-daemon`, ~2–4 MB RSS) with native `VPN → Self-Service VPN` menu entry, `/conf/config.xml` persistence, RBAC ACLs, 3x-ui style dashboard, and QR export modal.
- **VLESS + Reality (Xray-core)** management with non-443 TCP fallback port (e.g., `2053`) to survive TCP/443 disruptions.
- **Hysteria2** support with Salamander obfuscation, masquerade, and UDP port hopping (`mport`) via PF redirect.
- **AmneziaWG** support with 1-click anti-DPI randomizer (`Jc`/`Jmin`/`Jmax`/`S1`/`S2`/`H1`–`H4`) and zero-downtime `awg syncconf`.
- **Residential / Country Exit Nodes** (SOCKS5/HTTP) with per-client routing, IPv4-only / IPv6-only / Dual-Stack family-aware routing, connection & bandwidth caps with 90% graceful spillover + PF state caps, hysteresis health checks, automatic failover chains, and strict kill-switch + UDP leak guard + router DNS fix.
- **IPv4 + IPv6 Dual-Stack** support with safe IPv4-only default and RFC 3986 IPv6 URI bracketing.
- **Residential Router Mesh** (off by default) with `ssvpn-mesh://` invite/pair tokens, HMAC-SHA256 signed heartbeats with anti-replay protection, and strict anti-loop Xray routing.
- **Emergency Backup Cloudflare Servers** (opt-in tier across VLESS+WS+TLS, VLESS+gRPC+TLS, Trojan+WS+TLS, or custom URIs) grouped into `Emergency-Backup`.
- **GFW 2023–2026 Anti-Censorship & Smart Subscriptions** (`/sub/:token` and `/sub` with UA auto-detection and `/clash`, `/singbox`, `/surge`, `/qx`, `/loon`, `/base64`, `?format=` options), `Auto-Failover` + `Auto-Fastest` groups, CN-Whitelist + split-horizon encrypted DoH, direct QUIC (UDP/443) blocking, `Subscription-Userinfo` headers, and a 1-click GFW 2026 Audit panel.
- **Toggleable End-User Self-Service Portal** (disabled by default) using OPNsense Local/TOTP authentication for self-service client creation, exit-node switching, and multi-format export.
- **Quota & Expiry Enforcement + Live Stats** across Xray, Hysteria2, and AmneziaWG with progress bars and 1-click counter reset.
- **1-Line Installer, Core Bootstrapper & `.pkg` Builder** (`scripts/install.sh`, `scripts/install-cores.sh`, `scripts/build-freebsd.sh`, `scripts/build-pkg.sh`).
- **1-Click Import Live Router Config** from `/usr/local/etc`.
- **Open-Source Community Polish**: Hero banner, UI screenshots, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `CHANGELOG.md`, GitHub issue/PR templates, and BSD 2-Clause `LICENSE`.

### Fixed

- Moved OPNsense sidebar menu entry from **Services** to **VPN → Self-Service VPN**.
