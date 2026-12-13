use crate::config::{BackupServerConfig, ClientConfig, ExitNodeConfig, GeneralConfig, PluginConfig};
use crate::render::format_host_port;
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::Serialize;
use serde_json::{json, Value};
use std::io::{Read, Write};

#[derive(Debug, Clone, Serialize)]
pub struct ExportBundle {
    pub vless_uri: Option<String>,
    pub vless_xhttp_uri: Option<String>,
    pub hysteria2_uri: Option<String>,
    pub awg_conf: Option<String>,
    pub wg_plain_conf: Option<String>,
    pub amnezia_vpn_uri: Option<String>,
    pub backup_uris: Vec<String>,
    pub subscription_base64: String,
}

fn parse_preset_list_ids(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        .collect()
}

fn client_needs_local_dns(g: &GeneralConfig, c: &ClientConfig) -> bool {
    g.awg_exit_bridge_enabled
        && (!c.exit_node.is_empty()
            || !c.routing_profile.is_empty()
            || !c.custom_routes_json.trim().is_empty())
}

fn effective_awg_dns<'a>(
    g: &'a GeneralConfig,
    c: &ClientConfig,
    ab: &'a crate::config::AdblockStatus,
) -> &'a str {
    if client_needs_local_dns(g, c) {
        g.awg_subnet.split('/').next().unwrap_or("10.66.66.1").trim()
    } else if crate::config::adblock_active_for_client(g, c, ab) {
        ab.dns_ip.as_str()
    } else {
        g.awg_dns.as_str()
    }
}

fn is_adblock_list_id(id: &str) -> bool {
    id.contains("adblock") || id == "ads" || id.starts_with("ads-") || id.contains("reject")
}

fn subscription_preset_ids(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
) -> Vec<String> {
    let mut ids = parse_preset_list_ids(&g.sub_preset_lists);
    let ab = crate::config::detect_router_adblock(g);
    let any_adblock = items
        .iter()
        .any(|(c, _)| crate::config::adblock_active_for_client(g, c, &ab));
    let has_adblock_list = ids.iter().any(|id| is_adblock_list_id(id));
    if any_adblock && !has_adblock_list {
        ids.push("ads-oisd-small".to_string());
    }
    ids
}

fn resolve_preset_list_url(g: &GeneralConfig, raw: &str, fmt: &str) -> String {
    let t = raw.trim().to_ascii_lowercase();
    let (cat, id) = if let Some((c, i)) = t.split_once('/') {
        (c.to_string(), i.to_string())
    } else if let Some(meta) = crate::lists::find_meta_by_id(&t) {
        (meta.category.to_string(), meta.id.to_string())
    } else {
        ("custom".to_string(), t)
    };
    let base = preset_list_base_url(g);
    format!("{}/{}/{}?format={}", base, cat, id, fmt)
}

fn preset_list_base_url(g: &GeneralConfig) -> String {
    let base = g.portal_public_url.trim().trim_end_matches('/');
    if !base.is_empty() {
        format!("{}/lists", base)
    } else if !g.public_host.trim().is_empty() {
        format!("https://{}/lists", g.public_host.trim())
    } else {
        "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set".to_string()
    }
}

pub fn build_vless_xhttp_uri(g: &GeneralConfig, c: &ClientConfig, suffix: &str) -> Option<String> {
    if !g.xray_xhttp_enabled || !c.enable_vless || !g.xray_enabled || c.vless_uuid.is_empty() || g.public_host.is_empty() {
        return None;
    }
    let mut xhttp_port = g.xray_port.saturating_add(1000);
    let used = [
        g.xray_port,
        g.xray_fallback_port,
        g.xray_api_port,
        g.portal_listen_port,
        g.mesh_listen_port,
        g.awg_exit_tproxy_port,
    ];
    while used.contains(&xhttp_port) || xhttp_port == 0 {
        xhttp_port = xhttp_port.saturating_add(1);
    }
    let path = if g.xray_xhttp_path.trim().is_empty() {
        "/xhttp"
    } else {
        g.xray_xhttp_path.trim()
    };
    let sid = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("");
    let label = format!("{}-VLESS-XHTTP{}", c.name, suffix);
    Some(format!(
        "vless://{}@{}?encryption=none&security=reality&sni={}&fp={}&pbk={}&sid={}&type=xhttp&path={}#{}",
        c.vless_uuid,
        format_host_port(&g.public_host, xhttp_port),
        pct_encode(&g.xray_reality_sni),
        pct_encode(&g.xray_fingerprint),
        pct_encode(&g.xray_reality_public_key),
        pct_encode(sid),
        pct_encode(path),
        pct_encode(&label)
    ))
}

fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn build_vless_uri(g: &GeneralConfig, c: &ClientConfig, suffix: &str) -> Option<String> {
    if !c.enable_vless || !g.xray_enabled || c.vless_uuid.is_empty() || g.public_host.is_empty() {
        return None;
    }
    let sid = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("");
    let label = format!("{}-VLESS{}", c.name, suffix);
    Some(format!(
        "vless://{}@{}?encryption=none&flow=xtls-rprx-vision&security=reality&sni={}&fp={}&pbk={}&sid={}&type=tcp#{}",
        c.vless_uuid,
        format_host_port(&g.public_host, g.xray_port),
        pct_encode(&g.xray_reality_sni),
        pct_encode(&g.xray_fingerprint),
        pct_encode(&g.xray_reality_public_key),
        pct_encode(sid),
        pct_encode(&label)
    ))
}

pub fn build_hysteria2_uri(g: &GeneralConfig, c: &ClientConfig, suffix: &str) -> Option<String> {
    if !c.enable_hysteria
        || !g.hysteria_enabled
        || c.hysteria_password.is_empty()
        || g.public_host.is_empty()
    {
        return None;
    }
    let auth = if !c.hysteria_username.is_empty() {
        format!(
            "{}:{}",
            pct_encode(&c.hysteria_username),
            pct_encode(&c.hysteria_password)
        )
    } else {
        pct_encode(&c.hysteria_password)
    };
    let mut query = format!("sni={}", pct_encode(&g.public_host));
    if !g.hysteria_obfs_password.is_empty() {
        query.push_str(&format!(
            "&obfs=salamander&obfs-password={}",
            pct_encode(&g.hysteria_obfs_password)
        ));
    }
    let mport = g.hysteria_port_hopping.trim();
    if !mport.is_empty() {
        query.push_str(&format!("&mport={}", pct_encode(mport)));
    }
    let label = format!("{}-Hysteria2{}", c.name, suffix);
    Some(format!(
        "hysteria2://{}@{}?{}#{}",
        auth,
        format_host_port(&g.public_host, g.hysteria_port),
        query,
        pct_encode(&label)
    ))
}

pub fn build_awg_conf(g: &GeneralConfig, c: &ClientConfig) -> Option<String> {
    if !c.enable_awg
        || !g.awg_enabled
        || c.awg_private_key.is_empty()
        || g.awg_public_key.is_empty()
        || c.awg_address.is_empty()
        || g.public_host.is_empty()
    {
        return None;
    }
    let dual_stack = g.ipv6_enabled && !c.awg_address_v6.is_empty();
    let full_addr = if dual_stack {
        format!("{}, {}", c.awg_address, c.awg_address_v6)
    } else {
        c.awg_address.clone()
    };
    let ab = crate::config::detect_router_adblock(g);
    let dns_val = effective_awg_dns(g, c, &ab);
    let mut lines = vec![
        "[Interface]".to_string(),
        format!("PrivateKey = {}", c.awg_private_key),
        format!("Address = {}", full_addr),
        format!("DNS = {}", dns_val),
        format!("MTU = {}", g.awg_mtu),
        format!("Jc = {}", g.awg_jc),
        format!("Jmin = {}", g.awg_jmin),
        format!("Jmax = {}", g.awg_jmax),
        format!("S1 = {}", g.awg_s1),
        format!("S2 = {}", g.awg_s2),
        format!("H1 = {}", g.awg_h1),
        format!("H2 = {}", g.awg_h2),
        format!("H3 = {}", g.awg_h3),
        format!("H4 = {}", g.awg_h4),
    ];
    for (k, v) in [
        ("I1", &g.awg_i1),
        ("I2", &g.awg_i2),
        ("I3", &g.awg_i3),
        ("I4", &g.awg_i4),
        ("I5", &g.awg_i5),
    ] {
        let t = v.trim();
        if !t.is_empty() {
            lines.push(format!("{} = {}", k, t));
        }
    }
    lines.push(String::new());
    lines.push("[Peer]".to_string());
    lines.push(format!("PublicKey = {}", g.awg_public_key));
    if !c.awg_preshared_key.is_empty() {
        lines.push(format!("PresharedKey = {}", c.awg_preshared_key));
    }
    lines.push(if dual_stack {
        "AllowedIPs = 0.0.0.0/0, ::/0".to_string()
    } else {
        "AllowedIPs = 0.0.0.0/0".to_string()
    });
    lines.push(format!("Endpoint = {}", format_host_port(&g.public_host, g.awg_port)));
    lines.push("PersistentKeepalive = 25".to_string());
    Some(lines.join("\n"))
}

/// Build a plain WireGuard `.conf` (omits AmneziaWG Jc/Jmin/Jmax/S1/S2/H1-H4/I1-I5 headers).
pub fn build_wg_plain_conf(g: &GeneralConfig, c: &ClientConfig) -> Option<String> {
    if !c.enable_awg
        || !g.awg_enabled
        || c.awg_private_key.is_empty()
        || g.awg_public_key.is_empty()
        || c.awg_address.is_empty()
        || g.public_host.is_empty()
    {
        return None;
    }
    let dual_stack = g.ipv6_enabled && !c.awg_address_v6.is_empty();
    let full_addr = if dual_stack {
        format!("{}, {}", c.awg_address, c.awg_address_v6)
    } else {
        c.awg_address.clone()
    };
    let ab = crate::config::detect_router_adblock(g);
    let dns_val = effective_awg_dns(g, c, &ab);
    let mut lines = vec![
        "[Interface]".to_string(),
        format!("PrivateKey = {}", c.awg_private_key),
        format!("Address = {}", full_addr),
        format!("DNS = {}", dns_val),
        format!("MTU = {}", g.awg_mtu),
        String::new(),
        "[Peer]".to_string(),
        format!("PublicKey = {}", g.awg_public_key),
    ];
    if !c.awg_preshared_key.is_empty() {
        lines.push(format!("PresharedKey = {}", c.awg_preshared_key));
    }
    lines.push(if dual_stack {
        "AllowedIPs = 0.0.0.0/0, ::/0".to_string()
    } else {
        "AllowedIPs = 0.0.0.0/0".to_string()
    });
    lines.push(format!("Endpoint = {}", format_host_port(&g.public_host, g.awg_port)));
    lines.push("PersistentKeepalive = 25".to_string());
    Some(lines.join("\n"))
}

/// Encode JSON into AmneziaVPN `vpn://` URI (Qt qCompress 4-byte BE length header + zlib + Base64URL).
pub fn encode_amnezia_vpn_uri(payload: &Value) -> Result<String, String> {
    let raw = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&raw).map_err(|e| e.to_string())?;
    let compressed = encoder.finish().map_err(|e| e.to_string())?;
    let mut qbuf = Vec::with_capacity(4 + compressed.len());
    qbuf.extend_from_slice(&(raw.len() as u32).to_be_bytes());
    qbuf.extend_from_slice(&compressed);
    Ok(format!("vpn://{}", B64URL.encode(qbuf)))
}

#[allow(dead_code)]
pub fn decode_amnezia_vpn_uri(uri: &str) -> Result<Value, String> {
    let body = uri
        .strip_prefix("vpn://")
        .ok_or_else(|| "URI must start with vpn://".to_string())?;
    let qbuf = B64URL.decode(body).map_err(|e| format!("base64url decode: {}", e))?;
    if qbuf.len() < 5 {
        return Err("payload too short".into());
    }
    const MAX_DECOMPRESSED_BYTES: usize = 1_048_576;
    let expected_len = u32::from_be_bytes([qbuf[0], qbuf[1], qbuf[2], qbuf[3]]) as usize;
    if expected_len > MAX_DECOMPRESSED_BYTES {
        return Err("payload exceeds maximum allowed size".into());
    }
    let decoder = ZlibDecoder::new(&qbuf[4..]);
    let mut raw = Vec::new();
    decoder
        .take((MAX_DECOMPRESSED_BYTES + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(|e| format!("zlib inflate: {}", e))?;
    if raw.len() > MAX_DECOMPRESSED_BYTES {
        return Err("decompressed payload exceeds maximum allowed size".into());
    }
    if raw.len() != expected_len {
        return Err(format!("length mismatch: {} != {}", raw.len(), expected_len));
    }
    serde_json::from_slice(&raw).map_err(|e| format!("json decode: {}", e))
}

pub fn build_amnezia_awg_uri(g: &GeneralConfig, c: &ClientConfig, suffix: &str) -> Option<String> {
    let conf = build_awg_conf(g, c)?;
    let ab = crate::config::detect_router_adblock(g);
    let (dns1, dns2) = if client_needs_local_dns(g, c) {
        let gw = g.awg_subnet.split('/').next().unwrap_or("10.66.66.1").trim();
        (gw, gw)
    } else if crate::config::adblock_active_for_client(g, c, &ab) {
        (ab.dns_ip.as_str(), ab.dns_ip.as_str())
    } else {
        let dns: Vec<&str> = g.awg_dns.split(',').map(|s| s.trim()).collect();
        (
            dns.first().copied().unwrap_or("1.1.1.1"),
            dns.get(1).copied().unwrap_or("8.8.8.8"),
        )
    };
    let allowed_ips: Vec<&str> = if g.ipv6_enabled && !c.awg_address_v6.trim().is_empty() {
        vec!["0.0.0.0/0", "::/0"]
    } else {
        vec!["0.0.0.0/0"]
    };
    let client_ip = c.awg_address.split('/').next().unwrap_or(&c.awg_address);

    let mut last_config = json!({
        "H1": g.awg_h1, "H2": g.awg_h2, "H3": g.awg_h3, "H4": g.awg_h4,
        "Jc": g.awg_jc.to_string(), "Jmax": g.awg_jmax.to_string(), "Jmin": g.awg_jmin.to_string(),
        "S1": g.awg_s1.to_string(), "S2": g.awg_s2.to_string(),
        "allowed_ips": allowed_ips,
        "client_ip": client_ip,
        "client_priv_key": c.awg_private_key,
        "client_pub_key": c.awg_public_key,
        "config": conf,
        "hostName": g.public_host,
        "mtu": g.awg_mtu.to_string(),
        "persistent_keep_alive": "25",
        "port": g.awg_port,
        "psk_key": c.awg_preshared_key,
        "server_pub_key": g.awg_public_key
    });
    for (k, v) in [
        ("I1", g.awg_i1.trim()),
        ("I2", g.awg_i2.trim()),
        ("I3", g.awg_i3.trim()),
        ("I4", g.awg_i4.trim()),
        ("I5", g.awg_i5.trim()),
    ] {
        if !v.is_empty() {
            last_config[k] = json!(v);
        }
    }

    let payload = json!({
        "containers": [{
            "awg": {
                "H1": g.awg_h1, "H2": g.awg_h2, "H3": g.awg_h3, "H4": g.awg_h4,
                "Jc": g.awg_jc.to_string(), "Jmax": g.awg_jmax.to_string(), "Jmin": g.awg_jmin.to_string(),
                "S1": g.awg_s1.to_string(), "S2": g.awg_s2.to_string(),
                "last_config": serde_json::to_string(&last_config).unwrap_or_default(),
                "port": g.awg_port.to_string(),
                "transport_proto": "udp"
            },
            "container": "amnezia-awg"
        }],
        "defaultContainer": "amnezia-awg",
        "description": format!("{}{}", c.name, suffix),
        "dns1": dns1,
        "dns2": dns2,
        "hostName": g.public_host
    });

    encode_amnezia_vpn_uri(&payload).ok()
}

/// Filter enabled backup servers and sort by priority ascending.
pub fn sort_backup_servers<'a>(backups: &'a [&'a BackupServerConfig]) -> Vec<&'a BackupServerConfig> {
    let mut enabled: Vec<&'a BackupServerConfig> =
        backups.iter().copied().filter(|b| b.enabled).collect();
    enabled.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.name.cmp(&b.name))
    });
    enabled
}

fn backup_server_label(bs: &BackupServerConfig) -> String {
    let name = bs.name.trim();
    let name = if name.is_empty() { "Backup" } else { name };
    if name.to_ascii_lowercase().contains("[emergency backup]") {
        name.to_string()
    } else {
        format!("{} [Emergency Backup]", name)
    }
}

/// Resolve effective enabled backup servers for a client (respecting client.enable_backup_servers
/// and owner user's allow_backup_servers / allowed_backup_servers).
pub fn resolve_effective_backups<'a>(
    cfg: &'a PluginConfig,
    client: &ClientConfig,
) -> Vec<&'a BackupServerConfig> {
    if !client.enable_backup_servers {
        return Vec::new();
    }
    let owner = if !client.owner_user.is_empty() {
        cfg.users.get(&client.owner_user)
    } else {
        None
    };
    if let Some(u) = owner {
        if !u.allow_backup_servers {
            return Vec::new();
        }
    }
    let mut list: Vec<&'a BackupServerConfig> = cfg
        .backup_servers
        .values()
        .filter(|bs| {
            if !bs.enabled {
                return false;
            }
            if !client.backup_servers.is_empty() && !client.backup_servers.contains(&bs.uuid) {
                return false;
            }
            if let Some(u) = owner {
                if !u.allowed_backup_servers.is_empty()
                    && !u.allowed_backup_servers.contains(&bs.uuid)
                {
                    return false;
                }
                if client.backup_servers.is_empty()
                    && u.allowed_backup_servers.is_empty()
                    && !bs.allow_self_service
                {
                    return false;
                }
            }
            true
        })
        .collect();
    list.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.name.cmp(&b.name))
    });
    list
}

/// Build share URI for an Emergency / Backup Cloudflare server.
pub fn build_backup_server_uri(bs: &BackupServerConfig) -> Option<String> {
    if !bs.enabled {
        return None;
    }
    let btype = if bs.provider_type.trim().is_empty() {
        "cloudflare_ws"
    } else {
        bs.provider_type.trim()
    };
    if btype == "custom_uri" {
        let u = bs.custom_uri.trim();
        return if u.is_empty() { None } else { Some(u.to_string()) };
    }
    let addr = bs.address.trim();
    let secret = bs.uuid_secret.trim();
    if addr.is_empty() || secret.is_empty() {
        return None;
    }
    let port = if bs.port == 0 { 443 } else { bs.port };
    let host = bs.host.trim();
    let path = if bs.path.trim().is_empty() {
        "/?ed=2048"
    } else {
        bs.path.trim()
    };
    let fp = if bs.fingerprint.trim().is_empty() {
        "chrome"
    } else {
        bs.fingerprint.trim()
    };
    let alpn = bs.alpn.trim();
    let label = backup_server_label(bs);
    let security = if bs.tls { "tls" } else { "none" };

    if btype == "cloudflare_grpc" {
        let svc = bs.path.trim().trim_start_matches('/');
        let svc = if svc.is_empty() { "grpc" } else { svc };
        let mut q = format!(
            "encryption=none&security={}&type=grpc&serviceName={}&mode=gun",
            security,
            pct_encode(svc)
        );
        if bs.tls {
            if !host.is_empty() {
                q.push_str(&format!("&sni={}", pct_encode(host)));
            }
            q.push_str(&format!("&fp={}", pct_encode(fp)));
            if !alpn.is_empty() {
                q.push_str(&format!("&alpn={}", pct_encode(alpn)));
            }
        }
        return Some(format!(
            "vless://{}@{}?{}#{}",
            pct_encode(secret),
            format_host_port(addr, port),
            q,
            pct_encode(&label)
        ));
    }

    if btype == "trojan_ws" {
        let mut q = format!("security={}&type=ws&path={}", security, pct_encode(path));
        if !host.is_empty() {
            q.push_str(&format!("&host={}", pct_encode(host)));
        }
        if bs.tls {
            if !host.is_empty() {
                q.push_str(&format!("&sni={}", pct_encode(host)));
            }
            q.push_str(&format!("&fp={}", pct_encode(fp)));
            if !alpn.is_empty() {
                q.push_str(&format!("&alpn={}", pct_encode(alpn)));
            }
        }
        return Some(format!(
            "trojan://{}@{}?{}#{}",
            pct_encode(secret),
            format_host_port(addr, port),
            q,
            pct_encode(&label)
        ));
    }

    let mut q = format!(
        "encryption=none&security={}&type=ws&path={}",
        security,
        pct_encode(path)
    );
    if !host.is_empty() {
        q.push_str(&format!("&host={}", pct_encode(host)));
    }
    if bs.tls {
        if !host.is_empty() {
            q.push_str(&format!("&sni={}", pct_encode(host)));
        }
        q.push_str(&format!("&fp={}", pct_encode(fp)));
        if !alpn.is_empty() {
            q.push_str(&format!("&alpn={}", pct_encode(alpn)));
        }
    }
    Some(format!(
        "vless://{}@{}?{}#{}",
        pct_encode(secret),
        format_host_port(addr, port),
        q,
        pct_encode(&label)
    ))
}

pub fn export_client_bundle(
    g: &GeneralConfig,
    c: &ClientConfig,
    exit_node: Option<&ExitNodeConfig>,
    backup_servers: &[&BackupServerConfig],
) -> ExportBundle {
    let suffix = match exit_node {
        Some(en) if !en.country_code.is_empty() => format!("-[{}]", en.country_code.to_uppercase()),
        _ => String::new(),
    };
    let vless_uri = build_vless_uri(g, c, &suffix);
    let hysteria2_uri = build_hysteria2_uri(g, c, &suffix);
    let awg_conf = build_awg_conf(g, c);
    let amnezia_vpn_uri = build_amnezia_awg_uri(g, c, &suffix);

    let mut backup_uris = Vec::new();
    for bs in sort_backup_servers(backup_servers) {
        if let Some(u) = build_backup_server_uri(bs) {
            backup_uris.push(u);
        }
    }

    let vless_xhttp_uri = build_vless_xhttp_uri(g, c, &suffix);
    let wg_plain_conf = build_wg_plain_conf(g, c);

    let mut sub_lines = Vec::new();
    if let Some(ref u) = vless_uri {
        sub_lines.push(u.as_str());
    }
    if let Some(ref u) = vless_xhttp_uri {
        sub_lines.push(u.as_str());
    }
    if let Some(ref u) = hysteria2_uri {
        sub_lines.push(u.as_str());
    }
    for u in &backup_uris {
        sub_lines.push(u.as_str());
    }
    let subscription_base64 = B64.encode(sub_lines.join("\n"));

    ExportBundle {
        vless_uri,
        vless_xhttp_uri,
        hysteria2_uri,
        awg_conf,
        wg_plain_conf,
        amnezia_vpn_uri,
        backup_uris,
        subscription_base64,
    }
}

pub fn build_clash_yaml(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
    backup_servers: &[&BackupServerConfig],
) -> String {
    let sid = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("");

    let mport = g.hysteria_port_hopping.trim();
    let q = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| format!("\"{}\"", s));
    let has_pub_host = !g.public_host.trim().is_empty();
    let mut proxies = Vec::new();
    let mut names = Vec::new();

    for (c, en) in items {
        let suffix = match en {
            Some(node) if !node.country_code.is_empty() => {
                format!(" [{}]", node.country_code.to_uppercase())
            }
            _ => String::new(),
        };
        if has_pub_host && c.enable_vless && g.xray_enabled && !c.vless_uuid.is_empty() {
            let pname = format!("{}-VLESS{}", c.name, suffix);
            names.push(pname.clone());
            proxies.push(format!(
                "  - name: {}\n    type: vless\n    server: {}\n    port: {}\n    uuid: {}\n    network: tcp\n    tls: true\n    udp: true\n    flow: xtls-rprx-vision\n    servername: {}\n    client-fingerprint: {}\n    reality-opts:\n      public-key: {}\n      short-id: {}",
                q(&pname),
                q(&g.public_host),
                g.xray_port,
                q(&c.vless_uuid),
                q(&g.xray_reality_sni),
                q(&g.xray_fingerprint),
                q(&g.xray_reality_public_key),
                q(sid)
            ));
            if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
                let fb_name = format!("{}-VLESS-{}{}", c.name, g.xray_fallback_port, suffix);
                names.push(fb_name.clone());
                proxies.push(format!(
                    "  - name: {}\n    type: vless\n    server: {}\n    port: {}\n    uuid: {}\n    network: tcp\n    tls: true\n    udp: true\n    flow: xtls-rprx-vision\n    servername: {}\n    client-fingerprint: {}\n    reality-opts:\n      public-key: {}\n      short-id: {}",
                    q(&fb_name),
                    q(&g.public_host),
                    g.xray_fallback_port,
                    q(&c.vless_uuid),
                    q(&g.xray_reality_sni),
                    q(&g.xray_fingerprint),
                    q(&g.xray_reality_public_key),
                    q(sid)
                ));
            }
        }
        if has_pub_host && c.enable_hysteria && g.hysteria_enabled && !c.hysteria_password.is_empty() {
            let pname = format!("{}-Hysteria2{}", c.name, suffix);
            names.push(pname.clone());
            let auth = if !c.hysteria_username.is_empty() {
                format!("{}:{}", c.hysteria_username, c.hysteria_password)
            } else {
                c.hysteria_password.clone()
            };
            let mut block = format!(
                "  - name: {}\n    type: hysteria2\n    server: {}\n    port: {}\n    password: {}\n    sni: {}",
                q(&pname),
                q(&g.public_host),
                g.hysteria_port,
                q(&auth),
                q(&g.public_host)
            );
            if !mport.is_empty() {
                block.push_str(&format!("\n    ports: {}", q(mport)));
            }
            if !g.hysteria_obfs_password.is_empty() {
                block.push_str(&format!(
                    "\n    obfs: salamander\n    obfs-password: {}",
                    q(&g.hysteria_obfs_password)
                ));
            }
            proxies.push(block);
        }
    }

    // Emergency Backup Cloudflare servers (strictly after primary router nodes)
    let mut backup_names = Vec::new();
    for bs in sort_backup_servers(backup_servers) {
        let btype = if bs.provider_type.trim().is_empty() {
            "cloudflare_ws"
        } else {
            bs.provider_type.trim()
        };
        let baddr = bs.address.trim();
        let buuid = bs.uuid_secret.trim();
        if btype == "custom_uri" || baddr.is_empty() || buuid.is_empty() {
            continue;
        }
        let bport = if bs.port == 0 { 443 } else { bs.port };
        let bhost = bs.host.trim();
        let bpath = if bs.path.trim().is_empty() {
            "/?ed=2048"
        } else {
            bs.path.trim()
        };
        let bfp = if bs.fingerprint.trim().is_empty() {
            "chrome"
        } else {
            bs.fingerprint.trim()
        };
        let balpn: Vec<&str> = bs
            .alpn
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let bname = backup_server_label(bs);
        backup_names.push(bname.clone());

        if btype == "cloudflare_grpc" {
            let svc = bs.path.trim().trim_start_matches('/');
            let svc = if svc.is_empty() { "grpc" } else { svc };
            let mut block = format!(
                "  - name: {}\n    type: vless\n    server: {}\n    port: {}\n    uuid: {}\n    network: grpc\n    tls: {}\n    udp: true\n    client-fingerprint: {}",
                q(&bname),
                q(baddr),
                bport,
                q(buuid),
                if bs.tls { "true" } else { "false" },
                q(bfp)
            );
            if !bhost.is_empty() {
                block.push_str(&format!("\n    servername: {}", q(bhost)));
            }
            if bs.tls && !balpn.is_empty() {
                block.push_str(&format!("\n    alpn: {}", serde_json::to_string(&balpn).unwrap()));
            }
            block.push_str(&format!(
                "\n    grpc-opts:\n      grpc-service-name: {}",
                q(svc)
            ));
            proxies.push(block);
        } else if btype == "trojan_ws" {
            let mut block = format!(
                "  - name: {}\n    type: trojan\n    server: {}\n    port: {}\n    password: {}\n    network: ws\n    udp: true\n    client-fingerprint: {}",
                q(&bname),
                q(baddr),
                bport,
                q(buuid),
                q(bfp)
            );
            if !bhost.is_empty() {
                block.push_str(&format!("\n    sni: {}", q(bhost)));
            }
            if bs.tls && !balpn.is_empty() {
                block.push_str(&format!("\n    alpn: {}", serde_json::to_string(&balpn).unwrap()));
            }
            block.push_str(&format!(
                "\n    ws-opts:\n      path: {}",
                q(bpath)
            ));
            if !bhost.is_empty() {
                block.push_str(&format!(
                    "\n      headers:\n        Host: {}",
                    q(bhost)
                ));
            }
            proxies.push(block);
        } else {
            let mut block = format!(
                "  - name: {}\n    type: vless\n    server: {}\n    port: {}\n    uuid: {}\n    network: ws\n    tls: {}\n    udp: true\n    client-fingerprint: {}",
                q(&bname),
                q(baddr),
                bport,
                q(buuid),
                if bs.tls { "true" } else { "false" },
                q(bfp)
            );
            if !bhost.is_empty() {
                block.push_str(&format!("\n    servername: {}", q(bhost)));
            }
            if bs.tls && !balpn.is_empty() {
                block.push_str(&format!("\n    alpn: {}", serde_json::to_string(&balpn).unwrap()));
            }
            block.push_str(&format!(
                "\n    ws-opts:\n      path: {}",
                q(bpath)
            ));
            if !bhost.is_empty() {
                block.push_str(&format!(
                    "\n      headers:\n        Host: {}",
                    q(bhost)
                ));
            }
            proxies.push(block);
        }
    }

    let mut all_names = names.clone();
    all_names.extend(backup_names.iter().cloned());

    let mut out = String::new();
    if g.sub_routing_profile == "cn_whitelist" {
        out.push_str(
            "dns:\n  enable: true\n  enhanced-mode: fake-ip\n  fake-ip-range: 198.18.0.1/16\n  default-nameserver:\n    - 223.5.5.5\n    - 119.29.29.29\n  nameserver:\n    - https://cloudflare-dns.com/dns-query\n    - https://dns.google/dns-query\n  nameserver-policy:\n    'geosite:cn,private':\n      - https://dns.alidns.com/dns-query\n      - 223.5.5.5\n\n",
        );
    }
    out.push_str("proxies:\n");
    for p in proxies {
        out.push_str(&p);
        out.push('\n');
    }
    out.push_str("\nproxy-groups:\n  - name: \"Stealth-Tunnels\"\n    type: select\n    proxies:\n");
    if !all_names.is_empty() {
        out.push_str("      - \"Auto-Failover\"\n");
    }
    if !names.is_empty() {
        out.push_str("      - \"Auto-Fastest\"\n");
    }
    if !backup_names.is_empty() {
        out.push_str("      - \"Emergency-Backup\"\n");
    }
    for n in &all_names {
        out.push_str(&format!("      - {}\n", serde_json::to_string(n).unwrap()));
    }
    out.push_str("      - DIRECT\n");
    if !all_names.is_empty() {
        out.push_str("  - name: \"Auto-Failover\"\n    type: fallback\n    url: 'https://www.gstatic.com/generate_204'\n    interval: 120\n    proxies:\n");
        for n in &all_names {
            out.push_str(&format!("      - {}\n", serde_json::to_string(n).unwrap()));
        }
    }
    if !names.is_empty() {
        // Auto-Fastest strictly excludes Emergency Backup servers
        out.push_str("  - name: \"Auto-Fastest\"\n    type: url-test\n    url: 'https://www.gstatic.com/generate_204'\n    interval: 180\n    tolerance: 50\n    proxies:\n");
        for n in &names {
            out.push_str(&format!("      - {}\n", serde_json::to_string(n).unwrap()));
        }
    }
    if !backup_names.is_empty() {
        out.push_str("  - name: \"Emergency-Backup\"\n    type: fallback\n    url: 'https://www.gstatic.com/generate_204'\n    interval: 180\n    proxies:\n");
        for n in &backup_names {
            out.push_str(&format!("      - {}\n", serde_json::to_string(n).unwrap()));
        }
    }
    let preset_ids = subscription_preset_ids(g, items);
    if !preset_ids.is_empty() {
        out.push_str("\nrule-providers:\n");
        for id in &preset_ids {
            let url = resolve_preset_list_url(g, id, "clash");
            out.push_str(&format!(
                "  {}:\n    type: http\n    behavior: classical\n    format: yaml\n    url: {}\n    path: ./ruleset/{}.yaml\n    interval: 86400\n",
                id,
                serde_json::to_string(&url).unwrap(),
                id
            ));
        }
    }
    out.push_str("\nrules:\n");
    if g.sub_block_quic {
        out.push_str("  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT\n");
    }
    for id in &preset_ids {
        let target = if is_adblock_list_id(id) {
            "REJECT"
        } else {
            "Stealth-Tunnels"
        };
        out.push_str(&format!("  - RULE-SET,{},{}\n", id, target));
    }
    if g.sub_routing_profile == "cn_whitelist" {
        out.push_str("  - GEOIP,PRIVATE,DIRECT,no-resolve\n  - GEOSITE,CN,DIRECT\n  - GEOIP,CN,DIRECT,no-resolve\n");
    }
    out.push_str("  - MATCH,Stealth-Tunnels\n");
    out
}

/// Build Sing-Box 1.10+ JSON outbound subscription profile for a list of clients + optional backup servers.
pub fn build_singbox_subscription(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
    backup_servers: &[&BackupServerConfig],
) -> Value {
    let sid = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("");
    let mport = g.hysteria_port_hopping.trim();

    let mut outbounds: Vec<Value> = Vec::new();
    let mut tags: Vec<String> = Vec::new();
    let has_pub_host = !g.public_host.trim().is_empty();

    for (c, en) in items {
        let suffix = match en {
            Some(node) if !node.country_code.is_empty() => {
                format!(" [{}]", node.country_code.to_uppercase())
            }
            _ => String::new(),
        };
        if has_pub_host && c.enable_vless && g.xray_enabled && !c.vless_uuid.is_empty() {
            let tag = format!("{}-VLESS{}", c.name, suffix);
            tags.push(tag.clone());
            outbounds.push(json!({
                "type": "vless",
                "tag": tag,
                "server": g.public_host,
                "server_port": g.xray_port,
                "uuid": c.vless_uuid,
                "flow": "xtls-rprx-vision",
                "tls": {
                    "enabled": true,
                    "server_name": g.xray_reality_sni,
                    "utls": {
                        "enabled": true,
                        "fingerprint": g.xray_fingerprint
                    },
                    "reality": {
                        "enabled": true,
                        "public_key": g.xray_reality_public_key,
                        "short_id": sid
                    }
                }
            }));
            if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
                let fb_tag = format!("{}-VLESS-{}{}", c.name, g.xray_fallback_port, suffix);
                tags.push(fb_tag.clone());
                outbounds.push(json!({
                    "type": "vless",
                    "tag": fb_tag,
                    "server": g.public_host,
                    "server_port": g.xray_fallback_port,
                    "uuid": c.vless_uuid,
                    "flow": "xtls-rprx-vision",
                    "tls": {
                        "enabled": true,
                        "server_name": g.xray_reality_sni,
                        "utls": {
                            "enabled": true,
                            "fingerprint": g.xray_fingerprint
                        },
                        "reality": {
                            "enabled": true,
                            "public_key": g.xray_reality_public_key,
                            "short_id": sid
                        }
                    }
                }));
            }
        }
        if has_pub_host && c.enable_hysteria && g.hysteria_enabled && !c.hysteria_password.is_empty() {
            let tag = format!("{}-Hysteria2{}", c.name, suffix);
            tags.push(tag.clone());
            let password = if !c.hysteria_username.is_empty() {
                format!("{}:{}", c.hysteria_username, c.hysteria_password)
            } else {
                c.hysteria_password.clone()
            };
            let mut ob = json!({
                "type": "hysteria2",
                "tag": tag,
                "server": g.public_host,
                "password": password,
                "tls": {
                    "enabled": true,
                    "server_name": g.public_host
                }
            });
            if !mport.is_empty() {
                let ports: Vec<String> = mport
                    .split(',')
                    .map(|p| p.trim().replace('-', ":"))
                    .filter(|p| !p.is_empty())
                    .collect();
                if !ports.is_empty() {
                    ob["server_ports"] = json!(ports);
                    ob["hop_interval"] = json!("30s");
                } else {
                    ob["server_port"] = json!(g.hysteria_port);
                }
            } else {
                ob["server_port"] = json!(g.hysteria_port);
            }
            if !g.hysteria_obfs_password.is_empty() {
                ob["obfs"] = json!({
                    "type": "salamander",
                    "password": g.hysteria_obfs_password
                });
            }
            outbounds.push(ob);
        }
    }

    // Emergency Backup Cloudflare servers
    let mut backup_tags: Vec<String> = Vec::new();
    for bs in sort_backup_servers(backup_servers) {
        let btype = if bs.provider_type.trim().is_empty() {
            "cloudflare_ws"
        } else {
            bs.provider_type.trim()
        };
        let baddr = bs.address.trim();
        let buuid = bs.uuid_secret.trim();
        if btype == "custom_uri" || baddr.is_empty() || buuid.is_empty() {
            continue;
        }
        let bport = if bs.port == 0 { 443 } else { bs.port };
        let bhost = bs.host.trim();
        let bpath = if bs.path.trim().is_empty() {
            "/?ed=2048"
        } else {
            bs.path.trim()
        };
        let bfp = if bs.fingerprint.trim().is_empty() {
            "chrome"
        } else {
            bs.fingerprint.trim()
        };
        let balpn: Vec<&str> = bs
            .alpn
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let btag = backup_server_label(bs);
        backup_tags.push(btag.clone());

        let mut tls_obj = json!({ "enabled": bs.tls });
        if bs.tls {
            if !bhost.is_empty() {
                tls_obj["server_name"] = json!(bhost);
            }
            if !balpn.is_empty() {
                tls_obj["alpn"] = json!(balpn);
            }
            tls_obj["utls"] = json!({ "enabled": true, "fingerprint": bfp });
        }

        if btype == "cloudflare_grpc" {
            let svc = bs.path.trim().trim_start_matches('/');
            let svc = if svc.is_empty() { "grpc" } else { svc };
            outbounds.push(json!({
                "type": "vless",
                "tag": btag,
                "server": baddr,
                "server_port": bport,
                "uuid": buuid,
                "tls": tls_obj,
                "transport": { "type": "grpc", "service_name": svc }
            }));
        } else if btype == "trojan_ws" {
            let mut ws = json!({ "type": "ws", "path": bpath });
            if !bhost.is_empty() {
                ws["headers"] = json!({ "Host": bhost });
            }
            outbounds.push(json!({
                "type": "trojan",
                "tag": btag,
                "server": baddr,
                "server_port": bport,
                "password": buuid,
                "tls": tls_obj,
                "transport": ws
            }));
        } else {
            let mut ws = json!({ "type": "ws", "path": bpath });
            if !bhost.is_empty() {
                ws["headers"] = json!({ "Host": bhost });
            }
            outbounds.push(json!({
                "type": "vless",
                "tag": btag,
                "server": baddr,
                "server_port": bport,
                "uuid": buuid,
                "tls": tls_obj,
                "transport": ws
            }));
        }
    }

    let mut all_tags = tags.clone();
    all_tags.extend(backup_tags.iter().cloned());

    let mut selector_outbounds: Vec<String> = Vec::new();
    if !all_tags.is_empty() {
        selector_outbounds.push("Auto-Failover".into());
    }
    if !tags.is_empty() {
        selector_outbounds.push("Auto-Fastest".into());
    }
    if !backup_tags.is_empty() {
        selector_outbounds.push("Emergency-Backup".into());
    }
    selector_outbounds.extend(all_tags.clone());
    selector_outbounds.push("direct".into());

    let mut all_outbounds = vec![json!({
        "type": "selector",
        "tag": "Stealth-Tunnels",
        "outbounds": selector_outbounds
    })];
    if !all_tags.is_empty() {
        all_outbounds.push(json!({
            "type": "urltest",
            "tag": "Auto-Failover",
            "outbounds": all_tags,
            "url": "https://www.gstatic.com/generate_204",
            "interval": "2m",
            "tolerance": 50
        }));
    }
    if !tags.is_empty() {
        all_outbounds.push(json!({
            "type": "urltest",
            "tag": "Auto-Fastest",
            "outbounds": tags,
            "url": "https://www.gstatic.com/generate_204",
            "interval": "3m",
            "tolerance": 50
        }));
    }
    if !backup_tags.is_empty() {
        all_outbounds.push(json!({
            "type": "urltest",
            "tag": "Emergency-Backup",
            "outbounds": backup_tags,
            "url": "https://www.gstatic.com/generate_204",
            "interval": "3m",
            "tolerance": 50
        }));
    }
    all_outbounds.extend(outbounds);
    all_outbounds.push(json!({ "type": "direct", "tag": "direct" }));

    let preset_ids = subscription_preset_ids(g, items);
    let mut rules: Vec<Value> = Vec::new();
    if g.sub_block_quic {
        rules.push(json!({ "action": "sniff" }));
        rules.push(json!({ "protocol": "quic", "action": "reject" }));
    }
    for id in &preset_ids {
        if is_adblock_list_id(id) {
            rules.push(json!({ "rule_set": [id], "action": "reject" }));
        } else {
            rules.push(json!({ "rule_set": [id], "outbound": "Stealth-Tunnels" }));
        }
    }
    rules.push(json!({ "ip_is_private": true, "outbound": "direct" }));
    if g.sub_routing_profile == "cn_whitelist" {
        rules.push(json!({ "rule_set": ["geosite-cn", "geoip-cn"], "outbound": "direct" }));
    }

    let mut rule_sets: Vec<Value> = Vec::new();
    if !preset_ids.is_empty() {
        for id in &preset_ids {
            let url = resolve_preset_list_url(g, id, "singbox");
            rule_sets.push(json!({
                "tag": id,
                "type": "remote",
                "format": "source",
                "url": url,
                "download_detour": "Stealth-Tunnels"
            }));
        }
    }
    if g.sub_routing_profile == "cn_whitelist" {
        rule_sets.push(json!({
            "tag": "geosite-cn",
            "type": "remote",
            "format": "binary",
            "url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs",
            "download_detour": "Stealth-Tunnels"
        }));
        rule_sets.push(json!({
            "tag": "geoip-cn",
            "type": "remote",
            "format": "binary",
            "url": "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs",
            "download_detour": "Stealth-Tunnels"
        }));
    }

    let mut doc = json!({
        "outbounds": all_outbounds,
        "route": {
            "rules": rules,
            "final": "Stealth-Tunnels"
        }
    });
    if !rule_sets.is_empty() {
        doc["route"]["rule_set"] = json!(rule_sets);
    }

    if g.sub_routing_profile == "cn_whitelist" {
        doc["dns"] = json!({
            "servers": [
                { "tag": "dns-remote", "address": "https://cloudflare-dns.com/dns-query", "detour": "Stealth-Tunnels" },
                { "tag": "dns-cn", "address": "https://223.5.5.5/dns-query", "detour": "direct" }
            ],
            "rules": [
                { "rule_set": "geosite-cn", "server": "dns-cn" }
            ],
            "final": "dns-remote"
        });
    }
    doc
}

/// Build Surge (iOS/macOS) subscription profile.
pub fn build_surge_subscription(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
    backup_servers: &[&BackupServerConfig],
) -> String {
    let mut proxy_lines = Vec::new();
    let mut primary_names = Vec::new();
    let mut backup_names = Vec::new();

    for (c, en) in items {
        let suffix = match en {
            Some(node) if !node.country_code.is_empty() => {
                format!(" [{}]", node.country_code.to_uppercase())
            }
            _ => String::new(),
        };
        if !g.public_host.trim().is_empty() && c.enable_hysteria && g.hysteria_enabled && !c.hysteria_password.is_empty() {
            let pname = format!("{}-Hysteria2{}", c.name, suffix);
            primary_names.push(pname.clone());
            let auth = if !c.hysteria_username.is_empty() {
                format!("{}:{}", c.hysteria_username, c.hysteria_password)
            } else {
                c.hysteria_password.clone()
            };
            let mut line = format!(
                "{} = hysteria2, {}, {}, password={}, sni={}, download-bandwidth=100",
                pname, g.public_host, g.hysteria_port, auth, g.public_host
            );
            if !g.hysteria_obfs_password.is_empty() {
                line.push_str(&format!(
                    ", obfs=salamander, obfs-password={}",
                    g.hysteria_obfs_password
                ));
            }
            proxy_lines.push(line);
        }
    }

    for bs in sort_backup_servers(backup_servers) {
        let btype = if bs.provider_type.trim().is_empty() {
            "cloudflare_ws"
        } else {
            bs.provider_type.trim()
        };
        let baddr = bs.address.trim();
        let buuid = bs.uuid_secret.trim();
        if btype != "trojan_ws" || baddr.is_empty() || buuid.is_empty() {
            continue;
        }
        let bport = if bs.port == 0 { 443 } else { bs.port };
        let bhost = bs.host.trim();
        let bpath = if bs.path.trim().is_empty() {
            "/?ed=2048"
        } else {
            bs.path.trim()
        };
        let bname = backup_server_label(bs);
        backup_names.push(bname.clone());
        let mut parts = vec![
            format!("{} = trojan, {}, {}, password={}", bname, baddr, bport, buuid),
            "ws=true".to_string(),
            format!("ws-path={}", bpath),
        ];
        if !bhost.is_empty() {
            parts.push(format!("sni={}", bhost));
            parts.push(format!("ws-headers=Host:{}", bhost));
        }
        proxy_lines.push(parts.join(", "));
    }

    let mut all_names = primary_names.clone();
    all_names.extend(backup_names.iter().cloned());

    let mut lines = vec!["[Proxy]".to_string()];
    lines.extend(proxy_lines);
    lines.push(String::new());
    lines.push("[Proxy Group]".to_string());

    let mut sel = Vec::new();
    if !all_names.is_empty() {
        sel.push("Auto-Failover".to_string());
    }
    if !primary_names.is_empty() {
        sel.push("Auto-Fastest".to_string());
    }
    if !backup_names.is_empty() {
        sel.push("Emergency-Backup".to_string());
    }
    sel.extend(all_names.clone());
    sel.push("DIRECT".to_string());
    lines.push(format!("Stealth-Tunnels = select, {}", sel.join(", ")));

    if !all_names.is_empty() {
        lines.push(format!(
            "Auto-Failover = fallback, {}, url=http://www.gstatic.com/generate_204, interval=180",
            all_names.join(", ")
        ));
    }
    if !primary_names.is_empty() {
        lines.push(format!(
            "Auto-Fastest = url-test, {}, url=http://www.gstatic.com/generate_204, interval=180, tolerance=50",
            primary_names.join(", ")
        ));
    }
    if !backup_names.is_empty() {
        lines.push(format!(
            "Emergency-Backup = fallback, {}, url=http://www.gstatic.com/generate_204, interval=180",
            backup_names.join(", ")
        ));
    }
    lines.push(String::new());
    lines.push("[Rule]".to_string());
    if g.sub_block_quic {
        lines.push("AND,((PROTOCOL,UDP),(DEST-PORT,443)),REJECT".to_string());
    }
    if g.sub_routing_profile == "cn_whitelist" {
        lines.push("GEOIP,LAN,DIRECT".to_string());
        lines.push("GEOIP,CN,DIRECT".to_string());
    }
    lines.push("FINAL,Stealth-Tunnels".to_string());
    lines.join("\n") + "\n"
}

/// Build Quantumult X (iOS/macOS) [server_local] subscription lines.
pub fn build_qx_subscription(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
    backup_servers: &[&BackupServerConfig],
) -> String {
    let sid = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("");
    let mut lines = Vec::new();
    let has_pub_host = !g.public_host.trim().is_empty();

    for (c, en) in items {
        let suffix = match en {
            Some(node) if !node.country_code.is_empty() => {
                format!(" [{}]", node.country_code.to_uppercase())
            }
            _ => String::new(),
        };
        if has_pub_host && c.enable_vless && g.xray_enabled && !c.vless_uuid.is_empty() {
            let tag = format!("{}-VLESS{}", c.name, suffix);
            lines.push(format!(
                "vless={}, method=none, password={}, obfs=over-tls, obfs-host={}, reality-base64-pubkey={}, reality-hex-shortid={}, vless-flow=xtls-rprx-vision, udp-relay=true, tag={}",
                format_host_port(&g.public_host, g.xray_port), c.vless_uuid, g.xray_reality_sni, g.xray_reality_public_key, sid, tag
            ));
            if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
                let fb_tag = format!("{}-VLESS-{}{}", c.name, g.xray_fallback_port, suffix);
                lines.push(format!(
                    "vless={}, method=none, password={}, obfs=over-tls, obfs-host={}, reality-base64-pubkey={}, reality-hex-shortid={}, vless-flow=xtls-rprx-vision, udp-relay=true, tag={}",
                    format_host_port(&g.public_host, g.xray_fallback_port), c.vless_uuid, g.xray_reality_sni, g.xray_reality_public_key, sid, fb_tag
                ));
            }
        }
        if has_pub_host && c.enable_hysteria && g.hysteria_enabled && !c.hysteria_password.is_empty() {
            let tag = format!("{}-Hysteria2{}", c.name, suffix);
            let auth = if !c.hysteria_username.is_empty() {
                format!("{}:{}", c.hysteria_username, c.hysteria_password)
            } else {
                c.hysteria_password.clone()
            };
            let mut line = format!(
                "hysteria2={}, password={}, obfs-host={}, udp-relay=true",
                format_host_port(&g.public_host, g.hysteria_port), auth, g.public_host
            );
            if !g.hysteria_obfs_password.is_empty() {
                line.push_str(&format!(
                    ", obfs=salamander, obfs-password={}",
                    g.hysteria_obfs_password
                ));
            }
            line.push_str(&format!(", tag={}", tag));
            lines.push(line);
        }
    }

    for bs in sort_backup_servers(backup_servers) {
        let btype = if bs.provider_type.trim().is_empty() {
            "cloudflare_ws"
        } else {
            bs.provider_type.trim()
        };
        let baddr = bs.address.trim();
        let buuid = bs.uuid_secret.trim();
        if btype == "custom_uri" || btype == "cloudflare_grpc" || baddr.is_empty() || buuid.is_empty() {
            continue;
        }
        let bport = if bs.port == 0 { 443 } else { bs.port };
        let bhost = if bs.host.trim().is_empty() {
            baddr
        } else {
            bs.host.trim()
        };
        let bpath = if bs.path.trim().is_empty() {
            "/?ed=2048"
        } else {
            bs.path.trim()
        };
        let btag = backup_server_label(bs);
        let bhost_port = format_host_port(baddr, bport);
        let obfs = if bs.tls { "wss" } else { "ws" };
        let tls_verify = if bs.tls { ", tls-verification=true" } else { "" };
        if btype == "trojan_ws" {
            lines.push(format!(
                "trojan={}, password={}, obfs={}, obfs-host={}, obfs-uri={}{}, udp-relay=true, tag={}",
                bhost_port, buuid, obfs, bhost, bpath, tls_verify, btag
            ));
        } else {
            lines.push(format!(
                "vless={}, method=none, password={}, obfs={}, obfs-host={}, obfs-uri={}{}, udp-relay=true, tag={}",
                bhost_port, buuid, obfs, bhost, bpath, tls_verify, btag
            ));
        }
    }

    if lines.is_empty() {
        String::new()
    } else {
        lines.join("\n") + "\n"
    }
}

/// Build Loon (iOS/macOS) [Proxy] subscription lines.
pub fn build_loon_subscription(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
    backup_servers: &[&BackupServerConfig],
) -> String {
    let sid = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("");
    let mut lines = Vec::new();

    let has_pub_host = !g.public_host.trim().is_empty();
    for (c, en) in items {
        let suffix = match en {
            Some(node) if !node.country_code.is_empty() => {
                format!(" [{}]", node.country_code.to_uppercase())
            }
            _ => String::new(),
        };
        if has_pub_host && c.enable_vless && g.xray_enabled && !c.vless_uuid.is_empty() {
            let tag = format!("{}-VLESS{}", c.name, suffix);
            lines.push(format!(
                "{} = VLESS, {}, {}, \"{}\", transport=tcp, over-tls=true, sni={}, public-key=\"{}\", short-id=\"{}\", flow=xtls-rprx-vision, udp=true",
                tag, g.public_host, g.xray_port, c.vless_uuid, g.xray_reality_sni, g.xray_reality_public_key, sid
            ));
            if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
                let fb_tag = format!("{}-VLESS-{}{}", c.name, g.xray_fallback_port, suffix);
                lines.push(format!(
                    "{} = VLESS, {}, {}, \"{}\", transport=tcp, over-tls=true, sni={}, public-key=\"{}\", short-id=\"{}\", flow=xtls-rprx-vision, udp=true",
                    fb_tag, g.public_host, g.xray_fallback_port, c.vless_uuid, g.xray_reality_sni, g.xray_reality_public_key, sid
                ));
            }
        }
        if has_pub_host && c.enable_hysteria && g.hysteria_enabled && !c.hysteria_password.is_empty() {
            let tag = format!("{}-Hysteria2{}", c.name, suffix);
            let auth = if !c.hysteria_username.is_empty() {
                format!("{}:{}", c.hysteria_username, c.hysteria_password)
            } else {
                c.hysteria_password.clone()
            };
            let mut line = format!(
                "{} = Hysteria2, {}, {}, \"{}\", sni={}, udp=true",
                tag, g.public_host, g.hysteria_port, auth, g.public_host
            );
            if !g.hysteria_obfs_password.is_empty() {
                line.push_str(&format!(
                    ", salamander-password=\"{}\"",
                    g.hysteria_obfs_password
                ));
            }
            lines.push(line);
        }
    }

    for bs in sort_backup_servers(backup_servers) {
        let btype = if bs.provider_type.trim().is_empty() {
            "cloudflare_ws"
        } else {
            bs.provider_type.trim()
        };
        let baddr = bs.address.trim();
        let buuid = bs.uuid_secret.trim();
        if btype == "custom_uri" || baddr.is_empty() || buuid.is_empty() {
            continue;
        }
        let bport = if bs.port == 0 { 443 } else { bs.port };
        let bhost = if bs.host.trim().is_empty() {
            baddr
        } else {
            bs.host.trim()
        };
        let bpath = if bs.path.trim().is_empty() {
            "/?ed=2048"
        } else {
            bs.path.trim()
        };
        let btag = backup_server_label(bs);
        let tls_s = if bs.tls { "true" } else { "false" };
        if btype == "cloudflare_grpc" {
            let svc = bpath.trim_start_matches('/');
            let svc = if svc.is_empty() { "grpc" } else { svc };
            lines.push(format!(
                "{} = VLESS, {}, {}, \"{}\", transport=grpc, grpc-service-name=\"{}\", over-tls={}, sni={}, udp=true",
                btag, baddr, bport, buuid, svc, tls_s, bhost
            ));
        } else if btype == "trojan_ws" {
            lines.push(format!(
                "{} = Trojan, {}, {}, \"{}\", transport=ws, path=\"{}\", host=\"{}\", over-tls={}, sni={}, udp=true",
                btag, baddr, bport, buuid, bpath, bhost, tls_s, bhost
            ));
        } else {
            lines.push(format!(
                "{} = VLESS, {}, {}, \"{}\", transport=ws, path=\"{}\", host=\"{}\", over-tls={}, sni={}, udp=true",
                btag, baddr, bport, buuid, bpath, bhost, tls_s, bhost
            ));
        }
    }

    if lines.is_empty() {
        String::new()
    } else {
        lines.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exporter_quotes_clash_ipv6_singbox_backups_and_grpc_default() {
        let g = GeneralConfig {
            public_host: "2001:db8::1".into(),
            xray_enabled: true,
            hysteria_enabled: true,
            hysteria_port_hopping: "20000-20010,30000-30010".into(),
            ..Default::default()
        };
        let c = ClientConfig {
            name: "alice".into(),
            enable_vless: true,
            vless_uuid: "11111111-1111-1111-1111-111111111111".into(),
            enable_hysteria: true,
            hysteria_password: "pw".into(),
            ..Default::default()
        };
        let bs = BackupServerConfig {
            enabled: true,
            name: "CF".into(),
            provider_type: "cloudflare_grpc".into(),
            address: "cf.example.com".into(),
            uuid_secret: "22222222-2222-2222-2222-222222222222".into(),
            ..Default::default()
        };

        let clash = build_clash_yaml(&g, &[(&c, None)], &[&bs]);
        assert!(clash.contains("server: \"2001:db8::1\""));
        assert!(clash.contains("grpc-service-name: \"grpc\""));

        let sb = build_singbox_subscription(&g, &[(&c, None)], &[&bs]);
        let obs = sb["outbounds"].as_array().unwrap();
        let hy = obs.iter().find(|o| o["type"] == "hysteria2").unwrap();
        assert!(hy.get("server_port").is_none());
        assert_eq!(hy["server_ports"], json!(["20000:20010", "30000:30010"]));
        let failover = obs.iter().find(|o| o["tag"] == "Auto-Failover").unwrap();
        assert!(failover["outbounds"].to_string().contains("CF"));
    }
}
