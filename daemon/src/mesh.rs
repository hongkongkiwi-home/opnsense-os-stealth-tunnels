use crate::config::{load_from_opnsense_xml, GeneralConfig, MeshPeerConfig, PluginConfig};
use crate::exitnode::{
    apply_congestion_check, apply_hysteresis, load_health_state, save_health_state, ExitNodeHealth,
};
use crate::usage::now_epoch;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_INVITES_FILE: &str = "/var/db/stealthtunnels_mesh_invites.json";
const MESH_MANAGE_PHP: &str =
    "/usr/local/opnsense/scripts/OPNsense/StealthTunnels/mesh_manage.php";
const INVITE_TTL_SECS: u64 = 900; // 15 minutes
const REPLAY_WINDOW_SECS: u64 = 60;
const MAX_CONCURRENT_CONNS: usize = 32;
const MAX_REQUEST_BYTES: usize = 65_536;
const PAIR_MAX_FAILS: u32 = 10;
const PAIR_WINDOW_SECS: u64 = 300;

// ---------------------------------------------------------------------------
// Pure-Rust SHA-256 & HMAC-SHA256 (RFC 6234 / RFC 2104 — zero external crates)
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let kh = sha256(key);
        k_block[..32].copy_from_slice(&kh);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&opad);
    outer[64..].copy_from_slice(&inner_hash);
    sha256(&outer)
}

pub fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn sign_mesh_request(
    secret: &str,
    method: &str,
    path: &str,
    timestamp: u64,
    body: &[u8],
) -> String {
    let body_hash = hex_encode(&sha256(body));
    let canonical = format!(
        "{}\n{}\n{}\n{}",
        method.to_ascii_uppercase(),
        path,
        timestamp,
        body_hash
    );
    hex_encode(&hmac_sha256(secret.as_bytes(), canonical.as_bytes()))
}

pub fn verify_mesh_signature(
    secret: &str,
    method: &str,
    path: &str,
    timestamp: u64,
    body: &[u8],
    provided_sig: &str,
    now_secs: u64,
) -> Result<(), String> {
    if secret.is_empty() {
        return Err("empty shared secret".into());
    }
    let drift = now_secs.abs_diff(timestamp);
    if drift > REPLAY_WINDOW_SECS {
        return Err(format!("timestamp outside {}s replay window", REPLAY_WINDOW_SECS));
    }
    let expected = sign_mesh_request(secret, method, path, timestamp, body);
    let prov = provided_sig.trim().to_ascii_lowercase();
    if !constant_time_eq(expected.as_bytes(), prov.as_bytes()) {
        return Err("invalid HMAC signature".into());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Randomness & Invite Token Management
// ---------------------------------------------------------------------------

fn rand_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    let mut f = fs::File::open("/dev/urandom").expect("failed to open /dev/urandom");
    f.read_exact(&mut b).expect("failed to read /dev/urandom");
    b
}

fn gen_uuid_v4() -> String {
    let mut b = rand_bytes::<16>();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

fn gen_hex_token(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len];
    let mut f = fs::File::open("/dev/urandom").expect("failed to open /dev/urandom");
    f.read_exact(&mut buf).expect("failed to read /dev/urandom");
    hex_encode(&buf)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshInviteRecord {
    pub code: String,
    pub expires_at: u64,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshInvitePayload {
    pub url: String,
    pub code: String,
    pub node_name: String,
    pub country_code: String,
    pub expires_at: u64,
}

fn load_invites(path: &str) -> Vec<MeshInviteRecord> {
    let now = now_epoch();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<MeshInviteRecord>>(&s).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.expires_at > now)
        .collect()
}

fn invites_lock() -> &'static Mutex<()> {
    use std::sync::OnceLock;
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

fn save_invites(path: &str, invites: &[MeshInviteRecord]) -> Result<(), String> {
    let data = serde_json::to_string_pretty(invites).map_err(|e| e.to_string())?;
    crate::write_atomic(path, &data, 0o600)
}

fn consume_invite(path: &str, code: &str) -> bool {
    let _guard = invites_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut invites = load_invites(path);
    let now = now_epoch();
    let mut found = false;
    invites.retain(|r| {
        if !found && r.expires_at > now && constant_time_eq(r.code.as_bytes(), code.as_bytes()) {
            found = true;
            false
        } else {
            r.expires_at > now
        }
    });
    if found {
        let _ = save_invites(path, &invites);
    }
    found
}

fn is_disallowed_mesh_host(host: &str) -> bool {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    if h.is_empty()
        || h.chars().any(|c| c.is_ascii_control() || c.is_whitespace())
        || h.eq_ignore_ascii_case("localhost")
        || h.to_ascii_lowercase().ends_with(".localhost")
    {
        return true;
    }
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_loopback() || v4.is_link_local() || v4.is_unspecified()
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
    }
    false
}

fn validate_mesh_url(url: &str) -> Result<(), String> {
    let u = url.trim();
    if u.is_empty() {
        return Ok(());
    }
    if u.chars().any(|c| c.is_ascii_control() || c.is_whitespace()) {
        return Err("mesh URL contains invalid characters".into());
    }
    let rest = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .ok_or_else(|| "mesh URL must start with http:// or https://".to_string())?;
    let host_port = rest.split('/').next().unwrap_or("");
    let host = if let Some(h) = host_port.strip_prefix('[') {
        h.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    if is_disallowed_mesh_host(host) {
        return Err(format!("mesh URL host '{}' is not allowed", host));
    }
    Ok(())
}

pub fn encode_invite_token(payload: &MeshInvitePayload) -> Result<String, String> {
    let json = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    Ok(format!("stealthtunnels-mesh://{}", B64URL.encode(json)))
}

pub fn decode_invite_token(token: &str) -> Result<MeshInvitePayload, String> {
    let body = token
        .trim()
        .strip_prefix("stealthtunnels-mesh://")
        .ok_or_else(|| "Invite token must start with stealthtunnels-mesh://".to_string())?;
    let raw = B64URL
        .decode(body)
        .map_err(|e| format!("Invalid base64url invite token: {}", e))?;
    serde_json::from_slice(&raw).map_err(|e| format!("Invalid invite JSON: {}", e))
}

fn audit_log(msg: &str) {
    let _ = Command::new("logger")
        .args(["-t", "stealthtunnels", "-p", "local0.info", msg])
        .status();
}

fn call_mesh_manage(action: &str, payload: &Value) -> Result<Value, String> {
    let mut child = Command::new("/usr/local/bin/php")
        .args([MESH_MANAGE_PHP, action])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn mesh_manage.php: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        let data = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        stdin
            .write_all(&data)
            .map_err(|e| format!("failed writing stdin to mesh_manage.php: {}", e))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("failed waiting on mesh_manage.php: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "mesh_manage.php {} failed: {} {}",
            action,
            stdout.trim(),
            stderr.trim()
        ));
    }
    serde_json::from_str(&stdout).map_err(|e| format!("invalid JSON from mesh_manage.php: {} ({})", e, stdout))
}

fn mesh_node_name(g: &GeneralConfig) -> String {
    if !g.mesh_node_name.trim().is_empty() {
        g.mesh_node_name.trim().to_string()
    } else if !g.public_host.trim().is_empty() {
        g.public_host.trim().to_string()
    } else {
        "OPNsense-Router".to_string()
    }
}

fn is_loopback_ip(ip: &str) -> bool {
    ip == "127.0.0.1" || ip == "::1" || ip == "::ffff:127.0.0.1"
}

fn count_vless_active_conns(g: &GeneralConfig) -> u32 {
    let out = match Command::new("pfctl").arg("-ss").output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return 0,
    };
    // Only count ESTABLISHED inbound TCP states to the local Xray port, avoiding
    // unrelated outbound HTTPS connections (-> remote:443).
    let port_v4 = format!(":{}", g.xray_port);
    let port_v6 = format!("[{}]", g.xray_port);
    out.lines()
        .filter(|l| {
            let is_inbound = l.contains("<-") && l.contains("ESTABLISHED");
            is_inbound && (l.contains(&port_v4) || l.contains(&port_v6))
        })
        .count() as u32
}

// ---------------------------------------------------------------------------
// Rate limiter for /api/mesh/pair
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct PairRateLimiter {
    fails: Arc<Mutex<HashMap<String, (u32, u64)>>>,
}

impl PairRateLimiter {
    fn new() -> Self {
        Self {
            fails: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn is_limited(&self, ip: &str) -> bool {
        let now = now_epoch();
        let mut map = self.fails.lock().unwrap();
        map.retain(|_, (_, ts)| now.saturating_sub(*ts) < PAIR_WINDOW_SECS);
        map.get(ip).map(|(c, _)| *c >= PAIR_MAX_FAILS).unwrap_or(false)
    }

    fn record_fail(&self, ip: &str) {
        let now = now_epoch();
        let mut map = self.fails.lock().unwrap();
        let entry = map.entry(ip.to_string()).or_insert((0, now));
        if now.saturating_sub(entry.1) >= PAIR_WINDOW_SECS {
            *entry = (1, now);
        } else {
            entry.0 = entry.0.saturating_add(1);
            entry.1 = now;
        }
    }
}

// ---------------------------------------------------------------------------
// Mesh HTTP REST Server
// ---------------------------------------------------------------------------

pub fn run_mesh_server(
    config_xml: String,
    health_file: String,
    usage_file: String,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(&config_xml)?;
    if !cfg.general.mesh_enabled {
        return Err("mesh_enabled is false; refusing to start mesh listener".into());
    }
    let listener = TcpListener::bind((
        cfg.general.mesh_listen_host.as_str(),
        cfg.general.mesh_listen_port,
    ))
    .map_err(|e| {
        format!(
            "mesh bind {}:{}: {}",
            cfg.general.mesh_listen_host, cfg.general.mesh_listen_port, e
        )
    })?;

    let active_conns = Arc::new(AtomicUsize::new(0));
    let limiter = PairRateLimiter::new();

    for stream in listener.incoming().flatten() {
        let prev = active_conns.fetch_add(1, Ordering::SeqCst);
        if prev >= MAX_CONCURRENT_CONNS {
            active_conns.fetch_sub(1, Ordering::SeqCst);
            let mut s = stream;
            let _ = send_json(&mut s, "503 Service Unavailable", &json!({"status":"error","message":"busy"}));
            continue;
        }
        let peer_ip = stream
            .peer_addr()
            .map(|a: SocketAddr| a.ip().to_string())
            .unwrap_or_else(|_| "unknown".into());
        let xml_p = config_xml.clone();
        let hf_p = health_file.clone();
        let uf_p = usage_file.clone();
        let lim = limiter.clone();
        let counter = active_conns.clone();
        thread::spawn(move || {
            let _ = handle_mesh_conn(stream, &peer_ip, &xml_p, &hf_p, &uf_p, &lim);
            counter.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

fn find_peer_by_id<'a>(cfg: &'a PluginConfig, peer_id: &str) -> Option<&'a MeshPeerConfig> {
    cfg.mesh_peers
        .values()
        .find(|p| p.enabled && p.peer_id == peer_id)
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
                        for line in hdr_str.lines().skip(1) {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    content_len = v.trim().parse::<usize>().unwrap_or(0).min(MAX_REQUEST_BYTES);
                                    break;
                                }
                            }
                        }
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
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                break;
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

fn handle_mesh_conn(
    mut stream: TcpStream,
    peer_ip: &str,
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    limiter: &PairRateLimiter,
) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(6)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(6)));
    let req = read_http_request(&mut stream)?;
    if req.is_empty() {
        return Ok(());
    }
    let mut lines = req.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_path = parts.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");

    let mut hdr_peer_id = String::new();
    let mut hdr_ts = String::new();
    let mut hdr_sig = String::new();
    let mut client_ip = peer_ip.to_string();

    for line in &mut lines {
        if line.is_empty() {
            break;
        }
        if let Some((hk, hv)) = line.split_once(':') {
            let k = hk.trim().to_ascii_lowercase();
            let v = hv.trim();
            match k.as_str() {
                "x-mesh-peer-id" => hdr_peer_id = v.to_string(),
                "x-mesh-timestamp" => hdr_ts = v.to_string(),
                "x-mesh-signature" => hdr_sig = v.to_string(),
                "x-forwarded-for" if is_loopback_ip(peer_ip) => {
                    if let Some(first_ip) = v.split(',').next() {
                        if !first_ip.trim().is_empty() {
                            client_ip = first_ip.trim().to_string();
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let body = req.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
    let cfg = load_from_opnsense_xml(config_xml).unwrap_or_default();
    if !cfg.general.mesh_enabled {
        return send_json(
            &mut stream,
            "503 Service Unavailable",
            &json!({"status": "error", "message": "Mesh disabled"}),
        );
    }

    // 1. POST /api/mesh/pair (authenticated by single-use invite code)
    if method == "POST" && path == "/api/mesh/pair" {
        if limiter.is_limited(&client_ip) {
            audit_log(&format!("mesh pair rate-limited ip={}", client_ip));
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status": "error", "message": "Too many failed pairing attempts"}),
            );
        }
        let v: Value = serde_json::from_str(body).unwrap_or_default();
        let code = v.get("code").and_then(|x| x.as_str()).unwrap_or("").trim();
        let peer_name = v
            .get("peer_name")
            .and_then(|x| x.as_str())
            .unwrap_or("Remote Router")
            .trim();
        let peer_api_url = v
            .get("peer_api_url")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim();

        if let Err(e) = validate_mesh_url(peer_api_url) {
            return send_json(
                &mut stream,
                "400 Bad Request",
                &json!({"status": "error", "message": e}),
            );
        }
        if code.is_empty() || !consume_invite(DEFAULT_INVITES_FILE, code) {
            limiter.record_fail(&client_ip);
            audit_log(&format!("mesh pair invalid invite ip={}", client_ip));
            return send_json(
                &mut stream,
                "401 Unauthorized",
                &json!({"status": "error", "message": "Invalid or expired invite code"}),
            );
        }

        let peer_id = format!("peer-{}", gen_hex_token(4));
        let vless_uuid = gen_uuid_v4();
        let shared_secret = gen_hex_token(32);

        let add_payload = json!({
            "peer_id": peer_id,
            "peer_name": peer_name,
            "peer_api_url": peer_api_url,
            "vless_uuid": vless_uuid,
            "shared_secret": shared_secret,
            "max_connections": cfg.general.mesh_max_connections,
            "max_bandwidth_mbps": cfg.general.mesh_max_bandwidth_mbps,
            "notes": format!("Paired from {} at {}", client_ip, now_epoch())
        });

        if let Err(e) = call_mesh_manage("add_peer", &add_payload) {
            audit_log(&format!("mesh pair add_peer failed ip={} err={}", client_ip, e));
            return send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status": "error", "message": e}),
            );
        }

        let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
        audit_log(&format!(
            "mesh pair ok peer_id={} peer_name={} ip={}",
            peer_id, peer_name, client_ip
        ));

        let sid = cfg
            .general
            .xray_reality_short_ids
            .split(',')
            .map(|s| s.trim())
            .find(|s| !s.is_empty())
            .unwrap_or("");

        return send_json(
            &mut stream,
            "200 OK",
            &json!({
                "status": "ok",
                "peer_id": peer_id,
                "shared_secret": shared_secret,
                "vless_uuid": vless_uuid,
                "public_host": cfg.general.public_host,
                "xray_port": cfg.general.xray_port,
                "xray_fallback_port": cfg.general.xray_fallback_port,
                "reality_public_key": cfg.general.xray_reality_public_key,
                "reality_sni": cfg.general.xray_reality_sni,
                "reality_short_id": sid,
                "fingerprint": cfg.general.xray_fingerprint,
                "node_name": mesh_node_name(&cfg.general),
                "country_code": cfg.general.mesh_country_code,
                "city": cfg.general.mesh_city,
                "ip_family": cfg.general.mesh_ip_family,
                "max_connections": cfg.general.mesh_max_connections,
                "max_bandwidth_mbps": cfg.general.mesh_max_bandwidth_mbps
            }),
        );
    }

    // Allow remote provider router to revoke our outbound mesh exit_node on POST /api/mesh/revoke
    if method == "POST" && path == "/api/mesh/revoke" && find_peer_by_id(&cfg, &hdr_peer_id).is_none() {
        if let Some((exit_uuid, exit_node)) = cfg.exit_nodes.iter().find(|(_, n)| {
            n.provider_type == "mesh_peer"
                && !n.mesh_peer_id.is_empty()
                && !n.mesh_api_secret.is_empty()
                && constant_time_eq(n.mesh_peer_id.as_bytes(), hdr_peer_id.as_bytes())
        }) {
            let ts: u64 = hdr_ts.parse().unwrap_or(0);
            if let Err(e) = verify_mesh_signature(
                &exit_node.mesh_api_secret,
                method,
                path,
                ts,
                body.as_bytes(),
                &hdr_sig,
                now_epoch(),
            ) {
                audit_log(&format!(
                    "mesh exit revoke auth failed peer_id={} ip={} err={}",
                    hdr_peer_id, client_ip, e
                ));
                return send_json(
                    &mut stream,
                    "401 Unauthorized",
                    &json!({"status": "error", "message": e}),
                );
            }
            let upd = json!({ "uuid": exit_uuid, "enabled": "0" });
            if let Err(e) = call_mesh_manage("update_exit_node", &upd) {
                return send_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &json!({"status": "error", "message": e}),
                );
            }
            let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
            audit_log(&format!(
                "mesh exit node disabled by remote peer_id={} uuid={} ip={}",
                hdr_peer_id, exit_uuid, client_ip
            ));
            return send_json(
                &mut stream,
                "200 OK",
                &json!({"status": "ok", "revoked_exit_uuid": exit_uuid}),
            );
        }
    }

    // Signed endpoints require valid X-Mesh-Peer-Id + X-Mesh-Timestamp + X-Mesh-Signature
    let Some(peer) = find_peer_by_id(&cfg, &hdr_peer_id) else {
        return send_json(
            &mut stream,
            "401 Unauthorized",
            &json!({"status": "error", "message": "Unknown or disabled mesh peer"}),
        );
    };
    let ts: u64 = hdr_ts.parse().unwrap_or(0);
    if let Err(e) = verify_mesh_signature(
        &peer.shared_secret,
        method,
        path,
        ts,
        body.as_bytes(),
        &hdr_sig,
        now_epoch(),
    ) {
        audit_log(&format!(
            "mesh auth failed peer_id={} path={} ip={} err={}",
            peer.peer_id, path, client_ip, e
        ));
        return send_json(
            &mut stream,
            "401 Unauthorized",
            &json!({"status": "error", "message": e}),
        );
    }

    // 2. GET /api/mesh/heartbeat
    if method == "GET" && path == "/api/mesh/heartbeat" {
        let active_conns = count_vless_active_conns(&cfg.general);
        let eff_max_conn = if peer.max_connections > 0 {
            peer.max_connections
        } else {
            cfg.general.mesh_max_connections
        };
        let eff_max_bw = if peer.max_bandwidth_mbps > 0 {
            peer.max_bandwidth_mbps
        } else {
            cfg.general.mesh_max_bandwidth_mbps
        };
        return send_json(
            &mut stream,
            "200 OK",
            &json!({
                "status": "ok",
                "public_host": cfg.general.public_host,
                "xray_port": cfg.general.xray_port,
                "xray_fallback_port": cfg.general.xray_fallback_port,
                "ip_family": cfg.general.mesh_ip_family,
                "active_connections": active_conns,
                "max_connections": eff_max_conn,
                "max_bandwidth_mbps": eff_max_bw
            }),
        );
    }

    // 3. GET /api/mesh/info
    if method == "GET" && path == "/api/mesh/info" {
        return send_json(
            &mut stream,
            "200 OK",
            &json!({
                "status": "ok",
                "peer_id": peer.peer_id,
                "peer_name": peer.peer_name,
                "node_name": mesh_node_name(&cfg.general),
                "country_code": cfg.general.mesh_country_code,
                "city": cfg.general.mesh_city,
                "public_host": cfg.general.public_host,
                "xray_port": cfg.general.xray_port,
                "ip_family": cfg.general.mesh_ip_family
            }),
        );
    }

    // 4. POST /api/mesh/revoke
    if method == "POST" && path == "/api/mesh/revoke" {
        let rev = json!({ "peer_id": peer.peer_id });
        if let Err(e) = call_mesh_manage("revoke_peer", &rev) {
            return send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status": "error", "message": e}),
            );
        }
        let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
        audit_log(&format!("mesh peer self-revoked peer_id={} ip={}", peer.peer_id, client_ip));
        return send_json(
            &mut stream,
            "200 OK",
            &json!({"status": "ok", "revoked": peer.peer_id}),
        );
    }

    send_json(
        &mut stream,
        "404 Not Found",
        &json!({"status": "error", "message": "not_found"}),
    )
}

fn send_json(stream: &mut TcpStream, status: &str, val: &Value) -> Result<(), String> {
    let body = serde_json::to_string(val).unwrap_or_else(|_| "{}".into());
    let hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        status,
        body.len()
    );
    stream.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body.as_bytes()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Outbound HTTP/HTTPS Client (std::net for http://, curl/fetch for https://)
// ---------------------------------------------------------------------------

fn mesh_http_request(
    method: &str,
    full_url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
    timeout_secs: u64,
) -> Result<(u16, String), String> {
    validate_mesh_url(full_url)?;
    if let Some(rest) = full_url.strip_prefix("http://") {
        let (host_port_raw, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };
        if path.contains('\r') || path.contains('\n') || host_port_raw.contains('\r') || host_port_raw.contains('\n') {
            return Err("CRLF not allowed in mesh URL".into());
        }
        let host_port = if host_port_raw.starts_with('[') {
            if host_port_raw.contains("]:") {
                host_port_raw.to_string()
            } else {
                format!("{}:80", host_port_raw)
            }
        } else if host_port_raw.contains(':') {
            host_port_raw.to_string()
        } else {
            format!("{}:80", host_port_raw)
        };
        let mut addrs = host_port
            .to_socket_addrs()
            .map_err(|e| format!("DNS resolve {} failed: {}", host_port, e))?;
        let addr = addrs
            .next()
            .ok_or_else(|| format!("No address for {}", host_port))?;
        let timeout = Duration::from_secs(timeout_secs);
        let mut stream = TcpStream::connect_timeout(&addr, timeout)
            .map_err(|e| format!("TCP connect {} failed: {}", addr, e))?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        let payload = body.unwrap_or("");
        let mut req = format!(
            "{} {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
            method, path, host_port_raw
        );
        for (k, v) in headers {
            if k.contains('\r') || k.contains('\n') || v.contains('\r') || v.contains('\n') {
                return Err("CRLF not allowed in mesh headers".into());
            }
            req.push_str(&format!("{}: {}\r\n", k, v));
        }
        if !payload.is_empty() || method == "POST" {
            req.push_str("Content-Type: application/json\r\n");
            req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
        }
        req.push_str("\r\n");
        req.push_str(payload);

        stream
            .write_all(req.as_bytes())
            .map_err(|e| format!("HTTP write failed: {}", e))?;
        let mut resp = Vec::new();
        let _ = stream.take(1_048_576).read_to_end(&mut resp);
        let raw = String::from_utf8_lossy(&resp).to_string();
        let (hdr_part, body_part) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
        let is_chunked = hdr_part
            .lines()
            .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.to_ascii_lowercase().contains("chunked"));
        let decoded_body = if is_chunked {
            crate::usage::decode_chunked_body_bytes(body_part.as_bytes())
        } else {
            body_part.to_string()
        };
        let code = hdr_part
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        return Ok((code, decoded_body));
    }

    if full_url.starts_with("https://") {
        // Use curl if available, falling back to FreeBSD /usr/bin/fetch for simple GET
        let mut cmd = Command::new("curl");
        cmd.args([
            "-sS",
            "--max-time",
            &timeout_secs.to_string(),
            "-X",
            method,
            "-w",
            "\n%{http_code}",
        ]);
        for (k, v) in headers {
            if k.contains('\r') || k.contains('\n') || v.contains('\r') || v.contains('\n') {
                return Err("CRLF not allowed in mesh headers".into());
            }
            cmd.args(["-H", &format!("{}: {}", k, v)]);
        }
        if body.is_some() {
            cmd.args(["-H", "Content-Type: application/json", "--data-binary", "@-"]);
            cmd.stdin(std::process::Stdio::piped());
        }
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::piped());
        cmd.arg(full_url);

        if let Ok(mut child) = cmd.spawn() {
            if let Some(b) = body {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(b.as_bytes());
                }
            }
            if let Ok(out) = child.wait_with_output() {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout).to_string();
                    if let Some((body_s, code_s)) = text.rsplit_once('\n') {
                        let code = code_s.trim().parse::<u16>().unwrap_or(0);
                        return Ok((code, body_s.to_string()));
                    }
                    return Ok((200, text));
                }
                let err = String::from_utf8_lossy(&out.stderr);
                return Err(format!("HTTPS request via curl failed: {}", err.trim()));
            }
        }

        // Fallback to FreeBSD /usr/bin/fetch only for unauthenticated GET requests
        if method == "GET" && headers.is_empty() && Path::new("/usr/bin/fetch").exists() {
            let out = Command::new("/usr/bin/fetch")
                .args(["-q", "-T", &timeout_secs.to_string(), "-o", "-", full_url])
                .output()
                .map_err(|e| format!("fetch failed: {}", e))?;
            if out.status.success() {
                return Ok((200, String::from_utf8_lossy(&out.stdout).to_string()));
            }
            return Err(format!(
                "fetch failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        return Err("HTTPS mesh transport requires curl on PATH".into());
    }

    Err(format!("Unsupported mesh URL scheme: {}", full_url))
}

// ---------------------------------------------------------------------------
// Client-side Mesh CLI Commands
// ---------------------------------------------------------------------------

pub fn cmd_mesh_invite(config_xml: &str) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let g = &cfg.general;
    if !g.mesh_enabled {
        return Err("Enable Residential Router Mesh in Server Settings first".into());
    }
    let pub_url = g.mesh_public_url.trim().trim_end_matches('/');
    if pub_url.is_empty() {
        return Err("Set Mesh Public URL (e.g. https://mesh.example.com) in Server Settings first".into());
    }
    let now = now_epoch();
    let expires_at = now + INVITE_TTL_SECS;
    let code = gen_hex_token(24);

    let mut invites = load_invites(DEFAULT_INVITES_FILE);
    invites.push(MeshInviteRecord {
        code: code.clone(),
        expires_at,
        created_at: now,
    });
    save_invites(DEFAULT_INVITES_FILE, &invites)?;

    let payload = MeshInvitePayload {
        url: pub_url.to_string(),
        code,
        node_name: mesh_node_name(g),
        country_code: g.mesh_country_code.clone(),
        expires_at,
    };
    let token = encode_invite_token(&payload)?;
    audit_log(&format!("mesh invite created expires_at={}", expires_at));
    println!(
        "{}",
        json!({
            "status": "ok",
            "token": token,
            "expires_at": expires_at,
            "node_name": payload.node_name,
            "country_code": payload.country_code
        })
    );
    Ok(())
}

pub fn cmd_mesh_pair(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    token: &str,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let invite = decode_invite_token(token)?;
    let now = now_epoch();
    if invite.expires_at > 0 && now > invite.expires_at {
        return Err("Invite token has expired".into());
    }
    let base_url = invite.url.trim_end_matches('/');
    validate_mesh_url(base_url)?;
    let pair_url = format!("{}/api/mesh/pair", base_url);

    let req_body = serde_json::to_string(&json!({
        "code": invite.code,
        "peer_name": mesh_node_name(&cfg.general),
        "peer_api_url": cfg.general.mesh_public_url.trim()
    }))
    .map_err(|e| e.to_string())?;

    let (status_code, resp_text) = mesh_http_request("POST", &pair_url, &[], Some(&req_body), 12)?;
    if status_code != 200 {
        return Err(format!("Remote router rejected pair (HTTP {}): {}", status_code, resp_text.trim()));
    }
    let resp: Value = serde_json::from_str(&resp_text)
        .map_err(|e| format!("Invalid JSON from remote router: {}", e))?;
    if resp.get("status").and_then(|s| s.as_str()) != Some("ok") {
        let msg = resp
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("pairing failed");
        return Err(msg.to_string());
    }

    let remote_name = resp
        .get("node_name")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&invite.node_name);
    let remote_cc = resp
        .get("country_code")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&invite.country_code);

    let exit_payload = json!({
        "name": remote_name,
        "tag": format!("mesh-{}", resp.get("peer_id").and_then(|x| x.as_str()).unwrap_or("peer")),
        "country_code": remote_cc,
        "city": resp.get("city").and_then(|x| x.as_str()).unwrap_or(""),
        "host": resp.get("public_host").and_then(|x| x.as_str()).unwrap_or(""),
        "port": resp.get("xray_port").and_then(|x| x.as_u64()).unwrap_or(443),
        "ip_family": resp.get("ip_family").and_then(|x| x.as_str()).unwrap_or("ipv4_only"),
        "max_connections": resp.get("max_connections").and_then(|x| x.as_u64()).unwrap_or(0),
        "max_bandwidth_mbps": resp.get("max_bandwidth_mbps").and_then(|x| x.as_u64()).unwrap_or(0),
        "mesh_peer_id": resp.get("peer_id").and_then(|x| x.as_str()).unwrap_or(""),
        "mesh_api_url": base_url,
        "mesh_api_secret": resp.get("shared_secret").and_then(|x| x.as_str()).unwrap_or(""),
        "vless_uuid": resp.get("vless_uuid").and_then(|x| x.as_str()).unwrap_or(""),
        "vless_reality_public_key": resp.get("reality_public_key").and_then(|x| x.as_str()).unwrap_or(""),
        "vless_reality_sni": resp.get("reality_sni").and_then(|x| x.as_str()).unwrap_or("www.cloudflare.com"),
        "vless_reality_short_id": resp.get("reality_short_id").and_then(|x| x.as_str()).unwrap_or(""),
        "vless_fingerprint": resp.get("fingerprint").and_then(|x| x.as_str()).unwrap_or("chrome"),
        "vless_fallback_port": resp.get("xray_fallback_port").and_then(|x| x.as_u64()).unwrap_or(0)
    });

    let saved = call_mesh_manage("add_exit_node", &exit_payload)?;
    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
    audit_log(&format!(
        "mesh paired with remote={} peer_id={}",
        remote_name,
        exit_payload.get("mesh_peer_id").and_then(|x| x.as_str()).unwrap_or("")
    ));
    println!("{}", saved);
    Ok(())
}

pub fn cmd_mesh_sync(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    quiet: bool,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let mut health = load_health_state(health_file);
    let mut need_reconfigure = false;
    let mut synced = Vec::new();

    for (uuid, node) in &cfg.exit_nodes {
        if !node.enabled || node.provider_type != "mesh_peer" || node.mesh_api_url.is_empty() {
            continue;
        }
        let base = node.mesh_api_url.trim_end_matches('/');
        let path = "/api/mesh/heartbeat";
        let url = format!("{}{}", base, path);
        let ts = now_epoch();
        let sig = sign_mesh_request(&node.mesh_api_secret, "GET", path, ts, b"");
        let ts_s = ts.to_string();
        let hdrs = [
            ("X-Mesh-Peer-Id", node.mesh_peer_id.as_str()),
            ("X-Mesh-Timestamp", ts_s.as_str()),
            ("X-Mesh-Signature", sig.as_str()),
        ];

        let start = Instant::now();
        let prev_h = health.get(uuid).cloned();
        match mesh_http_request("GET", &url, &hdrs, None, 8) {
            Ok((200, body_text)) => {
                let latency_ms = start.elapsed().as_millis() as u64;
                if let Ok(v) = serde_json::from_str::<Value>(&body_text) {
                    let remote_host_raw = v.get("public_host").and_then(|x| x.as_str()).unwrap_or(&node.host);
                    let remote_host = if !remote_host_raw.trim().is_empty() && !is_disallowed_mesh_host(remote_host_raw) {
                        remote_host_raw.trim()
                    } else {
                        node.host.as_str()
                    };
                    let remote_port = v
                        .get("xray_port")
                        .and_then(|x| x.as_u64())
                        .and_then(|p| u16::try_from(p).ok())
                        .filter(|&p| p > 0)
                        .unwrap_or(node.port);
                    let remote_fb = v
                        .get("xray_fallback_port")
                        .and_then(|x| x.as_u64())
                        .and_then(|p| u16::try_from(p).ok())
                        .unwrap_or(node.vless_fallback_port);
                    let remote_fam = v.get("ip_family").and_then(|x| x.as_str()).unwrap_or(&node.ip_family);
                    let remote_max_c = v
                        .get("max_connections")
                        .and_then(|x| x.as_u64())
                        .and_then(|n| u32::try_from(n).ok())
                        .unwrap_or(node.max_connections);
                    let remote_max_bw = v
                        .get("max_bandwidth_mbps")
                        .and_then(|x| x.as_u64())
                        .and_then(|n| u32::try_from(n).ok())
                        .unwrap_or(node.max_bandwidth_mbps);
                    let active_conns = v
                        .get("active_connections")
                        .and_then(|x| x.as_u64())
                        .and_then(|n| u32::try_from(n).ok())
                        .unwrap_or(0);

                    if remote_host != node.host
                        || remote_port != node.port
                        || remote_fb != node.vless_fallback_port
                        || remote_fam != node.ip_family
                        || remote_max_c != node.max_connections
                        || remote_max_bw != node.max_bandwidth_mbps
                    {
                        let upd = json!({
                            "uuid": uuid,
                            "host": remote_host,
                            "port": remote_port,
                            "vless_fallback_port": remote_fb,
                            "ip_family": remote_fam,
                            "max_connections": remote_max_c,
                            "max_bandwidth_mbps": remote_max_bw
                        });
                        if call_mesh_manage("update_exit_node", &upd).is_ok() {
                            need_reconfigure = true;
                        }
                    }

                    let raw_probe = ExitNodeHealth {
                        healthy: true,
                        latency_ms: Some(latency_ms),
                        exit_ip: remote_host.to_string(),
                        exit_ip_v4: remote_host.to_string(),
                        exit_ip_v6: String::new(),
                        checked_at: now_epoch(),
                        error: String::new(),
                        consecutive_fails: 0,
                        consecutive_passes: 1,
                        active_connections: active_conns,
                        current_mbps: 0.0,
                        congested: false,
                        using_fallback_port: false,
                    };
                    let mut h = apply_hysteresis(prev_h.as_ref(), raw_probe, 2, 2);
                    let mut cap_node = node.clone();
                    cap_node.max_connections = remote_max_c;
                    cap_node.max_bandwidth_mbps = remote_max_bw;
                    apply_congestion_check(prev_h.as_ref(), &mut h, &cap_node);
                    if prev_h.as_ref().map(|p| (p.healthy, p.congested)) != Some((h.healthy, h.congested)) {
                        need_reconfigure = true;
                    }
                    health.insert(uuid.clone(), h);
                    synced.push(json!({"uuid": uuid, "name": node.name, "ok": true, "latency_ms": latency_ms}));
                } else {
                    let raw_probe = ExitNodeHealth {
                        healthy: false,
                        checked_at: now_epoch(),
                        error: "Invalid JSON in heartbeat response".into(),
                        consecutive_fails: 1,
                        ..Default::default()
                    };
                    let h = apply_hysteresis(prev_h.as_ref(), raw_probe, 2, 2);
                    if prev_h.as_ref().map(|p| p.healthy) != Some(h.healthy) {
                        need_reconfigure = true;
                    }
                    health.insert(uuid.clone(), h);
                    synced.push(json!({"uuid": uuid, "name": node.name, "ok": false, "error": "invalid_json"}));
                }
            }
            Ok((code, err_body)) => {
                let raw_probe = ExitNodeHealth {
                    healthy: false,
                    checked_at: now_epoch(),
                    error: format!("HTTP {}: {}", code, err_body.trim()),
                    consecutive_fails: 1,
                    ..Default::default()
                };
                let h = apply_hysteresis(prev_h.as_ref(), raw_probe, 2, 2);
                if prev_h.as_ref().map(|p| p.healthy) != Some(h.healthy) {
                    need_reconfigure = true;
                }
                health.insert(uuid.clone(), h);
                synced.push(json!({"uuid": uuid, "name": node.name, "ok": false, "http": code}));
            }
            Err(e) => {
                let raw_probe = ExitNodeHealth {
                    healthy: false,
                    checked_at: now_epoch(),
                    error: e.clone(),
                    consecutive_fails: 1,
                    ..Default::default()
                };
                let h = apply_hysteresis(prev_h.as_ref(), raw_probe, 2, 2);
                if prev_h.as_ref().map(|p| p.healthy) != Some(h.healthy) {
                    need_reconfigure = true;
                }
                health.insert(uuid.clone(), h);
                synced.push(json!({"uuid": uuid, "name": node.name, "ok": false, "error": e}));
            }
        }
    }

    let _ = save_health_state(health_file, &health);
    if need_reconfigure {
        let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
    }
    if !quiet {
        println!(
            "{}",
            json!({
                "status": "ok",
                "reconfigured": need_reconfigure,
                "peers": synced
            })
        );
    }
    Ok(())
}

/// Revoke a paired mesh peer by UUID: best-effort notify remote router, remove locally via PHP helper, and reconfigure.
pub fn cmd_mesh_revoke(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    peer_uuid: &str,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let Some(peer) = cfg.mesh_peers.get(peer_uuid) else {
        return Err(format!("Mesh peer '{}' not found", peer_uuid));
    };
    let mut remote_notified = false;
    if !peer.peer_api_url.trim().is_empty() && !peer.shared_secret.trim().is_empty() {
        let base = peer.peer_api_url.trim().trim_end_matches('/');
        let path = "/api/mesh/revoke";
        let url = format!("{}{}", base, path);
        let ts = now_epoch();
        let body = "{}";
        let sig = sign_mesh_request(&peer.shared_secret, "POST", path, ts, body.as_bytes());
        let ts_s = ts.to_string();
        let headers = [
            ("Content-Type", "application/json"),
            ("X-Mesh-Peer-Id", peer.peer_id.as_str()),
            ("X-Mesh-Timestamp", ts_s.as_str()),
            ("X-Mesh-Signature", sig.as_str()),
        ];
        if let Ok((code, _)) = mesh_http_request("POST", &url, &headers, Some(body), 5) {
            remote_notified = (200..300).contains(&code);
        }
    }
    let rev = json!({ "peer_id": peer.peer_id });
    call_mesh_manage("revoke_peer", &rev)?;
    let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
    println!(
        "{}",
        json!({
            "status": "ok",
            "revoked_uuid": peer_uuid,
            "peer_id": peer.peer_id,
            "remote_notified": remote_notified
        })
    );
    Ok(())
}
