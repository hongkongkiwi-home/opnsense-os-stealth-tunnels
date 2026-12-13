use crate::config::{PluginConfig, RoutingListConfig};
use crate::lists::{is_valid_slug, parse_inline_entries, DEFAULT_LISTS_DIR, GITHUB_LISTS_RAW_BASE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_ENTRIES: usize = 200_000;
const MAX_FETCH_BYTES: usize = 10 * 1024 * 1024;
const CATALOG_JSON: &str = include_str!("../../lists/catalog.json");

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncMetaEntry {
    #[serde(default)]
    pub etag: String,
    #[serde(default)]
    pub last_modified: String,
    #[serde(default)]
    pub last_sync_ts: u64,
    #[serde(default)]
    pub entry_count: usize,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub last_error: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncResult {
    pub list_ref: String,
    pub ok: bool,
    pub changed: bool,
    pub entry_count: usize,
    pub error: String,
}

#[derive(Debug, Deserialize)]
struct CatalogSource {
    url: String,
    #[serde(default = "default_plain")]
    parser: String,
}

fn default_plain() -> String {
    "plain".to_string()
}

#[derive(Debug, Deserialize)]
struct CatalogList {
    id: String,
    category: String,
    #[serde(default = "default_mixed")]
    kind: String,
    #[serde(default)]
    include: Vec<String>,
    #[serde(default)]
    sources: Vec<CatalogSource>,
    #[serde(default)]
    fallback_sources: Vec<CatalogSource>,
    #[serde(default)]
    builtin: Vec<String>,
}

fn default_mixed() -> String {
    "mixed".to_string()
}

#[derive(Debug, Deserialize)]
struct CatalogDoc {
    #[serde(default)]
    lists: Vec<CatalogList>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn meta_path(lists_dir: &str) -> PathBuf {
    Path::new(lists_dir).join("..").join("lists_meta.json")
}

pub fn load_sync_meta(lists_dir: &str) -> BTreeMap<String, SyncMetaEntry> {
    let p = if lists_dir == DEFAULT_LISTS_DIR {
        PathBuf::from("/var/db/stealthtunnels/lists_meta.json")
    } else {
        Path::new(lists_dir).join("lists_meta.json")
    };
    let Ok(raw) = fs::read_to_string(p) else {
        return BTreeMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_sync_meta(lists_dir: &str, meta: &BTreeMap<String, SyncMetaEntry>) -> Result<(), String> {
    let p = if lists_dir == DEFAULT_LISTS_DIR {
        PathBuf::from("/var/db/stealthtunnels/lists_meta.json")
    } else {
        let _ = meta_path(lists_dir);
        Path::new(lists_dir).join("lists_meta.json")
    };
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create meta dir: {}", e))?;
    }
    let body = serde_json::to_string_pretty(meta).map_err(|e| format!("serialize meta: {}", e))?;
    atomic_write(&p, body.as_bytes())
}

fn atomic_write(target: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }
    let tmp = target.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&tmp, data).map_err(|e| format!("write {}: {}", tmp.display(), e))?;
    fs::rename(&tmp, target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("rename {} -> {}: {}", tmp.display(), target.display(), e)
    })
}

/// FNV-1a 64-bit hex digest (fast, zero-dep change detector for cached list files).
fn content_hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

fn is_valid_domain_body(s: &str) -> bool {
    if s.is_empty() || s.len() > 253 {
        return false;
    }
    if s.starts_with('.') || s.ends_with('.') || s.starts_with('-') || s.ends_with('-') {
        return false;
    }
    s.bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        && s.split('.')
            .all(|lbl| !lbl.is_empty() && lbl.len() <= 63 && !lbl.starts_with('-') && !lbl.ends_with('-'))
}

pub fn parse_ipv4_cidr(s: &str) -> Option<(u32, u8)> {
    let s = s.trim();
    if let Some((ip_s, p_s)) = s.split_once('/') {
        let ip: Ipv4Addr = ip_s.trim().parse().ok()?;
        let pfx: u8 = p_s.trim().parse().ok()?;
        if pfx > 32 {
            return None;
        }
        let bits = u32::from(ip);
        let mask = if pfx == 0 { 0 } else { !0u32 << (32 - pfx) };
        Some((bits & mask, pfx))
    } else {
        let ip: Ipv4Addr = s.parse().ok()?;
        Some((u32::from(ip), 32))
    }
}

pub fn parse_ipv6_cidr(s: &str) -> Option<(u128, u8)> {
    let s = s.trim();
    if let Some((ip_s, p_s)) = s.split_once('/') {
        let ip: Ipv6Addr = ip_s.trim().parse().ok()?;
        let pfx: u8 = p_s.trim().parse().ok()?;
        if pfx > 128 {
            return None;
        }
        let bits = u128::from(ip);
        let mask = if pfx == 0 { 0 } else { !0u128 << (128 - pfx) };
        Some((bits & mask, pfx))
    } else if s.contains(':') {
        let ip: Ipv6Addr = s.parse().ok()?;
        Some((u128::from(ip), 128))
    } else {
        None
    }
}

pub fn collapse_cidrs_v4(raw: &[(u32, u8)]) -> Vec<String> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut ranges: Vec<(u32, u32)> = raw
        .iter()
        .map(|&(net, pfx)| {
            if pfx == 0 {
                (0u32, u32::MAX)
            } else if pfx == 32 {
                (net, net)
            } else {
                let size_minus_1 = (!0u32) >> pfx;
                (net, net.saturating_add(size_minus_1))
            }
        })
        .collect();
    ranges.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut() {
            if start <= last.1.saturating_add(1) {
                if end > last.1 {
                    last.1 = end;
                }
                continue;
            }
        }
        merged.push((start, end));
    }
    let mut out = Vec::new();
    for (mut cur, end) in merged {
        loop {
            let max_align = if cur == 0 { 32 } else { cur.trailing_zeros() };
            let remaining = (end as u64) - (cur as u64) + 1;
            let mut max_rem = 0u32;
            let mut tmp = remaining;
            while tmp > 1 {
                tmp >>= 1;
                max_rem += 1;
            }
            let shift = max_align.min(max_rem);
            let pfx = (32 - shift) as u8;
            out.push(format!("{}/{}", Ipv4Addr::from(cur), pfx));
            let step = 1u64 << shift;
            let next = (cur as u64) + step;
            if next > (end as u64) {
                break;
            }
            cur = next as u32;
        }
    }
    out
}

pub fn collapse_cidrs_v6(raw: &[(u128, u8)]) -> Vec<String> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut ranges: Vec<(u128, u128)> = raw
        .iter()
        .map(|&(net, pfx)| {
            if pfx == 0 {
                (0u128, u128::MAX)
            } else if pfx == 128 {
                (net, net)
            } else {
                let size_minus_1 = (!0u128) >> pfx;
                (net, net.saturating_add(size_minus_1))
            }
        })
        .collect();
    ranges.sort_unstable();
    let mut merged: Vec<(u128, u128)> = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut() {
            if start <= last.1.saturating_add(1) {
                if end > last.1 {
                    last.1 = end;
                }
                continue;
            }
        }
        merged.push((start, end));
    }
    let mut out = Vec::new();
    for (mut cur, end) in merged {
        loop {
            let max_align = if cur == 0 { 128 } else { cur.trailing_zeros() };
            let span = end.wrapping_sub(cur);
            let max_rem = if span == u128::MAX {
                128
            } else {
                127 - (span + 1).leading_zeros()
            };
            let shift = max_align.min(max_rem);
            let pfx = (128 - shift) as u8;
            out.push(format!("{}/{}", Ipv6Addr::from(cur), pfx));
            if shift == 128 {
                break;
            }
            let step = 1u128 << shift;
            match cur.checked_add(step) {
                Some(next) if next <= end => cur = next,
                _ => break,
            }
        }
    }
    out
}

pub fn detect_parser(body: &str) -> &'static str {
    let trimmed = body.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if trimmed.contains("\"prefixes\"") || trimmed.contains("\"announced_prefixes\"") {
            return "ip_json";
        }
        if trimmed.contains("\"rules\"") || trimmed.contains("\"domain_suffix\"") || trimmed.contains("\"ip_cidr\"") {
            return "singbox";
        }
        return "ip_json";
    }
    if trimmed.contains("\npayload:") || trimmed.starts_with("payload:") {
        return "clash";
    }
    let sample: Vec<&str> = body.lines().take(60).collect();
    if sample.iter().any(|l| {
        let t = l.trim();
        t.starts_with("||") || t.starts_with("0.0.0.0 ") || t.starts_with("127.0.0.1 ") || t.starts_with("server=/") || t.starts_with("address=/")
    }) {
        return "adblock_hosts";
    }
    if sample.iter().any(|l| {
        let u = l.trim().to_ascii_uppercase();
        u.starts_with("DOMAIN-SUFFIX,")
            || u.starts_with("DOMAIN,")
            || u.starts_with("DOMAIN-KEYWORD,")
            || u.starts_with("HOST-SUFFIX,")
            || u.starts_with("HOST,")
            || u.starts_with("IP-CIDR,")
            || u.starts_with("IP-CIDR6,")
            || u.starts_with("IP6-CIDR,")
    }) {
        return "surge_qx";
    }
    if sample.iter().any(|l| {
        let t = l.trim();
        t.starts_with("domain:") || t.starts_with("full:") || t.starts_with("keyword:") || t.starts_with("include:")
    }) {
        return "v2ray";
    }
    "plain"
}

fn parse_ip_json_body(body: &str, out: &mut Vec<String>) {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return;
    };
    // RIPE Stat announced-prefixes format: { "data": { "prefixes": [ { "prefix": "..." } ] } }
    if let Some(arr) = val
        .get("data")
        .and_then(|d| d.get("prefixes"))
        .and_then(|p| p.as_array())
    {
        for item in arr {
            if let Some(p) = item.get("prefix").and_then(|v| v.as_str()) {
                out.push(p.trim().to_ascii_lowercase());
            }
        }
        return;
    }
    // AWS / OpenAI / Google ip-ranges JSON format: { "prefixes": [ { "ip_prefix" | "ipv4Prefix" | "ipv6Prefix" | "cidr": "..." } ] }
    if let Some(arr) = val.get("prefixes").and_then(|p| p.as_array()) {
        for item in arr {
            for key in ["ipv4Prefix", "ipv6Prefix", "ip_prefix", "ipv6_prefix", "cidr", "prefix"] {
                if let Some(p) = item.get(key).and_then(|v| v.as_str()) {
                    out.push(p.trim().to_ascii_lowercase());
                }
            }
        }
    }
    if let Some(arr) = val.get("ipv6_prefixes").and_then(|p| p.as_array()) {
        for item in arr {
            if let Some(p) = item.get("ipv6_prefix").and_then(|v| v.as_str()) {
                out.push(p.trim().to_ascii_lowercase());
            }
        }
    }
}

fn parse_singbox_body(body: &str, out: &mut Vec<String>) {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return;
    };
    let Some(rules) = val.get("rules").and_then(|r| r.as_array()) else {
        return;
    };
    for rule in rules {
        if let Some(arr) = rule.get("domain_suffix").and_then(|v| v.as_array()) {
            for item in arr.iter().filter_map(|v| v.as_str()) {
                let d = item.trim().trim_start_matches('.').to_ascii_lowercase();
                if !d.is_empty() {
                    out.push(d);
                }
            }
        }
        if let Some(arr) = rule.get("domain").and_then(|v| v.as_array()) {
            for item in arr.iter().filter_map(|v| v.as_str()) {
                let d = item.trim().trim_start_matches('.').to_ascii_lowercase();
                if !d.is_empty() {
                    out.push(format!("full:{}", d));
                }
            }
        }
        if let Some(arr) = rule.get("domain_keyword").and_then(|v| v.as_array()) {
            for item in arr.iter().filter_map(|v| v.as_str()) {
                let d = item.trim().to_ascii_lowercase();
                if !d.is_empty() {
                    out.push(format!("keyword:{}", d));
                }
            }
        }
        if let Some(arr) = rule.get("domain_regex").and_then(|v| v.as_array()) {
            for item in arr.iter().filter_map(|v| v.as_str()) {
                let d = item.trim();
                if !d.is_empty() {
                    out.push(format!("regexp:{}", d));
                }
            }
        }
        if let Some(arr) = rule.get("ip_cidr").and_then(|v| v.as_array()) {
            for item in arr.iter().filter_map(|v| v.as_str()) {
                out.push(item.trim().to_ascii_lowercase());
            }
        }
    }
}

fn parse_text_line(line: &str, parser: &str) -> Option<String> {
    let mut s = line.trim();
    if s.is_empty() || s.starts_with('#') || s.starts_with(';') || s.starts_with('!') || s.starts_with("//") {
        return None;
    }
    if parser == "clash" {
        if s.starts_with("payload:") {
            return None;
        }
        if let Some(rest) = s.strip_prefix('-') {
            s = rest.trim();
        }
        s = s.trim_matches(|c| c == '\'' || c == '"').trim();
        if let Some(rest) = s.strip_prefix("+.") {
            return Some(rest.trim_matches('.').to_ascii_lowercase());
        }
        if let Some(rest) = s.strip_prefix('.') {
            return Some(rest.trim_matches('.').to_ascii_lowercase());
        }
    }
    if parser == "clash" || parser == "surge_qx" || parser == "ruleset" {
        let upper = s.to_ascii_uppercase();
        if upper.starts_with("PROCESS-NAME,")
            || upper.starts_with("IP-ASN,")
            || upper.starts_with("USER-AGENT,")
            || upper.starts_with("URL-REGEX,")
            || upper.starts_with("AND,")
            || upper.starts_with("OR,")
            || upper.starts_with("NOT,")
        {
            return None;
        }
        let mut parts = s.splitn(3, ',');
        let first = parts.next().unwrap_or("").trim().to_ascii_uppercase();
        if let Some(second) = parts.next() {
            let val = second.trim().trim_start_matches("+.").trim_matches('.');
            return match first.as_str() {
                "DOMAIN-SUFFIX" | "HOST-SUFFIX" => Some(val.to_ascii_lowercase()),
                "DOMAIN" | "HOST" => Some(format!("full:{}", val.to_ascii_lowercase())),
                "DOMAIN-KEYWORD" | "HOST-KEYWORD" => Some(format!("keyword:{}", val.to_ascii_lowercase())),
                "IP-CIDR" | "IP-CIDR6" | "IP6-CIDR" => Some(val.to_ascii_lowercase()),
                _ => None,
            };
        }
        if let Some(rest) = s.strip_prefix("+.") {
            return Some(rest.trim_matches('.').to_ascii_lowercase());
        }
        if let Some(rest) = s.strip_prefix('.') {
            return Some(rest.trim_matches('.').to_ascii_lowercase());
        }
        return Some(s.split('#').next().unwrap_or(s).trim().to_ascii_lowercase());
    }
    if parser == "v2ray" {
        if s.starts_with("include:") {
            return None;
        }
        let clean = s.split('@').next().unwrap_or(s).trim();
        if let Some(rest) = clean.strip_prefix("domain:") {
            return Some(rest.trim_matches('.').to_ascii_lowercase());
        }
        if let Some(rest) = clean.strip_prefix("full:") {
            return Some(format!("full:{}", rest.trim_matches('.').to_ascii_lowercase()));
        }
        if let Some(rest) = clean.strip_prefix("keyword:") {
            return Some(format!("keyword:{}", rest.trim().to_ascii_lowercase()));
        }
        if let Some(rest) = clean.strip_prefix("regexp:") {
            return Some(format!("regexp:{}", rest.trim()));
        }
        return Some(clean.trim_matches('.').to_ascii_lowercase());
    }
    if parser == "adblock_hosts" {
        if s.starts_with("@@") {
            return None;
        }
        if let Some(rest) = s.strip_prefix("||") {
            let dom = rest.split('^').next().unwrap_or(rest).split('$').next().unwrap_or(rest);
            return Some(dom.trim().trim_matches('.').to_ascii_lowercase());
        }
        if let Some(rest) = s.strip_prefix("server=/").or_else(|| s.strip_prefix("address=/")) {
            let dom = rest.split('/').next().unwrap_or(rest);
            return Some(dom.trim().trim_matches('.').to_ascii_lowercase());
        }
        for pfx in ["0.0.0.0 ", "0.0.0.0\t", "127.0.0.1 ", "127.0.0.1\t", ":: ", "::\t"] {
            if let Some(rest) = s.strip_prefix(pfx) {
                let dom = rest.split_whitespace().next().unwrap_or("");
                if !dom.is_empty() && dom != "localhost" {
                    return Some(dom.trim_matches('.').to_ascii_lowercase());
                }
                return None;
            }
        }
        let dom = s.strip_prefix("*.").unwrap_or(s);
        let dom = dom.split('$').next().unwrap_or(dom).split('#').next().unwrap_or(dom).trim();
        return Some(dom.trim_matches('.').to_ascii_lowercase());
    }
    // plain
    let clean = s.split('#').next().unwrap_or(s).split(';').next().unwrap_or(s).trim();
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_ascii_lowercase())
    }
}

pub fn parse_feed_body(body: &str, parser: &str) -> Vec<String> {
    let eff = match parser.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => detect_parser(body),
        "ip_json" => "ip_json",
        "singbox" => "singbox",
        "clash" => "clash",
        "surge_qx" | "surge" | "qx" | "loon" | "ruleset" => "surge_qx",
        "v2ray" => "v2ray",
        "adblock_hosts" | "adblock" | "hosts" | "dnsmasq" | "domains" => "adblock_hosts",
        _ => "plain",
    };
    let mut out = Vec::new();
    match eff {
        "ip_json" => parse_ip_json_body(body, &mut out),
        "singbox" => parse_singbox_body(body, &mut out),
        _ => {
            for line in body.lines() {
                if let Some(item) = parse_text_line(line, eff) {
                    out.push(item);
                    if out.len() >= MAX_ENTRIES {
                        break;
                    }
                }
            }
        }
    }
    out
}

pub fn normalize_and_filter(raw: &[String], kind: &str, excludes: &[String]) -> Vec<String> {
    let allow_cidr = kind == "cidr" || kind == "mixed";
    let allow_domain = kind == "domain" || kind == "mixed";
    let ex_set: BTreeSet<String> = excludes.iter().map(|s| s.trim().to_ascii_lowercase()).collect();

    let mut v4_raw: Vec<(u32, u8)> = Vec::new();
    let mut v6_raw: Vec<(u128, u8)> = Vec::new();
    let mut doms: BTreeSet<String> = BTreeSet::new();

    for entry in raw {
        let t = entry.trim();
        if t.is_empty() || ex_set.contains(&t.to_ascii_lowercase()) {
            continue;
        }
        if let Some(rest) = t.strip_prefix("full:") {
            let d = rest.trim().trim_matches('.').to_ascii_lowercase();
            if allow_domain && is_valid_domain_body(&d) && !ex_set.contains(&d) {
                doms.insert(format!("full:{}", d));
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("keyword:") {
            let kw = rest.trim().to_ascii_lowercase();
            if allow_domain && !kw.is_empty() && kw.len() <= 128 && !kw.contains(char::is_whitespace) {
                doms.insert(format!("keyword:{}", kw));
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("regexp:") {
            let rx = rest.trim();
            if allow_domain && !rx.is_empty() && rx.len() <= 256 {
                doms.insert(format!("regexp:{}", rx));
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("domain:") {
            let d = rest.trim().trim_matches('.').to_ascii_lowercase();
            if allow_domain && is_valid_domain_body(&d) && !ex_set.contains(&d) {
                doms.insert(d);
            }
            continue;
        }
        if t.contains(':') {
            if allow_cidr {
                if let Some(v6) = parse_ipv6_cidr(t) {
                    v6_raw.push(v6);
                }
            }
            continue;
        }
        if allow_cidr {
            if let Some(v4) = parse_ipv4_cidr(t) {
                v4_raw.push(v4);
                continue;
            }
        }
        if allow_domain {
            let d = t.trim_matches('.').to_ascii_lowercase();
            if is_valid_domain_body(&d) && !ex_set.contains(&d) {
                doms.insert(d);
            }
        }
    }

    let mut result = collapse_cidrs_v4(&v4_raw);
    result.extend(collapse_cidrs_v6(&v6_raw));
    result.extend(doms);
    if result.len() > MAX_ENTRIES {
        result.truncate(MAX_ENTRIES);
    }
    result
}

fn is_safe_http_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

fn fetch_url_curl(url: &str) -> Result<String, String> {
    if !is_safe_http_url(url) {
        return Err(format!("Unsafe URL scheme: {}", url));
    }
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "30",
            "--max-filesize",
            &MAX_FETCH_BYTES.to_string(),
            "-A",
            "opnsense-os-stealth-tunnels/1.0",
            url.trim(),
        ])
        .output()
        .map_err(|e| format!("curl exec failed: {}", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("curl exit {}", out.status)
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn parse_asn_tokens(raw: &str) -> Vec<String> {
    raw.split(|c: char| c == ',' || c == '\n' || c == '\r' || c.is_whitespace())
        .filter_map(|tok| {
            let t = tok.trim().to_ascii_uppercase();
            if t.is_empty() {
                return None;
            }
            let num = t.strip_prefix("AS").unwrap_or(&t);
            if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) {
                Some(format!("AS{}", num))
            } else {
                None
            }
        })
        .collect()
}

pub fn sync_custom_list(
    rl: &RoutingListConfig,
    lists_dir: &str,
    meta: &mut BTreeMap<String, SyncMetaEntry>,
) -> SyncResult {
    let list_ref = format!("custom/{}", rl.tag);
    if !is_valid_slug(&rl.tag) {
        return SyncResult {
            list_ref,
            ok: false,
            changed: false,
            entry_count: 0,
            error: "Invalid list tag slug".into(),
        };
    }

    let mut raw: Vec<String> = parse_inline_entries(&rl.inline_entries);
    let excludes = parse_inline_entries(&rl.exclude_entries);
    let mut fetch_err = String::new();

    match rl.source_type.as_str() {
        "url" => {
            if rl.source_url.trim().is_empty() {
                fetch_err = "Empty source URL".into();
            } else {
                match fetch_url_curl(&rl.source_url) {
                    Ok(body) => {
                        raw.extend(parse_feed_body(&body, &rl.format_parser));
                    }
                    Err(e) => fetch_err = e,
                }
            }
        }
        "asn" => {
            let asns = parse_asn_tokens(&rl.source_url);
            if asns.is_empty() {
                fetch_err = "No valid AS numbers specified (e.g. AS13335)".into();
            } else {
                let mut ok_any = false;
                for asn in asns {
                    let ripe_url = format!(
                        "https://stat.ripe.net/data/announced-prefixes/data.json?resource={}",
                        asn
                    );
                    match fetch_url_curl(&ripe_url) {
                        Ok(body) => {
                            let parsed = parse_feed_body(&body, "ip_json");
                            if !parsed.is_empty() {
                                raw.extend(parsed);
                                ok_any = true;
                            }
                        }
                        Err(e) => {
                            let num = asn.trim_start_matches("AS");
                            let fb_url = format!(
                                "https://raw.githubusercontent.com/ipverse/asn-ip/master/as/{}/ipv4-aggregated.txt",
                                num
                            );
                            if let Ok(fb_body) = fetch_url_curl(&fb_url) {
                                raw.extend(parse_feed_body(&fb_body, "plain"));
                                ok_any = true;
                            } else {
                                fetch_err = e;
                            }
                        }
                    }
                }
                if ok_any {
                    fetch_err.clear();
                }
            }
        }
        _ => {}
    }

    let entry = meta.entry(list_ref.clone()).or_default();
    if !fetch_err.is_empty() && rl.source_type != "inline" {
        entry.last_error = fetch_err.clone();
        return SyncResult {
            list_ref,
            ok: false,
            changed: false,
            entry_count: entry.entry_count,
            error: fetch_err,
        };
    }

    let normalized = normalize_and_filter(&raw, "mixed", &excludes);
    let body = if normalized.is_empty() {
        String::new()
    } else {
        format!("{}\n", normalized.join("\n"))
    };
    let hash = content_hash(&body);
    let changed = hash != entry.sha256;
    let target = Path::new(lists_dir).join("custom").join(format!("{}.txt", rl.tag));
    if let Err(e) = atomic_write(&target, body.as_bytes()) {
        entry.last_error = e.clone();
        return SyncResult {
            list_ref,
            ok: false,
            changed: false,
            entry_count: entry.entry_count,
            error: e,
        };
    }
    entry.last_sync_ts = now_secs();
    entry.entry_count = normalized.len();
    entry.sha256 = hash;
    entry.last_error.clear();
    SyncResult {
        list_ref,
        ok: true,
        changed,
        entry_count: normalized.len(),
        error: String::new(),
    }
}

pub fn sync_preset_list(
    category: &str,
    id: &str,
    lists_dir: &str,
    meta: &mut BTreeMap<String, SyncMetaEntry>,
) -> SyncResult {
    let list_ref = format!("{}/{}", category, id);
    if !is_valid_slug(category) || !is_valid_slug(id) {
        return SyncResult {
            list_ref,
            ok: false,
            changed: false,
            entry_count: 0,
            error: "Invalid preset category or id".into(),
        };
    }
    let catalog: CatalogDoc = serde_json::from_str(CATALOG_JSON).unwrap_or(CatalogDoc { lists: vec![] });
    let Some(cl) = catalog.lists.iter().find(|l| l.category == category && l.id == id) else {
        return SyncResult {
            list_ref,
            ok: false,
            changed: false,
            entry_count: 0,
            error: "Unknown preset list".into(),
        };
    };

    // Prefer pre-built canonical mirror from GitHub `lists` branch, then fall back to upstream catalog sources.
    let mirror_url = format!("{}/canonical/{}/{}.txt", GITHUB_LISTS_RAW_BASE, category, id);
    let mut raw: Vec<String> = cl.builtin.clone();
    let mut fetched_ok = false;
    let mut last_err = String::new();

    if let Ok(body) = fetch_url_curl(&mirror_url) {
        let parsed = parse_feed_body(&body, "plain");
        if !parsed.is_empty() {
            raw.extend(parsed);
            fetched_ok = true;
        }
    }

    if !fetched_ok && !cl.include.is_empty() {
        for inc_id in &cl.include {
            if let Some(inc_cl) = catalog.lists.iter().find(|l| l.id == *inc_id) {
                let inc_res = sync_preset_list(&inc_cl.category, &inc_cl.id, lists_dir, meta);
                if inc_res.ok {
                    let p = Path::new(lists_dir).join(&inc_cl.category).join(format!("{}.txt", inc_cl.id));
                    if let Ok(b) = fs::read_to_string(p) {
                        raw.extend(parse_feed_body(&b, "plain"));
                        fetched_ok = true;
                    }
                }
            }
        }
    }

    if !fetched_ok && !cl.sources.is_empty() {
        for src in &cl.sources {
            match fetch_url_curl(&src.url) {
                Ok(body) => {
                    raw.extend(parse_feed_body(&body, &src.parser));
                    fetched_ok = true;
                }
                Err(e) => last_err = e,
            }
        }
        if !fetched_ok {
            for src in &cl.fallback_sources {
                match fetch_url_curl(&src.url) {
                    Ok(body) => {
                        raw.extend(parse_feed_body(&body, &src.parser));
                        fetched_ok = true;
                    }
                    Err(e) => last_err = e,
                }
            }
        }
    }

    let entry = meta.entry(list_ref.clone()).or_default();
    if !fetched_ok && raw.is_empty() {
        entry.last_error = if last_err.is_empty() { "No entries fetched".into() } else { last_err.clone() };
        return SyncResult {
            list_ref,
            ok: false,
            changed: false,
            entry_count: entry.entry_count,
            error: entry.last_error.clone(),
        };
    }

    let normalized = normalize_and_filter(&raw, &cl.kind, &[]);
    let body = format!("{}\n", normalized.join("\n"));
    let hash = content_hash(&body);
    let changed = hash != entry.sha256;
    let target = Path::new(lists_dir).join(category).join(format!("{}.txt", id));
    if let Err(e) = atomic_write(&target, body.as_bytes()) {
        entry.last_error = e.clone();
        return SyncResult {
            list_ref,
            ok: false,
            changed: false,
            entry_count: entry.entry_count,
            error: e,
        };
    }
    entry.last_sync_ts = now_secs();
    entry.entry_count = normalized.len();
    entry.sha256 = hash;
    entry.last_error.clear();
    SyncResult {
        list_ref,
        ok: true,
        changed,
        entry_count: normalized.len(),
        error: String::new(),
    }
}

pub fn referenced_list_refs(cfg: &PluginConfig) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    for p in cfg.routing_profiles.values() {
        if !p.enabled {
            continue;
        }
        for r in p.parsed_rules() {
            let trimmed = r.list.trim();
            if !trimmed.is_empty() && trimmed != "manual" {
                refs.insert(trimmed.to_string());
            }
        }
    }
    for c in cfg.clients.values() {
        if !c.enabled {
            continue;
        }
        for r in c.parsed_custom_routes() {
            let trimmed = r.list.trim();
            if !trimmed.is_empty() && trimmed != "manual" {
                refs.insert(trimmed.to_string());
            }
        }
    }
    for raw in cfg.general.sub_preset_lists.split(',') {
        let t = raw.trim();
        if !t.is_empty() {
            if t.contains('/') {
                refs.insert(t.to_string());
            } else if let Some(m) = crate::lists::find_meta_by_id(t) {
                refs.insert(format!("{}/{}", m.category, m.id));
            }
        }
    }
    refs
}

pub fn sync_lists_for_config(
    cfg: &PluginConfig,
    lists_dir: &str,
    only_ref: Option<&str>,
    force: bool,
) -> (Vec<SyncResult>, bool) {
    let mut meta = load_sync_meta(lists_dir);
    let mut results = Vec::new();
    let mut any_changed = false;
    let now = now_secs();

    if let Some(target) = only_ref.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let res = if let Some(tag) = target.strip_prefix("custom/") {
            if let Some(rl) = cfg.routing_lists.values().find(|l| l.tag == tag) {
                sync_custom_list(rl, lists_dir, &mut meta)
            } else {
                SyncResult {
                    list_ref: target.to_string(),
                    ok: false,
                    changed: false,
                    entry_count: 0,
                    error: "Custom list not found".into(),
                }
            }
        } else if let Some((cat, id)) = target.split_once('/') {
            sync_preset_list(cat, id, lists_dir, &mut meta)
        } else {
            SyncResult {
                list_ref: target.to_string(),
                ok: false,
                changed: false,
                entry_count: 0,
                error: "Expected <category>/<id> or custom/<tag>".into(),
            }
        };
        if res.changed {
            any_changed = true;
        }
        results.push(res);
        let _ = save_sync_meta(lists_dir, &meta);
        return (results, any_changed);
    }

    // 1. Custom lists
    for rl in cfg.routing_lists.values() {
        if !rl.enabled || rl.tag.is_empty() {
            continue;
        }
        let key = format!("custom/{}", rl.tag);
        let due = force
            || rl.source_type == "inline"
            || (rl.refresh_interval_hours > 0
                && now.saturating_sub(meta.get(&key).map(|e| e.last_sync_ts).unwrap_or(0))
                    >= (rl.refresh_interval_hours as u64) * 3600);
        if due {
            let res = sync_custom_list(rl, lists_dir, &mut meta);
            if res.changed {
                any_changed = true;
            }
            results.push(res);
        }
    }

    // 2. Referenced preset lists (refresh every 24h by default)
    for r in referenced_list_refs(cfg) {
        if r.starts_with("custom/") {
            continue;
        }
        if let Some((cat, id)) = r.split_once('/') {
            let due = force
                || now.saturating_sub(meta.get(&r).map(|e| e.last_sync_ts).unwrap_or(0)) >= 86400;
            if due {
                let res = sync_preset_list(cat, id, lists_dir, &mut meta);
                if res.changed {
                    any_changed = true;
                }
                results.push(res);
            }
        }
    }

    let _ = save_sync_meta(lists_dir, &meta);
    (results, any_changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_subscription_formats() {
        let clash = "payload:\n  - 'DOMAIN-SUFFIX,openai.com'\n  - 'DOMAIN,api.claude.ai'\n  - 'IP-CIDR,160.79.104.0/21,no-resolve'\n  - 'PROCESS-NAME,curl'\n";
        let cp = parse_feed_body(clash, "auto");
        assert!(cp.contains(&"openai.com".to_string()));
        assert!(cp.contains(&"full:api.claude.ai".to_string()));
        assert!(cp.contains(&"160.79.104.0/21".to_string()));
        assert!(!cp.iter().any(|s| s.contains("curl")));

        let singbox = r#"{"version":2,"rules":[{"domain":["a.example"],"domain_suffix":["b.example"],"domain_keyword":["gpt"],"ip_cidr":["1.1.1.0/24"]}]}"#;
        let sp = parse_feed_body(singbox, "auto");
        assert!(sp.contains(&"full:a.example".to_string()));
        assert!(sp.contains(&"b.example".to_string()));
        assert!(sp.contains(&"keyword:gpt".to_string()));
        assert!(sp.contains(&"1.1.1.0/24".to_string()));

        let v2ray = "domain:example.com @cn\nfull:exact.example.com\nkeyword:openai\ninclude:other\n";
        let vp = parse_feed_body(v2ray, "auto");
        assert_eq!(vp, vec!["example.com", "full:exact.example.com", "keyword:openai"]);

        let adblock = "||ads.example.com^\n0.0.0.0 tracker.example.net\nserver=/bad.org/127.0.0.1\n@@||allow.example.com^\n";
        let ap = parse_feed_body(adblock, "auto");
        assert_eq!(ap, vec!["ads.example.com", "tracker.example.net", "bad.org"]);

        let ip_json = r#"{"prefixes":[{"ipv4Prefix":"10.0.0.0/8"},{"ipv6Prefix":"2001:db8::/32"}]}"#;
        let ip = parse_feed_body(ip_json, "auto");
        assert_eq!(ip, vec!["10.0.0.0/8", "2001:db8::/32"]);

        let ripe = r#"{"data":{"prefixes":[{"prefix":"1.1.1.0/24"},{"prefix":"2606:4700::/32"}]}}"#;
        let rp = parse_feed_body(ripe, "ip_json");
        assert_eq!(rp, vec!["1.1.1.0/24", "2606:4700::/32"]);

        let surge = "DOMAIN-SUFFIX,netflix.com\nIP-CIDR,23.246.0.0/18,no-resolve\nHOST-SUFFIX,nflxvideo.net,JP\n";
        let sgp = parse_feed_body(surge, "auto");
        assert!(sgp.contains(&"netflix.com".to_string()));
        assert!(sgp.contains(&"23.246.0.0/18".to_string()));
        assert!(sgp.contains(&"nflxvideo.net".to_string()));
    }

    #[test]
    fn collapses_v4_v6_and_applies_excludes() {
        let raw = vec![
            "192.0.2.0/25".to_string(),
            "192.0.2.128/25".to_string(),
            "192.0.2.1/32".to_string(),
            "2001:db8:0::/49".to_string(),
            "2001:db8:0:8000::/49".to_string(),
            "openai.com".to_string(),
            "skip.example.com".to_string(),
        ];
        let out = normalize_and_filter(&raw, "mixed", &["skip.example.com".to_string()]);
        assert_eq!(out, vec!["192.0.2.0/24", "2001:db8::/48", "openai.com"]);
    }
}
