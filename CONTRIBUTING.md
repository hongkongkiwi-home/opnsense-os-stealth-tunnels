# Contributing to OPNsense Self-Service VPN

Thanks for your interest in improving `os-selfservicevpn`! Every bug report, documentation fix, test case, and pull request helps make this plugin stronger for the OPNsense community.

## Ways to Contribute

- **Report bugs & compatibility issues** — OPNsense version quirks, FreeBSD `pf` edge cases, or client app subscription parsing issues.
- **Suggest or implement features** — new subscription formats, anti-censorship checks, UI polish, or localization.
- **Improve docs** — real-world deployment guides (Caddy/HAProxy TLS setup, IPv6 Dual-Stack notes, exit-node topologies).
- **Test releases** — try builds on FreeBSD 14 / OPNsense and share feedback.

## Repository Layout

| Path | Description |
| --- | --- |
| `src/` | Thin OPNsense MVC plugin (PHP controllers, XML models/forms/ACLs/menus, Volt UI, `configd` actions). |
| `daemon/` | Lightweight Rust daemon (`selfservicevpn-daemon`, ~2–4 MB RSS) handling config rendering, exit-node health probes, failover, mesh heartbeats, Self-Service Portal, and `/sub/:token` endpoints. |
| `scripts/` | Cross-compilation (`build-freebsd.sh`), `.pkg` staging (`build-pkg.sh`), SSH deploy (`deploy.sh`), and installers (`install.sh`, `install-cores.sh`). |
| `tests/` | PHP unit tests (`php_unit_test.php`). |
| `.github/` | CI workflow (`release.yml`), issue forms, and PR template. |

## Local Development Setup

### Prerequisites

- **Rust** (`rustup` stable toolchain) for `daemon/`
- **PHP 8.x** CLI for syntax checks and unit tests
- Optional: **FreeBSD 14.4 sysroot** (auto-cached by `./scripts/build-freebsd.sh`) for cross-compiling `selfservicevpn-daemon-freebsd-amd64`

### Run Checks & Tests

```sh
# 1. Rust daemon unit tests
cd daemon && cargo test

# 2. PHP syntax check across all plugin files
find src -name '*.php' -print0 | xargs -0 -n1 php -l

# 3. PHP unit tests
php tests/php_unit_test.php
```

### Build the FreeBSD `amd64` Daemon Binary

No Docker or Zig required on macOS/Linux (uses `rustup`, bundled `rust-lld`, and a cached minimal FreeBSD 14.4 sysroot):

```sh
./scripts/build-freebsd.sh
# Output: dist/selfservicevpn-daemon-freebsd-amd64
```

### Build the Native FreeBSD `.pkg`

On FreeBSD/OPNsense (stages the tree on macOS/Linux):

```sh
./scripts/build-pkg.sh
```

### Deploy to a Test OPNsense Box

```sh
./scripts/deploy.sh root@<opnsense-ip>
```

## Coding & Commit Guidelines

- **Keep changes minimal and focused** — avoid unrelated refactors in feature or fix PRs.
- **Safe defaults first** — public listeners (Self-Service Portal, Mesh REST API), Emergency Backup tiers, and IPv6 Dual-Stack must stay opt-in.
- **Keep `/conf/config.xml` clean** — OPNsense backups depend on valid XML models and migrations.
- **Never commit secrets or real keys** — use placeholder tokens/UUIDs in tests, docs, and examples.
- **Commit messages** — follow [Conventional Commits](https://www.conventionalcommits.org/):
  - `feat: ...` for new features
  - `fix: ...` for bug fixes
  - `docs: ...` for documentation updates
  - `test: ...` for test additions or updates
  - `chore: ...` for maintenance / CI / build scripts

## Pull Request Checklist

1. Branch from `main` with a clear name (e.g., `fix/sub-loon-header`).
2. Add or update tests for behavior changes (`cargo test` and/or `tests/php_unit_test.php`).
3. Confirm `cargo test`, `php -l`, and `php tests/php_unit_test.php` pass locally.
4. Keep the PR description concise: explain **what** changed, **why**, and **how** you verified it.
5. For UI changes, attach before/after screenshots.

## Need Help?

Open a GitHub Issue or Discussion if you are unsure about an approach before writing a large patch. Welcome aboard!
