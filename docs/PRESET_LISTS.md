# Preset Rule & GeoIP Lists

`os-stealth-tunnels` provides curated, auto-updated GeoIP and split-tunnel rule lists across **7 categories** and **10 client formats**. Lists aggregate verified top upstream sources (`MetaCubeX/meta-rules-dat`, `blackmatrix7/ios_rule_script`, `ipverse/rir-ip`, `herrbischoff/country-ip-blocks`, `felixonmars/dnsmasq-china-list`, `Loyalsoldier/v2ray-rules-dat`, `hagezi/dns-blocklists`, `oisd.nl`, `core.telegram.org`, `cloudflare.com`) and are delivered in two ways:

1. **GitHub Raw Mirror (`lists` branch)** — Automatically rebuilt weekly by `.github/workflows/update-lists.yml` from `lists/catalog.json` via `scripts/generate-lists.py` and published to an orphan `lists` branch (keeping `main` lightweight).
   ```text
   https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/<format>/<category>/<id>.<ext>
   ```
2. **Built-in Self-Service Portal & Daemon API** — Browse, filter, copy subscription URLs, or download directly from the portal (`GET /api/lists` and `GET /lists/<category>/<id>?format=<fmt>&policy=<POL>&download=1`). Upstream-only lists (like full country CIDR blocks) are served locally if present under `/var/db/stealthtunnels/lists/<category>/<id>.txt`, or transparently `302` redirected to the GitHub `lists` branch.

---

## Supported Formats (10)

| Format ID | Ext | Target Applications |
| --- | --- | --- |
| `plain` | `.txt` | OPNsense Firewall Alias (URL Table), pf/scripts |
| `clash` | `.yaml` | Clash, Mihomo, Clash Verge, Stash |
| `singbox` | `.json` | sing-box, SFA, SFI, Hiddify (Rule Set v2) |
| `surge` | `.list` | Surge (iOS / macOS) |
| `qx` | `.list` | Quantumult X (supports `?policy=PROXY\|DIRECT\|REJECT\|CUSTOM`) |
| `loon` | `.list` | Loon |
| `shadowrocket` | `.list` | Shadowrocket |
| `amnezia` | `.json` | AmneziaVPN split-tunnel JSON import |
| `wireguard` | `.txt` | WireGuard / AmneziaWG `AllowedIPs` |
| `xray` | `.json` | Xray / V2RayN / V2RayNG routing rule object |

---

## Categories Overview

| Category ID | Lists Included | Default Policy |
| --- | --- | --- |
| `countries` | 32 major countries (IPv4 + IPv6 collapsed): `cn`, `us`, `hk`, `tw`, `jp`, `sg`, `kr`, `gb`, `de`, `fr`, `nl`, `ca`, `au`, `nz`, `in`, `ru`, `ir`, `br`, `mx`, `id`, `vn`, `th`, `my`, `ph`, `ae`, `tr`, `ch`, `se`, `pl`, `ua`, `za`, `it` + aggregates `eu`, `asia-east` | `DIRECT` (`cn`), `PROXY` (others) |
| `split-tunnel` | `lan-private`, `china-direct-ip`, `china-direct-domains`, `gfw-proxy-domains`, `china-apple-direct` | `DIRECT` / `PROXY` |
| `ai` | `ai-all`, `openai`, `anthropic`, `google-ai`, `github-copilot`, `cursor-codeium`, `perplexity-xai` | `PROXY` |
| `streaming` | `streaming-all`, `netflix`, `youtube`, `disney-plus`, `spotify`, `tiktok`, `twitch`, `bbc-iplayer`, `hbo-max`, `bilibili` | `PROXY` (`bilibili`: `DIRECT`) |
| `social-gaming` | `telegram` (official CIDRs + domains), `discord`, `whatsapp`, `x-twitter`, `meta-instagram`, `reddit`, `steam`, `gaming-consoles` | `PROXY` |
| `adblock-privacy` | `ads-hagezi-light`, `ads-oisd-small`, `ads-adguard`, `malware-phishing`, `trackers-telemetry` | `REJECT` |
| `cloud-dev` | `github`, `google`, `apple`, `microsoft`, `cloudflare` (official CIDRs + domains), `aws` | `PROXY` (`apple`: `DIRECT`) |

---

## Quick Examples

### OPNsense Firewall Alias (URL Table)

1. Go to **Firewall → Aliases → +**
2. Set **Type** to `URL Table (IPs)`
3. Set **Content** to:
   ```text
   https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/plain/countries/cn.txt
   ```
4. Set **Refresh Frequency** to `7` days and apply.

### Clash / Mihomo (`rule-providers`)

```yaml
rule-providers:
  cn-ip:
    type: http
    behavior: classical
    url: https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/clash/countries/cn.yaml
    path: ./ruleset/cn-ip.yaml
    interval: 604800
  ai-all:
    type: http
    behavior: classical
    url: https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/clash/ai/ai-all.yaml
    path: ./ruleset/ai-all.yaml
    interval: 86400
```

### sing-box (`route.rule_set`)

```json
{
  "route": {
    "rule_set": [
      {
        "tag": "cn-ip",
        "type": "remote",
        "format": "source",
        "url": "https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/singbox/countries/cn.json",
        "update_interval": "7d"
      },
      {
        "tag": "ai-all",
        "type": "remote",
        "format": "source",
        "url": "https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/singbox/ai/ai-all.json",
        "update_interval": "1d"
      }
    ]
  }
}
```

### Surge / Loon / Shadowrocket

```ini
[Rule]
RULE-SET,https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/surge/ai/ai-all.list,PROXY
RULE-SET,https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/surge/countries/cn.list,DIRECT,no-resolve
```

### Quantumult X

```ini
[filter_remote]
https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/qx/ai/ai-all.list, tag=AI, force-policy=PROXY, enabled=true
https://raw.githubusercontent.com/hongkongkiwi-selfhosted/opnsense-os-stealth-tunnels/lists/qx/countries/cn.list, tag=CN, force-policy=DIRECT, enabled=true
```

Or use your local portal with a custom policy tag:

```text
https://<your-portal>/lists/social-gaming/telegram?format=qx&policy=US_EXIT
```

### AmneziaVPN / WireGuard / Xray

- **AmneziaVPN**: Import `.../amnezia/ai/ai-all.json` or `.../amnezia/countries/cn.json` under Split Tunneling.
- **WireGuard / AmneziaWG**: Copy `AllowedIPs = ...` from `.../wireguard/countries/cn.txt` or `.../wireguard/social-gaming/telegram.txt`.
- **Xray / V2RayN / V2RayNG**: Drop the rule object from `.../xray/ai/ai-all.json` into `routing.rules[]`:
  ```json
  {
    "type": "field",
    "domain": ["domain:openai.com", "domain:anthropic.com"],
    "outboundTag": "proxy"
  }
  ```

---

## Generating Lists Locally

```sh
# Offline (built-in entries only)
python3 scripts/generate-lists.py --offline --out /tmp/preset-lists

# Full build with upstream GeoIP & blocklist fetches
python3 scripts/generate-lists.py --out /tmp/preset-lists

# Filtered subset
python3 scripts/generate-lists.py --only cn,us,openai,ai-all,telegram --out /tmp/preset-lists
```

To inspect the daemon's catalog from the CLI:

```sh
stealthtunnels-daemon list-presets
```
