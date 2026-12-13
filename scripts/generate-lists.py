#!/usr/bin/env python3
"""Generate multi-format preset GeoIP & rule lists from lists/catalog.json.

Stdlib Python 3 only. Produces 9 client formats plus canonical lists,
manifest.json, and a README.md index for the published `lists` branch.
"""

from __future__ import annotations

import argparse
import datetime as dt
import ipaddress
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Dict, Iterable, List, Set, Tuple

DOMAIN_RE = re.compile(
    r"^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)*[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$"
)
DNSMASQ_RE = re.compile(r"^(?:server|address)=/([^/]+)/")
HOSTS_RE = re.compile(r"^(?:0\.0\.0\.0|127\.0\.0\.1|::)\s+([a-zA-Z0-9.-]+)")
ADBLOCK_RE = re.compile(r"^\|\|([a-zA-Z0-9.-]+)\^")

FORMATS = [
    ("plain", "txt"),
    ("clash", "yaml"),
    ("singbox", "json"),
    ("surge", "list"),
    ("qx", "list"),
    ("loon", "list"),
    ("shadowrocket", "list"),
    ("amnezia", "json"),
    ("wireguard", "txt"),
    ("xray", "json"),
]

USER_AGENT = "opnsense-os-selfservice-vpn-lists-generator/1.0"


def fetch_url(url: str, timeout: int = 30) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        raw = resp.read()
    return raw.decode("utf-8", errors="ignore")


def parse_line(line: str, parser: str) -> str | None:
    s = line.strip()
    if not s or s.startswith(("#", ";", "!", "//")):
        return None

    if parser == "dnsmasq":
        m = DNSMASQ_RE.match(s)
        if not m:
            return None
        return m.group(1).strip(".").lower()

    if parser == "v2ray":
        if s.startswith("regexp:"):
            return None
        for prefix in ("domain:", "full:"):
            if s.startswith(prefix):
                s = s[len(prefix):]
                break
        if s.startswith("include:") or s.startswith("keyword:"):
            return None
        s = s.split("@", 1)[0].strip()
        return s.strip(".").lower()

    if parser == "domains":
        if s.startswith("@@"):
            return None
        m = ADBLOCK_RE.match(s)
        if m:
            return m.group(1).strip(".").lower()
        m = HOSTS_RE.match(s)
        if m:
            return m.group(1).strip(".").lower()
        if s.startswith("*."):
            s = s[2:]
        s = s.split("$", 1)[0].split("#", 1)[0].split(" ", 1)[0].strip()
        return s.strip(".").lower()

    if parser == "ruleset":
        upper = s.upper()
        if upper.startswith((
            "DOMAIN-KEYWORD,", "PROCESS-NAME,", "IP-ASN,",
            "USER-AGENT,", "URL-REGEX,", "AND,", "OR,", "NOT,",
        )):
            return None
        if s.startswith("+."):
            return s[2:].strip(".").lower()
        if s.startswith("."):
            return s[1:].strip(".").lower()
        if upper.startswith(("DOMAIN-SUFFIX,", "DOMAIN,", "HOST-SUFFIX,", "HOST,")):
            parts = s.split(",", 2)
            if len(parts) >= 2:
                return parts[1].strip().lstrip("+.").strip(".").lower()
            return None
        if upper.startswith(("IP-CIDR,", "IP-CIDR6,", "IP6-CIDR,")):
            parts = s.split(",", 2)
            if len(parts) >= 2:
                return parts[1].strip().lower()
            return None

    # plain (CIDR or domain)
    s = s.split("#", 1)[0].split(";", 1)[0].strip()
    return s.lower()


def classify_and_validate(entry: str) -> Tuple[str, str] | None:
    """Return ('v4'|'v6'|'domain', normalized_value) or None."""
    if not entry:
        return None
    if "/" in entry or ":" in entry:
        try:
            net = ipaddress.ip_network(entry, strict=False)
            if isinstance(net, ipaddress.IPv4Network):
                return ("v4", str(net))
            return ("v6", str(net))
        except ValueError:
            pass
    # Bare IPv4 address -> /32
    try:
        addr = ipaddress.ip_address(entry)
        if isinstance(addr, ipaddress.IPv4Address):
            return ("v4", f"{addr}/32")
        return ("v6", f"{addr}/128")
    except ValueError:
        pass

    if len(entry) <= 253 and DOMAIN_RE.match(entry):
        return ("domain", entry)
    return None


def normalize_entries(
    raw_entries: Iterable[str],
    kind: str,
) -> Tuple[List[str], List[str], List[str]]:
    v4_nets: Set[ipaddress.IPv4Network] = set()
    v6_nets: Set[ipaddress.IPv6Network] = set()
    domains: Set[str] = set()

    for raw in raw_entries:
        parsed = classify_and_validate(raw)
        if not parsed:
            continue
        etype, val = parsed
        if etype == "v4" and kind in ("cidr", "mixed"):
            v4_nets.add(ipaddress.IPv4Network(val))
        elif etype == "v6" and kind in ("cidr", "mixed"):
            v6_nets.add(ipaddress.IPv6Network(val))
        elif etype == "domain" and kind in ("domain", "mixed"):
            domains.add(val)

    v4_collapsed = [str(n) for n in ipaddress.collapse_addresses(v4_nets)]
    v6_collapsed = [str(n) for n in ipaddress.collapse_addresses(v6_nets)]
    sorted_domains = sorted(domains)
    return v4_collapsed, v6_collapsed, sorted_domains


def parse_ip_json(body: str) -> List[str]:
    out: List[str] = []
    try:
        doc = json.loads(body)
    except json.JSONDecodeError:
        return out
    prefixes = doc.get("prefixes", []) if isinstance(doc, dict) else []
    if isinstance(prefixes, list):
        for item in prefixes:
            if not isinstance(item, dict):
                continue
            for key in ("ipv4Prefix", "ipv6Prefix", "ip_prefix", "ipv6_prefix", "cidr"):
                val = item.get(key)
                if isinstance(val, str) and val.strip():
                    out.append(val.strip().lower())
    return out


def fetch_sources(sources: List[Dict[str, str]]) -> Tuple[List[str], int]:
    entries: List[str] = []
    ok_count = 0
    for src in sources:
        url = src["url"]
        parser = src.get("parser", "plain")
        try:
            body = fetch_url(url)
            if parser == "ip_json":
                entries.extend(parse_ip_json(body))
            else:
                for line in body.splitlines():
                    val = parse_line(line, parser)
                    if val:
                        entries.append(val)
            ok_count += 1
        except (urllib.error.URLError, TimeoutError, OSError) as exc:
            print(f"  WARN: fetch failed {url}: {exc}", file=sys.stderr)
    return entries, ok_count


def header_lines(meta: Dict, fmt: str, count: int, updated: str) -> List[str]:
    return [
        f"# {meta['name']} ({meta['category']}/{meta['id']})",
        f"# Format: {fmt} | Entries: {count} | Updated: {updated}",
        f"# Generated by opnsense-os-selfservice-vpn (scripts/generate-lists.py)",
    ]


def render_plain(meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    items = v4 + v6 + domains
    return "\n".join(header_lines(meta, "plain", len(items), updated) + items) + "\n"


def render_clash(meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    lines = header_lines(meta, "clash", len(v4) + len(v6) + len(domains), updated)
    lines.append("payload:")
    for cidr in v4:
        lines.append(f"  - 'IP-CIDR,{cidr},no-resolve'")
    for cidr in v6:
        lines.append(f"  - 'IP-CIDR6,{cidr},no-resolve'")
    for dom in domains:
        lines.append(f"  - 'DOMAIN-SUFFIX,{dom}'")
    return "\n".join(lines) + "\n"


def render_singbox(meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    rule: Dict[str, List[str]] = {}
    if domains:
        rule["domain_suffix"] = domains
    ips = v4 + v6
    if ips:
        rule["ip_cidr"] = ips
    doc = {"version": 2, "rules": [rule] if rule else []}
    return json.dumps(doc, indent=2) + "\n"


def render_rule_list(meta: Dict, v4: List[str], v6: List[str], domains: List[str], fmt: str, updated: str) -> str:
    lines = header_lines(meta, fmt, len(v4) + len(v6) + len(domains), updated)
    for cidr in v4:
        lines.append(f"IP-CIDR,{cidr},no-resolve")
    for cidr in v6:
        lines.append(f"IP-CIDR6,{cidr},no-resolve")
    for dom in domains:
        lines.append(f"DOMAIN-SUFFIX,{dom}")
    return "\n".join(lines) + "\n"


def render_qx(meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    policy = meta.get("default_policy", "PROXY")
    lines = header_lines(meta, "qx", len(v4) + len(v6) + len(domains), updated)
    for cidr in v4:
        lines.append(f"IP-CIDR,{cidr},{policy}")
    for cidr in v6:
        lines.append(f"IP6-CIDR,{cidr},{policy}")
    for dom in domains:
        lines.append(f"HOST-SUFFIX,{dom},{policy}")
    return "\n".join(lines) + "\n"


def render_amnezia(meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    out = []
    for cidr in v4 + v6:
        out.append({"hostname": cidr, "ip": cidr})
    for dom in domains:
        out.append({"hostname": dom, "ip": ""})
    return json.dumps(out, indent=2) + "\n"


def render_wireguard(meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    ips = v4 + v6
    lines = header_lines(meta, "wireguard", len(ips), updated)
    if ips:
        lines.append(f"AllowedIPs = {', '.join(ips)}")
    else:
        lines.append("# No IP/CIDR entries in this domain-only list; use clash/singbox/surge/etc.")
    return "\n".join(lines) + "\n"


def render_xray(meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    policy = meta.get("default_policy", "PROXY").upper()
    outbound = "direct" if policy == "DIRECT" else "block" if policy == "REJECT" else "proxy"
    ips = v4 + v6
    if domains and ips:
        # Xray evaluates domain+ip inside one rule as AND; emit separate rules for OR semantics.
        rules = [
            {
                "type": "field",
                "domain": [f"domain:{d}" for d in domains],
                "outboundTag": outbound,
            },
            {
                "type": "field",
                "ip": ips,
                "outboundTag": outbound,
            },
        ]
        return json.dumps(rules, indent=2) + "\n"
    rule: Dict[str, object] = {"type": "field"}
    if domains:
        rule["domain"] = [f"domain:{d}" for d in domains]
    if ips:
        rule["ip"] = ips
    rule["outboundTag"] = outbound
    return json.dumps(rule, indent=2) + "\n"


def render_format(fmt: str, meta: Dict, v4: List[str], v6: List[str], domains: List[str], updated: str) -> str:
    if fmt == "plain":
        return render_plain(meta, v4, v6, domains, updated)
    if fmt == "clash":
        return render_clash(meta, v4, v6, domains, updated)
    if fmt == "singbox":
        return render_singbox(meta, v4, v6, domains, updated)
    if fmt in ("surge", "loon", "shadowrocket"):
        return render_rule_list(meta, v4, v6, domains, fmt, updated)
    if fmt == "qx":
        return render_qx(meta, v4, v6, domains, updated)
    if fmt == "amnezia":
        return render_amnezia(meta, v4, v6, domains, updated)
    if fmt == "wireguard":
        return render_wireguard(meta, v4, v6, domains, updated)
    if fmt == "xray":
        return render_xray(meta, v4, v6, domains, updated)
    raise ValueError(f"Unknown format: {fmt}")


def write_file(path: Path, content: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def build_readme(catalog: Dict, items_manifest: List[Dict], updated: str) -> str:
    base = catalog["github_raw_base"]
    lines = [
        "# OPNsense Self-Service VPN — Preset Lists",
        "",
        f"Auto-generated multi-format GeoIP & split-tunnel rule lists. Last updated: `{updated}`.",
        "",
        f"Base raw URL: `{base}/<format>/<category>/<id>.<ext>`",
        "",
        "## Formats",
        "",
        "| Format | Extension | Use With |",
        "|--------|-----------|----------|",
        "| `plain` | `.txt` | OPNsense Firewall Alias (URL Table), scripts |",
        "| `clash` | `.yaml` | Clash, Mihomo, Clash Verge, Stash |",
        "| `singbox` | `.json` | sing-box, SFA, SFI, Hiddify |",
        "| `surge` | `.list` | Surge (iOS/macOS) |",
        "| `qx` | `.list` | Quantumult X |",
        "| `loon` | `.list` | Loon |",
        "| `shadowrocket` | `.list` | Shadowrocket |",
        "| `amnezia` | `.json` | AmneziaVPN split-tunnel import |",
        "| `wireguard` | `.txt` | WireGuard / AmneziaWG `AllowedIPs` |",
        "| `xray` | `.json` | Xray / V2RayN / V2RayNG routing rule |",
        "",
        "## Lists",
        "",
        "| Category | ID | Name | Policy | IPv4 | IPv6 | Domains |",
        "|----------|----|------|--------|-----:|-----:|--------:|",
    ]
    for it in items_manifest:
        lines.append(
            f"| `{it['category']}` | `{it['id']}` | {it['name']} | `{it['default_policy']}` "
            f"| {it['ipv4_count']} | {it['ipv6_count']} | {it['domain_count']} |"
        )
    lines.append("")
    return "\n".join(lines)


def validate_catalog(catalog: Dict) -> int:
    errors: List[str] = []
    cat_ids = {c["id"] for c in catalog.get("categories", []) if isinstance(c, dict) and c.get("id")}
    lists = catalog.get("lists", [])
    seen_ids: Set[str] = set()
    by_id: Dict[str, Dict] = {}
    for meta in lists:
        lid = meta.get("id", "")
        cat = meta.get("category", "")
        if not lid or not re.match(r"^[a-z0-9-]+$", lid):
            errors.append(f"Invalid list id: {lid!r}")
        if lid in seen_ids:
            errors.append(f"Duplicate list id: {lid}")
        seen_ids.add(lid)
        by_id[lid] = meta
        if cat not in cat_ids:
            errors.append(f"Unknown category {cat!r} on list {lid}")
        kind = meta.get("kind", "mixed")
        if kind not in ("cidr", "domain", "mixed"):
            errors.append(f"Invalid kind {kind!r} on list {lid}")
        for entry in meta.get("builtin", []):
            if classify_and_validate(entry) is None:
                errors.append(f"Invalid builtin entry {entry!r} in {cat}/{lid}")
    for lid, meta in by_id.items():
        for inc in meta.get("include", []):
            if inc not in by_id:
                errors.append(f"List {lid} includes unknown id {inc!r}")
    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    print(f"Catalog OK: {len(cat_ids)} categories, {len(lists)} lists validated.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate multi-format preset VPN lists.")
    parser.add_argument("--catalog", default="lists/catalog.json", help="Path to catalog.json")
    parser.add_argument("--out", default="", help="Output directory")
    parser.add_argument("--offline", action="store_true", help="Skip HTTP fetches; use built-in entries only")
    parser.add_argument("--only", default="", help="Comma-separated list IDs to generate")
    parser.add_argument("--validate-only", action="store_true", help="Validate catalog schema and builtin entries offline")
    args = parser.parse_args()

    catalog_path = Path(args.catalog)
    catalog = json.loads(catalog_path.read_text(encoding="utf-8"))
    if args.validate_only:
        return validate_catalog(catalog)
    if not args.out:
        parser.error("--out is required unless --validate-only is set")
    out_dir = Path(args.out)
    updated = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    only_ids: Set[str] = {s.strip() for s in args.only.split(",") if s.strip()}
    all_lists: List[Dict] = catalog["lists"]
    by_id: Dict[str, Dict] = {item["id"]: item for item in all_lists}

    # Determine which IDs we need to resolve (include dependencies of aggregates).
    target_ids: Set[str] = set()
    if only_ids:
        for lid in only_ids:
            if lid in by_id:
                target_ids.add(lid)
                for inc in by_id[lid].get("include", []):
                    target_ids.add(inc)
    else:
        target_ids = set(by_id.keys())

    # Pass 1: resolve non-aggregate lists
    resolved: Dict[str, Tuple[List[str], List[str], List[str]]] = {}
    for meta in all_lists:
        lid = meta["id"]
        if lid not in target_ids or meta.get("include"):
            continue
        raw: List[str] = list(meta.get("builtin", []))
        sources = meta.get("sources", [])
        if sources and not args.offline:
            print(f"[{meta['category']}/{lid}] fetching {len(sources)} source(s)...")
            fetched, ok = fetch_sources(sources)
            if ok > 0:
                raw.extend(fetched)
            elif meta.get("fallback_sources"):
                print(f"[{meta['category']}/{lid}] trying fallback source(s)...")
                fb_fetched, _ = fetch_sources(meta["fallback_sources"])
                raw.extend(fb_fetched)
        v4, v6, doms = normalize_entries(raw, meta.get("kind", "mixed"))
        resolved[lid] = (v4, v6, doms)

    # Pass 2: resolve aggregate lists
    for meta in all_lists:
        lid = meta["id"]
        if lid not in target_ids or not meta.get("include"):
            continue
        raw = list(meta.get("builtin", []))
        for inc in meta["include"]:
            if inc in resolved:
                v4, v6, doms = resolved[inc]
                raw.extend(v4)
                raw.extend(v6)
                raw.extend(doms)
        resolved[lid] = normalize_entries(raw, meta.get("kind", "mixed"))

    # Emit files
    manifest_items: List[Dict] = []
    for meta in all_lists:
        lid = meta["id"]
        if only_ids and lid not in only_ids:
            continue
        if lid not in resolved:
            continue
        cat = meta["category"]
        v4, v6, doms = resolved[lid]
        total = len(v4) + len(v6) + len(doms)

        # Canonical plain file (no header) for router sync
        canon_items = v4 + v6 + doms
        write_file(out_dir / "canonical" / cat / f"{lid}.txt", ("\n".join(canon_items) + "\n") if canon_items else "")

        # All 9 formats
        paths: Dict[str, str] = {}
        for fmt, ext in FORMATS:
            rel = f"{fmt}/{cat}/{lid}.{ext}"
            content = render_format(fmt, meta, v4, v6, doms, updated)
            write_file(out_dir / rel, content)
            paths[fmt] = rel

        manifest_items.append({
            "id": lid,
            "category": cat,
            "name": meta["name"],
            "description": meta.get("description", ""),
            "kind": meta.get("kind", "mixed"),
            "default_policy": meta.get("default_policy", "PROXY"),
            "ipv4_count": len(v4),
            "ipv6_count": len(v6),
            "domain_count": len(doms),
            "total_count": total,
            "paths": paths,
        })

    manifest = {
        "version": catalog.get("version", 1),
        "updated_at": updated,
        "github_raw_base": catalog["github_raw_base"],
        "formats": [{"id": f, "ext": e} for f, e in FORMATS],
        "categories": catalog["categories"],
        "lists": manifest_items,
    }
    write_file(out_dir / "manifest.json", json.dumps(manifest, indent=2) + "\n")
    write_file(out_dir / "README.md", build_readme(catalog, manifest_items, updated))

    print(f"Done: generated {len(manifest_items)} lists x {len(FORMATS)} formats -> {out_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
