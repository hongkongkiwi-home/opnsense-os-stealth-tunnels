use crate::config::{ClientConfig, ExitNodeConfig, GeneralConfig};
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
    pub hysteria2_uri: Option<String>,
    pub awg_conf: Option<String>,
    pub amnezia_vpn_uri: Option<String>,
    pub subscription_base64: String,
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
    let dns_val = if g.awg_exit_bridge_enabled && !c.exit_node.is_empty() {
        g.awg_subnet.split('/').next().unwrap_or("10.66.66.1")
    } else {
        g.awg_dns.as_str()
    };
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
    let expected_len = u32::from_be_bytes([qbuf[0], qbuf[1], qbuf[2], qbuf[3]]) as usize;
    let mut decoder = ZlibDecoder::new(&qbuf[4..]);
    let mut raw = Vec::new();
    decoder
        .read_to_end(&mut raw)
        .map_err(|e| format!("zlib inflate: {}", e))?;
    if raw.len() != expected_len {
        return Err(format!("length mismatch: {} != {}", raw.len(), expected_len));
    }
    serde_json::from_slice(&raw).map_err(|e| format!("json decode: {}", e))
}

pub fn build_amnezia_awg_uri(g: &GeneralConfig, c: &ClientConfig, suffix: &str) -> Option<String> {
    let conf = build_awg_conf(g, c)?;
    let dns: Vec<&str> = g.awg_dns.split(',').map(|s| s.trim()).collect();
    let dns1 = dns.first().copied().unwrap_or("1.1.1.1");
    let dns2 = dns.get(1).copied().unwrap_or("8.8.8.8");
    let client_ip = c.awg_address.split('/').next().unwrap_or(&c.awg_address);

    let last_config = json!({
        "H1": g.awg_h1, "H2": g.awg_h2, "H3": g.awg_h3, "H4": g.awg_h4,
        "Jc": g.awg_jc.to_string(), "Jmax": g.awg_jmax.to_string(), "Jmin": g.awg_jmin.to_string(),
        "S1": g.awg_s1.to_string(), "S2": g.awg_s2.to_string(),
        "allowed_ips": ["0.0.0.0/0", "::/0"],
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

pub fn export_client_bundle(
    g: &GeneralConfig,
    c: &ClientConfig,
    exit_node: Option<&ExitNodeConfig>,
) -> ExportBundle {
    let suffix = match exit_node {
        Some(en) if !en.country_code.is_empty() => format!("-[{}]", en.country_code.to_uppercase()),
        _ => String::new(),
    };
    let vless_uri = build_vless_uri(g, c, &suffix);
    let hysteria2_uri = build_hysteria2_uri(g, c, &suffix);
    let awg_conf = build_awg_conf(g, c);
    let amnezia_vpn_uri = build_amnezia_awg_uri(g, c, &suffix);

    let mut sub_lines = Vec::new();
    if let Some(ref u) = vless_uri {
        sub_lines.push(u.as_str());
    }
    if let Some(ref u) = hysteria2_uri {
        sub_lines.push(u.as_str());
    }
    let subscription_base64 = B64.encode(sub_lines.join("\n"));

    ExportBundle {
        vless_uri,
        hysteria2_uri,
        awg_conf,
        amnezia_vpn_uri,
        subscription_base64,
    }
}

pub fn build_clash_yaml(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
) -> String {
    let sid = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("");

    let mport = g.hysteria_port_hopping.trim();
    let mut proxies = Vec::new();
    let mut names = Vec::new();

    for (c, en) in items {
        let suffix = match en {
            Some(node) if !node.country_code.is_empty() => {
                format!(" [{}]", node.country_code.to_uppercase())
            }
            _ => String::new(),
        };
        if c.enable_vless && g.xray_enabled && !c.vless_uuid.is_empty() {
            let pname = format!("{}-VLESS{}", c.name, suffix);
            names.push(pname.clone());
            proxies.push(format!(
                "  - name: {}\n    type: vless\n    server: {}\n    port: {}\n    uuid: {}\n    network: tcp\n    tls: true\n    udp: true\n    flow: xtls-rprx-vision\n    servername: {}\n    client-fingerprint: {}\n    reality-opts:\n      public-key: {}\n      short-id: {}",
                serde_json::to_string(&pname).unwrap(),
                g.public_host,
                g.xray_port,
                c.vless_uuid,
                g.xray_reality_sni,
                g.xray_fingerprint,
                g.xray_reality_public_key,
                serde_json::to_string(sid).unwrap()
            ));
            if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
                let fb_name = format!("{}-VLESS-{}{}", c.name, g.xray_fallback_port, suffix);
                names.push(fb_name.clone());
                proxies.push(format!(
                    "  - name: {}\n    type: vless\n    server: {}\n    port: {}\n    uuid: {}\n    network: tcp\n    tls: true\n    udp: true\n    flow: xtls-rprx-vision\n    servername: {}\n    client-fingerprint: {}\n    reality-opts:\n      public-key: {}\n      short-id: {}",
                    serde_json::to_string(&fb_name).unwrap(),
                    g.public_host,
                    g.xray_fallback_port,
                    c.vless_uuid,
                    g.xray_reality_sni,
                    g.xray_fingerprint,
                    g.xray_reality_public_key,
                    serde_json::to_string(sid).unwrap()
                ));
            }
        }
        if c.enable_hysteria && g.hysteria_enabled && !c.hysteria_password.is_empty() {
            let pname = format!("{}-Hysteria2{}", c.name, suffix);
            names.push(pname.clone());
            let auth = if !c.hysteria_username.is_empty() {
                format!("{}:{}", c.hysteria_username, c.hysteria_password)
            } else {
                c.hysteria_password.clone()
            };
            let mut block = format!(
                "  - name: {}\n    type: hysteria2\n    server: {}\n    port: {}\n    password: {}\n    sni: {}",
                serde_json::to_string(&pname).unwrap(),
                g.public_host,
                g.hysteria_port,
                serde_json::to_string(&auth).unwrap(),
                g.public_host
            );
            if !mport.is_empty() {
                block.push_str(&format!("\n    ports: {}", serde_json::to_string(mport).unwrap()));
            }
            if !g.hysteria_obfs_password.is_empty() {
                block.push_str(&format!(
                    "\n    obfs: salamander\n    obfs-password: {}",
                    serde_json::to_string(&g.hysteria_obfs_password).unwrap()
                ));
            }
            proxies.push(block);
        }
    }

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
    out.push_str("\nproxy-groups:\n  - name: \"SelfService-VPN\"\n    type: select\n    proxies:\n");
    if !names.is_empty() {
        out.push_str("      - \"Auto-Failover\"\n      - \"Auto-Fastest\"\n");
    }
    for n in &names {
        out.push_str(&format!("      - {}\n", serde_json::to_string(n).unwrap()));
    }
    out.push_str("      - DIRECT\n");
    if !names.is_empty() {
        out.push_str("  - name: \"Auto-Failover\"\n    type: fallback\n    url: 'https://www.gstatic.com/generate_204'\n    interval: 120\n    proxies:\n");
        for n in &names {
            out.push_str(&format!("      - {}\n", serde_json::to_string(n).unwrap()));
        }
        out.push_str("  - name: \"Auto-Fastest\"\n    type: url-test\n    url: 'https://www.gstatic.com/generate_204'\n    interval: 180\n    tolerance: 50\n    proxies:\n");
        for n in &names {
            out.push_str(&format!("      - {}\n", serde_json::to_string(n).unwrap()));
        }
    }
    out.push_str("\nrules:\n");
    if g.sub_block_quic {
        out.push_str("  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT\n");
    }
    if g.sub_routing_profile == "cn_whitelist" {
        out.push_str("  - GEOIP,PRIVATE,DIRECT,no-resolve\n  - GEOSITE,CN,DIRECT\n  - GEOIP,CN,DIRECT,no-resolve\n");
    }
    out.push_str("  - MATCH,SelfService-VPN\n");
    out
}

/// Build Sing-Box 1.10+ JSON outbound subscription profile for a list of clients.
pub fn build_singbox_subscription(
    g: &GeneralConfig,
    items: &[(&ClientConfig, Option<&ExitNodeConfig>)],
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

    for (c, en) in items {
        let suffix = match en {
            Some(node) if !node.country_code.is_empty() => {
                format!(" [{}]", node.country_code.to_uppercase())
            }
            _ => String::new(),
        };
        if c.enable_vless && g.xray_enabled && !c.vless_uuid.is_empty() {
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
        if c.enable_hysteria && g.hysteria_enabled && !c.hysteria_password.is_empty() {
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
                "server_port": g.hysteria_port,
                "password": password,
                "tls": {
                    "enabled": true,
                    "server_name": g.public_host
                }
            });
            if !mport.is_empty() {
                ob["server_ports"] = json!([mport.replace('-', ":")]);
                ob["hop_interval"] = json!("30s");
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

    let mut selector_outbounds: Vec<String> = Vec::new();
    if !tags.is_empty() {
        selector_outbounds.push("Auto-Failover".into());
    }
    selector_outbounds.extend(tags.clone());
    selector_outbounds.push("direct".into());

    let mut all_outbounds = vec![json!({
        "type": "selector",
        "tag": "SelfService-VPN",
        "outbounds": selector_outbounds
    })];
    if !tags.is_empty() {
        all_outbounds.push(json!({
            "type": "urltest",
            "tag": "Auto-Failover",
            "outbounds": tags,
            "url": "https://www.gstatic.com/generate_204",
            "interval": "2m",
            "tolerance": 50
        }));
    }
    all_outbounds.extend(outbounds);
    all_outbounds.push(json!({ "type": "direct", "tag": "direct" }));
    all_outbounds.push(json!({ "type": "block", "tag": "block" }));

    let mut rules: Vec<Value> = Vec::new();
    if g.sub_block_quic {
        rules.push(json!({ "protocol": "quic", "outbound": "block" }));
    }
    rules.push(json!({ "ip_is_private": true, "outbound": "direct" }));
    if g.sub_routing_profile == "cn_whitelist" {
        rules.push(json!({ "rule_set": ["geosite-cn", "geoip-cn"], "outbound": "direct" }));
    }

    let mut doc = json!({
        "outbounds": all_outbounds,
        "route": {
            "rules": rules,
            "final": "SelfService-VPN"
        }
    });

    if g.sub_routing_profile == "cn_whitelist" {
        doc["dns"] = json!({
            "servers": [
                { "tag": "dns-remote", "address": "https://cloudflare-dns.com/dns-query", "detour": "SelfService-VPN" },
                { "tag": "dns-cn", "address": "https://223.5.5.5/dns-query", "detour": "direct" }
            ],
            "rules": [
                { "rule_set": "geosite-cn", "server": "dns-cn" }
            ],
            "final": "dns-remote"
        });
        doc["route"]["rule_set"] = json!([
            {
                "tag": "geosite-cn",
                "type": "remote",
                "format": "binary",
                "url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs",
                "download_detour": "SelfService-VPN"
            },
            {
                "tag": "geoip-cn",
                "type": "remote",
                "format": "binary",
                "url": "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs",
                "download_detour": "SelfService-VPN"
            }
        ]);
    }
    doc
}
