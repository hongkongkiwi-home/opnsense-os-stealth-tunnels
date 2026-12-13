use crate::config::{load_from_opnsense_xml, PluginConfig};
use crate::exitnode::{load_health_state, resolve_for_client, ExitNodeHealth};
use crate::exporter::{
    build_clash_yaml, build_loon_subscription, build_qx_subscription, build_singbox_subscription,
    build_surge_subscription, export_client_bundle, resolve_effective_backups,
};
use crate::usage::{
    client_block_reason_for_cfg, expiry_to_epoch, load_usage, now_epoch, ClientUsage, BYTES_PER_GB,
    DEFAULT_USAGE_FILE,
};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const MAX_CONCURRENT_CONNS: usize = 64;
const MAX_REQUEST_BYTES: usize = 65_536;
const LOGIN_MAX_FAILS: u32 = 5;
const LOGIN_WINDOW_SECS: u64 = 300;
const SUB_MAX_HITS: u32 = 60;
const SUB_WINDOW_SECS: u64 = 60;
const DEFAULT_HWID_FILE: &str = "/var/db/stealthtunnels_hwid.json";
const PORTAL_CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'";

const PORTAL_HTML: &str = include_str!("portal.html");

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct HwidRecord {
    hwid: String,
    #[serde(default)]
    device_os: String,
    #[serde(default)]
    device_model: String,
    #[serde(default)]
    last_ip: String,
    #[serde(default)]
    last_seen: u64,
}

fn load_hwid_store(path: &str) -> BTreeMap<String, Vec<HwidRecord>> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn hwid_store_lock() -> &'static Mutex<()> {
    use std::sync::OnceLock;
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn magic_links_lock() -> &'static Mutex<()> {
    use std::sync::OnceLock;
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn save_hwid_store(path: &str, store: &BTreeMap<String, Vec<HwidRecord>>) -> Result<(), String> {
    let data = serde_json::to_string(store).map_err(|e| e.to_string())?;
    crate::write_atomic(path, &data, 0o600)
}

struct HwidRequest<'a> {
    token: &'a str,
    hwid: &'a str,
    device_os: &'a str,
    device_model: &'a str,
    client_ip: &'a str,
    max_devices: u32,
    now: u64,
}

/// Pure HWID enforcement helper: records/updates `hwid` for `token` and enforces `max_devices` (0 = unlimited).
fn check_and_record_hwid(
    store: &mut BTreeMap<String, Vec<HwidRecord>>,
    req: HwidRequest<'_>,
) -> Result<bool, &'static str> {
    let h = req.hwid.trim();
    if h.is_empty() {
        return Ok(false);
    }
    if h.len() > 128 {
        return Err("Invalid HWID header");
    }
    let list = store.entry(req.token.to_string()).or_default();
    if let Some(rec) = list.iter_mut().find(|r| r.hwid == h) {
        rec.device_os = req.device_os.chars().take(64).collect();
        rec.device_model = req.device_model.chars().take(64).collect();
        rec.last_ip = req.client_ip.chars().take(64).collect();
        rec.last_seen = req.now;
        return Ok(true);
    }
    if req.max_devices > 0 && list.len() >= req.max_devices as usize {
        return Err("Subscription device limit reached");
    }
    list.push(HwidRecord {
        hwid: h.to_string(),
        device_os: req.device_os.chars().take(64).collect(),
        device_model: req.device_model.chars().take(64).collect(),
        last_ip: req.client_ip.chars().take(64).collect(),
        last_seen: req.now,
    });
    Ok(true)
}

fn is_valid_forward_auth_user(u: &str) -> bool {
    !u.is_empty()
        && u.len() <= 64
        && u.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'@' | b'-'))
}

fn check_same_origin(
    method: &str,
    _path: &str,
    sec_fetch_site: &str,
    origin: &str,
    effective_host: &str,
) -> bool {
    if !matches!(method, "POST" | "PUT" | "DELETE") {
        return true;
    }
    if !sec_fetch_site.is_empty()
        && !sec_fetch_site.eq_ignore_ascii_case("same-origin")
        && !sec_fetch_site.eq_ignore_ascii_case("none")
    {
        return false;
    }
    if !origin.is_empty() {
        if effective_host.is_empty() {
            return false;
        }
        let origin_host = origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"))
            .unwrap_or(origin)
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("");
        if !origin_host.eq_ignore_ascii_case(effective_host) {
            return false;
        }
        return true;
    }
    if !sec_fetch_site.is_empty() {
        return true;
    }
    false
}

fn escape_prom_label(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn render_prometheus_metrics(
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
) -> String {
    let mut out = String::new();
    let online = usage.values().filter(|u| u.online).count();
    let healthy_nodes = health.values().filter(|h| h.healthy).count();
    out.push_str("# HELP stealthtunnels_clients_total Total configured VPN clients.\n");
    out.push_str("# TYPE stealthtunnels_clients_total gauge\n");
    out.push_str(&format!("stealthtunnels_clients_total {}\n", cfg.clients.len()));
    out.push_str("# HELP stealthtunnels_clients_online Currently online VPN clients.\n");
    out.push_str("# TYPE stealthtunnels_clients_online gauge\n");
    out.push_str(&format!("stealthtunnels_clients_online {}\n", online));
    out.push_str("# HELP stealthtunnels_exitnodes_healthy Healthy upstream exit nodes.\n");
    out.push_str("# TYPE stealthtunnels_exitnodes_healthy gauge\n");
    out.push_str(&format!("stealthtunnels_exitnodes_healthy {}\n", healthy_nodes));
    out.push_str("# TYPE stealthtunnels_client_tx_bytes counter\n");
    out.push_str("# TYPE stealthtunnels_client_rx_bytes counter\n");
    for (uuid, cl) in &cfg.clients {
        let name = escape_prom_label(&cl.name);
        let u = usage.get(uuid);
        let tx = u.map(|x| x.tx_bytes).unwrap_or(0);
        let rx = u.map(|x| x.rx_bytes).unwrap_or(0);
        out.push_str(&format!(
            "stealthtunnels_client_tx_bytes{{uuid=\"{}\",name=\"{}\"}} {}\n",
            escape_prom_label(uuid), name, tx
        ));
        out.push_str(&format!(
            "stealthtunnels_client_rx_bytes{{uuid=\"{}\",name=\"{}\"}} {}\n",
            escape_prom_label(uuid), name, rx
        ));
    }
    out.push_str("# TYPE stealthtunnels_exitnode_healthy gauge\n");
    out.push_str("# TYPE stealthtunnels_exitnode_rtt_ms gauge\n");
    out.push_str("# TYPE stealthtunnels_exitnode_mbps gauge\n");
    out.push_str("# TYPE stealthtunnels_exitnode_connections gauge\n");
    for (uuid, node) in &cfg.exit_nodes {
        let tag = escape_prom_label(&node.tag);
        let h = health.get(uuid);
        let ok = if h.map(|x| x.healthy).unwrap_or(false) { 1 } else { 0 };
        let rtt = h.and_then(|x| x.latency_ms).unwrap_or(0);
        let mbps = h.map(|x| x.current_mbps).unwrap_or(0.0);
        let conns = h.map(|x| x.active_connections).unwrap_or(0);
        out.push_str(&format!("stealthtunnels_exitnode_healthy{{tag=\"{}\"}} {}\n", tag, ok));
        out.push_str(&format!("stealthtunnels_exitnode_rtt_ms{{tag=\"{}\"}} {}\n", tag, rtt));
        out.push_str(&format!("stealthtunnels_exitnode_mbps{{tag=\"{}\"}} {:.2}\n", tag, mbps));
        out.push_str(&format!("stealthtunnels_exitnode_connections{{tag=\"{}\"}} {}\n", tag, conns));
    }
    out
}

const MAX_MAP_ENTRIES: usize = 4096;
const TOTP_CHALLENGE_MAX_ATTEMPTS: u32 = 5;

type WebAuthnChallengeEntry = (String, String, String, u64);
type TotpChallengeEntry = (String, String, u64, u32);
type WebAuthnChallengeMap = HashMap<String, WebAuthnChallengeEntry>;
type TotpChallengeMap = HashMap<String, TotpChallengeEntry>;

#[derive(Clone)]
struct SessionStore {
    tokens: Arc<Mutex<HashMap<String, (String, u64)>>>,
    rate_limit: Arc<Mutex<HashMap<String, (u32, u64)>>>,
    user_rate_limit: Arc<Mutex<HashMap<String, (u32, u64)>>>,
    sub_hits: Arc<Mutex<HashMap<String, (u32, u64)>>>,
    webauthn_challenges: Arc<Mutex<WebAuthnChallengeMap>>,
    totp_challenges: Arc<Mutex<TotpChallengeMap>>,
}

impl SessionStore {
    fn new() -> Self {
        Self {
            tokens: Arc::new(Mutex::new(HashMap::new())),
            rate_limit: Arc::new(Mutex::new(HashMap::new())),
            user_rate_limit: Arc::new(Mutex::new(HashMap::new())),
            sub_hits: Arc::new(Mutex::new(HashMap::new())),
            webauthn_challenges: Arc::new(Mutex::new(HashMap::new())),
            totp_challenges: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn create(&self, username: &str) -> String {
        let token = format!("{:016x}{:016x}", rand_u64(), rand_u64());
        let exp = now_epoch() + 86400;
        let mut map = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_epoch();
        map.retain(|_, (_, e)| *e > now);
        if map.len() >= MAX_MAP_ENTRIES {
            if let Some(oldest) = map.iter().min_by_key(|(_, (_, e))| *e).map(|(k, _)| k.clone()) {
                map.remove(&oldest);
            }
        }
        map.insert(token.clone(), (username.to_string(), exp));
        token
    }

    fn get(&self, tok: &str) -> Option<String> {
        let now = now_epoch();
        let map = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        map.get(tok)
            .and_then(|(u, exp)| if *exp > now { Some(u.clone()) } else { None })
    }

    fn remove(&self, tok: &str) {
        self.tokens.lock().unwrap_or_else(|e| e.into_inner()).remove(tok);
    }

    fn is_rate_limited(&self, ip: &str) -> bool {
        let now = now_epoch();
        let mut map = self.rate_limit.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, ts)| now.saturating_sub(*ts) < LOGIN_WINDOW_SECS);
        if let Some((fails, _)) = map.get(ip) {
            *fails >= LOGIN_MAX_FAILS
        } else {
            false
        }
    }

    fn is_user_rate_limited(&self, username: &str) -> bool {
        let key = username.trim().to_ascii_lowercase();
        let now = now_epoch();
        let mut map = self.user_rate_limit.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, ts)| now.saturating_sub(*ts) < LOGIN_WINDOW_SECS);
        map.get(&key).map(|(f, _)| *f >= LOGIN_MAX_FAILS).unwrap_or(false)
    }

    /// Returns true if this failure just crossed the lockout threshold.
    fn record_login_fail(&self, ip: &str) -> bool {
        let now = now_epoch();
        let mut map = self.rate_limit.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, ts)| now.saturating_sub(*ts) < LOGIN_WINDOW_SECS);
        if !map.contains_key(ip) && map.len() >= MAX_MAP_ENTRIES {
            if let Some(oldest) = map.iter().min_by_key(|(_, (_, ts))| *ts).map(|(k, _)| k.clone()) {
                map.remove(&oldest);
            }
        }
        let entry = map.entry(ip.to_string()).or_insert((0, now));
        if now.saturating_sub(entry.1) >= LOGIN_WINDOW_SECS {
            *entry = (1, now);
        } else {
            entry.0 = entry.0.saturating_add(1);
            entry.1 = now;
        }
        entry.0 == LOGIN_MAX_FAILS
    }

    fn record_user_login_fail(&self, username: &str) -> bool {
        let key = username.trim().to_ascii_lowercase();
        if key.is_empty() {
            return false;
        }
        let now = now_epoch();
        let mut map = self.user_rate_limit.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, ts)| now.saturating_sub(*ts) < LOGIN_WINDOW_SECS);
        if !map.contains_key(&key) && map.len() >= MAX_MAP_ENTRIES {
            if let Some(oldest) = map.iter().min_by_key(|(_, (_, ts))| *ts).map(|(k, _)| k.clone()) {
                map.remove(&oldest);
            }
        }
        let entry = map.entry(key).or_insert((0, now));
        if now.saturating_sub(entry.1) >= LOGIN_WINDOW_SECS {
            *entry = (1, now);
        } else {
            entry.0 = entry.0.saturating_add(1);
            entry.1 = now;
        }
        entry.0 == LOGIN_MAX_FAILS
    }

    fn clear_login_fail(&self, ip: &str) {
        self.rate_limit.lock().unwrap_or_else(|e| e.into_inner()).remove(ip);
    }

    fn clear_user_login_fail(&self, username: &str) {
        self.user_rate_limit
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&username.trim().to_ascii_lowercase());
    }

    /// Token-bucket-like fixed window limiter for `/sub*` and `/lists/*`.
    fn allow_sub_hit(&self, ip: &str) -> bool {
        let now = now_epoch();
        let mut map = self.sub_hits.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, ts)| now.saturating_sub(*ts) < SUB_WINDOW_SECS);
        if !map.contains_key(ip) && map.len() >= MAX_MAP_ENTRIES {
            if let Some(oldest) = map.iter().min_by_key(|(_, (_, ts))| *ts).map(|(k, _)| k.clone()) {
                map.remove(&oldest);
            }
        }
        let entry = map.entry(ip.to_string()).or_insert((0, now));
        if now.saturating_sub(entry.1) >= SUB_WINDOW_SECS {
            *entry = (1, now);
            true
        } else if entry.0 >= SUB_MAX_HITS {
            false
        } else {
            entry.0 = entry.0.saturating_add(1);
            true
        }
    }

    fn create_webauthn_challenge(&self, kind: &str, user_uuid: &str, username: &str) -> String {
        let ch = crate::webauthn::gen_b64url_challenge();
        let now = now_epoch();
        let mut map = self.webauthn_challenges.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, _, _, e)| *e > now);
        if map.len() >= MAX_MAP_ENTRIES {
            if let Some(oldest) = map.iter().min_by_key(|(_, (_, _, _, e))| *e).map(|(k, _)| k.clone()) {
                map.remove(&oldest);
            }
        }
        map.insert(
            ch.clone(),
            (kind.to_string(), user_uuid.to_string(), username.to_string(), now + 300),
        );
        ch
    }

    fn consume_webauthn_challenge(&self, ch: &str, expected_kind: &str) -> Option<(String, String)> {
        let now = now_epoch();
        let mut map = self.webauthn_challenges.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, _, _, e)| *e > now);
        if let Some((kind, _, _, _)) = map.get(ch) {
            if kind == expected_kind {
                return map.remove(ch).map(|(_, uid, uname, _)| (uid, uname));
            }
        }
        None
    }

    fn create_totp_challenge(&self, user_uuid: &str, username: &str) -> String {
        let tok = crate::webauthn::gen_b64url_challenge();
        let now = now_epoch();
        let mut map = self.totp_challenges.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, (_, _, e, _)| *e > now);
        if map.len() >= MAX_MAP_ENTRIES {
            if let Some(oldest) = map.iter().min_by_key(|(_, (_, _, e, _))| *e).map(|(k, _)| k.clone()) {
                map.remove(&oldest);
            }
        }
        map.insert(
            tok.clone(),
            (user_uuid.to_string(), username.to_string(), now + 300, 0),
        );
        tok
    }

    fn peek_totp_challenge(&self, tok: &str) -> Option<(String, String)> {
        let now = now_epoch();
        let map = self.totp_challenges.lock().unwrap_or_else(|e| e.into_inner());
        map.get(tok).and_then(|(uid, uname, e, attempts)| {
            if *e > now && *attempts < TOTP_CHALLENGE_MAX_ATTEMPTS {
                Some((uid.clone(), uname.clone()))
            } else {
                None
            }
        })
    }

    fn record_totp_challenge_fail(&self, tok: &str) {
        let mut map = self.totp_challenges.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = map.get_mut(tok) {
            entry.3 = entry.3.saturating_add(1);
            if entry.3 >= TOTP_CHALLENGE_MAX_ATTEMPTS {
                map.remove(tok);
            }
        }
    }

    fn remove_totp_challenge(&self, tok: &str) {
        self.totp_challenges.lock().unwrap_or_else(|e| e.into_inner()).remove(tok);
    }
}

fn rand_u64() -> u64 {
    let mut b = [0u8; 8];
    let mut f = std::fs::File::open("/dev/urandom").expect("failed to open /dev/urandom");
    f.read_exact(&mut b).expect("failed to read /dev/urandom");
    u64::from_le_bytes(b)
}

fn is_loopback_ip(ip: &str) -> bool {
    ip == "127.0.0.1" || ip == "::1" || ip == "::ffff:127.0.0.1"
}

fn php_result_ok(raw: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|v| v.get("status").and_then(|s| s.as_str()).map(|s| s == "ok"))
        .unwrap_or(false)
}

fn audit_log(msg: &str) {
    let safe: String = msg
        .chars()
        .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
        .collect();
    let _ = Command::new("logger")
        .args(["-t", "stealthtunnels", "-p", "local0.info", &safe])
        .status();
}

struct ConnGuard(Arc<AtomicUsize>);
impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn run_portal_server(
    config_xml: String,
    health_file: String,
    usage_file: String,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(&config_xml)?;
    if !cfg.general.portal_enabled {
        return Err("portal_enabled is false; refusing to bind public HTTP listener".into());
    }
    let listener = TcpListener::bind((
        cfg.general.portal_listen_host.as_str(),
        cfg.general.portal_listen_port,
    ))
    .map_err(|e| {
        format!(
            "bind {}:{}: {}",
            cfg.general.portal_listen_host, cfg.general.portal_listen_port, e
        )
    })?;
    let sessions = SessionStore::new();
    let active_conns = Arc::new(AtomicUsize::new(0));

    for stream in listener.incoming().flatten() {
        let prev = active_conns.fetch_add(1, Ordering::SeqCst);
        if prev >= MAX_CONCURRENT_CONNS {
            active_conns.fetch_sub(1, Ordering::SeqCst);
            let mut s = stream;
            let _ = send_resp(&mut s, "503 Service Unavailable", "text/plain", b"busy", None);
            continue;
        }
        let peer_ip = stream
            .peer_addr()
            .map(|a: SocketAddr| a.ip().to_string())
            .unwrap_or_else(|_| "unknown".into());
        let xml_path = config_xml.clone();
        let h_path = health_file.clone();
        let u_path = usage_file.clone();
        let sess = sessions.clone();
        let counter = active_conns.clone();
        thread::spawn(move || {
            let _guard = ConnGuard(counter);
            let _ = handle_conn(stream, &peer_ip, &xml_path, &h_path, &u_path, &sess);
        });
    }
    Ok(())
}

fn parse_content_length(headers: &str) -> usize {
    for line in headers.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                return v.trim().parse::<usize>().unwrap_or(0).min(MAX_REQUEST_BYTES);
            }
        }
    }
    0
}

fn read_http_request(stream: &mut TcpStream) -> Result<String, String> {
    let mut raw = Vec::with_capacity(2048);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_len: usize = 0;

    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let take = n.min(MAX_REQUEST_BYTES.saturating_sub(raw.len()));
                raw.extend_from_slice(&chunk[..take]);
                if header_end.is_none() {
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let hdr_str = String::from_utf8_lossy(&raw[..pos]);
                        content_len = parse_content_length(&hdr_str);
                    }
                }
                if let Some(hend) = header_end {
                    if raw.len() >= hend + content_len || raw.len() >= MAX_REQUEST_BYTES {
                        break;
                    }
                } else if raw.len() >= MAX_REQUEST_BYTES {
                    break;
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                break;
            }
            Err(e) => return Err(e.to_string()),
        }
    }

    Ok(String::from_utf8_lossy(&raw).into_owned())
}

fn normalize_sub_format(v: &str) -> Option<&'static str> {
    match v.trim().to_ascii_lowercase().as_str() {
        "clash" | "mihomo" | "stash" => Some("clash"),
        "singbox" | "sing-box" | "sfa" | "sfi" => Some("singbox"),
        "surge" => Some("surge"),
        "qx" | "quantumultx" => Some("qx"),
        "loon" => Some("loon"),
        "wg" | "wireguard" => Some("wg"),
        "base64" | "v2ray" | "shadowrocket" => Some("base64"),
        _ => None,
    }
}

fn parse_sub_route(path: &str, query_str: &str) -> Option<(String, Option<&'static str>)> {
    if path == "/sub" || path == "/sub/" {
        let mut tok = String::new();
        let mut qfmt: Option<&'static str> = None;
        for kv in query_str.split('&') {
            if let Some((k, v)) = kv.split_once('=') {
                if k.eq_ignore_ascii_case("token") {
                    tok = v.trim().to_string();
                } else if k.eq_ignore_ascii_case("format") {
                    qfmt = normalize_sub_format(v);
                }
            }
        }
        return if tok.is_empty() { None } else { Some((tok, qfmt)) };
    }
    if let Some(rest) = path.strip_prefix("/sub/") {
        let (tok, fmt_override) = if let Some(t) = rest.strip_suffix("/clash") {
            (t, Some("clash"))
        } else if let Some(t) = rest.strip_suffix("/singbox") {
            (t, Some("singbox"))
        } else if let Some(t) = rest.strip_suffix("/surge") {
            (t, Some("surge"))
        } else if let Some(t) = rest.strip_suffix("/qx") {
            (t, Some("qx"))
        } else if let Some(t) = rest.strip_suffix("/loon") {
            (t, Some("loon"))
        } else if let Some(t) = rest.strip_suffix("/wg") {
            (t, Some("wg"))
        } else if let Some(t) = rest.strip_suffix("/base64") {
            (t, Some("base64"))
        } else {
            let mut qfmt: Option<&'static str> = None;
            for kv in query_str.split('&') {
                if let Some((k, v)) = kv.split_once('=') {
                    if k.eq_ignore_ascii_case("format") {
                        qfmt = normalize_sub_format(v);
                    }
                }
            }
            (rest.trim_end_matches('/'), qfmt)
        };
        if !tok.is_empty() {
            return Some((tok.to_string(), fmt_override));
        }
    }
    None
}

fn handle_conn(
    mut stream: TcpStream,
    peer_ip: &str,
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    sessions: &SessionStore,
) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let req = read_http_request(&mut stream)?;
    if req.is_empty() {
        return Ok(());
    }
    let mut lines = req.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_target = parts.next().unwrap_or("/");
    let (path, query_str) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };

    let mut cookie_tok: Option<String> = None;
    let mut user_agent = String::new();
    let mut is_https = false;
    let mut client_ip = peer_ip.to_string();
    let mut headers_map: HashMap<String, String> = HashMap::new();

    for line in &mut lines {
        if line.is_empty() {
            break;
        }
        if let Some((hk, hv)) = line.split_once(':') {
            let hkl = hk.trim().to_ascii_lowercase();
            let hvv = hv.trim();
            headers_map.insert(hkl.clone(), hvv.to_string());
            match hkl.as_str() {
                "cookie" => {
                    for kv in hvv.split(';') {
                        if let Some((k, v)) = kv.trim().split_once('=') {
                            if k == "stealthtunnels_session" {
                                cookie_tok = Some(v.trim().to_string());
                            }
                        }
                    }
                }
                "user-agent" => user_agent = hvv.to_string(),
                "x-forwarded-proto" if is_loopback_ip(peer_ip) && hvv.eq_ignore_ascii_case("https") => is_https = true,
                "x-forwarded-for" if is_loopback_ip(peer_ip) => {
                    if let Some(real_ip) = hvv.rsplit(',').map(str::trim).find(|s| !s.is_empty()) {
                        client_ip = real_ip.to_string();
                    }
                }
                _ => {}
            }
        }
    }
    let body = req.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
    CURRENT_IS_HTTPS.with(|f| f.set(is_https));
    let sec_fetch_site = headers_map.get("sec-fetch-site").map(|s| s.as_str()).unwrap_or("");
    let origin_hdr = headers_map.get("origin").map(|s| s.as_str()).unwrap_or("");
    let effective_host = if is_loopback_ip(peer_ip) {
        headers_map
            .get("x-forwarded-host")
            .or_else(|| headers_map.get("host"))
            .map(|s| s.as_str())
            .unwrap_or("")
    } else {
        headers_map.get("host").map(|s| s.as_str()).unwrap_or("")
    };
    if !check_same_origin(method, path, sec_fetch_site, origin_hdr, effective_host) {
        return send_json(
            &mut stream,
            "403 Forbidden",
            &json!({"status":"error","message":"Cross-origin request rejected"}),
            None,
        );
    }

    let cfg = load_from_opnsense_xml(config_xml).unwrap_or_default();
    let health = load_health_state(if health_file.is_empty() {
        crate::exitnode::DEFAULT_HEALTH_FILE
    } else {
        health_file
    });
    let usage = load_usage(if usage_file.is_empty() {
        DEFAULT_USAGE_FILE
    } else {
        usage_file
    });
    let now = now_epoch();

    if method == "GET" && path == "/healthz" {
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), None);
    }
    if method == "GET" && path == "/metrics" {
        if !cfg.general.metrics_enabled || !is_loopback_ip(peer_ip) {
            return send_resp(&mut stream, "404 Not Found", "text/plain", b"Not Found", None);
        }
        let body = render_prometheus_metrics(&cfg, &health, &usage);
        return send_resp(
            &mut stream,
            "200 OK",
            "text/plain; version=0.0.4; charset=utf-8",
            body.as_bytes(),
            None,
        );
    }

    // Public subscription endpoints by token (smart User-Agent auto-detect + explicit suffixes + ?format= + /sub?token=)
    if method == "GET" && (path == "/sub" || path.starts_with("/sub/")) {
        if !sessions.allow_sub_hit(&client_ip) {
            return send_resp(
                &mut stream,
                "429 Too Many Requests",
                "text/plain",
                b"Too Many Requests",
                None,
            );
        }
        if let Some((tok, fmt_override)) = parse_sub_route(path, query_str) {
            let hwid = headers_map.get("x-hwid").map(|s| s.as_str()).unwrap_or("");
            let dev_os = headers_map.get("x-device-os").map(|s| s.as_str()).unwrap_or("");
            let dev_model = headers_map.get("x-device-model").map(|s| s.as_str()).unwrap_or("");
            return handle_subscription(
                &mut stream,
                &cfg,
                &health,
                &usage,
                now,
                &tok,
                fmt_override,
                &user_agent,
                &client_ip,
                hwid,
                dev_os,
                dev_model,
            );
        }
        return send_resp(&mut stream, "404 Not Found", "text/plain", b"Not Found", None);
    }

    if method == "GET" && path == "/api/lists" {
        let custom_lists: Vec<crate::config::RoutingListConfig> =
            cfg.routing_lists.values().cloned().collect();
        return send_json(
            &mut stream,
            "200 OK",
            &crate::lists::catalog_json_with_custom(crate::lists::DEFAULT_LISTS_DIR, &custom_lists),
            None,
        );
    }

    if method == "GET" && path.starts_with("/lists/") {
        if !sessions.allow_sub_hit(&client_ip) {
            return send_resp(
                &mut stream,
                "429 Too Many Requests",
                "text/plain",
                b"Too Many Requests",
                None,
            );
        }
        let rest = &path[7..];
        let mut parts = rest.splitn(2, '/');
        let category = parts.next().unwrap_or("");
        let raw_id = parts.next().unwrap_or("").trim_end_matches('/');
        let (id, ext_fmt) = if let Some((base, ext)) = raw_id.rsplit_once('.') {
            let ef = match ext.to_ascii_lowercase().as_str() {
                "yaml" | "yml" => Some("clash"),
                "json" => Some("singbox"),
                "list" => Some("surge"),
                "txt" => Some("plain"),
                _ => None,
            };
            (base, ef)
        } else {
            (raw_id, None)
        };

        if !crate::lists::is_valid_slug(category) || !crate::lists::is_valid_slug(id) {
            return send_json(
                &mut stream,
                "400 Bad Request",
                &json!({"status":"error","message":"Invalid category or list id"}),
                None,
            );
        }

        let mut fmt = ext_fmt.unwrap_or("plain").to_string();
        let mut policy_override: Option<String> = None;
        let mut download = false;
        for kv in query_str.split('&') {
            if let Some((k, v)) = kv.split_once('=') {
                if k.eq_ignore_ascii_case("format") && !v.is_empty() {
                    fmt = v.to_string();
                } else if k.eq_ignore_ascii_case("policy") && !v.is_empty() {
                    policy_override = Some(v.to_string());
                } else if k.eq_ignore_ascii_case("download") && (v == "1" || v.eq_ignore_ascii_case("true")) {
                    download = true;
                }
            }
        }

        if let Err(err) = crate::lists::normalize_format(&fmt) {
            return send_json(
                &mut stream,
                "400 Bad Request",
                &json!({"status":"error","message": err}),
                None,
            );
        }

        if category == "custom" {
            let Some(rl) = cfg.routing_lists.values().find(|l| l.tag == id && l.enabled) else {
                return send_json(
                    &mut stream,
                    "404 Not Found",
                    &json!({"status":"error","message":"Custom list not found"}),
                    None,
                );
            };
            let entries = crate::lists::resolve_list_entries_ext(
                &cfg,
                crate::lists::DEFAULT_LISTS_DIR,
                &format!("custom/{}", id),
            );
            let meta = crate::lists::ListMeta {
                id: "custom",
                category: "custom",
                name: "Custom List",
                description: "",
                kind: "mixed",
                default_policy: "PROXY",
                include: &[],
                builtin: &[],
            };
            let _ = rl;
            match crate::lists::format_entries(&meta, &entries, &fmt, policy_override.as_deref()) {
                Ok((ctype, fname, body_out)) => {
                    let fname_out = fname.replace("custom-custom", &format!("custom-{}", id));
                    let cd_val = format!("attachment; filename=\"{}\"", fname_out);
                    let extra: Vec<(&str, &str)> = if download {
                        vec![("Content-Disposition", cd_val.as_str())]
                    } else {
                        vec![]
                    };
                    return send_resp_headers(
                        &mut stream,
                        "200 OK",
                        &ctype,
                        body_out.as_bytes(),
                        &extra,
                    );
                }
                Err(err) => {
                    return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message": err}), None);
                }
            }
        }

        match crate::lists::resolve_list_entries(crate::lists::DEFAULT_LISTS_DIR, category, id) {
            None => {
                return send_json(
                    &mut stream,
                    "404 Not Found",
                    &json!({"status":"error","message":"List not found"}),
                    None,
                );
            }
            Some((_meta, entries)) if entries.is_empty() => {
                let loc = match crate::lists::github_fallback_url(category, id, &fmt) {
                    Ok(u) => u,
                    Err(e) => {
                        return send_json(
                            &mut stream,
                            "400 Bad Request",
                            &json!({"status":"error","message": e}),
                            None,
                        );
                    }
                };
                return send_resp_headers(
                    &mut stream,
                    "302 Found",
                    "text/plain; charset=utf-8",
                    loc.as_bytes(),
                    &[("Location", loc.as_str())],
                );
            }
            Some((meta, entries)) => {
                let (ctype, filename, body) = match crate::lists::format_entries(
                    meta,
                    &entries,
                    &fmt,
                    policy_override.as_deref(),
                ) {
                    Ok(t) => t,
                    Err(e) => {
                        return send_json(
                            &mut stream,
                            "400 Bad Request",
                            &json!({"status":"error","message": e}),
                            None,
                        );
                    }
                };
                if download {
                    let disp = format!("attachment; filename=\"{}\"", filename);
                    return send_resp_headers(
                        &mut stream,
                        "200 OK",
                        &ctype,
                        body.as_bytes(),
                        &[("Content-Disposition", disp.as_str())],
                    );
                }
                return send_resp(&mut stream, "200 OK", &ctype, body.as_bytes(), None);
            }
        }
    }

    if method == "GET" && path == "/" {
        return send_resp(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            PORTAL_HTML.as_bytes(),
            None,
        );
    }

    if method == "POST" && path == "/api/login" {
        if sessions.is_rate_limited(&client_ip) {
            audit_log(&format!("portal login rate-limited ip={}", client_ip));
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let u = v.get("username").and_then(|x| x.as_str()).unwrap_or("");
        let p = v.get("password").and_then(|x| x.as_str()).unwrap_or("");
        if u.is_empty() || p.is_empty() {
            return send_json(
                &mut stream,
                "400 Bad Request",
                &json!({"status":"error","message":"Username and password required"}),
                None,
            );
        }
        if sessions.is_user_rate_limited(u) {
            audit_log(&format!("portal login user rate-limited user={} ip={}", u, client_ip));
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts for this account. Try again in 5 minutes."}),
                None,
            );
        }
        if verify_opnsense_auth(&cfg.general.portal_auth_server, u, p) {
            let canonical_user = if let Some(ur) = find_user_by_name(&cfg, u) {
                if !ur.enabled || crate::usage::is_user_expired(ur, now_epoch()) {
                    audit_log(&format!("portal login disabled-or-expired user={} ip={}", ur.username, client_ip));
                    return send_json(
                        &mut stream,
                        "403 Forbidden",
                        &json!({"status":"error","message":"Account is disabled or expired."}),
                        None,
                    );
                }
                let _lock = crate::webauthn::auth_store_lock().lock().unwrap_or_else(|e| e.into_inner());
                let mut auth_store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
                let totp_enabled = auth_store.totp.get(&ur.uuid).map(|t| t.enabled).unwrap_or(false);
                if totp_enabled {
                    let inline_code = v.get("totp").and_then(|x| x.as_str()).unwrap_or("");
                    if let Some(rec) = auth_store.totp.get_mut(&ur.uuid) {
                        if let Some(step) = crate::webauthn::verify_totp(
                            &rec.secret_base32,
                            inline_code,
                            now_epoch(),
                            rec.last_used_step,
                        ) {
                            rec.last_used_step = step;
                            let _ = crate::webauthn::save_auth_store(
                                crate::webauthn::DEFAULT_AUTH_STORE_FILE,
                                &auth_store,
                            );
                        } else {
                            let ch = sessions.create_totp_challenge(&ur.uuid, &ur.username);
                            return send_json(
                                &mut stream,
                                "200 OK",
                                &json!({"status": "totp_required", "challenge": ch}),
                                None,
                            );
                        }
                    }
                }
                ur.username.clone()
            } else {
                u.to_string()
            };
            sessions.clear_login_fail(&client_ip);
            sessions.clear_user_login_fail(u);
            sessions.clear_user_login_fail(&canonical_user);
            let tok = sessions.create(&canonical_user);
            let secure_flag = if is_https { "; Secure" } else { "" };
            let cookie = format!(
                "stealthtunnels_session={}; HttpOnly; SameSite=Strict; Path=/{}",
                tok, secure_flag
            );
            audit_log(&format!("portal login ok user={} ip={}", canonical_user, client_ip));
            return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), Some(&cookie));
        }
        let ip_locked = sessions.record_login_fail(&client_ip);
        let user_locked = sessions.record_user_login_fail(u);
        if ip_locked || user_locked {
            crate::notify::notify_async(
                cfg.general.clone(),
                "auth".into(),
                format!("Portal login lockout: {}", u),
                format!("Repeated failed login attempts for '{}' from IP {}.", u, client_ip),
            );
        }
        audit_log(&format!("portal login failed user={} ip={}", u, client_ip));
        return send_json(
            &mut stream,
            "401 Unauthorized",
            &json!({"status":"error","message":"Invalid credentials"}),
            None,
        );
    }

    if method == "POST" && path == "/api/magic-login" {
        if sessions.is_rate_limited(&client_ip) {
            audit_log(&format!("portal magic-login rate-limited ip={}", client_ip));
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let token = v.get("token").and_then(|x| x.as_str()).unwrap_or("").trim();
        if token.is_empty() {
            return send_json(
                &mut stream,
                "400 Bad Request",
                &json!({"status":"error","message":"Invitation token required."}),
                None,
            );
        }
        let Some(rec) = consume_magic_link(DEFAULT_MAGIC_LINKS_FILE, token) else {
            sessions.record_login_fail(&client_ip);
            audit_log(&format!("portal magic-login invalid ip={}", client_ip));
            return send_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"status":"error","message":"Invitation link is invalid or expired."}),
                None,
            );
        };
        let user_opt = cfg
            .users
            .get(&rec.user_uuid)
            .or_else(|| find_user_by_name(&cfg, &rec.username));
        let Some(user) = user_opt else {
            audit_log(&format!("portal magic-login missing-user uuid={} ip={}", rec.user_uuid, client_ip));
            return send_json(
                &mut stream,
                "403 Forbidden",
                &json!({"status":"error","message":"Account is disabled or expired."}),
                None,
            );
        };
        if !user.enabled || crate::usage::is_user_expired(user, now_epoch()) {
            audit_log(&format!("portal magic-login disabled-or-expired user={} ip={}", user.username, client_ip));
            return send_json(
                &mut stream,
                "403 Forbidden",
                &json!({"status":"error","message":"Account is disabled or expired."}),
                None,
            );
        }
        sessions.clear_login_fail(&client_ip);
        let tok = sessions.create(&user.username);
        let secure_flag = if is_https { "; Secure" } else { "" };
        let cookie = format!(
            "stealthtunnels_session={}; HttpOnly; SameSite=Strict; Path=/{}",
            tok, secure_flag
        );
        audit_log(&format!("portal magic-login ok user={} ip={}", user.username, client_ip));
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), Some(&cookie));
    }

    if method == "POST" && path == "/api/login/totp" {
        if sessions.is_rate_limited(&client_ip) {
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let ch = v.get("challenge").and_then(|x| x.as_str()).unwrap_or("").trim();
        let code = v.get("code").and_then(|x| x.as_str()).unwrap_or("").trim();
        let Some((user_uuid, username)) = sessions.peek_totp_challenge(ch) else {
            return send_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"status":"error","message":"Verification session expired. Sign in again."}),
                None,
            );
        };
        if sessions.is_user_rate_limited(&username) {
            sessions.remove_totp_challenge(ch);
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts for this account. Try again in 5 minutes."}),
                None,
            );
        }
        let _lock = crate::webauthn::auth_store_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut auth_store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        let verified_step = auth_store
            .totp
            .get(&user_uuid)
            .filter(|t| t.enabled)
            .and_then(|t| crate::webauthn::verify_totp(&t.secret_base32, code, now_epoch(), t.last_used_step));
        let Some(step) = verified_step else {
            sessions.record_login_fail(&client_ip);
            sessions.record_user_login_fail(&username);
            sessions.record_totp_challenge_fail(ch);
            audit_log(&format!("portal totp failed user={} ip={}", username, client_ip));
            return send_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"status":"error","message":"Invalid 6-digit authenticator code."}),
                None,
            );
        };
        let Some(user) = cfg.users.get(&user_uuid).or_else(|| find_user_by_name(&cfg, &username)) else {
            sessions.remove_totp_challenge(ch);
            return send_json(
                &mut stream,
                "403 Forbidden",
                &json!({"status":"error","message":"Account is disabled or expired."}),
                None,
            );
        };
        if !user.enabled || crate::usage::is_user_expired(user, now_epoch()) {
            sessions.remove_totp_challenge(ch);
            return send_json(
                &mut stream,
                "403 Forbidden",
                &json!({"status":"error","message":"Account is disabled or expired."}),
                None,
            );
        }
        if let Some(rec) = auth_store.totp.get_mut(&user_uuid) {
            rec.last_used_step = step;
            let _ = crate::webauthn::save_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE, &auth_store);
        }
        sessions.remove_totp_challenge(ch);
        sessions.clear_login_fail(&client_ip);
        sessions.clear_user_login_fail(&user.username);
        let tok = sessions.create(&user.username);
        let secure_flag = if is_https { "; Secure" } else { "" };
        let cookie = format!("stealthtunnels_session={}; HttpOnly; SameSite=Strict; Path=/{}", tok, secure_flag);
        audit_log(&format!("portal totp login ok user={} ip={}", user.username, client_ip));
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), Some(&cookie));
    }

    if method == "POST" && path == "/api/auth/passkey/login/start" {
        if sessions.is_rate_limited(&client_ip) {
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let req_user = v.get("username").and_then(|x| x.as_str()).unwrap_or("").trim();
        let (rp_id, _origin) = crate::webauthn::derive_rp_and_origin(&cfg.general.portal_public_url, effective_host, is_https);
        let store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        let allow_creds: Vec<serde_json::Value> = if !req_user.is_empty() {
            if let Some(u) = find_user_by_name(&cfg, req_user) {
                store
                    .passkeys
                    .iter()
                    .filter(|pk| pk.user_uuid == u.uuid)
                    .map(|pk| json!({"type": "public-key", "id": pk.id}))
                    .collect()
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        let ch = sessions.create_webauthn_challenge("login", "", req_user);
        return send_json(
            &mut stream,
            "200 OK",
            &json!({
                "status": "ok",
                "challenge": ch,
                "rpId": rp_id,
                "allowCredentials": allow_creds,
                "userVerification": "preferred"
            }),
            None,
        );
    }

    if method == "POST" && path == "/api/auth/passkey/login/finish" {
        if sessions.is_rate_limited(&client_ip) {
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let challenge = v.get("challenge").and_then(|x| x.as_str()).unwrap_or("").trim();
        let cred_id = v.get("credential_id").and_then(|x| x.as_str()).unwrap_or("").trim();
        let cd_b64 = v.get("client_data_json").and_then(|x| x.as_str()).unwrap_or("");
        let ad_b64 = v.get("authenticator_data").and_then(|x| x.as_str()).unwrap_or("");
        let sig_b64 = v.get("signature").and_then(|x| x.as_str()).unwrap_or("");
        if sessions.consume_webauthn_challenge(challenge, "login").is_none() {
            sessions.record_login_fail(&client_ip);
            return send_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"status":"error","message":"Passkey challenge invalid or expired."}),
                None,
            );
        }
        let (rp_id, origin) = crate::webauthn::derive_rp_and_origin(&cfg.general.portal_public_url, effective_host, is_https);
        let cd_raw = match crate::webauthn::parse_client_data(cd_b64, "webauthn.get", challenge, &origin) {
            Ok(r) => r,
            Err(e) => {
                sessions.record_login_fail(&client_ip);
                return send_json(&mut stream, "401 Unauthorized", &json!({"status":"error","message":e}), None);
            }
        };
        let (ad_raw, sign_count) = match crate::webauthn::parse_and_verify_auth_data(ad_b64, &rp_id) {
            Ok(r) => r,
            Err(e) => {
                sessions.record_login_fail(&client_ip);
                return send_json(&mut stream, "401 Unauthorized", &json!({"status":"error","message":e}), None);
            }
        };
        let mut store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        let Some(idx) = store.passkeys.iter().position(|pk| pk.id == cred_id) else {
            sessions.record_login_fail(&client_ip);
            return send_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"status":"error","message":"Passkey not recognized."}),
                None,
            );
        };
        if let Err(e) = crate::webauthn::verify_webauthn_signature(&store.passkeys[idx].public_key_pem, &ad_raw, &cd_raw, sig_b64) {
            sessions.record_login_fail(&client_ip);
            audit_log(&format!("portal passkey sig failed cred={} ip={}", cred_id, client_ip));
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"error","message":e}), None);
        }
        let prev_count = store.passkeys[idx].sign_count;
        if (prev_count > 0 || sign_count > 0) && sign_count <= prev_count {
            audit_log(&format!("portal passkey replay/clone cred={} ip={}", cred_id, client_ip));
            return send_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"status":"error","message":"Passkey signature counter mismatch."}),
                None,
            );
        }
        let user_uuid = store.passkeys[idx].user_uuid.clone();
        let pk_username = store.passkeys[idx].username.clone();
        let Some(user) = cfg.users.get(&user_uuid).or_else(|| find_user_by_name(&cfg, &pk_username)) else {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Account is disabled or expired."}), None);
        };
        if !user.enabled || crate::usage::is_user_expired(user, now_epoch()) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Account is disabled or expired."}), None);
        }
        if sign_count > 0 {
            store.passkeys[idx].sign_count = sign_count;
        }
        store.passkeys[idx].last_used_at = now_epoch();
        let _ = crate::webauthn::save_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE, &store);
        sessions.clear_login_fail(&client_ip);
        let tok = sessions.create(&user.username);
        let secure_flag = if is_https { "; Secure" } else { "" };
        let cookie = format!("stealthtunnels_session={}; HttpOnly; SameSite=Strict; Path=/{}", tok, secure_flag);
        audit_log(&format!("portal passkey login ok user={} ip={}", user.username, client_ip));
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), Some(&cookie));
    }

    if method == "POST" && path == "/api/logout" {
        if let Some(tok) = cookie_tok {
            sessions.remove(&tok);
        }
        let secure_flag = if is_https { "; Secure" } else { "" };
        let clear_cookie = format!(
            "stealthtunnels_session=; HttpOnly; SameSite=Strict; Max-Age=0; Path=/{}",
            secure_flag
        );
        return send_json(
            &mut stream,
            "200 OK",
            &json!({"status":"ok"}),
            Some(&clear_cookie),
        );
    }

    let session_user = cookie_tok.as_deref().and_then(|t| sessions.get(t));
    let forward_auth_user = if session_user.is_none()
        && cfg.general.portal_forward_auth_enabled
        && is_loopback_ip(peer_ip)
    {
        let hdr_name = cfg.general.portal_forward_auth_header.trim().to_ascii_lowercase();
        if !hdr_name.is_empty() {
            headers_map
                .get(&hdr_name)
                .map(|s| s.trim())
                .filter(|s| is_valid_forward_auth_user(s))
                .map(|s| s.to_string())
        } else {
            None
        }
    } else {
        None
    };
    let auth_mode = if session_user.is_none() && forward_auth_user.is_some() {
        "forward_auth"
    } else {
        "session"
    };
    let authed_user = session_user.or(forward_auth_user);

    if method == "GET" && path == "/api/me" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "200 OK", &json!({"authenticated": false}), None);
        };
        let hwid_store = load_hwid_store(DEFAULT_HWID_FILE);
        let user_rec = find_user_by_name(&cfg, &username);
        let account_disabled = user_rec
            .map(|u| !u.enabled || crate::usage::is_user_expired(u, now))
            .unwrap_or(false);
        let active_user = user_rec.filter(|u| u.enabled && !crate::usage::is_user_expired(u, now));
        let mut clients_out = Vec::new();
        if let Some(ur) = active_user {
            for c in cfg.clients.values() {
                if !c.enabled || c.owner_user != ur.uuid {
                    continue;
                }
                let route = resolve_for_client(c, &cfg.exit_nodes, &health, &cfg.general.exit_failover_policy);
                let label = route
                    .active_exit_uuid
                    .as_ref()
                    .and_then(|id| cfg.exit_nodes.get(id))
                    .map(|en| format!("[{}] {}", en.country_code, en.name))
                    .unwrap_or_else(|| {
                        if route.mode == "block" {
                            "BLOCKED".into()
                        } else {
                            "Direct (Router)".into()
                        }
                    });
                let ustat = usage.get(&c.uuid);
                let blocked_reason = client_block_reason_for_cfg(&cfg, c, &usage, now);
                let (sub_path, sub_url) = build_sub_links(&cfg, &c.subscription_token);
                clients_out.push(json!({
                    "uuid": c.uuid,
                    "name": c.name,
                    "enable_vless": c.enable_vless && cfg.general.xray_enabled,
                    "enable_hysteria": c.enable_hysteria && cfg.general.hysteria_enabled,
                    "enable_awg": c.enable_awg && cfg.general.awg_enabled,
                    "awg_address": c.awg_address,
                    "exit_node_uuid": c.exit_node,
                    "routing_profile_uuid": c.routing_profile,
                    "route_label": label,
                    "failed_over": route.failed_over,
                    "mode": route.mode,
                    "tx_bytes": ustat.map(|u| u.tx_bytes).unwrap_or(0),
                    "rx_bytes": ustat.map(|u| u.rx_bytes).unwrap_or(0),
                    "last_seen": ustat.map(|u| u.last_seen).unwrap_or(0),
                    "online": ustat.map(|u| u.online).unwrap_or(false),
                    "quota_gb": c.quota_gb,
                    "sub_devices": hwid_store.get(&c.subscription_token).map(|v| v.len()).unwrap_or(0),
                    "max_sub_devices": c.max_sub_devices,
                    "expiry_date": c.expiry_date,
                    "enable_backup_servers": c.enable_backup_servers,
                    "enable_adblock": c.enable_adblock,
                    "blocked_reason": blocked_reason,
                    "sub_path": sub_path,
                    "sub_url": sub_url
                }));
            }
        }
        let mut exits_out = Vec::new();
        if !account_disabled {
            for en in cfg.exit_nodes.values() {
                if !en.enabled || !en.allow_self_service {
                    continue;
                }
                if let Some(ur) = active_user {
                    if !ur.allow_exit_nodes {
                        continue;
                    }
                    if !ur.allowed_exit_nodes.is_empty() && !ur.allowed_exit_nodes.contains(&en.uuid) {
                        continue;
                    }
                }
                let h = health.get(&en.uuid);
                let healthy = h.map(|x| x.healthy).unwrap_or(true);
                let congested = h.map(|x| x.congested).unwrap_or(false);
                let latency_ms = h.and_then(|x| x.latency_ms);
                exits_out.push(json!({
                    "uuid": en.uuid,
                    "name": en.name,
                    "country_code": en.country_code,
                    "city": en.city,
                    "ip_family": en.ip_family,
                    "healthy": healthy,
                    "congested": congested,
                    "latency_ms": latency_ms
                }));
            }
        }
        let mut profiles_out = Vec::new();
        if !account_disabled {
            for rp in cfg.routing_profiles.values() {
                if !rp.enabled || !rp.allow_self_service {
                    continue;
                }
                if let Some(ur) = active_user {
                    if !ur.allow_routing_profiles {
                        continue;
                    }
                    if !ur.allowed_routing_profiles.is_empty() && !ur.allowed_routing_profiles.contains(&rp.uuid) {
                        continue;
                    }
                }
                let summaries: Vec<String> = rp
                    .parsed_rules()
                    .iter()
                    .take(6)
                    .map(|r| {
                        let target = match r.action.as_str() {
                            "direct" | "client_direct" => "Direct".to_string(),
                            "block" => "Block".to_string(),
                            _ => cfg
                                .exit_nodes
                                .get(&r.exit_node)
                                .map(|en| en.name.clone())
                                .unwrap_or_else(|| "Exit".to_string()),
                        };
                        format!("{} → {}", r.list, target)
                    })
                    .collect();
                profiles_out.push(json!({
                    "uuid": rp.uuid,
                    "name": rp.name,
                    "description": rp.description,
                    "rule_count": rp.parsed_rules().len(),
                    "rule_summaries": summaries
                }));
            }
        }
        let allow_routing_profile_pick = !account_disabled
            && cfg.general.portal_allow_routing_profile_pick
            && active_user.map(|u| u.allow_routing_profiles).unwrap_or(true);
        let allow_backup_servers = active_user.map(|u| u.allow_backup_servers).unwrap_or(false)
            && cfg.backup_servers.values().any(|b| b.enabled);
        let adblock_status = crate::config::detect_router_adblock(&cfg.general);
        let allow_exit_node_pick = !account_disabled
            && cfg.general.portal_allow_exit_node_pick
            && active_user.map(|u| u.allow_exit_nodes).unwrap_or(true);
        let max_clients = active_user
            .map(|u| u.max_clients)
            .unwrap_or(cfg.general.portal_default_max_clients);
        let allow_client_create = !account_disabled && cfg.general.portal_allow_client_create;
        let user_sub_url = active_user
            .filter(|u| !u.subscription_token.is_empty())
            .map(|u| {
                let (p, full) = build_sub_links(&cfg, &u.subscription_token);
                if full.is_empty() { p } else { full }
            })
            .unwrap_or_default();
        let user_used_bytes: u64 = if let Some(ur) = active_user {
            cfg.clients
                .values()
                .filter(|c| {
                    c.owner_user == ur.uuid
                        || (!ur.username.is_empty() && c.owner_user.eq_ignore_ascii_case(&ur.username))
                })
                .map(|c| usage.get(&c.uuid).map(|u| u.total_bytes()).unwrap_or(0))
                .fold(0u64, |acc, v| acc.saturating_add(v))
        } else {
            0
        };
        let user_quota_gb = active_user.map(|u| u.quota_gb).unwrap_or(0);
        let (totp_enabled, passkeys_out) = if let Some(ur) = active_user {
            let store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
            let te = store.totp.get(&ur.uuid).map(|t| t.enabled).unwrap_or(false);
            let pks: Vec<serde_json::Value> = store
                .passkeys
                .iter()
                .filter(|pk| pk.user_uuid == ur.uuid)
                .map(|pk| {
                    json!({
                        "id": pk.id,
                        "name": pk.name,
                        "created_at": pk.created_at,
                        "last_used_at": pk.last_used_at
                    })
                })
                .collect();
            (te, pks)
        } else {
            (false, Vec::new())
        };
        return send_json(
            &mut stream,
            "200 OK",
            &json!({
                "authenticated": true,
                "username": username,
                "display_name": active_user.map(|u| u.display_name.as_str()).filter(|s| !s.is_empty()).unwrap_or(&username),
                "auth_server": cfg.general.portal_auth_server,
                "auth_mode": auth_mode,
                "account_disabled": account_disabled,
                "user_sub_url": user_sub_url,
                "clients": clients_out,
                "exit_nodes": exits_out,
                "routing_profiles": profiles_out,
                "allow_backup_servers": allow_backup_servers,
                "auth_methods": {
                    "totp_enabled": totp_enabled,
                    "passkeys": passkeys_out
                },
                "policy": {
                    "allow_client_create": allow_client_create,
                    "allow_exit_node_pick": allow_exit_node_pick,
                    "allow_routing_profile_pick": allow_routing_profile_pick,
                    "allow_backup_servers": allow_backup_servers,
                    "adblock_available": adblock_status.available,
                    "adblock_provider": adblock_status.provider,
                    "adblock_default_enabled": cfg.general.adblock_default_enabled,
                    "max_clients": max_clients,
                    "used_clients": clients_out.len(),
                    "user_quota_gb": user_quota_gb,
                    "user_used_bytes": user_used_bytes
                },
                "server_protocols": {
                    "vless": cfg.general.xray_enabled,
                    "hysteria": cfg.general.hysteria_enabled,
                    "awg": cfg.general.awg_enabled
                }
            }),
            None,
        );
    }

    if method == "POST" && path == "/api/auth/passkey/register/start" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(user) = find_user_by_name(&cfg, &username).filter(|u| u.enabled) else {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Active user profile required."}), None);
        };
        use base64::Engine;
        let (rp_id, _origin) = crate::webauthn::derive_rp_and_origin(&cfg.general.portal_public_url, effective_host, is_https);
        let store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        let exclude: Vec<serde_json::Value> = store
            .passkeys
            .iter()
            .filter(|pk| pk.user_uuid == user.uuid)
            .map(|pk| json!({"type": "public-key", "id": pk.id}))
            .collect();
        let ch = sessions.create_webauthn_challenge("register", &user.uuid, &user.username);
        let user_id_b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(user.uuid.as_bytes());
        let display = if user.display_name.trim().is_empty() { &user.username } else { &user.display_name };
        return send_json(
            &mut stream,
            "200 OK",
            &json!({
                "status": "ok",
                "challenge": ch,
                "rp": { "name": "Stealth Tunnels", "id": rp_id },
                "user": { "id": user_id_b64, "name": user.username, "displayName": display },
                "pubKeyCredParams": [
                    { "type": "public-key", "alg": -7 },
                    { "type": "public-key", "alg": -257 }
                ],
                "authenticatorSelection": { "residentKey": "preferred", "userVerification": "preferred" },
                "excludeCredentials": exclude
            }),
            None,
        );
    }

    if method == "POST" && path == "/api/auth/passkey/register/finish" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(user) = find_user_by_name(&cfg, &username).filter(|u| u.enabled) else {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Active user profile required."}), None);
        };
        use base64::Engine;
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let challenge = v.get("challenge").and_then(|x| x.as_str()).unwrap_or("").trim();
        let cred_id = v.get("credential_id").and_then(|x| x.as_str()).unwrap_or("").trim();
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("Passkey").trim();
        let cd_b64 = v.get("client_data_json").and_then(|x| x.as_str()).unwrap_or("");
        let ad_b64 = v.get("authenticator_data").and_then(|x| x.as_str()).unwrap_or("");
        let spki_b64 = v.get("public_key_spki").and_then(|x| x.as_str()).unwrap_or("");
        if cred_id.is_empty() || cred_id.len() > 512 {
            return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":"Invalid credential ID."}), None);
        }
        let Some((ch_uid, _)) = sessions.consume_webauthn_challenge(challenge, "register") else {
            return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":"Registration challenge invalid or expired."}), None);
        };
        if ch_uid != user.uuid {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Challenge mismatch."}), None);
        }
        let (rp_id, origin) = crate::webauthn::derive_rp_and_origin(&cfg.general.portal_public_url, effective_host, is_https);
        if let Err(e) = crate::webauthn::parse_client_data(cd_b64, "webauthn.create", challenge, &origin) {
            return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":e}), None);
        }
        let submitted_spki = if spki_b64.trim().is_empty() {
            None
        } else {
            match base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(spki_b64.trim().trim_end_matches('=')) {
                Ok(b) if !b.is_empty() => Some(b),
                _ => return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":"Invalid public key encoding."}), None),
            }
        };
        let (_ad_raw, sign_count, derived_spki) = match crate::webauthn::parse_registration_auth_data(
            ad_b64,
            &rp_id,
            cred_id,
            submitted_spki.as_deref(),
        ) {
            Ok(r) => r,
            Err(e) => return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":e}), None),
        };
        let pem = crate::webauthn::spki_der_to_pem(&derived_spki);
        if let Err(e) = crate::webauthn::validate_spki_pem(&pem) {
            return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":e}), None);
        }
        let _lock = crate::webauthn::auth_store_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        if store.passkeys.iter().any(|pk| pk.id == cred_id) {
            return send_json(&mut stream, "409 Conflict", &json!({"status":"error","message":"This passkey is already registered."}), None);
        }
        if store.passkeys.iter().filter(|pk| pk.user_uuid == user.uuid).count() >= 10 {
            return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":"Maximum of 10 passkeys per user reached."}), None);
        }
        let label = if name.is_empty() { "Passkey".to_string() } else { name.chars().take(64).collect() };
        store.passkeys.push(crate::webauthn::PasskeyRecord {
            id: cred_id.to_string(),
            user_uuid: user.uuid.clone(),
            username: user.username.clone(),
            name: label,
            public_key_pem: pem,
            sign_count,
            created_at: now_epoch(),
            last_used_at: 0,
        });
        if let Err(e) = crate::webauthn::save_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE, &store) {
            return send_json(&mut stream, "500 Internal Server Error", &json!({"status":"error","message":e}), None);
        }
        audit_log(&format!("portal passkey registered user={} ip={}", user.username, client_ip));
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), None);
    }

    if method == "DELETE" && path.starts_with("/api/auth/passkeys/") {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(user) = find_user_by_name(&cfg, &username).filter(|u| u.enabled) else {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Active user profile required."}), None);
        };
        let id = path["/api/auth/passkeys/".len()..].trim();
        let mut store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        let before = store.passkeys.len();
        store.passkeys.retain(|pk| !(pk.id == id && pk.user_uuid == user.uuid));
        if store.passkeys.len() == before {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Passkey not found."}), None);
        }
        if let Err(e) = crate::webauthn::save_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE, &store) {
            return send_json(&mut stream, "500 Internal Server Error", &json!({"status":"error","message":e}), None);
        }
        audit_log(&format!("portal passkey deleted user={} ip={}", user.username, client_ip));
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), None);
    }

    if method == "POST" && path == "/api/auth/totp/setup" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(user) = find_user_by_name(&cfg, &username).filter(|u| u.enabled) else {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Active user profile required."}), None);
        };
        let secret = match crate::webauthn::try_generate_totp_secret() {
            Ok(s) => s,
            Err(e) => return send_json(&mut stream, "500 Internal Server Error", &json!({"status":"error","message":e}), None),
        };
        let account = if !user.email.trim().is_empty() { user.email.trim() } else { user.username.trim() };
        let uri = crate::webauthn::totp_uri("Stealth Tunnels", account, &secret);
        let _lock = crate::webauthn::auth_store_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        if store.totp.get(&user.uuid).map(|t| t.enabled).unwrap_or(false) {
            return send_json(
                &mut stream,
                "409 Conflict",
                &json!({"status":"error","message":"Disable existing TOTP with a valid code before setting up a new secret."}),
                None,
            );
        }
        store.totp.insert(
            user.uuid.clone(),
            crate::webauthn::TotpRecord {
                secret_base32: secret.clone(),
                enabled: false,
                created_at: now_epoch(),
                last_used_step: 0,
            },
        );
        if let Err(e) = crate::webauthn::save_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE, &store) {
            return send_json(&mut stream, "500 Internal Server Error", &json!({"status":"error","message":e}), None);
        }
        return send_json(&mut stream, "200 OK", &json!({"status":"ok","secret":secret,"uri":uri}), None);
    }

    if method == "POST" && path == "/api/auth/totp/verify" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(user) = find_user_by_name(&cfg, &username).filter(|u| u.enabled) else {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Active user profile required."}), None);
        };
        if sessions.is_rate_limited(&client_ip) || sessions.is_user_rate_limited(&user.username) {
            return send_json(&mut stream, "429 Too Many Requests", &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}), None);
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let code = v.get("code").and_then(|x| x.as_str()).unwrap_or("").trim();
        let _lock = crate::webauthn::auth_store_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        let Some(rec) = store.totp.get_mut(&user.uuid) else {
            return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":"Start TOTP setup first."}), None);
        };
        let Some(step) = crate::webauthn::verify_totp(&rec.secret_base32, code, now_epoch(), rec.last_used_step) else {
            sessions.record_login_fail(&client_ip);
            sessions.record_user_login_fail(&user.username);
            return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":"Invalid 6-digit code."}), None);
        };
        rec.enabled = true;
        rec.last_used_step = step;
        if let Err(e) = crate::webauthn::save_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE, &store) {
            return send_json(&mut stream, "500 Internal Server Error", &json!({"status":"error","message":e}), None);
        }
        audit_log(&format!("portal totp enabled user={} ip={}", user.username, client_ip));
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), None);
    }

    if method == "POST" && path == "/api/auth/totp/disable" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(user) = find_user_by_name(&cfg, &username).filter(|u| u.enabled) else {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Active user profile required."}), None);
        };
        if sessions.is_rate_limited(&client_ip) || sessions.is_user_rate_limited(&user.username) {
            return send_json(&mut stream, "429 Too Many Requests", &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}), None);
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let code = v.get("code").and_then(|x| x.as_str()).unwrap_or("").trim();
        let _lock = crate::webauthn::auth_store_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut store = crate::webauthn::load_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE);
        if let Some(rec) = store.totp.get(&user.uuid) {
            if rec.enabled
                && crate::webauthn::verify_totp(&rec.secret_base32, code, now_epoch(), rec.last_used_step).is_none()
            {
                sessions.record_login_fail(&client_ip);
                sessions.record_user_login_fail(&user.username);
                return send_json(&mut stream, "400 Bad Request", &json!({"status":"error","message":"Valid 6-digit code required to disable TOTP."}), None);
            }
        }
        store.totp.remove(&user.uuid);
        if let Err(e) = crate::webauthn::save_auth_store(crate::webauthn::DEFAULT_AUTH_STORE_FILE, &store) {
            return send_json(&mut stream, "500 Internal Server Error", &json!({"status":"error","message":e}), None);
        }
        audit_log(&format!("portal totp disabled user={} ip={}", user.username, client_ip));
        return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), None);
    }

    if method == "GET" && path.starts_with("/api/clients/") && path.ends_with("/export") {
        let Some(uuid) = path.strip_prefix("/api/clients/").and_then(|s| s.strip_suffix("/export")).filter(|u| !u.is_empty()) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
        };
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        if let Some(c) = cfg.clients.get(uuid) {
            if !user_owns_client(&cfg, &username, c) {
                return send_json(&mut stream, "403 Forbidden", &json!({"status":"forbidden"}), None);
            }
            if let Some(reason) = client_block_reason_for_cfg(&cfg, c, &usage, now) {
                return send_json(
                    &mut stream,
                    "403 Forbidden",
                    &json!({"status":"error","message": format!("Client is {}", reason)}),
                    None,
                );
            }
            let route = resolve_for_client(c, &cfg.exit_nodes, &health, &cfg.general.exit_failover_policy);
            let en = route.active_exit_uuid.as_ref().and_then(|id| cfg.exit_nodes.get(id));
            let route_label = en
                .map(|node| format!("[{}] {}", node.country_code, node.name))
                .unwrap_or_else(|| if route.mode == "block" { "BLOCKED".into() } else { "Direct (Router)".into() });
            let backups = resolve_effective_backups(&cfg, c);
            let bundle = export_client_bundle(&cfg.general, c, en, &backups);
            let items = [(c, en)];
            let clash_yaml = build_clash_yaml(&cfg.general, &items, &backups);
            let singbox_json = serde_json::to_string_pretty(&build_singbox_subscription(&cfg.general, &items, &backups)).unwrap_or_default();
            let surge_conf = build_surge_subscription(&cfg.general, &items, &backups);
            let qx_conf = build_qx_subscription(&cfg.general, &items, &backups);
            let loon_conf = build_loon_subscription(&cfg.general, &items, &backups);
            let mut val = serde_json::to_value(bundle).unwrap_or_default();
            val["name"] = json!(c.name);
            val["route_label"] = json!(route_label);
            val["clash_yaml"] = json!(clash_yaml);
            val["singbox_json"] = json!(singbox_json);
            val["surge_conf"] = json!(surge_conf);
            val["qx_conf"] = json!(qx_conf);
            val["loon_conf"] = json!(loon_conf);
            let (sub_path, sub_url) = build_sub_links(&cfg, &c.subscription_token);
            if !sub_path.is_empty() {
                val["sub_path"] = json!(sub_path);
            }
            if !sub_url.is_empty() {
                val["sub_url"] = json!(sub_url);
            }
            return send_json(&mut stream, "200 OK", &val, None);
        }
        return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
    }

    if method == "POST" && path == "/api/clients" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        if !cfg.general.portal_allow_client_create {
            return send_json(
                &mut stream,
                "403 Forbidden",
                &json!({"status":"error","message":"Client self-creation is disabled by admin"}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
        let exit_node = v.get("exit_node").and_then(|x| x.as_str()).unwrap_or("").trim();
        let protocols_csv = match v.get("protocols") {
            Some(serde_json::Value::Array(arr)) => arr
                .iter()
                .filter_map(|p| p.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| matches!(s.as_str(), "vless" | "hysteria" | "awg"))
                .collect::<Vec<_>>()
                .join(","),
            Some(serde_json::Value::String(s)) => s
                .split(',')
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| matches!(p.as_str(), "vless" | "hysteria" | "awg"))
                .collect::<Vec<_>>()
                .join(","),
            _ => String::new(),
        };
        let routing_profile = v
            .get("routing_profile")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim();
        let mut args = vec![
            "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_create.php",
            &username,
            name,
            exit_node,
        ];
        if !protocols_csv.is_empty() || !routing_profile.is_empty() {
            args.push(&protocols_csv);
        }
        if !routing_profile.is_empty() {
            args.push(routing_profile);
        }
        let out = Command::new("/usr/local/bin/php").args(&args).output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!("portal client_create user={} name={} exit={}", username, name, exit_node));
                    // Immediately trigger reconfigure so the newly minted client works right away
                    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to create client"}),
                None,
            ),
        };
    }

    if method == "POST" && path == "/api/user/rotate_token" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        if find_user_by_name(&cfg, &username).map(|u| !u.enabled || crate::usage::is_user_expired(u, now)).unwrap_or(true) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Account is disabled or expired."}), None);
        }
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "rotate_user_token",
                &username,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if let Ok(mut parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if parsed.get("status").and_then(|s| s.as_str()) == Some("ok") {
                        audit_log(&format!("portal user_rotate_token user={}", username));
                        let tok = parsed.get("subscription_token").and_then(|s| s.as_str()).unwrap_or("");
                        let (sub_path, sub_full) = build_sub_links(&cfg, tok);
                        parsed["user_sub_url"] = json!(if sub_full.is_empty() { sub_path } else { sub_full });
                    }
                    send_json(&mut stream, "200 OK", &parsed, None)
                } else {
                    send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
                }
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to rotate user subscription token"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/edit") {
        let Some(uuid) = path.strip_prefix("/api/clients/").and_then(|s| s.strip_suffix("/edit")).filter(|u| !u.is_empty()) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
        };
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(c) = cfg.clients.get(uuid) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Client not found"}), None);
        };
        if !user_owns_client(&cfg, &username, c) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Access denied"}), None);
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
        let protocols_csv = match v.get("protocols") {
            Some(serde_json::Value::Array(arr)) => arr
                .iter()
                .filter_map(|p| p.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| matches!(s.as_str(), "vless" | "hysteria" | "awg"))
                .collect::<Vec<_>>()
                .join(","),
            Some(serde_json::Value::String(s)) => s
                .split(',')
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| matches!(p.as_str(), "vless" | "hysteria" | "awg"))
                .collect::<Vec<_>>()
                .join(","),
            _ => String::new(),
        };
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "edit_client",
                &username,
                uuid,
                name,
                &protocols_csv,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!("portal client_edit user={} client={}", username, uuid));
                    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to update device"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/exit") {
        let Some(uuid) = path.strip_prefix("/api/clients/").and_then(|s| s.strip_suffix("/exit")).filter(|u| !u.is_empty()) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
        };
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(c) = cfg.clients.get(uuid) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Client not found"}), None);
        };
        if !user_owns_client(&cfg, &username, c) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Access denied"}), None);
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let exit_node = v.get("exit_node").and_then(|x| x.as_str()).unwrap_or("").trim();
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "set_exit",
                &username,
                uuid,
                exit_node,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!("portal set_exit user={} client={} exit={}", username, uuid, exit_node));
                    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to update exit node"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/routing-profile") {
        let Some(uuid) = path.strip_prefix("/api/clients/").and_then(|s| s.strip_suffix("/routing-profile")).filter(|u| !u.is_empty()) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
        };
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(c) = cfg.clients.get(uuid) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Client not found"}), None);
        };
        if !user_owns_client(&cfg, &username, c) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Access denied"}), None);
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let profile_uuid = v.get("routing_profile").and_then(|x| x.as_str()).unwrap_or("").trim();
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "set_routing_profile",
                &username,
                uuid,
                profile_uuid,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!("portal set_routing_profile user={} client={} profile={}", username, uuid, profile_uuid));
                    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to update routing profile"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/backup") {
        let Some(uuid) = path.strip_prefix("/api/clients/").and_then(|s| s.strip_suffix("/backup")).filter(|u| !u.is_empty()) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
        };
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(c) = cfg.clients.get(uuid) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Client not found"}), None);
        };
        if !user_owns_client(&cfg, &username, c) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Access denied"}), None);
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
        let flag = if enabled { "1" } else { "0" };
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "set_backup",
                &username,
                uuid,
                flag,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!(
                        "portal client set_backup user={} client={} enabled={}",
                        username, uuid, flag
                    ));
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to update backup setting"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/adblock") {
        let Some(uuid) = path.strip_prefix("/api/clients/").and_then(|s| s.strip_suffix("/adblock")).filter(|u| !u.is_empty()) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
        };
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(c) = cfg.clients.get(uuid) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Client not found"}), None);
        };
        if !user_owns_client(&cfg, &username, c) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Access denied"}), None);
        }
        let ab = crate::config::detect_router_adblock(&cfg.general);
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
        if enabled && !ab.available {
            return send_json(
                &mut stream,
                "400 Bad Request",
                &json!({"status":"error","message":"Router ad-blocking is not configured or active"}),
                None,
            );
        }
        let flag = if enabled { "1" } else { "0" };
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "set_adblock",
                &username,
                uuid,
                flag,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!(
                        "portal client set_adblock user={} client={} enabled={}",
                        username, uuid, flag
                    ));
                    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to update ad-blocking setting"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/rotate_token") {
        let Some(uuid) = path.strip_prefix("/api/clients/").and_then(|s| s.strip_suffix("/rotate_token")).filter(|u| !u.is_empty()) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
        };
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let Some(c) = cfg.clients.get(uuid) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Client not found"}), None);
        };
        if !user_owns_client(&cfg, &username, c) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Access denied"}), None);
        }
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "rotate_token",
                &username,
                uuid,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!("portal rotate_token user={} client={}", username, uuid));
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to rotate token"}),
                None,
            ),
        };
    }

    if method == "DELETE" && path.starts_with("/api/clients/") {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let uuid = &path["/api/clients/".len()..];
        let Some(c) = cfg.clients.get(uuid) else {
            return send_json(&mut stream, "404 Not Found", &json!({"status":"error","message":"Client not found"}), None);
        };
        if !user_owns_client(&cfg, &username, c) {
            return send_json(&mut stream, "403 Forbidden", &json!({"status":"error","message":"Access denied"}), None);
        }
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/portal_client_manage.php",
                "delete",
                &username,
                uuid,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                if php_result_ok(&raw) {
                    audit_log(&format!("portal client_delete user={} client={}", username, uuid));
                    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                }
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to delete client"}),
                None,
            ),
        };
    }

    send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None)
}

pub const DEFAULT_MAGIC_LINKS_FILE: &str = "/var/db/stealthtunnels_magic_links.json";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MagicLinkRecord {
    pub token: String,
    pub user_uuid: String,
    pub username: String,
    pub expires_at: u64,
    pub created_at: u64,
}

fn gen_magic_token() -> String {
    let mut b = [0u8; 32];
    let mut f = std::fs::File::open("/dev/urandom").expect("failed to open /dev/urandom");
    f.read_exact(&mut b).expect("failed to read /dev/urandom");
    b.iter().map(|byte| format!("{:02x}", byte)).collect()
}

fn load_magic_links(path: &str, now: u64) -> Vec<MagicLinkRecord> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<MagicLinkRecord>>(&s).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.expires_at > now)
        .collect()
}

fn save_magic_links(path: &str, links: &[MagicLinkRecord]) -> Result<(), String> {
    let data = serde_json::to_string_pretty(links).map_err(|e| e.to_string())?;
    crate::write_atomic(path, &data, 0o600)
}

pub fn create_magic_link(
    path: &str,
    user_uuid: &str,
    username: &str,
    ttl_secs: u64,
) -> Result<MagicLinkRecord, String> {
    let _guard = magic_links_lock().lock().unwrap_or_else(|e| e.into_inner());
    let now = now_epoch();
    let mut links = load_magic_links(path, now);
    let rec = MagicLinkRecord {
        token: gen_magic_token(),
        user_uuid: user_uuid.to_string(),
        username: username.to_string(),
        expires_at: now.saturating_add(ttl_secs),
        created_at: now,
    };
    links.push(rec.clone());
    save_magic_links(path, &links)?;
    Ok(rec)
}

pub fn consume_magic_link(path: &str, token: &str) -> Option<MagicLinkRecord> {
    let tok = token.trim();
    if tok.is_empty() {
        return None;
    }
    let _guard = magic_links_lock().lock().unwrap_or_else(|e| e.into_inner());
    let now = now_epoch();
    let mut links = load_magic_links(path, now);
    let mut matched: Option<MagicLinkRecord> = None;
    links.retain(|r| {
        if matched.is_none()
            && r.expires_at > now
            && crate::mesh::constant_time_eq(r.token.as_bytes(), tok.as_bytes())
        {
            matched = Some(r.clone());
            false
        } else {
            r.expires_at > now
        }
    });
    if matched.is_some() {
        let _ = save_magic_links(path, &links);
    }
    matched
}

fn find_user_by_name<'a>(cfg: &'a PluginConfig, username: &str) -> Option<&'a crate::config::UserConfig> {
    let q = username.trim();
    cfg.users.values().find(|u| {
        u.username.eq_ignore_ascii_case(q)
            || u.opnsense_user.eq_ignore_ascii_case(q)
            || (!u.email.trim().is_empty() && u.email.trim().eq_ignore_ascii_case(q))
    })
}

fn build_sub_links(cfg: &PluginConfig, token: &str) -> (String, String) {
    if token.is_empty() {
        return (String::new(), String::new());
    }
    let path = format!("/sub/{}", token);
    let base = cfg.general.portal_public_url.trim_end_matches('/');
    let full = if base.is_empty() {
        String::new()
    } else {
        format!("{}/sub/{}", base, token)
    };
    (path, full)
}

fn user_owns_client(cfg: &PluginConfig, username: &str, client: &crate::config::ClientConfig) -> bool {
    let now = now_epoch();
    match find_user_by_name(cfg, username) {
        Some(u) if u.enabled && !crate::usage::is_user_expired(u, now) => {
            client.owner_user == u.uuid
                || (!u.username.is_empty() && client.owner_user.eq_ignore_ascii_case(&u.username))
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_subscription(
    stream: &mut TcpStream,
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
    now: u64,
    token: &str,
    fmt_override: Option<&str>,
    user_agent: &str,
    client_ip: &str,
    hwid: &str,
    device_os: &str,
    device_model: &str,
) -> Result<(), String> {
    if token.is_empty() {
        return send_resp(stream, "404 Not Found", "text/plain", b"Not Found", None);
    }
    let mut matched = Vec::new();
    let mut upload_total: u64 = 0;
    let mut download_total: u64 = 0;
    let mut quota_total_bytes: u64 = 0;
    let mut expire_ts: u64 = 0;
    let mut max_sub_devices: u32 = 0;

    if let Some(c) = cfg
        .clients
        .values()
        .find(|c| {
            client_block_reason_for_cfg(cfg, c, usage, now).is_none()
                && !c.subscription_token.is_empty()
                && crate::mesh::constant_time_eq(c.subscription_token.as_bytes(), token.as_bytes())
        })
    {
        let route = resolve_for_client(c, &cfg.exit_nodes, health, &cfg.general.exit_failover_policy);
        let en = route.active_exit_uuid.as_ref().and_then(|id| cfg.exit_nodes.get(id));
        if let Some(u) = usage.get(&c.uuid) {
            upload_total = u.tx_bytes;
            download_total = u.rx_bytes;
        }
        quota_total_bytes = if c.quota_gb > 0 {
            c.quota_gb.saturating_mul(BYTES_PER_GB)
        } else {
            cfg.users
                .get(&c.owner_user)
                .map(|u| u.quota_gb.saturating_mul(BYTES_PER_GB))
                .unwrap_or(0)
        };
        let client_exp = expiry_to_epoch(&c.expiry_date).unwrap_or(0);
        let user_exp = cfg
            .users
            .get(&c.owner_user)
            .and_then(|u| expiry_to_epoch(&u.expiry_date))
            .unwrap_or(0);
        expire_ts = match (client_exp, user_exp) {
            (0, u) => u,
            (ce, 0) => ce,
            (ce, u) => ce.min(u),
        };
        max_sub_devices = if c.max_sub_devices > 0 {
            c.max_sub_devices
        } else {
            cfg.users
                .get(&c.owner_user)
                .map(|u| u.max_sub_devices)
                .unwrap_or(0)
        };
        matched.push((c, en));
    } else if let Some(u) = cfg
        .users
        .values()
        .find(|u| {
            u.enabled
                && !crate::usage::is_user_expired(u, now)
                && !u.subscription_token.is_empty()
                && crate::mesh::constant_time_eq(u.subscription_token.as_bytes(), token.as_bytes())
        })
    {
        let u_uuid = u.uuid.as_str();
        for c in cfg.clients.values() {
            let owned = c.owner_user == u_uuid
                || (!u.username.is_empty() && c.owner_user.eq_ignore_ascii_case(&u.username));
            if owned {
                if let Some(us) = usage.get(&c.uuid) {
                    upload_total = upload_total.saturating_add(us.tx_bytes);
                    download_total = download_total.saturating_add(us.rx_bytes);
                }
                if client_block_reason_for_cfg(cfg, c, usage, now).is_none() {
                    let route = resolve_for_client(c, &cfg.exit_nodes, health, &cfg.general.exit_failover_policy);
                    let en = route.active_exit_uuid.as_ref().and_then(|id| cfg.exit_nodes.get(id));
                    matched.push((c, en));
                }
            }
        }
        quota_total_bytes = u.quota_gb.saturating_mul(BYTES_PER_GB);
        expire_ts = expiry_to_epoch(&u.expiry_date).unwrap_or(0);
        max_sub_devices = u.max_sub_devices;
    }

    if matched.is_empty() {
        return send_resp(stream, "404 Not Found", "text/plain", b"Subscription not found or expired", None);
    }

    if !hwid.trim().is_empty() {
        let _guard = hwid_store_lock().lock().unwrap_or_else(|e| e.into_inner());
        let mut hwid_store = load_hwid_store(DEFAULT_HWID_FILE);
        match check_and_record_hwid(
            &mut hwid_store,
            HwidRequest {
                token,
                hwid,
                device_os,
                device_model,
                client_ip,
                max_devices: max_sub_devices,
                now,
            },
        ) {
            Ok(true) => {
                let _ = save_hwid_store(DEFAULT_HWID_FILE, &hwid_store);
            }
            Ok(false) => {}
            Err(msg) => {
                return send_resp(stream, "403 Forbidden", "text/plain", msg.as_bytes(), None);
            }
        }
    }

    // Merge effective backup servers across matched clients (deduped by uuid, priority-sorted)
    let mut backup_map: BTreeMap<&str, &crate::config::BackupServerConfig> = BTreeMap::new();
    for (c, _) in &matched {
        for bs in resolve_effective_backups(cfg, c) {
            backup_map.insert(bs.uuid.as_str(), bs);
        }
    }
    let effective_backups: Vec<&crate::config::BackupServerConfig> =
        backup_map.values().copied().collect();

    // Smart User-Agent auto-detection when no explicit format suffix or ?format= is given
    let ua = user_agent.to_ascii_lowercase();
    let format = fmt_override.unwrap_or_else(|| {
        if ua.contains("clash")
            || ua.contains("mihomo")
            || ua.contains("stash")
            || ua.contains("verge")
            || ua.contains("flclash")
        {
            "clash"
        } else if ua.contains("sing-box")
            || ua.contains("singbox")
            || ua.contains("sfa/")
            || ua.contains("sfi/")
            || ua.contains("hiddify")
            || ua.contains("karing")
        {
            "singbox"
        } else if ua.contains("surge") {
            "surge"
        } else if ua.contains("quantumult") {
            "qx"
        } else if ua.contains("loon") {
            "loon"
        } else {
            "base64"
        }
    });

    let userinfo = format!(
        "upload={}; download={}; total={}; expire={}",
        upload_total, download_total, quota_total_bytes, expire_ts
    );
    let extra_headers = [
        ("Subscription-Userinfo", userinfo.as_str()),
        ("Profile-Update-Interval", "12"),
        ("Profile-Title", "Stealth-Tunnels"),
    ];

    match format {
        "clash" => {
            let yaml = build_clash_yaml(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/yaml; charset=utf-8", yaml.as_bytes(), &extra_headers)
        }
        "singbox" => {
            let sb = build_singbox_subscription(&cfg.general, &matched, &effective_backups);
            let body = serde_json::to_string_pretty(&sb).unwrap_or_default();
            send_resp_headers(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes(), &extra_headers)
        }
        "surge" => {
            let surge = build_surge_subscription(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", surge.as_bytes(), &extra_headers)
        }
        "qx" => {
            let qx = build_qx_subscription(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", qx.as_bytes(), &extra_headers)
        }
        "loon" => {
            let loon = build_loon_subscription(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", loon.as_bytes(), &extra_headers)
        }
        "wg" => {
            let mut blocks = Vec::new();
            for (c, _) in &matched {
                if let Some(conf) = crate::exporter::build_wg_plain_conf(&cfg.general, c) {
                    blocks.push(conf);
                }
            }
            if blocks.is_empty() {
                send_resp(stream, "404 Not Found", "text/plain", b"No WireGuard config available", None)
            } else {
                let body = blocks.join("\n\n");
                send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", body.as_bytes(), &extra_headers)
            }
        }
        _ => {
            let mut uris = Vec::new();
            for (c, en) in &matched {
                let b = export_client_bundle(&cfg.general, c, *en, &[]);
                if let Some(u) = b.vless_uri {
                    uris.push(u);
                }
                if let Some(u) = b.vless_xhttp_uri {
                    uris.push(u);
                }
                if let Some(u) = b.hysteria2_uri {
                    uris.push(u);
                }
            }
            for bs in crate::exporter::sort_backup_servers(&effective_backups) {
                if let Some(u) = crate::exporter::build_backup_server_uri(bs) {
                    uris.push(u);
                }
            }
            let body = B64.encode(uris.join("\n"));
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", body.as_bytes(), &extra_headers)
        }
    }
}

fn verify_opnsense_auth(auth_server: &str, username: &str, password: &str) -> bool {
    let mut child = match Command::new("/usr/local/bin/php")
        .args([
            "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/auth_check.php",
            auth_server,
            username,
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(password.as_bytes());
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

fn send_json(
    stream: &mut TcpStream,
    status: &str,
    val: &serde_json::Value,
    cookie: Option<&str>,
) -> Result<(), String> {
    let body = serde_json::to_string(val).unwrap_or_else(|_| "{}".into());
    send_resp(stream, status, "application/json; charset=utf-8", body.as_bytes(), cookie)
}

thread_local! {
    static CURRENT_IS_HTTPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn send_resp(
    stream: &mut TcpStream,
    status: &str,
    ctype: &str,
    body: &[u8],
    cookie: Option<&str>,
) -> Result<(), String> {
    let mut hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: {}\r\nConnection: close\r\n",
        status,
        ctype,
        body.len(),
        PORTAL_CSP
    );
    if CURRENT_IS_HTTPS.with(|f| f.get()) {
        hdr.push_str("Strict-Transport-Security: max-age=31536000; includeSubDomains\r\n");
    }
    if let Some(c) = cookie {
        hdr.push_str(&format!("Set-Cookie: {}\r\n", c));
    }
    hdr.push_str("\r\n");
    stream.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())
}

fn send_resp_headers(
    stream: &mut TcpStream,
    status: &str,
    ctype: &str,
    body: &[u8],
    extra: &[(&str, &str)],
) -> Result<(), String> {
    let mut hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        status,
        ctype,
        body.len()
    );
    if CURRENT_IS_HTTPS.with(|f| f.get()) {
        hdr.push_str("Strict-Transport-Security: max-age=31536000; includeSubDomains\r\n");
    }
    for (k, v) in extra {
        hdr.push_str(&format!("{}: {}\r\n", k, v));
    }
    hdr.push_str("\r\n");
    stream.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ClientConfig, PluginConfig, UserConfig};

    #[test]
    fn ownership_strictly_denies_unmapped_and_disabled_users() {
        let mut cfg = PluginConfig::default();
        cfg.users.insert(
            "u1".into(),
            UserConfig {
                uuid: "u1".into(),
                enabled: true,
                username: "alice".into(),
                opnsense_user: "alice_opn".into(),
                ..Default::default()
            },
        );
        cfg.users.insert(
            "u2".into(),
            UserConfig {
                uuid: "u2".into(),
                enabled: false,
                username: "bob".into(),
                ..Default::default()
            },
        );

        let alice_client = ClientConfig {
            uuid: "c1".into(),
            owner_user: "u1".into(),
            ..Default::default()
        };
        let bob_client = ClientConfig {
            uuid: "c2".into(),
            owner_user: "u2".into(),
            ..Default::default()
        };
        let unowned_client = ClientConfig {
            uuid: "c3".into(),
            owner_user: String::new(),
            ..Default::default()
        };

        assert!(user_owns_client(&cfg, "alice", &alice_client));
        assert!(user_owns_client(&cfg, "ALICE_OPN", &alice_client));
        assert!(!user_owns_client(&cfg, "alice", &bob_client));
        assert!(!user_owns_client(&cfg, "alice", &unowned_client));
        assert!(!user_owns_client(&cfg, "bob", &bob_client));
        assert!(!user_owns_client(&cfg, "stranger", &alice_client));
        assert!(!user_owns_client(&cfg, "stranger", &unowned_client));
    }

    #[test]
    fn sub_route_parses_path_and_query_tokens() {
        assert_eq!(parse_sub_route("/sub/abc123", ""), Some(("abc123".into(), None)));
        assert_eq!(parse_sub_route("/sub/abc123/clash", ""), Some(("abc123".into(), Some("clash"))));
        assert_eq!(parse_sub_route("/sub/abc123", "format=singbox"), Some(("abc123".into(), Some("singbox"))));
        assert_eq!(parse_sub_route("/sub", "token=abc123&format=loon"), Some(("abc123".into(), Some("loon"))));
        assert_eq!(parse_sub_route("/sub", ""), None);
    }

    #[test]
    fn content_length_parses_case_insensitively() {
        let hdr = "POST /api/login HTTP/1.1\r\nHost: localhost\r\ncontent-length: 42\r\n";
        assert_eq!(parse_content_length(hdr), 42);
    }

    #[test]
    fn loopback_check_guards_forwarded_headers() {
        assert!(is_loopback_ip("127.0.0.1"));
        assert!(is_loopback_ip("::1"));
        assert!(!is_loopback_ip("203.0.113.5"));
    }

    #[test]
    fn security_hardening_and_hwid_helpers() {
        let store = SessionStore::new();
        for _ in 0..4 {
            assert!(!store.record_user_login_fail("Alice"));
        }
        assert!(store.record_user_login_fail("alice"));
        assert!(store.is_user_rate_limited("ALICE"));
        store.clear_user_login_fail("alice");
        assert!(!store.is_user_rate_limited("alice"));

        for _ in 0..SUB_MAX_HITS {
            assert!(store.allow_sub_hit("198.51.100.1"));
        }
        assert!(!store.allow_sub_hit("198.51.100.1"));

        assert!(check_same_origin("GET", "/api/me", "cross-site", "https://evil.example", "vpn.example.com"));
        assert!(!check_same_origin("POST", "/api/login", "cross-site", "https://evil.example", "vpn.example.com"));
        assert!(!check_same_origin("POST", "/api/clients", "same-site", "", "vpn.example.com"));
        assert!(!check_same_origin("POST", "/api/clients", "", "", "vpn.example.com"));
        assert!(!check_same_origin("POST", "/api/clients", "cross-site", "", "vpn.example.com"));
        assert!(!check_same_origin("DELETE", "/api/clients/1", "same-origin", "https://evil.example", "vpn.example.com"));
        assert!(check_same_origin("POST", "/api/clients", "same-origin", "https://vpn.example.com", "vpn.example.com"));

        assert!(is_valid_forward_auth_user("alice.smith@example.com"));
        assert!(!is_valid_forward_auth_user("alice\r\nX-Evil: 1"));
        assert!(!is_valid_forward_auth_user(""));

        let mut hwid = BTreeMap::new();
        assert_eq!(
            check_and_record_hwid(
                &mut hwid,
                HwidRequest {
                    token: "tok1",
                    hwid: "dev-1",
                    device_os: "iOS",
                    device_model: "iPhone",
                    client_ip: "1.2.3.4",
                    max_devices: 1,
                    now: 100,
                }
            ),
            Ok(true)
        );
        // Refreshing existing device succeeds even at cap
        assert_eq!(
            check_and_record_hwid(
                &mut hwid,
                HwidRequest {
                    token: "tok1",
                    hwid: "dev-1",
                    device_os: "iOS",
                    device_model: "iPhone",
                    client_ip: "1.2.3.5",
                    max_devices: 1,
                    now: 200,
                }
            ),
            Ok(true)
        );
        // Second unique device exceeds cap
        assert!(check_and_record_hwid(
            &mut hwid,
            HwidRequest {
                token: "tok1",
                hwid: "dev-2",
                device_os: "Android",
                device_model: "Pixel",
                client_ip: "1.2.3.6",
                max_devices: 1,
                now: 200,
            }
        )
        .is_err());

        let metrics = render_prometheus_metrics(&PluginConfig::default(), &BTreeMap::new(), &BTreeMap::new());
        assert!(metrics.contains("stealthtunnels_clients_total 0"));
        assert!(metrics.contains("stealthtunnels_exitnodes_healthy 0"));
    }

    #[test]
    fn test_magic_links_single_use_expiry_and_email_match() {
        let tmp = format!(
            "/tmp/stealthtunnels-magic-test-{}-{}.json",
            std::process::id(),
            now_epoch()
        );
        let _ = std::fs::remove_file(&tmp);

        let rec = create_magic_link(&tmp, "u-alice", "alice", 3600).expect("create magic link");
        assert_eq!(rec.token.len(), 64);

        // First consumption succeeds
        let got = consume_magic_link(&tmp, &rec.token).expect("consume valid");
        assert_eq!(got.user_uuid, "u-alice");
        assert_eq!(got.username, "alice");

        // Replay rejected
        assert!(consume_magic_link(&tmp, &rec.token).is_none());

        // Expired record rejected
        let expired = vec![MagicLinkRecord {
            token: "expired-tok".into(),
            user_uuid: "u-bob".into(),
            username: "bob".into(),
            expires_at: now_epoch().saturating_sub(10),
            created_at: now_epoch().saturating_sub(100),
        }];
        save_magic_links(&tmp, &expired).unwrap();
        assert!(consume_magic_link(&tmp, "expired-tok").is_none());

        let _ = std::fs::remove_file(&tmp);

        let mut cfg = PluginConfig::default();
        cfg.users.insert(
            "u-email".into(),
            crate::config::UserConfig {
                uuid: "u-email".into(),
                enabled: true,
                username: "charlie".into(),
                email: "Charlie@Example.COM".into(),
                ..Default::default()
            },
        );
        assert!(find_user_by_name(&cfg, "charlie@example.com").is_some());
        assert!(find_user_by_name(&cfg, "CHARLIE").is_some());
        assert!(find_user_by_name(&cfg, "nobody@example.com").is_none());
    }
}
