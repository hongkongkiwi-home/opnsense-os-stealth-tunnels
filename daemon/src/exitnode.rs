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

pub const DEFAULT_HEALTH_FILE: &str = "/var/db/stealthtunnels_exit_health.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExitNodeHealth {
    pub healthy: bool,
    pub latency_ms: Option<u64>,
    pub exit_ip: String,
    #[serde(default)]
    pub exit_ip_v4: String,
    #[serde(default)]
    pub exit_ip_v6: String,
    pub checked_at: u64,
    pub error: String,
    #[serde(default)]
    pub consecutive_fails: u32,
    #[serde(default)]
    pub consecutive_passes: u32,
    #[serde(default)]
    pub active_connections: u32,
    #[serde(default)]
    pub current_mbps: f64,
    #[serde(default)]
    pub congested: bool,
    #[serde(default)]
    pub using_fallback_port: bool,
}

/// Evaluate connection & bandwidth utilization against optional per-node caps with hysteresis:
/// marks `congested = true` at >= 90% of `max_connections` or `max_bandwidth_mbps`, and
/// clears `congested = false` only once load drops below 75%.
pub fn apply_congestion_check(
    prev: Option<&ExitNodeHealth>,
    health: &mut ExitNodeHealth,
    node: &ExitNodeConfig,
) {
    let was_congested = prev.map(|p| p.congested).unwrap_or(false);
    let conn_pct = if node.max_connections > 0 {
        (health.active_connections as f64) / (node.max_connections as f64)
    } else {
        0.0
    };
    let bw_pct = if node.max_bandwidth_mbps > 0 {
        health.current_mbps / (node.max_bandwidth_mbps as f64)
    } else {
        0.0
    };
    let peak = conn_pct.max(bw_pct);
    health.congested = if was_congested {
        peak >= 0.75
    } else {
        peak >= 0.90
    };
}

/// Count active PF states targeting `node.host:node.port` on OPNsense/FreeBSD.
/// Resolves hostnames to numeric IPs and matches both IPv4 `ip:port` and FreeBSD IPv6 `ip[port]` formats.
pub fn count_active_connections(node: &ExitNodeConfig) -> u32 {
    if node.host.is_empty() || node.port == 0 {
        return 0;
    }
    let out = match std::process::Command::new("pfctl").arg("-ss").output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return 0,
    };
    let mut ports = vec![node.port];
    if node.vless_fallback_port > 0 && node.vless_fallback_port != node.port {
        ports.push(node.vless_fallback_port);
    }
    let mut hosts = vec![node.host.clone()];
    for &p in &ports {
        if let Ok(addrs) = (node.host.as_str(), p).to_socket_addrs() {
            for addr in addrs {
                let ip = addr.ip().to_string();
                if !hosts.contains(&ip) {
                    hosts.push(ip);
                }
            }
        }
    }
    let mut needles = Vec::new();
    for h in &hosts {
        for &p in &ports {
            needles.push(format!("{}:{}", h, p));
            needles.push(format!("[{}]:{}", h, p));
            needles.push(format!("{}[{}]", h, p));
        }
    }
    out.lines()
        .filter(|line| {
            let active = line.contains("ESTABLISHED") || line.contains("SINGLE:MULTIPLE") || line.contains("MULTIPLE:SINGLE");
            active && line.split_whitespace().any(|tok| needles.iter().any(|n| tok == n))
        })
        .count() as u32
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
            if probe.latency_ms.is_none() {
                probe.latency_ms = p.latency_ms;
            }
            if probe.exit_ip.is_empty() {
                probe.exit_ip = p.exit_ip.clone();
            }
            if probe.exit_ip_v4.is_empty() {
                probe.exit_ip_v4 = p.exit_ip_v4.clone();
            }
            if probe.exit_ip_v6.is_empty() {
                probe.exit_ip_v6 = p.exit_ip_v6.clone();
            }
            if !probe.using_fallback_port && p.using_fallback_port {
                probe.using_fallback_port = true;
            }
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
    #[serde(default)]
    pub throttled: bool,
}

/// Compute per-exit-node approximate throughput (Mbps) from consecutive usage snapshots.
pub fn compute_exit_mbps(
    cfg: &crate::config::PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    prev_usage: &BTreeMap<String, crate::usage::ClientUsage>,
    cur_usage: &BTreeMap<String, crate::usage::ClientUsage>,
    elapsed_secs: u64,
) -> std::collections::HashMap<String, f64> {
    let mut map = std::collections::HashMap::new();
    if elapsed_secs == 0 {
        return map;
    }
    for client in cfg.clients.values() {
        let route = resolve_for_client(
            client,
            &cfg.exit_nodes,
            health,
            &cfg.general.exit_failover_policy,
        );
        let Some(exit_uuid) = route.active_exit_uuid else {
            continue;
        };
        let cur = match cur_usage.get(&client.uuid) {
            Some(u) => u.tx_bytes.saturating_add(u.rx_bytes),
            None => continue,
        };
        let prev = prev_usage
            .get(&client.uuid)
            .map(|u| u.tx_bytes.saturating_add(u.rx_bytes))
            .unwrap_or(0);
        let delta_bytes = cur.saturating_sub(prev);
        if delta_bytes > 0 {
            let mbps = (delta_bytes as f64) * 8.0 / ((elapsed_secs as f64) * 1_000_000.0);
            *map.entry(exit_uuid).or_insert(0.0) += mbps;
        }
    }
    map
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

pub fn health_file_lock() -> &'static std::sync::Mutex<()> {
    use std::sync::{Mutex, OnceLock};
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub fn save_health_state<P: AsRef<Path>>(
    path: P,
    state: &BTreeMap<String, ExitNodeHealth>,
) -> Result<(), String> {
    let _guard = health_file_lock().lock().unwrap_or_else(|e| e.into_inner());
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    crate::write_atomic(&path.as_ref().to_string_lossy(), &json, 0o600)
}

/// Build cycle-safe ordered failover chain of exit node UUIDs starting from primary/fallback UUIDs.
pub fn build_chain_from(
    primary_uuid: &str,
    fallback_uuid: &str,
    exit_nodes: &BTreeMap<String, ExitNodeConfig>,
) -> Vec<String> {
    let mut chain = Vec::new();
    let mut visited = HashSet::new();

    if !primary_uuid.is_empty() && exit_nodes.contains_key(primary_uuid) {
        visited.insert(primary_uuid.to_string());
        chain.push(primary_uuid.to_string());
    }
    if !fallback_uuid.is_empty()
        && exit_nodes.contains_key(fallback_uuid)
        && visited.insert(fallback_uuid.to_string())
    {
        chain.push(fallback_uuid.to_string());
    }

    // Walk primary's fallback chain without stopping just because a node matched `fallback_uuid`.
    let mut cursor_visited = HashSet::new();
    let mut cursor = primary_uuid.to_string();
    if !cursor.is_empty() {
        cursor_visited.insert(cursor.clone());
    }
    for _ in 0..8 {
        let next = match exit_nodes.get(&cursor) {
            Some(n) if !n.fallback_exit_node.is_empty() => n.fallback_exit_node.clone(),
            _ => break,
        };
        if !exit_nodes.contains_key(&next) || !cursor_visited.insert(next.clone()) {
            break;
        }
        if visited.insert(next.clone()) {
            chain.push(next.clone());
        }
        cursor = next;
    }

    // Also walk client's fallback_exit_node chain if it has downstream fallbacks.
    if !fallback_uuid.is_empty() && exit_nodes.contains_key(fallback_uuid) {
        let mut fb_visited = HashSet::new();
        let mut fb_cursor = fallback_uuid.to_string();
        fb_visited.insert(fb_cursor.clone());
        for _ in 0..8 {
            let next = match exit_nodes.get(&fb_cursor) {
                Some(n) if !n.fallback_exit_node.is_empty() => n.fallback_exit_node.clone(),
                _ => break,
            };
            if !exit_nodes.contains_key(&next) || !fb_visited.insert(next.clone()) {
                break;
            }
            if visited.insert(next.clone()) {
                chain.push(next.clone());
            }
            fb_cursor = next;
        }
    }

    chain
}

/// Build cycle-safe ordered failover chain of exit node UUIDs for a client.
#[allow(dead_code)]
pub fn build_chain(
    client: &ClientConfig,
    exit_nodes: &BTreeMap<String, ExitNodeConfig>,
) -> Vec<String> {
    build_chain_from(&client.exit_node, &client.fallback_exit_node, exit_nodes)
}

fn is_underlay_healthy(
    node: &ExitNodeConfig,
    exit_nodes: &BTreeMap<String, ExitNodeConfig>,
    health: &BTreeMap<String, ExitNodeHealth>,
) -> bool {
    let via = node.via_exit_node.trim();
    if via.is_empty() {
        return true;
    }
    if via == node.uuid {
        return false;
    }
    let Some(underlay) = exit_nodes.get(via) else {
        return false;
    };
    if !underlay.enabled || underlay.host.trim().is_empty() || !underlay.via_exit_node.trim().is_empty() {
        return false;
    }
    health.get(via).map(|h| h.healthy).unwrap_or(true)
}

pub fn resolve_exit_target(
    primary_uuid: &str,
    fallback_uuid: &str,
    policy_raw: &str,
    exit_nodes: &BTreeMap<String, ExitNodeConfig>,
    health: &BTreeMap<String, ExitNodeHealth>,
) -> ResolvedRoute {
    let policy = policy_raw.to_string();
    if primary_uuid.is_empty() {
        return ResolvedRoute {
            mode: "direct".into(),
            outbound_tag: "direct".into(),
            active_exit_uuid: None,
            failed_over: false,
            policy,
            throttled: false,
        };
    }

    let mut chain = build_chain_from(primary_uuid, fallback_uuid, exit_nodes);
    if policy == "direct_only" && chain.len() > 1 {
        chain.truncate(1);
    }

    let mut congested_fallback: Option<(usize, String, String)> = None;
    for (idx, uuid) in chain.iter().enumerate() {
        if let Some(node) = exit_nodes.get(uuid) {
            if !node.enabled || node.host.trim().is_empty() {
                continue;
            }
            let h = health.get(uuid);
            let healthy = h.map(|x| x.healthy).unwrap_or(true);
            if !healthy || !is_underlay_healthy(node, exit_nodes, health) {
                continue;
            }
            let congested = h.map(|x| x.congested).unwrap_or(false);
            if congested && node.overload_action == "failover_next" {
                if congested_fallback.is_none() {
                    congested_fallback = Some((idx, uuid.clone(), outbound_tag(&node.tag)));
                }
                continue;
            }
            if congested && node.overload_action == "block_new" {
                return ResolvedRoute {
                    mode: "block".into(),
                    outbound_tag: "block".into(),
                    active_exit_uuid: None,
                    failed_over: true,
                    policy,
                    throttled: false,
                };
            }
            let throttled = congested && node.overload_action == "throttle_only";
            return ResolvedRoute {
                mode: "exit_node".into(),
                outbound_tag: outbound_tag(&node.tag),
                active_exit_uuid: Some(uuid.clone()),
                failed_over: idx > 0,
                policy,
                throttled,
            };
        }
    }

    if let Some((idx, uuid, tag)) = congested_fallback {
        return ResolvedRoute {
            mode: "exit_node".into(),
            outbound_tag: tag,
            active_exit_uuid: Some(uuid),
            failed_over: idx > 0,
            policy,
            throttled: true,
        };
    }

    if policy == "fallback_then_block" {
        ResolvedRoute {
            mode: "block".into(),
            outbound_tag: "block".into(),
            active_exit_uuid: None,
            failed_over: true,
            policy,
            throttled: false,
        }
    } else {
        ResolvedRoute {
            mode: "direct".into(),
            outbound_tag: "direct".into(),
            active_exit_uuid: None,
            failed_over: true,
            policy,
            throttled: false,
        }
    }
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
        global_policy
    } else {
        client.exit_failover_override.as_str()
    };
    resolve_exit_target(
        &client.exit_node,
        &client.fallback_exit_node,
        policy,
        exit_nodes,
        health,
    )
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Probe an upstream exit node, optionally through Xray's local `127.0.0.1:<bridge_port>` SOCKS5
/// bridge for end-to-end verification of `https`, `socks5_tls`, `vless_reality`, `warp`, and chained
/// `via_exit_node` nodes.
pub fn probe_exit_node_with_bridge(
    node: &ExitNodeConfig,
    bridge_port: Option<u16>,
    timeout: Duration,
) -> ExitNodeHealth {
    let checked_at = now_epoch();
    if !node.enabled {
        return ExitNodeHealth {
            healthy: false,
            checked_at,
            error: "disabled".into(),
            consecutive_fails: 1,
            ..Default::default()
        };
    }
    let start = Instant::now();

    // 1. Prefer Xray's local loopback SOCKS5 bridge when active (tests full TLS / WG / VLESS / 2-hop chain).
    if let Some(port) = bridge_port {
        if port > 0 && connect_with_timeout("127.0.0.1", port, Duration::from_secs(2)).is_ok() {
            let bridge_node = ExitNodeConfig {
                host: "127.0.0.1".into(),
                port,
                protocol: "socks5".into(),
                ip_family: node.ip_family.clone(),
                health_check_url: node.health_check_url.clone(),
                ..Default::default()
            };
            let family = if node.ip_family.is_empty() {
                "ipv4_only"
            } else {
                node.ip_family.as_str()
            };
            let mut ip_v4 = String::new();
            let mut ip_v6 = String::new();
            let mut last_err = String::new();
            if let Some((c_host, c_port, c_path)) = parse_http_probe_url(&node.health_check_url) {
                let is_v6 = c_host.contains(':');
                match probe_socks5_proxy_target(&bridge_node, &c_host, c_port, &c_path, is_v6, timeout) {
                    Ok(ip) => {
                        if family == "ipv6_only" {
                            ip_v6 = if ip.is_empty() { c_host.clone() } else { ip };
                        } else {
                            ip_v4 = if ip.is_empty() { c_host.clone() } else { ip };
                        }
                    }
                    Err(e) => last_err = e,
                }
            } else {
                if family == "ipv4_only" || family == "dual_stack" {
                    match probe_socks5_proxy_target(&bridge_node, "1.1.1.1", 80, "/cdn-cgi/trace", false, timeout) {
                        Ok(ip) => ip_v4 = ip,
                        Err(e) => last_err = e,
                    }
                }
                if family == "ipv6_only" || family == "dual_stack" {
                    match probe_socks5_proxy_target(&bridge_node, "2606:4700:4700::1111", 80, "/cdn-cgi/trace", true, timeout) {
                        Ok(ip) => ip_v6 = ip,
                        Err(e) => {
                            if last_err.is_empty() {
                                last_err = e;
                            }
                        }
                    }
                }
            }
            let ok = match family {
                "ipv6_only" => !ip_v6.is_empty(),
                "dual_stack" => !ip_v4.is_empty() || !ip_v6.is_empty(),
                _ => !ip_v4.is_empty(),
            };
            let primary_ip = if !ip_v4.is_empty() { ip_v4.clone() } else { ip_v6.clone() };
            let active_connections = count_active_connections(node);
            return if ok {
                ExitNodeHealth {
                    healthy: true,
                    latency_ms: Some(start.elapsed().as_millis() as u64),
                    exit_ip: primary_ip,
                    exit_ip_v4: ip_v4,
                    exit_ip_v6: ip_v6,
                    checked_at,
                    error: String::new(),
                    consecutive_fails: 0,
                    consecutive_passes: 1,
                    active_connections,
                    current_mbps: 0.0,
                    congested: false,
                    using_fallback_port: false,
                }
            } else {
                ExitNodeHealth {
                    healthy: false,
                    checked_at,
                    error: if last_err.is_empty() { "bridge probe failed".into() } else { last_err },
                    consecutive_fails: 1,
                    active_connections,
                    ..Default::default()
                }
            };
        }
    }

    // 2. Fallback for HTTPS proxy when Xray bridge is unavailable: curl with config on STDIN (never leaks creds in argv).
    if node.protocol == "https" {
        return probe_https_proxy_via_curl(node, timeout, checked_at, start);
    }
    if node.protocol == "socks5_tls" {
        return ExitNodeHealth {
            healthy: false,
            checked_at,
            error: "Xray loopback bridge unavailable for socks5_tls probe".into(),
            consecutive_fails: 1,
            active_connections: count_active_connections(node),
            ..Default::default()
        };
    }

    probe_exit_node_direct(node, timeout, checked_at, start)
}

fn curl_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\r', '\n'], "")
}

fn probe_https_proxy_via_curl(
    node: &ExitNodeConfig,
    timeout: Duration,
    checked_at: u64,
    start: Instant,
) -> ExitNodeHealth {
    let active_connections = count_active_connections(node);
    let secs = timeout.as_secs().max(2);
    let target = if node.health_check_url.trim().is_empty() {
        "https://1.1.1.1/cdn-cgi/trace"
    } else {
        node.health_check_url.trim()
    };
    let hp = crate::render::format_host_port(&node.host, node.port);
    let mut cfg = format!(
        "proxy = \"https://{}\"\nurl = \"{}\"\nmax-time = {}\nsilent\nshow-error\n",
        curl_escape(&hp),
        curl_escape(target),
        secs
    );
    if !node.username.is_empty() {
        cfg.push_str(&format!(
            "proxy-user = \"{}:{}\"\n",
            curl_escape(&node.username),
            curl_escape(&node.password)
        ));
    }
    if node.tls_insecure {
        cfg.push_str("proxy-insecure\n");
    }
    let mut child = match std::process::Command::new("curl")
        .args(["--config", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return ExitNodeHealth {
                healthy: false,
                checked_at,
                error: format!("curl spawn failed: {}", e),
                consecutive_fails: 1,
                active_connections,
                ..Default::default()
            };
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }
    match child.wait_with_output() {
        Ok(o) if o.status.success() => {
            let body = String::from_utf8_lossy(&o.stdout);
            let mut ip = String::new();
            for line in body.lines() {
                if let Some(val) = line.strip_prefix("ip=") {
                    ip = val.trim().to_string();
                    break;
                }
            }
            let is_v6 = ip.contains(':');
            ExitNodeHealth {
                healthy: true,
                latency_ms: Some(start.elapsed().as_millis() as u64),
                exit_ip: ip.clone(),
                exit_ip_v4: if !is_v6 { ip.clone() } else { String::new() },
                exit_ip_v6: if is_v6 { ip } else { String::new() },
                checked_at,
                error: String::new(),
                consecutive_fails: 0,
                consecutive_passes: 1,
                active_connections,
                current_mbps: 0.0,
                congested: false,
                using_fallback_port: false,
            }
        }
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            ExitNodeHealth {
                healthy: false,
                checked_at,
                error: if err.is_empty() { "HTTPS proxy probe failed".into() } else { err },
                consecutive_fails: 1,
                active_connections,
                ..Default::default()
            }
        }
        Err(e) => ExitNodeHealth {
            healthy: false,
            checked_at,
            error: format!("curl wait failed: {}", e),
            consecutive_fails: 1,
            active_connections,
            ..Default::default()
        },
    }
}

/// Probe an upstream SOCKS5 or HTTP proxy via pure std::net (zero external HTTP crate bloat).
/// Respects `node.ip_family` (`ipv4_only`, `ipv6_only`, `dual_stack`) so IPv4-only proxies are never
/// falsely marked down on IPv6 and dual-stack proxies report both `exit_ip_v4` and `exit_ip_v6`.
#[allow(dead_code)]
pub fn probe_exit_node(node: &ExitNodeConfig, timeout: Duration) -> ExitNodeHealth {
    probe_exit_node_with_bridge(node, None, timeout)
}

fn probe_exit_node_direct(
    node: &ExitNodeConfig,
    timeout: Duration,
    checked_at: u64,
    start: Instant,
) -> ExitNodeHealth {
    // For Cloudflare WARP (WireGuard UDP), validate required config and verify endpoint resolution/UDP bind.
    if node.protocol == "warp" {
        let missing = if node.host.trim().is_empty() || node.port == 0 {
            Some("missing WARP endpoint host/port")
        } else if node.warp_private_key.trim().is_empty() {
            Some("missing WARP private key")
        } else if node.warp_peer_public_key.trim().is_empty() {
            Some("missing WARP peer public key")
        } else {
            None
        };
        if let Some(msg) = missing {
            return ExitNodeHealth {
                healthy: false,
                checked_at,
                error: msg.into(),
                consecutive_fails: 1,
                ..Default::default()
            };
        }
        use std::net::{ToSocketAddrs, UdpSocket};
        return match (node.host.trim(), node.port).to_socket_addrs().ok().and_then(|mut it| it.next()) {
            Some(addr) => {
                let bind = if addr.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" };
                match UdpSocket::bind(bind).and_then(|s| s.connect(addr)) {
                    Ok(()) => ExitNodeHealth {
                        healthy: true,
                        latency_ms: Some(start.elapsed().as_millis() as u64),
                        exit_ip: addr.ip().to_string(),
                        exit_ip_v4: if addr.is_ipv4() { addr.ip().to_string() } else { String::new() },
                        exit_ip_v6: if addr.is_ipv6() { addr.ip().to_string() } else { String::new() },
                        checked_at,
                        error: String::new(),
                        consecutive_fails: 0,
                        consecutive_passes: 1,
                        active_connections: count_active_connections(node),
                        current_mbps: 0.0,
                        congested: false,
                        using_fallback_port: false,
                    },
                    Err(e) => ExitNodeHealth {
                        healthy: false,
                        checked_at,
                        error: format!("WARP UDP connect failed: {}", e),
                        consecutive_fails: 1,
                        ..Default::default()
                    },
                }
            }
            None => ExitNodeHealth {
                healthy: false,
                checked_at,
                error: format!("WARP endpoint DNS resolution failed: {}:{}", node.host.trim(), node.port),
                consecutive_fails: 1,
                ..Default::default()
            },
        };
    }
    // For VLESS+Reality mesh peers, verify TCP reachability directly (heartbeat sync provides
    // full authenticated status & congestion metrics). Fall back to `vless_fallback_port` when configured.
    if node.protocol == "vless_reality" {
        let active_connections = count_active_connections(node);
        return match connect_with_timeout(&node.host, node.port, timeout) {
            Ok(_) => ExitNodeHealth {
                healthy: true,
                latency_ms: Some(start.elapsed().as_millis() as u64),
                exit_ip: node.host.clone(),
                exit_ip_v4: node.host.clone(),
                exit_ip_v6: String::new(),
                checked_at,
                error: String::new(),
                consecutive_fails: 0,
                consecutive_passes: 1,
                active_connections,
                current_mbps: 0.0,
                congested: false,
                using_fallback_port: false,
            },
            Err(primary_err) => {
                if node.vless_fallback_port > 0
                    && node.vless_fallback_port != node.port
                    && connect_with_timeout(&node.host, node.vless_fallback_port, timeout).is_ok()
                {
                    return ExitNodeHealth {
                        healthy: true,
                        latency_ms: Some(start.elapsed().as_millis() as u64),
                        exit_ip: node.host.clone(),
                        exit_ip_v4: node.host.clone(),
                        exit_ip_v6: String::new(),
                        checked_at,
                        error: format!("using fallback port {}", node.vless_fallback_port),
                        consecutive_fails: 0,
                        consecutive_passes: 1,
                        active_connections,
                        current_mbps: 0.0,
                        congested: false,
                        using_fallback_port: true,
                    };
                }
                ExitNodeHealth {
                    healthy: false,
                    latency_ms: None,
                    exit_ip: String::new(),
                    exit_ip_v4: String::new(),
                    exit_ip_v6: String::new(),
                    checked_at,
                    error: primary_err,
                    consecutive_fails: 1,
                    consecutive_passes: 0,
                    active_connections,
                    current_mbps: 0.0,
                    congested: false,
                    using_fallback_port: false,
                }
            }
        };
    }

    let family = if node.ip_family.is_empty() {
        "ipv4_only"
    } else {
        node.ip_family.as_str()
    };

    let custom_probe = parse_http_probe_url(&node.health_check_url);
    let probe_target = |target_host: &str, target_port: u16, target_path: &str, is_v6: bool| -> Result<String, String> {
        match node.protocol.as_str() {
            "http" => probe_http_proxy_target(node, target_host, target_port, target_path, timeout),
            _ => probe_socks5_proxy_target(node, target_host, target_port, target_path, is_v6, timeout),
        }
    };

    let mut ip_v4 = String::new();
    let mut ip_v6 = String::new();
    let mut last_err = String::new();

    if let Some((c_host, c_port, c_path)) = custom_probe {
        let is_v6 = c_host.contains(':');
        match probe_target(&c_host, c_port, &c_path, is_v6) {
            Ok(ip) => {
                if family == "ipv6_only" {
                    ip_v6 = if ip.is_empty() { c_host.clone() } else { ip };
                } else {
                    ip_v4 = if ip.is_empty() { c_host.clone() } else { ip };
                }
            }
            Err(e) => last_err = e,
        }
    } else {
        if family == "ipv4_only" || family == "dual_stack" {
            match probe_target("1.1.1.1", 80, "/cdn-cgi/trace", false) {
                Ok(ip) => ip_v4 = ip,
                Err(e) => last_err = e,
            }
        }
        if family == "ipv6_only" || family == "dual_stack" {
            match probe_target("2606:4700:4700::1111", 80, "/cdn-cgi/trace", true) {
                Ok(ip) => ip_v6 = ip,
                Err(e) => {
                    if last_err.is_empty() {
                        last_err = e;
                    }
                }
            }
        }
    }

    let ok = match family {
        "ipv6_only" => !ip_v6.is_empty(),
        "dual_stack" => !ip_v4.is_empty() || !ip_v6.is_empty(),
        _ => !ip_v4.is_empty(),
    };
    let primary_ip = if !ip_v4.is_empty() {
        ip_v4.clone()
    } else {
        ip_v6.clone()
    };
    let active_connections = count_active_connections(node);

    if ok {
        ExitNodeHealth {
            healthy: true,
            latency_ms: Some(start.elapsed().as_millis() as u64),
            exit_ip: primary_ip,
            exit_ip_v4: ip_v4,
            exit_ip_v6: ip_v6,
            checked_at,
            error: String::new(),
            consecutive_fails: 0,
            consecutive_passes: 1,
            active_connections,
            current_mbps: 0.0,
            congested: false,
            using_fallback_port: false,
        }
    } else {
        ExitNodeHealth {
            healthy: false,
            latency_ms: None,
            exit_ip: String::new(),
            exit_ip_v4: String::new(),
            exit_ip_v6: String::new(),
            checked_at,
            error: last_err,
            consecutive_fails: 1,
            consecutive_passes: 0,
            active_connections,
            current_mbps: 0.0,
            congested: false,
            using_fallback_port: false,
        }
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

fn parse_http_probe_url(raw: &str) -> Option<(String, u16, String)> {
    let url = raw.trim();
    if url.contains('\r') || url.contains('\n') {
        return None;
    }
    let rest = url.strip_prefix("http://")?;
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, "/".to_string()),
    };
    if host_port.is_empty() || path.contains('\r') || path.contains('\n') {
        return None;
    }
    let (host, port) = if let Some(after) = host_port.strip_prefix('[') {
        let end = after.find(']')?;
        let h = &after[..end];
        let p = after[end + 1..]
            .strip_prefix(':')
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(80);
        (h.to_string(), p)
    } else if let Some((h, p_str)) = host_port.rsplit_once(':') {
        (h.to_string(), p_str.parse::<u16>().ok().unwrap_or(80))
    } else {
        (host_port.to_string(), 80)
    };
    Some((host, port, path))
}

fn probe_socks5_proxy_target(
    node: &ExitNodeConfig,
    target_host: &str,
    target_port: u16,
    target_path: &str,
    is_v6: bool,
    timeout: Duration,
) -> Result<String, String> {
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

    let port_bytes = target_port.to_be_bytes();
    if is_v6 {
        let ip6: std::net::Ipv6Addr = target_host
            .parse()
            .map_err(|e| format!("invalid IPv6 probe target: {}", e))?;
        let mut req = Vec::with_capacity(22);
        req.extend_from_slice(&[0x05, 0x01, 0x00, 0x04]);
        req.extend_from_slice(&ip6.octets());
        req.extend_from_slice(&port_bytes);
        s.write_all(&req).map_err(|e| e.to_string())?;
    } else if let Ok(ip4) = target_host.parse::<std::net::Ipv4Addr>() {
        let mut req = Vec::with_capacity(10);
        req.extend_from_slice(&[0x05, 0x01, 0x00, 0x01]);
        req.extend_from_slice(&ip4.octets());
        req.extend_from_slice(&port_bytes);
        s.write_all(&req).map_err(|e| e.to_string())?;
    } else {
        let hb = target_host.as_bytes();
        if hb.len() > 255 {
            return Err("probe hostname too long".into());
        }
        let mut req = Vec::with_capacity(7 + hb.len());
        req.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, hb.len() as u8]);
        req.extend_from_slice(hb);
        req.extend_from_slice(&port_bytes);
        s.write_all(&req).map_err(|e| e.to_string())?;
    }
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

    fetch_trace_ip(&mut s, target_host, target_path)
}

fn probe_http_proxy_target(
    node: &ExitNodeConfig,
    target_host: &str,
    target_port: u16,
    target_path: &str,
    timeout: Duration,
) -> Result<String, String> {
    let mut s = connect_with_timeout(&node.host, node.port, timeout)?;
    let host_hdr = if target_host.contains(':') {
        format!("[{}]", target_host)
    } else {
        target_host.to_string()
    };
    let port_suffix = if target_port == 80 {
        String::new()
    } else {
        format!(":{}", target_port)
    };
    let mut req = format!(
        "GET http://{}{}{} HTTP/1.1\r\nHost: {}{}\r\nConnection: close\r\n",
        host_hdr, port_suffix, target_path, host_hdr, port_suffix
    );
    if !node.username.is_empty() {
        let cred = B64.encode(format!("{}:{}", node.username, node.password));
        req.push_str(&format!("Proxy-Authorization: Basic {}\r\n", cred));
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    read_trace_response(&mut s)
}

fn fetch_trace_ip(s: &mut TcpStream, target_host: &str, target_path: &str) -> Result<String, String> {
    let host_hdr = if target_host.contains(':') {
        format!("[{}]", target_host)
    } else {
        target_host.to_string()
    };
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        target_path, host_hdr
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    read_trace_response(s)
}

fn read_trace_response(s: &mut TcpStream) -> Result<String, String> {
    let mut buf = Vec::new();
    let _ = s.take(65_536).read_to_end(&mut buf);
    let body = String::from_utf8_lossy(&buf);
    if !body.starts_with("HTTP/1.") {
        return Err("non-HTTP response from probe".into());
    }
    let status_line = body.lines().next().unwrap_or("");
    let code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    if !(200..400).contains(&code) {
        return Err(format!("probe returned HTTP {}", code));
    }
    for line in body.lines() {
        if let Some(ip) = line.strip_prefix("ip=") {
            return Ok(ip.trim().to_string());
        }
    }
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_chain_overlapping_fallback_and_hysteresis_metadata() {
        let mut nodes = BTreeMap::new();
        let a = ExitNodeConfig {
            uuid: "a".into(),
            enabled: true,
            host: "1.1.1.1".into(),
            fallback_exit_node: "b".into(),
            ..Default::default()
        };
        let b = ExitNodeConfig {
            uuid: "b".into(),
            enabled: true,
            host: "2.2.2.2".into(),
            fallback_exit_node: "c".into(),
            ..Default::default()
        };
        let c = ExitNodeConfig {
            uuid: "c".into(),
            enabled: true,
            host: "3.3.3.3".into(),
            ..Default::default()
        };
        nodes.insert("a".into(), a);
        nodes.insert("b".into(), b);
        nodes.insert("c".into(), c);
        assert_eq!(build_chain_from("a", "b", &nodes), vec!["a", "b", "c"]);

        let prev = ExitNodeHealth {
            healthy: true,
            latency_ms: Some(42),
            exit_ip: "1.2.3.4".into(),
            using_fallback_port: true,
            ..Default::default()
        };
        let fail = ExitNodeHealth {
            healthy: false,
            error: "timeout".into(),
            ..Default::default()
        };
        let kept = apply_hysteresis(Some(&prev), fail, 2, 2);
        assert!(kept.healthy);
        assert_eq!(kept.latency_ms, Some(42));
        assert_eq!(kept.exit_ip, "1.2.3.4");
        assert!(kept.using_fallback_port);
    }

    #[test]
    fn resolve_fails_over_when_underlay_unhealthy() {
        let mut nodes = BTreeMap::new();
        nodes.insert(
            "mesh".into(),
            ExitNodeConfig {
                uuid: "mesh".into(),
                enabled: true,
                tag: "mesh-uk".into(),
                host: "uk.example.com".into(),
                port: 443,
                ..Default::default()
            },
        );
        nodes.insert(
            "chained".into(),
            ExitNodeConfig {
                uuid: "chained".into(),
                enabled: true,
                tag: "pc-us".into(),
                host: "proxy.example.com".into(),
                port: 8443,
                via_exit_node: "mesh".into(),
                fallback_exit_node: "backup".into(),
                ..Default::default()
            },
        );
        nodes.insert(
            "backup".into(),
            ExitNodeConfig {
                uuid: "backup".into(),
                enabled: true,
                tag: "bk-sg".into(),
                host: "sg.example.com".into(),
                port: 1080,
                ..Default::default()
            },
        );
        let mut health = BTreeMap::new();
        health.insert(
            "mesh".into(),
            ExitNodeHealth {
                healthy: false,
                ..Default::default()
            },
        );
        health.insert(
            "chained".into(),
            ExitNodeHealth {
                healthy: true,
                ..Default::default()
            },
        );
        health.insert(
            "backup".into(),
            ExitNodeHealth {
                healthy: true,
                ..Default::default()
            },
        );
        let r = resolve_exit_target("chained", "", "fallback_then_direct", &nodes, &health);
        assert_eq!(r.outbound_tag, "exit-bk-sg");
        assert!(r.failed_over);
    }
}
