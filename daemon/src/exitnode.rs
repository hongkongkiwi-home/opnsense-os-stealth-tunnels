use crate::config::{ClientConfig, ExitNodeConfig};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_HEALTH_FILE: &str = "/var/db/selfservicevpn_exit_health.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExitNodeHealth {
    pub healthy: bool,
    pub latency_ms: Option<u64>,
    pub exit_ip: String,
    pub checked_at: u64,
    pub error: String,
    #[serde(default)]
    pub consecutive_fails: u32,
    #[serde(default)]
    pub consecutive_passes: u32,
}

/// Apply hysteresis so a single transient timeout doesn't flap failovers.
/// Requires `fail_threshold` consecutive failures to mark unhealthy, and
/// `pass_threshold` consecutive passes to recover from unhealthy.
pub fn apply_hysteresis(
    prev: Option<&ExitNodeHealth>,
    mut probe: ExitNodeHealth,
    fail_threshold: u32,
    pass_threshold: u32,
) -> ExitNodeHealth {
    let fail_th = fail_threshold.max(1);
    let pass_th = pass_threshold.max(1);
    let Some(p) = prev else {
        probe.consecutive_fails = if probe.healthy { 0 } else { 1 };
        probe.consecutive_passes = if probe.healthy { 1 } else { 0 };
        return probe;
    };

    if probe.healthy {
        probe.consecutive_passes = p.consecutive_passes.saturating_add(1);
        probe.consecutive_fails = 0;
        if !p.healthy && probe.consecutive_passes < pass_th {
            probe.healthy = false;
            probe.error = format!(
                "recovering ({}/{})",
                probe.consecutive_passes, pass_th
            );
        }
    } else {
        probe.consecutive_fails = p.consecutive_fails.saturating_add(1);
        probe.consecutive_passes = 0;
        if p.healthy && probe.consecutive_fails < fail_th {
            probe.healthy = true;
        }
    }
    probe
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolvedRoute {
    pub mode: String,         // "direct" | "exit_node" | "block"
    pub outbound_tag: String, // "direct" | "block" | "exit-<tag>"
    pub active_exit_uuid: Option<String>,
    pub failed_over: bool,
    pub policy: String,
}

pub fn outbound_tag(tag: &str) -> String {
    let clean: String = tag
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' })
        .collect();
    let trimmed = clean.trim_matches('-');
    if trimmed.is_empty() {
        "direct".to_string()
    } else {
        format!("exit-{}", trimmed)
    }
}

pub fn load_health_state<P: AsRef<Path>>(path: P) -> BTreeMap<String, ExitNodeHealth> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_health_state<P: AsRef<Path>>(
    path: P,
    state: &BTreeMap<String, ExitNodeHealth>,
) -> Result<(), String> {
    let p = path.as_ref();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = format!("{}.tmp.{}", p.display(), std::process::id());
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, p).map_err(|e| e.to_string())?;
    Ok(())
}

/// Build cycle-safe ordered failover chain of exit node UUIDs for a client.
pub fn build_chain(
    client: &ClientConfig,
    exit_nodes: &BTreeMap<String, ExitNodeConfig>,
) -> Vec<String> {
    let mut chain = Vec::new();
    let mut visited = HashSet::new();

    if !client.exit_node.is_empty() && exit_nodes.contains_key(&client.exit_node) {
        visited.insert(client.exit_node.clone());
        chain.push(client.exit_node.clone());
    }
    if !client.fallback_exit_node.is_empty()
        && exit_nodes.contains_key(&client.fallback_exit_node)
        && visited.insert(client.fallback_exit_node.clone())
    {
        chain.push(client.fallback_exit_node.clone());
    }

    let mut cursor = client.exit_node.clone();
    for _ in 0..8 {
        let next = match exit_nodes.get(&cursor) {
            Some(n) if !n.fallback_exit_node.is_empty() => n.fallback_exit_node.clone(),
            _ => break,
        };
        if !exit_nodes.contains_key(&next) || !visited.insert(next.clone()) {
            break;
        }
        chain.push(next.clone());
        cursor = next;
    }

    chain
}

pub fn resolve_for_client(
    client: &ClientConfig,
    exit_nodes: &BTreeMap<String, ExitNodeConfig>,
    health: &BTreeMap<String, ExitNodeHealth>,
    global_policy: &str,
) -> ResolvedRoute {
    let policy = if client.exit_failover_override.is_empty()
        || client.exit_failover_override == "inherit"
    {
        global_policy.to_string()
    } else {
        client.exit_failover_override.clone()
    };

    if client.exit_node.is_empty() {
        return ResolvedRoute {
            mode: "direct".into(),
            outbound_tag: "direct".into(),
            active_exit_uuid: None,
            failed_over: false,
            policy,
        };
    }

    let mut chain = build_chain(client, exit_nodes);
    if policy == "direct_only" && chain.len() > 1 {
        chain.truncate(1);
    }

    for (idx, uuid) in chain.iter().enumerate() {
        if let Some(node) = exit_nodes.get(uuid) {
            if !node.enabled {
                continue;
            }
            let healthy = health.get(uuid).map(|h| h.healthy).unwrap_or(true);
            if healthy {
                return ResolvedRoute {
                    mode: "exit_node".into(),
                    outbound_tag: outbound_tag(&node.tag),
                    active_exit_uuid: Some(uuid.clone()),
                    failed_over: idx > 0,
                    policy,
                };
            }
        }
    }

    if policy == "fallback_then_block" {
        ResolvedRoute {
            mode: "block".into(),
            outbound_tag: "block".into(),
            active_exit_uuid: None,
            failed_over: true,
            policy,
        }
    } else {
        ResolvedRoute {
            mode: "direct".into(),
            outbound_tag: "direct".into(),
            active_exit_uuid: None,
            failed_over: true,
            policy,
        }
    }
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Probe an upstream SOCKS5 or HTTP proxy via pure std::net (zero external HTTP crate bloat).
pub fn probe_exit_node(node: &ExitNodeConfig, timeout: Duration) -> ExitNodeHealth {
    let checked_at = now_epoch();
    if !node.enabled {
        return ExitNodeHealth {
            healthy: false,
            latency_ms: None,
            exit_ip: String::new(),
            checked_at,
            error: "disabled".into(),
            consecutive_fails: 1,
            consecutive_passes: 0,
        };
    }
    let start = Instant::now();
    let res = match node.protocol.as_str() {
        "http" => probe_http_proxy(node, timeout),
        _ => probe_socks5_proxy(node, timeout),
    };
    match res {
        Ok(ip) => ExitNodeHealth {
            healthy: true,
            latency_ms: Some(start.elapsed().as_millis() as u64),
            exit_ip: ip,
            checked_at,
            error: String::new(),
            consecutive_fails: 0,
            consecutive_passes: 1,
        },
        Err(err) => ExitNodeHealth {
            healthy: false,
            latency_ms: None,
            exit_ip: String::new(),
            checked_at,
            error: err,
            consecutive_fails: 1,
            consecutive_passes: 0,
        },
    }
}

fn connect_with_timeout(host: &str, port: u16, timeout: Duration) -> Result<TcpStream, String> {
    let mut addrs: Vec<std::net::SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("DNS resolve failed: {}", e))?
        .collect();
    if addrs.is_empty() {
        return Err("no socket address resolved".to_string());
    }
    // Prefer IPv4 first so hosts with broken/unconfigured IPv6 do not fail when IPv4 is reachable,
    // while still seamlessly falling back to IPv6 for IPv6-only proxies.
    addrs.sort_by_key(|a| if a.is_ipv4() { 0u8 } else { 1u8 });
    let mut last_err = String::new();
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(stream) => {
                let _ = stream.set_read_timeout(Some(timeout));
                let _ = stream.set_write_timeout(Some(timeout));
                return Ok(stream);
            }
            Err(e) => {
                last_err = format!("TCP connect {} failed: {}", addr, e);
            }
        }
    }
    Err(last_err)
}

fn probe_socks5_proxy(node: &ExitNodeConfig, timeout: Duration) -> Result<String, String> {
    let mut s = connect_with_timeout(&node.host, node.port, timeout)?;
    let use_auth = !node.username.is_empty();
    if use_auth {
        s.write_all(&[0x05, 0x02, 0x00, 0x02]).map_err(|e| e.to_string())?;
    } else {
        s.write_all(&[0x05, 0x01, 0x00]).map_err(|e| e.to_string())?;
    }
    let mut resp = [0u8; 2];
    s.read_exact(&mut resp).map_err(|e| format!("SOCKS5 greeting read: {}", e))?;
    if resp[0] != 0x05 {
        return Err("invalid SOCKS5 version".into());
    }
    if resp[1] == 0x02 {
        let u = node.username.as_bytes();
        let p = node.password.as_bytes();
        if u.len() > 255 || p.len() > 255 {
            return Err("SOCKS5 credentials too long".into());
        }
        let mut auth = Vec::with_capacity(3 + u.len() + p.len());
        auth.push(0x01);
        auth.push(u.len() as u8);
        auth.extend_from_slice(u);
        auth.push(p.len() as u8);
        auth.extend_from_slice(p);
        s.write_all(&auth).map_err(|e| e.to_string())?;
        let mut aresp = [0u8; 2];
        s.read_exact(&mut aresp).map_err(|e| format!("SOCKS5 auth read: {}", e))?;
        if aresp[1] != 0x00 {
            return Err("SOCKS5 authentication failed".into());
        }
    } else if resp[1] != 0x00 {
        return Err(format!("SOCKS5 method rejected: {}", resp[1]));
    }

    // CONNECT 1.1.1.1:80
    s.write_all(&[0x05, 0x01, 0x00, 0x01, 1, 1, 1, 1, 0x00, 0x50])
        .map_err(|e| e.to_string())?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).map_err(|e| format!("SOCKS5 connect read: {}", e))?;
    if head[1] != 0x00 {
        return Err(format!("SOCKS5 connect error code {}", head[1]));
    }
    match head[3] {
        0x01 => {
            let mut skip = [0u8; 6];
            s.read_exact(&mut skip).map_err(|e| e.to_string())?;
        }
        0x03 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len).map_err(|e| e.to_string())?;
            let mut skip = vec![0u8; len[0] as usize + 2];
            s.read_exact(&mut skip).map_err(|e| e.to_string())?;
        }
        0x04 => {
            let mut skip = [0u8; 18];
            s.read_exact(&mut skip).map_err(|e| e.to_string())?;
        }
        _ => return Err("unknown SOCKS5 ATYP".into()),
    }

    fetch_trace_ip(&mut s)
}

fn probe_http_proxy(node: &ExitNodeConfig, timeout: Duration) -> Result<String, String> {
    let mut s = connect_with_timeout(&node.host, node.port, timeout)?;
    let mut req = String::from("GET http://1.1.1.1/cdn-cgi/trace HTTP/1.1\r\nHost: 1.1.1.1\r\nConnection: close\r\n");
    if !node.username.is_empty() {
        let cred = B64.encode(format!("{}:{}", node.username, node.password));
        req.push_str(&format!("Proxy-Authorization: Basic {}\r\n", cred));
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    read_trace_response(&mut s)
}

fn fetch_trace_ip(s: &mut TcpStream) -> Result<String, String> {
    let req = b"GET /cdn-cgi/trace HTTP/1.1\r\nHost: 1.1.1.1\r\nConnection: close\r\n\r\n";
    s.write_all(req).map_err(|e| e.to_string())?;
    read_trace_response(s)
}

fn read_trace_response(s: &mut TcpStream) -> Result<String, String> {
    let mut buf = Vec::new();
    let _ = s.read_to_end(&mut buf);
    let body = String::from_utf8_lossy(&buf);
    if !body.starts_with("HTTP/1.") {
        return Err("non-HTTP response from probe".into());
    }
    for line in body.lines() {
        if let Some(ip) = line.strip_prefix("ip=") {
            return Ok(ip.trim().to_string());
        }
    }
    if body.contains(" 200 ") {
        Ok(String::new())
    } else {
        Err("probe returned non-200 status".into())
    }
}
