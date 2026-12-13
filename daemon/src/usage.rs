use crate::config::{ClientConfig, PluginConfig};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DEFAULT_USAGE_FILE: &str = "/var/db/selfservicevpn_usage.json";
pub const BYTES_PER_GB: u64 = 1_073_741_824;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClientUsage {
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    /// Last observed raw protocol counters so daemon restarts don't double-count.
    #[serde(default)]
    pub last_xray_tx: u64,
    #[serde(default)]
    pub last_xray_rx: u64,
    #[serde(default)]
    pub last_hy2_tx: u64,
    #[serde(default)]
    pub last_hy2_rx: u64,
    #[serde(default)]
    pub last_awg_tx: u64,
    #[serde(default)]
    pub last_awg_rx: u64,
    #[serde(default)]
    pub last_seen: u64,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub last_reset_ts: u64,
}

impl ClientUsage {
    pub fn total_bytes(&self) -> u64 {
        self.tx_bytes.saturating_add(self.rx_bytes)
    }
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Convert UNIX epoch seconds to UTC (year, month, day) using Howard Hinnant's civil_from_days algorithm.
pub fn epoch_to_ymd(secs: u64) -> (i64, u32, u32) {
    let z = (secs / 86400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32)
}

/// Parse "YYYY-MM-DD" to (year, month, day).
pub fn parse_ymd(s: &str) -> Option<(i64, u32, u32)> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let parts: Vec<&str> = t.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y = parts[0].parse::<i64>().ok()?;
    let m = parts[1].parse::<u32>().ok()?;
    let d = parts[2].parse::<u32>().ok()?;
    let max_d = days_in_month(y, m);
    if max_d == 0 || d < 1 || d > max_d {
        return None;
    }
    Some((y, m, d))
}

/// Convert "YYYY-MM-DD" (end of day 23:59:59 UTC) to UNIX epoch for Subscription-Userinfo expire=.
pub fn expiry_to_epoch(s: &str) -> Option<u64> {
    let (y, m, d) = parse_ymd(s)?;
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let m_adj = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * m_adj + 2) / 5 + (d as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + (doe as i64) - 719_468;
    if days < 0 {
        return None;
    }
    Some((days as u64) * 86400 + 86399)
}

fn ymd_to_epoch_start(y: i64, m: u32, d: u32) -> Option<u64> {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let m_adj = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * m_adj + 2) / 5 + (d as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + (doe as i64) - 719_468;
    if days < 0 {
        return None;
    }
    Some((days as u64) * 86400)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Compute the UTC 00:00:00 epoch of the most recent scheduled reset boundary <= `now`.
/// `reset_day` is 1..=7 (ISO weekday, 1=Mon..7=Sun) for `weekly`, and 1..=31 for `monthly`.
pub fn latest_reset_boundary(period: &str, reset_day: u32, now: u64) -> Option<u64> {
    let day_start = (now / 86400) * 86400;
    match period.trim().to_lowercase().as_str() {
        "" | "none" => None,
        "daily" => Some(day_start),
        "weekly" => {
            // 1970-01-01 was Thursday (ISO weekday 4).
            let days_since_epoch = now / 86400;
            let iso_wd = (((days_since_epoch + 3) % 7) + 1) as u32; // 1=Mon..7=Sun
            let target = reset_day.clamp(1, 7);
            let back = (iso_wd + 7 - target) % 7;
            Some(day_start.saturating_sub((back as u64) * 86400))
        }
        "monthly" => {
            let (y, m, d) = epoch_to_ymd(now);
            let target_this = reset_day.clamp(1, 31).min(days_in_month(y, m));
            if d >= target_this {
                ymd_to_epoch_start(y, m, target_this)
            } else {
                let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
                let target_prev = reset_day.clamp(1, 31).min(days_in_month(py, pm));
                ymd_to_epoch_start(py, pm, target_prev)
            }
        }
        _ => None,
    }
}

/// Apply scheduled quota resets to clients whose period boundary has passed since `last_reset_ts`.
/// Deliberately preserves `last_xray_*`, `last_hy2_*`, `last_awg_*` baselines so running services'
/// cumulative counters are NOT re-counted after a reset.
pub fn apply_scheduled_resets(
    cfg: &PluginConfig,
    usage: &mut BTreeMap<String, ClientUsage>,
    now: u64,
) -> Vec<String> {
    let mut reset_uuids = Vec::new();
    for (uuid, client) in &cfg.clients {
        let (period, day) = if !client.quota_reset_period.is_empty()
            && client.quota_reset_period != "none"
        {
            (client.quota_reset_period.as_str(), client.quota_reset_day)
        } else if let Some(user) = cfg.users.get(&client.owner_user).or_else(|| {
            cfg.users
                .values()
                .find(|u| !client.owner_user.is_empty() && u.username == client.owner_user)
        }) {
            (user.quota_reset_period.as_str(), user.quota_reset_day)
        } else {
            continue;
        };
        let Some(boundary) = latest_reset_boundary(period, day, now) else {
            continue;
        };
        let entry = usage.entry(uuid.clone()).or_default();
        if entry.last_reset_ts == 0 {
            // Initialize baseline on first observation without wiping existing accumulated usage.
            entry.last_reset_ts = now;
            continue;
        }
        if entry.last_reset_ts < boundary {
            entry.tx_bytes = 0;
            entry.rx_bytes = 0;
            entry.last_reset_ts = now;
            reset_uuids.push(uuid.clone());
        }
    }
    reset_uuids
}

/// Returns true if the client's expiry_date is strictly before today (UTC).
pub fn is_client_expired(client: &ClientConfig, now_secs: u64) -> bool {
    let Some(exp) = parse_ymd(&client.expiry_date) else {
        return false;
    };
    let today = epoch_to_ymd(now_secs);
    exp < today
}

/// Returns true if the user's expiry_date is strictly before today (UTC).
pub fn is_user_expired(user: &crate::config::UserConfig, now_secs: u64) -> bool {
    let Some(exp) = parse_ymd(&user.expiry_date) else {
        return false;
    };
    let today = epoch_to_ymd(now_secs);
    exp < today
}

/// Returns true if the client has a positive quota_gb and has reached or exceeded it.
pub fn is_client_over_quota(
    client: &ClientConfig,
    usage: &BTreeMap<String, ClientUsage>,
) -> bool {
    if client.quota_gb == 0 {
        return false;
    }
    let limit = client.quota_gb.saturating_mul(BYTES_PER_GB);
    let used = usage.get(&client.uuid).map(|u| u.total_bytes()).unwrap_or(0);
    used >= limit
}

/// Returns None if active, or Some("disabled" | "expired" | "over_quota") if blocked.
pub fn client_block_reason(
    client: &ClientConfig,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> Option<&'static str> {
    if !client.enabled {
        return Some("disabled");
    }
    if is_client_expired(client, now_secs) {
        return Some("expired");
    }
    if is_client_over_quota(client, usage) {
        return Some("over_quota");
    }
    None
}

/// Same as `client_block_reason`, plus owner `UserConfig` enabled and aggregate `quota_gb` checks.
pub fn client_block_reason_for_cfg(
    cfg: &PluginConfig,
    client: &ClientConfig,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> Option<&'static str> {
    if let Some(reason) = client_block_reason(client, usage, now_secs) {
        return Some(reason);
    }
    if !client.owner_user.is_empty() {
        let user_opt = cfg.users.get(&client.owner_user).or_else(|| {
            cfg.users
                .values()
                .find(|u| u.username.eq_ignore_ascii_case(&client.owner_user))
        });
        if let Some(user) = user_opt {
            if !user.enabled {
                return Some("user_disabled");
            }
            if is_user_expired(user, now_secs) {
                return Some("user_expired");
            }
            if user.quota_gb > 0 {
                let limit = user.quota_gb.saturating_mul(BYTES_PER_GB);
                let total_used: u64 = cfg
                    .clients
                    .values()
                    .filter(|c| {
                        c.owner_user == user.uuid
                            || (!user.username.is_empty()
                                && c.owner_user.eq_ignore_ascii_case(&user.username))
                    })
                    .map(|c| usage.get(&c.uuid).map(|u| u.total_bytes()).unwrap_or(0))
                    .fold(0u64, |acc, v| acc.saturating_add(v));
                if total_used >= limit {
                    return Some("user_over_quota");
                }
            }
        }
    }
    None
}

pub fn load_usage<P: AsRef<Path>>(path: P) -> BTreeMap<String, ClientUsage> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_usage<P: AsRef<Path>>(
    path: P,
    usage: &BTreeMap<String, ClientUsage>,
) -> Result<(), String> {
    let json = serde_json::to_string_pretty(usage).map_err(|e| e.to_string())?;
    crate::write_atomic(&path.as_ref().to_string_lossy(), &json, 0o600)
}

fn delta(cur: u64, prev: u64) -> u64 {
    if cur >= prev {
        cur - prev
    } else {
        // Counter reset (daemon/service restarted)
        cur
    }
}

/// Poll Xray stats via `xray api statsquery -s 127.0.0.1:<api_port>`.
/// Returns map of email -> (tx_uplink, rx_downlink).
fn poll_xray_stats(xray_bin: &str, api_port: u16) -> BTreeMap<String, (u64, u64)> {
    let mut out = BTreeMap::new();
    let server = format!("127.0.0.1:{}", api_port);
    let Ok(res) = Command::new(xray_bin)
        .args(["api", "statsquery", "-s", &server, "-pattern", "user>>>"])
        .output()
    else {
        return out;
    };
    if !res.status.success() {
        return out;
    }
    let text = String::from_utf8_lossy(&res.stdout);
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return out;
    };
    if let Some(arr) = v.get("stat").and_then(|s| s.as_array()) {
        for item in arr {
            let name = item.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let val = item
                .get("value")
                .and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
                .unwrap_or(0);
            // Format: user>>><email>>>>traffic>>>uplink|downlink
            let parts: Vec<&str> = name.split(">>>").collect();
            if parts.len() == 4 && parts[0] == "user" && parts[2] == "traffic" {
                let entry = out.entry(parts[1].to_string()).or_insert((0u64, 0u64));
                if parts[3] == "uplink" {
                    entry.0 = val;
                } else if parts[3] == "downlink" {
                    entry.1 = val;
                }
            }
        }
    }
    out
}

/// Decode HTTP/1.1 `Transfer-Encoding: chunked` body operating on raw bytes so chunk boundaries
/// inside multi-byte UTF-8 sequences never panic.
pub fn decode_chunked_body_bytes(raw_body: &[u8]) -> String {
    let mut out = Vec::new();
    let mut rest = raw_body;
    while let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
        let size_line = &rest[..pos];
        let after_size = &rest[pos + 2..];
        let size_str = std::str::from_utf8(size_line).unwrap_or("");
        let size_hex = size_str.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(size_hex, 16) else {
            break;
        };
        if len == 0 || after_size.len() < len {
            break;
        }
        out.extend_from_slice(&after_size[..len]);
        let rem = &after_size[len..];
        rest = rem.strip_prefix(b"\r\n").unwrap_or(rem);
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Decode HTTP/1.1 `Transfer-Encoding: chunked` body (e.g., Go `net/http` responses from Hysteria2).
pub fn decode_chunked_body(raw_body: &str) -> String {
    decode_chunked_body_bytes(raw_body.as_bytes())
}

/// Poll Hysteria2 HTTP traffic stats (`GET /traffic`).
/// Returns map of auth_id -> (tx, rx).
fn poll_hysteria_stats(listen: &str, secret: &str) -> BTreeMap<String, (u64, u64)> {
    let mut out = BTreeMap::new();
    let Ok(mut s) = TcpStream::connect(listen) else {
        return out;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let mut req = format!("GET /traffic HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n", listen);
    if !secret.is_empty() {
        req.push_str(&format!("Authorization: {}\r\n", secret));
    }
    req.push_str("\r\n");
    if s.write_all(req.as_bytes()).is_err() {
        return out;
    }
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf);
    let raw = String::from_utf8_lossy(&buf);
    let Some((headers, body_raw)) = raw.split_once("\r\n\r\n") else {
        return out;
    };
    let is_chunked = headers.lines().any(|l| {
        let low = l.to_ascii_lowercase();
        low.starts_with("transfer-encoding:") && low.contains("chunked")
    });
    let decoded_body;
    let body = if is_chunked {
        decoded_body = decode_chunked_body(body_raw);
        decoded_body.as_str()
    } else {
        body_raw
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(body) else {
        return out;
    };
    if let Some(obj) = v.as_object() {
        for (user, stats) in obj {
            let tx = stats.get("tx").and_then(|x| x.as_u64()).unwrap_or(0);
            let rx = stats.get("rx").and_then(|x| x.as_u64()).unwrap_or(0);
            out.insert(user.clone(), (tx, rx));
        }
    }
    out
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    let h = hex.trim();
    if h.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Parse WireGuard / AmneziaWG UAPI `get=1` output into `peer_pubkey_b64 -> (tx, rx, latest_handshake_epoch)`.
pub fn parse_awg_uapi_get(raw: &str) -> BTreeMap<String, (u64, u64, u64)> {
    use base64::Engine;
    let mut out = BTreeMap::new();
    let mut cur_pub = String::new();
    let mut cur_tx = 0u64;
    let mut cur_rx = 0u64;
    let mut cur_hs = 0u64;

    for line in raw.lines() {
        let Some((k, v)) = line.trim().split_once('=') else {
            continue;
        };
        match k {
            "public_key" => {
                if !cur_pub.is_empty() {
                    out.insert(cur_pub.clone(), (cur_tx, cur_rx, cur_hs));
                }
                cur_pub = decode_hex_32(v)
                    .map(|b| base64::engine::general_purpose::STANDARD.encode(b))
                    .unwrap_or_default();
                cur_tx = 0;
                cur_rx = 0;
                cur_hs = 0;
            }
            "tx_bytes" if !cur_pub.is_empty() => {
                cur_tx = v.parse::<u64>().unwrap_or(0);
            }
            "rx_bytes" if !cur_pub.is_empty() => {
                cur_rx = v.parse::<u64>().unwrap_or(0);
            }
            "last_handshake_time_sec" if !cur_pub.is_empty() => {
                cur_hs = v.parse::<u64>().unwrap_or(0);
            }
            _ => {}
        }
    }
    if !cur_pub.is_empty() {
        out.insert(cur_pub, (cur_tx, cur_rx, cur_hs));
    }
    out
}

/// Poll AmneziaWG peer transfer & latest handshake via `awg show <iface> dump`,
/// falling back on FreeBSD/OPNsense to the `amneziawg-go` UAPI Unix socket (`/var/run/amneziawg/<iface>.sock`).
/// Returns map of peer_pubkey -> (tx, rx, latest_handshake_epoch).
fn poll_awg_stats(iface: &str) -> BTreeMap<String, (u64, u64, u64)> {
    let mut out = BTreeMap::new();
    if let Ok(res) = Command::new("awg").args(["show", iface, "dump"]).output() {
        if res.status.success() {
            let text = String::from_utf8_lossy(&res.stdout);
            for line in text.lines().skip(1) {
                let cols: Vec<&str> = line.split('\t').collect();
                if cols.len() >= 7 {
                    let pubkey = cols[0].trim().to_string();
                    let hs = cols[4].trim().parse::<u64>().unwrap_or(0);
                    let rx = cols[5].trim().parse::<u64>().unwrap_or(0);
                    let tx = cols[6].trim().parse::<u64>().unwrap_or(0);
                    if !pubkey.is_empty() {
                        out.insert(pubkey, (tx, rx, hs));
                    }
                }
            }
            return out;
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        for sock_path in [
            format!("/var/run/amneziawg/{}.sock", iface),
            format!("/var/run/wireguard/{}.sock", iface),
        ] {
            if let Ok(mut sock) = UnixStream::connect(&sock_path) {
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = sock.set_write_timeout(Some(Duration::from_secs(2)));
                if sock.write_all(b"get=1\n\n").is_ok() {
                    let mut buf = Vec::new();
                    let _ = sock.read_to_end(&mut buf);
                    let parsed = parse_awg_uapi_get(&String::from_utf8_lossy(&buf));
                    if !parsed.is_empty() {
                        return parsed;
                    }
                }
            }
        }
    }

    out
}

/// Poll all active protocols, merge deltas into persistent usage map, and return true if any client crossed quota.
pub fn poll_and_update_usage(
    cfg: &PluginConfig,
    usage: &mut BTreeMap<String, ClientUsage>,
) -> bool {
    let now = now_epoch();
    let g = &cfg.general;

    let xray_map = if g.xray_enabled {
        poll_xray_stats(&g.xray_binary, g.xray_api_port)
    } else {
        BTreeMap::new()
    };
    let hy2_map = if g.hysteria_enabled && !g.hysteria_stats_listen.is_empty() {
        poll_hysteria_stats(&g.hysteria_stats_listen, &g.hysteria_stats_secret)
    } else {
        BTreeMap::new()
    };
    let awg_map = if g.awg_enabled && !g.awg_interface.is_empty() {
        poll_awg_stats(&g.awg_interface)
    } else {
        BTreeMap::new()
    };

    let user_over_quota = |cfg: &PluginConfig, usage: &BTreeMap<String, ClientUsage>, user: &crate::config::UserConfig| -> bool {
        if user.quota_gb == 0 {
            return false;
        }
        let limit = user.quota_gb.saturating_mul(BYTES_PER_GB);
        let total = cfg
            .clients
            .values()
            .filter(|c| {
                c.owner_user == user.uuid
                    || (!user.username.is_empty() && c.owner_user.eq_ignore_ascii_case(&user.username))
            })
            .map(|c| usage.get(&c.uuid).map(|u| u.total_bytes()).unwrap_or(0))
            .fold(0u64, |acc, v| acc.saturating_add(v));
        total >= limit
    };
    let users_was_over: BTreeMap<String, bool> = cfg
        .users
        .iter()
        .map(|(uid, u)| (uid.clone(), user_over_quota(cfg, usage, u)))
        .collect();

    let mut newly_over_quota = false;

    for (uuid, client) in &cfg.clients {
        let was_over = is_client_over_quota(client, usage);
        let u = usage.entry(uuid.clone()).or_default();
        let mut active = false;

        // Xray email format matches render.rs (`xray_client_email`), falling back to legacy `client:<name>`
        let xray_email = crate::render::xray_client_email(client);
        let legacy_email = format!("client:{}", client.name);
        if let Some(&(tx, rx)) = xray_map.get(&xray_email).or_else(|| xray_map.get(&legacy_email)) {
            let dtx = delta(tx, u.last_xray_tx);
            let drx = delta(rx, u.last_xray_rx);
            if dtx > 0 || drx > 0 {
                u.tx_bytes = u.tx_bytes.saturating_add(dtx);
                u.rx_bytes = u.rx_bytes.saturating_add(drx);
                u.last_seen = now;
                active = true;
            }
            u.last_xray_tx = tx;
            u.last_xray_rx = rx;
        }

        // Hysteria2 auth id matches client.hysteria_username
        if !client.hysteria_username.is_empty() {
            if let Some(&(tx, rx)) = hy2_map.get(&client.hysteria_username) {
                let dtx = delta(tx, u.last_hy2_tx);
                let drx = delta(rx, u.last_hy2_rx);
                if dtx > 0 || drx > 0 {
                    u.tx_bytes = u.tx_bytes.saturating_add(dtx);
                    u.rx_bytes = u.rx_bytes.saturating_add(drx);
                    u.last_seen = now;
                    active = true;
                }
                u.last_hy2_tx = tx;
                u.last_hy2_rx = rx;
            }
        }

        // AmneziaWG peer pubkey
        if !client.awg_public_key.is_empty() {
            if let Some(&(tx, rx, hs)) = awg_map.get(&client.awg_public_key) {
                let dtx = delta(tx, u.last_awg_tx);
                let drx = delta(rx, u.last_awg_rx);
                if dtx > 0 || drx > 0 {
                    u.tx_bytes = u.tx_bytes.saturating_add(dtx);
                    u.rx_bytes = u.rx_bytes.saturating_add(drx);
                }
                if hs > u.last_seen {
                    u.last_seen = hs;
                }
                if hs > 0 && now.saturating_sub(hs) <= 180 {
                    active = true;
                }
                u.last_awg_tx = tx;
                u.last_awg_rx = rx;
            }
        }

        u.online = active || (u.last_seen > 0 && now.saturating_sub(u.last_seen) <= 180);

        if !was_over && is_client_over_quota(client, usage) {
            newly_over_quota = true;
        }
    }

    for (uid, user) in &cfg.users {
        if !users_was_over.get(uid).copied().unwrap_or(false) && user_over_quota(cfg, usage, user) {
            newly_over_quota = true;
        }
    }

    newly_over_quota
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_chunked_body_parses_multi_chunk_json() {
        let chunked = "d\r\n{\"alice\":{\"tx\r\ne\r\n\":10,\"rx\":20}}\r\n0\r\n\r\n";
        let decoded = decode_chunked_body(chunked);
        assert_eq!(decoded, "{\"alice\":{\"tx\":10,\"rx\":20}}");
    }

    #[test]
    fn client_block_reason_for_cfg_enforces_user_quota_and_disabled_owner() {
        use crate::config::UserConfig;
        let mut cfg = PluginConfig::default();
        cfg.users.insert(
            "u1".into(),
            UserConfig {
                uuid: "u1".into(),
                enabled: true,
                quota_gb: 10,
                ..Default::default()
            },
        );
        let c1 = ClientConfig {
            uuid: "c1".into(),
            enabled: true,
            owner_user: "u1".into(),
            ..Default::default()
        };
        let c2 = ClientConfig {
            uuid: "c2".into(),
            enabled: true,
            owner_user: "u1".into(),
            ..Default::default()
        };
        cfg.clients.insert("c1".into(), c1.clone());
        cfg.clients.insert("c2".into(), c2);

        let mut usage = BTreeMap::new();
        usage.insert(
            "c1".into(),
            ClientUsage {
                tx_bytes: 6 * BYTES_PER_GB,
                ..Default::default()
            },
        );
        usage.insert(
            "c2".into(),
            ClientUsage {
                rx_bytes: 4 * BYTES_PER_GB,
                ..Default::default()
            },
        );

        assert_eq!(
            client_block_reason_for_cfg(&cfg, &c1, &usage, 1_700_000_000),
            Some("user_over_quota")
        );
        cfg.users.get_mut("u1").unwrap().enabled = false;
        assert_eq!(
            client_block_reason_for_cfg(&cfg, &c1, &usage, 1_700_000_000),
            Some("user_disabled")
        );
    }

    #[test]
    fn test_latest_reset_boundary_and_apply() {
        // 2024-03-15 12:00:00 UTC (Friday, ISO weekday 5)
        let now = ymd_to_epoch_start(2024, 3, 15).unwrap() + 12 * 3600;
        assert_eq!(latest_reset_boundary("none", 1, now), None);
        assert_eq!(
            latest_reset_boundary("daily", 1, now),
            ymd_to_epoch_start(2024, 3, 15)
        );
        // Weekly reset on Monday (1) -> 2024-03-11
        assert_eq!(
            latest_reset_boundary("weekly", 1, now),
            ymd_to_epoch_start(2024, 3, 11)
        );
        // Monthly reset on 1st -> 2024-03-01
        assert_eq!(
            latest_reset_boundary("monthly", 1, now),
            ymd_to_epoch_start(2024, 3, 1)
        );
        // Monthly reset on 31st -> Feb 2024 (leap year) clamped to Feb 29
        assert_eq!(
            latest_reset_boundary("monthly", 31, now),
            ymd_to_epoch_start(2024, 2, 29)
        );

        let mut cfg = PluginConfig::default();
        cfg.clients.insert(
            "c1".into(),
            ClientConfig {
                uuid: "c1".into(),
                enabled: true,
                quota_reset_period: "daily".into(),
                quota_reset_day: 1,
                ..Default::default()
            },
        );
        let mut usage = BTreeMap::new();
        usage.insert(
            "c1".into(),
            ClientUsage {
                tx_bytes: 500,
                rx_bytes: 900,
                last_xray_tx: 500,
                last_hy2_tx: 200,
                last_awg_tx: 100,
                last_reset_ts: ymd_to_epoch_start(2024, 3, 14).unwrap(),
                ..Default::default()
            },
        );
        let reset = apply_scheduled_resets(&cfg, &mut usage, now);
        assert_eq!(reset, vec!["c1".to_string()]);
        let u = usage.get("c1").unwrap();
        assert_eq!(u.tx_bytes, 0);
        assert_eq!(u.rx_bytes, 0);
        // Raw daemon baselines MUST be preserved so running counters are not double-counted
        assert_eq!(u.last_xray_tx, 500);
        assert_eq!(u.last_hy2_tx, 200);
        assert_eq!(u.last_awg_tx, 100);
        assert_eq!(u.last_reset_ts, now);
    }

    #[test]
    fn test_user_expiry_and_unattached_isolation() {
        use crate::config::UserConfig;
        let now = ymd_to_epoch_start(2026, 6, 15).unwrap() + 3600;
        let mut cfg = PluginConfig::default();
        cfg.users.insert(
            "u-exp".into(),
            UserConfig {
                uuid: "u-exp".into(),
                enabled: true,
                expiry_date: "2026-06-14".into(),
                ..Default::default()
            },
        );
        cfg.users.insert(
            "u-fut".into(),
            UserConfig {
                uuid: "u-fut".into(),
                enabled: true,
                expiry_date: "2026-12-31".into(),
                ..Default::default()
            },
        );
        let c_attached_expired_user = ClientConfig {
            uuid: "c1".into(),
            enabled: true,
            owner_user: "u-exp".into(),
            expiry_date: "2026-12-31".into(),
            ..Default::default()
        };
        let c_attached_earlier_device = ClientConfig {
            uuid: "c2".into(),
            enabled: true,
            owner_user: "u-fut".into(),
            expiry_date: "2026-06-01".into(),
            ..Default::default()
        };
        let c_unattached = ClientConfig {
            uuid: "c3".into(),
            enabled: true,
            owner_user: String::new(),
            expiry_date: String::new(),
            ..Default::default()
        };
        let usage = BTreeMap::new();

        assert!(is_user_expired(cfg.users.get("u-exp").unwrap(), now));
        assert!(!is_user_expired(cfg.users.get("u-fut").unwrap(), now));
        assert_eq!(
            client_block_reason_for_cfg(&cfg, &c_attached_expired_user, &usage, now),
            Some("user_expired")
        );
        assert_eq!(
            client_block_reason_for_cfg(&cfg, &c_attached_earlier_device, &usage, now),
            Some("expired")
        );
        assert_eq!(
            client_block_reason_for_cfg(&cfg, &c_unattached, &usage, now),
            None
        );
    }

    #[test]
    fn parse_awg_uapi_get_converts_hex_pubkey_to_base64_and_reads_counters() {
        let uapi = "\
private_key=0000000000000000000000000000000000000000000000000000000000000000
listen_port=443
public_key=a5ae56a5eeec9f4dc96ed0b34bed910b2b40233117cbc5b23591a702131baa1c
tx_bytes=4096
rx_bytes=8192
last_handshake_time_sec=1700000123
errno=0

";
        let m = parse_awg_uapi_get(uapi);
        assert_eq!(
            m.get("pa5Wpe7sn03JbtCzS+2RCytAIzEXy8WyNZGnAhMbqhw="),
            Some(&(4096, 8192, 1700000123))
        );
    }

    #[test]
    fn decode_chunked_body_bytes_handles_split_utf8_and_parse_ymd_validates_month_days() {
        // "é" is [0xC3, 0xA9] split across two HTTP chunks.
        let raw = b"1\r\n\xc3\r\n1\r\n\xa9\r\n0\r\n\r\n";
        assert_eq!(decode_chunked_body_bytes(raw), "é");
        assert!(parse_ymd("2026-02-31").is_none());
        assert!(parse_ymd("2024-02-29").is_some());
        assert!(parse_ymd("2026-02-29").is_none());
    }
}
