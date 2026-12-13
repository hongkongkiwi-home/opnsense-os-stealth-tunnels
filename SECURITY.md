# Security Policy

Security is a core design goal of `os-stealth-tunnels`. Thank you for helping keep users safe by reporting vulnerabilities responsibly.

## Supported Versions

| Version | Supported |
| --- | --- |
| `1.x` | Yes |
| `< 1.0` | No |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for suspected security vulnerabilities.

Instead, report privately using one of these channels:

1. **GitHub Security Advisories** (preferred): Go to the repository's **Security** tab and click **Report a vulnerability**.
2. **Email**: Contact `andy@starship.nexus` with the subject `[SECURITY] os-stealth-tunnels: <short summary>`.

Include as much of the following as you can:

- Affected version and OPNsense / FreeBSD release
- Steps to reproduce or proof of concept
- Potential impact (e.g., auth bypass, secret leak, routing leak, command injection)
- Suggested remediation (if known)

You can expect an initial acknowledgement within **72 hours** and a coordinated disclosure timeline once a fix is ready.

## Safe-by-Default Security Architecture

`os-stealth-tunnels` intentionally minimizes exposure out of the box:

- **Self-Service Portal disabled by default**: Zero public HTTP listener when off. When enabled, bind to `127.0.0.1` behind a TLS reverse proxy (Caddy/HAProxy) and use OPNsense Local/TOTP authentication.
- **Residential Router Mesh disabled by default**: Heartbeats are HMAC-SHA256 signed with anti-replay checks, and inbound mesh peers exit strictly via WAN to prevent routing loops.
- **IPv4-only default**: Opt-in 1-checkbox Dual-Stack upgrade avoids broken IPv6 leaks on IPv4-only routers.
- **Emergency Backup tier isolated**: Opt-in Cloudflare fallback servers are never preferred over primary nodes in `Auto-Fastest`.
- **Kill-switch & UDP leak guard**: Supports `fallback_then_block` so upstream proxy failures do not silently leak traffic directly.
- **1-click GFW 2026 Audit**: Built-in panel flags missing obfuscation, unsafe `0.0.0.0` portal/mesh binds, and missing fallback ports.
