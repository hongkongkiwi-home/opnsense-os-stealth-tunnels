use crate::config::{ExitNodeConfig, PluginConfig};
use crate::exitnode::{outbound_tag, resolve_for_client, ExitNodeHealth};
use crate::usage::{client_block_reason_for_cfg, ClientUsage};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Format host:port, bracketing raw IPv6 literals per RFC 3986.
pub fn format_host_port(host: &str, port: u16) -> String {
    let h = host.trim();
    if h.contains(':') && !h.starts_with('[') {
        format!("[{}]:{}", h, port)
    } else {
        format!("{}:{}", h, port)
    }
}

fn xray_freedom_domain_strategy(mode: &str) -> &'static str {
    match mode {
        "ipv4_only" => "UseIPv4",
        "prefer_ipv4" => "UseIPv4v6",
        "prefer_ipv6" => "UseIPv6v4",
        _ => "AsIs",
    }
}

fn hysteria_direct_mode(mode: &str) -> &'static str {
    match mode {
        "ipv4_only" => "4",
        "prefer_ipv4" => "46",
        "prefer_ipv6" => "64",
        _ => "auto",
    }
}

/// Render Xray JSON config with VLESS+Reality inbound, optional AWG transparent bridge inbound,
/// upstream residential Exit Node outbounds, and per-client routing rules.
/// Automatically excludes disabled, expired, and over-quota clients.
pub fn render_xray_config(
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> Value {
    let g = &cfg.general;
    let mut vless_clients = Vec::new();
    let mut routing_rules = Vec::new();

    // Inbound Authorized Residential Mesh Peers -> strict anti-loop rule pinning to "direct"
    // Only rendered when mesh_enabled == true so turning Mesh OFF immediately closes exposure.
    let mut mesh_emails: Vec<String> = Vec::new();
    if g.mesh_enabled {
        for peer in cfg.mesh_peers.values() {
            if !peer.enabled || peer.vless_uuid.trim().is_empty() || peer.peer_id.trim().is_empty() {
                continue;
            }
            let email = format!("mesh:{}", peer.peer_id.trim());
            vless_clients.push(json!({
                "id": peer.vless_uuid.trim(),
                "flow": "xtls-rprx-vision",
                "email": email
            }));
            mesh_emails.push(email);
        }
    }

    let mut vless_tags = vec!["vless-reality"];
    if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
        vless_tags.push("vless-reality-fb");
    }
    if g.ipv6_enabled {
        vless_tags.push("vless-reality-v6");
        if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
            vless_tags.push("vless-reality-fb-v6");
        }
    }
    if g.xray_xhttp_enabled {
        vless_tags.push("vless-reality-xhttp");
    }

    // Top-priority Anti-Loop Rule: inbound mesh peer traffic ALWAYS exits directly via WAN, never into another exit node
    if !mesh_emails.is_empty() {
        routing_rules.push(json!({
            "type": "field",
            "inboundTag": vless_tags,
            "user": mesh_emails,
            "outboundTag": "direct"
        }));
    }

    // Anti-lockout rule: loopback, LAN, and link-local destinations always bypass external/WARP exit nodes
    routing_rules.push(json!({
        "type": "field",
        "ip": [
            "127.0.0.0/8",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "::1/128",
            "fc00::/7",
            "fe80::/10"
        ],
        "outboundTag": "direct"
    }));

    let mut xhttp_clients: Vec<Value> = Vec::new();
    for client in cfg.clients.values() {
        if client_block_reason_for_cfg(cfg, client, usage, now_secs).is_some() {
            continue;
        }
        let route = resolve_for_client(
            client,
            &cfg.exit_nodes,
            health,
            &g.exit_failover_policy,
        );

        if client.enable_vless && !client.vless_uuid.is_empty() {
            let email = format!("client:{}", client.name);
            vless_clients.push(json!({
                "id": client.vless_uuid,
                "flow": "xtls-rprx-vision",
                "email": email
            }));
            xhttp_clients.push(json!({
                "id": client.vless_uuid,
                "email": email
            }));
            if route.outbound_tag != "direct" {
                let active_node = route
                    .active_exit_uuid
                    .as_ref()
                    .and_then(|u| cfg.exit_nodes.get(u));
                let active_family = active_node
                    .map(|n| n.ip_family.as_str())
                    .unwrap_or("dual_stack");
                let active_udp = active_node.map(|n| n.udp_enabled).unwrap_or(true);
                if route.outbound_tag != "block" && !active_udp {
                    routing_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "network": "udp",
                        "outboundTag": "block"
                    }));
                }
                if route.outbound_tag != "block" && active_family == "ipv4_only" {
                    routing_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["0.0.0.0/0"],
                        "outboundTag": route.outbound_tag
                    }));
                    // Reject IPv6 for IPv4-only exit nodes so clients immediately fall back to IPv4 via Happy Eyeballs
                    routing_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["::/0"],
                        "outboundTag": "block"
                    }));
                } else if route.outbound_tag != "block" && active_family == "ipv6_only" {
                    routing_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["::/0"],
                        "outboundTag": route.outbound_tag
                    }));
                    // Reject IPv4 for IPv6-only exit nodes so traffic does not leak via direct WAN
                    routing_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["0.0.0.0/0"],
                        "outboundTag": "block"
                    }));
                } else {
                    routing_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "outboundTag": route.outbound_tag
                    }));
                }
            }
        }

        if g.awg_exit_bridge_enabled && client.enable_awg && !client.awg_address.is_empty()
            && route.outbound_tag != "direct"
        {
            let ip = client.awg_address.split('/').next().unwrap_or(&client.awg_address);
            routing_rules.push(json!({
                "type": "field",
                "inboundTag": ["awg-bridge"],
                "source": [format!("{}/32", ip)],
                "outboundTag": route.outbound_tag
            }));
            if g.ipv6_enabled && !client.awg_address_v6.is_empty() {
                let ip6 = client.awg_address_v6.split('/').next().unwrap_or(&client.awg_address_v6);
                routing_rules.push(json!({
                    "type": "field",
                    "inboundTag": ["awg-bridge-v6"],
                    "source": [format!("{}/128", ip6)],
                    "outboundTag": route.outbound_tag
                }));
            }
        }
    }

    let short_ids: Vec<String> = g
        .xray_reality_short_ids
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let reality_stream = json!({
        "network": "tcp",
        "security": "reality",
        "realitySettings": {
            "show": false,
            "dest": g.xray_reality_dest,
            "xver": 0,
            "serverNames": [g.xray_reality_sni],
            "privateKey": g.xray_reality_private_key,
            "shortIds": short_ids
        }
    });

    let mut inbounds = vec![
        json!({
            "tag": "api",
            "listen": "127.0.0.1",
            "port": g.xray_api_port,
            "protocol": "dokodemo-door",
            "settings": { "address": "127.0.0.1" }
        }),
        // Always bind IPv4 explicitly (safe on FreeBSD where net.inet6.ip6.v6only=1 or IPv6 is unconfigured)
        json!({
            "tag": "vless-reality",
            "listen": "0.0.0.0",
            "port": g.xray_port,
            "protocol": "vless",
            "settings": {
                "clients": vless_clients,
                "decryption": "none"
            },
            "streamSettings": reality_stream,
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"]
            }
        }),
    ];

    if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
        inbounds.push(json!({
            "tag": "vless-reality-fb",
            "listen": "0.0.0.0",
            "port": g.xray_fallback_port,
            "protocol": "vless",
            "settings": {
                "clients": vless_clients,
                "decryption": "none"
            },
            "streamSettings": reality_stream,
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"]
            }
        }));
    }

    if g.ipv6_enabled {
        inbounds.push(json!({
            "tag": "vless-reality-v6",
            "listen": "::",
            "port": g.xray_port,
            "protocol": "vless",
            "settings": {
                "clients": vless_clients,
                "decryption": "none"
            },
            "streamSettings": reality_stream,
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"]
            }
        }));
        if g.xray_fallback_port > 0 && g.xray_fallback_port != g.xray_port {
            inbounds.push(json!({
                "tag": "vless-reality-fb-v6",
                "listen": "::",
                "port": g.xray_fallback_port,
                "protocol": "vless",
                "settings": {
                    "clients": vless_clients,
                    "decryption": "none"
                },
                "streamSettings": reality_stream,
                "sniffing": {
                    "enabled": true,
                    "destOverride": ["http", "tls", "quic"]
                }
            }));
        }
    }

    if g.xray_xhttp_enabled {
        let mut xhttp_port = g.xray_port.saturating_add(1000);
        if xhttp_port == g.xray_port || xhttp_port == g.xray_fallback_port || xhttp_port == g.xray_api_port {
            xhttp_port = 8444;
        }
        let xhttp_path = if g.xray_xhttp_path.trim().is_empty() {
            "/xhttp"
        } else {
            g.xray_xhttp_path.trim()
        };
        inbounds.push(json!({
            "tag": "vless-reality-xhttp",
            "listen": "0.0.0.0",
            "port": xhttp_port,
            "protocol": "vless",
            "settings": {
                "clients": xhttp_clients,
                "decryption": "none"
            },
            "streamSettings": {
                "network": "xhttp",
                "security": "reality",
                "xhttpSettings": {
                    "path": xhttp_path
                },
                "realitySettings": {
                    "show": false,
                    "dest": g.xray_reality_dest,
                    "xver": 0,
                    "serverNames": [g.xray_reality_sni],
                    "privateKey": g.xray_reality_private_key,
                    "shortIds": short_ids
                }
            },
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"]
            }
        }));
    }

    if g.awg_exit_bridge_enabled {
        inbounds.push(json!({
            "tag": "awg-bridge",
            "listen": "127.0.0.1",
            "port": g.awg_exit_tproxy_port,
            "protocol": "dokodemo-door",
            "settings": {
                "network": "tcp,udp",
                "followRedirect": true
            },
            "streamSettings": {
                "sockopt": { "tproxy": "redirect" }
            },
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"]
            }
        }));
        if g.ipv6_enabled {
            inbounds.push(json!({
                "tag": "awg-bridge-v6",
                "listen": "::1",
                "port": g.awg_exit_tproxy_port,
                "protocol": "dokodemo-door",
                "settings": {
                    "network": "tcp,udp",
                    "followRedirect": true
                },
                "streamSettings": {
                    "sockopt": { "tproxy": "redirect" }
                },
                "sniffing": {
                    "enabled": true,
                    "destOverride": ["http", "tls", "quic"]
                }
            }));
        }
    }

    let mut outbounds = vec![
        json!({
            "tag": "direct",
            "protocol": "freedom",
            "settings": {
                "domainStrategy": xray_freedom_domain_strategy(&g.ipv6_egress_mode)
            }
        }),
        json!({ "tag": "block", "protocol": "blackhole" }),
    ];

    for node in cfg.exit_nodes.values() {
        if !node.enabled || node.host.is_empty() {
            continue;
        }
        outbounds.push(render_xray_exit_outbound(node, health.get(&node.uuid)));
    }

    // Loopback SOCKS5 bridges so Hysteria2 can route clients through Xray-only exit nodes
    // (vless_reality mesh peers and Cloudflare WARP WireGuard outbounds).
    if g.hysteria_enabled {
        for (tag, port, ob_tag) in hy2_xray_bridge_entries(cfg) {
            inbounds.push(json!({
                "tag": tag,
                "listen": "127.0.0.1",
                "port": port,
                "protocol": "socks",
                "settings": { "auth": "noauth", "udp": true }
            }));
            routing_rules.insert(
                0,
                json!({
                    "type": "field",
                    "inboundTag": [tag],
                    "outboundTag": ob_tag
                }),
            );
        }
    }

    routing_rules.insert(
        0,
        json!({
            "type": "field",
            "inboundTag": ["api"],
            "outboundTag": "api"
        }),
    );

    json!({
        "log": { "loglevel": "warning" },
        "stats": {},
        "api": {
            "tag": "api",
            "services": ["StatsService", "HandlerService"]
        },
        "policy": {
            "levels": {
                "0": {
                    "connIdle": 120,
                    "uplinkOnly": 2,
                    "downlinkOnly": 5,
                    "statsUserUplink": true,
                    "statsUserDownlink": true
                }
            },
            "system": {
                "statsInboundUplink": true,
                "statsInboundDownlink": true
            }
        },
        "inbounds": inbounds,
        "outbounds": outbounds,
        "routing": {
            "domainStrategy": "AsIs",
            "rules": routing_rules
        }
    })
}

/// Deterministic loopback SOCKS5 bridge entries for exit nodes that Hysteria2 cannot speak directly
/// (`vless_reality` mesh peers and `warp` WireGuard outbounds).
pub fn hy2_xray_bridge_entries(cfg: &PluginConfig) -> Vec<(String, u16, String)> {
    let mut entries = Vec::new();
    let mut idx: u16 = 0;
    for node in cfg.exit_nodes.values() {
        if !node.enabled || node.host.is_empty() {
            continue;
        }
        if node.protocol == "vless_reality" || node.protocol == "warp" {
            let tag = format!("hy2-bridge-{}", node.tag);
            let port = 10900u16.saturating_add(idx);
            let ob_tag = outbound_tag(&node.tag);
            entries.push((tag, port, ob_tag));
            idx = idx.saturating_add(1);
        }
    }
    entries
}

fn render_xray_exit_outbound(node: &ExitNodeConfig, health: Option<&ExitNodeHealth>) -> Value {
    let tag = outbound_tag(&node.tag);
    if node.protocol == "warp" {
        let addresses: Vec<String> = node
            .warp_local_address
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let addr_list = if addresses.is_empty() {
            vec!["172.16.0.2/32".to_string()]
        } else {
            addresses
        };
        let mtu = if node.warp_mtu >= 1200 && node.warp_mtu <= 1500 {
            node.warp_mtu
        } else {
            1280
        };
        let mut settings = json!({
            "secretKey": node.warp_private_key,
            "address": addr_list,
            "peers": [{
                "publicKey": node.warp_peer_public_key,
                "endpoint": format_host_port(&node.host, node.port)
            }],
            "mtu": mtu
        });
        let reserved: Vec<u8> = node
            .warp_reserved
            .split(',')
            .filter_map(|s| s.trim().parse::<u8>().ok())
            .collect();
        if reserved.len() == 3 {
            settings["reserved"] = json!(reserved);
        }
        return json!({
            "tag": tag,
            "protocol": "wireguard",
            "settings": settings
        });
    }
    if node.protocol == "vless_reality" {
        let port = if health.map(|h| h.using_fallback_port).unwrap_or(false) && node.vless_fallback_port > 0 {
            node.vless_fallback_port
        } else {
            node.port
        };
        let fp = if node.vless_fingerprint.trim().is_empty() {
            "chrome"
        } else {
            node.vless_fingerprint.trim()
        };
        let sni = if node.vless_reality_sni.trim().is_empty() {
            "www.cloudflare.com"
        } else {
            node.vless_reality_sni.trim()
        };
        return json!({
            "tag": tag,
            "protocol": "vless",
            "settings": {
                "vnext": [{
                    "address": node.host,
                    "port": port,
                    "users": [{
                        "id": node.vless_uuid,
                        "encryption": "none",
                        "flow": "xtls-rprx-vision"
                    }]
                }]
            },
            "streamSettings": {
                "network": "tcp",
                "security": "reality",
                "realitySettings": {
                    "show": false,
                    "fingerprint": fp,
                    "serverName": sni,
                    "publicKey": node.vless_reality_public_key,
                    "shortId": node.vless_reality_short_id,
                    "spiderX": ""
                }
            }
        });
    }
    let mut server = json!({
        "address": node.host,
        "port": node.port
    });
    if !node.username.is_empty() {
        server["users"] = json!([{
            "user": node.username,
            "pass": node.password
        }]);
    }
    let proto = if node.protocol == "http" { "http" } else { "socks" };
    json!({
        "tag": tag,
        "protocol": proto,
        "settings": {
            "servers": [server]
        }
    })
}

fn yaml_quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| format!("\"{}\"", s))
}

/// Render Hysteria2 YAML config with per-client userpass auth, upstream residential Exit Node outbounds,
/// and per-client `auth.id` ACL rules.
pub fn render_hysteria_yaml(
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> String {
    let g = &cfg.general;
    let mut out = String::new();
    out.push_str("# Managed by OPNsense Self-Service VPN\n");
    if g.ipv6_enabled {
        out.push_str(&format!("listen: :{}\n\n", g.hysteria_port));
    } else {
        out.push_str(&format!("listen: 0.0.0.0:{}\n\n", g.hysteria_port));
    }
    out.push_str("tls:\n");
    out.push_str(&format!("  cert: {}\n", yaml_quote(&g.hysteria_cert_path)));
    out.push_str(&format!("  key: {}\n\n", yaml_quote(&g.hysteria_key_path)));

    if !g.hysteria_obfs_password.is_empty() {
        out.push_str("obfs:\n");
        out.push_str("  type: salamander\n");
        out.push_str("  salamander:\n");
        out.push_str(&format!("    password: {}\n\n", yaml_quote(&g.hysteria_obfs_password)));
    }

    if g.hysteria_up_mbps > 0 || g.hysteria_down_mbps > 0 {
        out.push_str("bandwidth:\n");
        if g.hysteria_up_mbps > 0 {
            out.push_str(&format!("  up: {} mbps\n", g.hysteria_up_mbps));
        }
        if g.hysteria_down_mbps > 0 {
            out.push_str(&format!("  down: {} mbps\n", g.hysteria_down_mbps));
        }
        out.push('\n');
    }

    if !g.hysteria_masquerade_url.is_empty() {
        out.push_str("masquerade:\n");
        out.push_str("  type: proxy\n");
        out.push_str("  proxy:\n");
        out.push_str(&format!("    url: {}\n", yaml_quote(&g.hysteria_masquerade_url)));
        out.push_str("    rewriteHost: true\n\n");
    }

    if !g.hysteria_stats_listen.is_empty() {
        out.push_str("trafficStats:\n");
        out.push_str(&format!("  listen: {}\n", yaml_quote(&g.hysteria_stats_listen)));
        if !g.hysteria_stats_secret.is_empty() {
            out.push_str(&format!("  secret: {}\n", yaml_quote(&g.hysteria_stats_secret)));
        }
        out.push('\n');
    }

    // Auth (userpass)
    out.push_str("auth:\n");
    out.push_str("  type: userpass\n");
    out.push_str("  userpass:\n");
    let mut acl_rules = Vec::new();
    let mut has_users = false;

    for client in cfg.clients.values() {
        if client_block_reason_for_cfg(cfg, client, usage, now_secs).is_some()
            || !client.enable_hysteria
            || client.hysteria_username.is_empty()
        {
            continue;
        }
        has_users = true;
        out.push_str(&format!(
            "    {}: {}\n",
            yaml_quote(&client.hysteria_username),
            yaml_quote(&client.hysteria_password)
        ));

        let route = resolve_for_client(
            client,
            &cfg.exit_nodes,
            health,
            &g.exit_failover_policy,
        );
        if route.outbound_tag == "block" {
            let safe_user = client.hysteria_username.replace('\'', "");
            acl_rules.push((
                "reject".to_string(),
                format!("auth.id == '{}'", safe_user),
            ));
        } else if route.outbound_tag != "direct" {
            let active_node = route
                .active_exit_uuid
                .as_ref()
                .and_then(|u| cfg.exit_nodes.get(u));
            let is_xray_only = matches!(
                active_node.map(|n| n.protocol.as_str()),
                Some("vless_reality") | Some("warp")
            );
            // When Xray is enabled, vless_reality/warp nodes are bridged over loopback SOCKS5.
            if !is_xray_only || g.xray_enabled {
                let safe_user = client.hysteria_username.replace('\'', "");
                let active_family = active_node
                    .map(|n| n.ip_family.as_str())
                    .unwrap_or("dual_stack");
                if active_family == "ipv4_only" {
                    acl_rules.push((
                        route.outbound_tag,
                        format!("auth.id == '{}' && dst.ipv4 != ''", safe_user),
                    ));
                    acl_rules.push((
                        "reject".to_string(),
                        format!("auth.id == '{}' && dst.ipv6 != ''", safe_user),
                    ));
                } else if active_family == "ipv6_only" {
                    acl_rules.push((
                        route.outbound_tag,
                        format!("auth.id == '{}' && dst.ipv6 != ''", safe_user),
                    ));
                } else {
                    acl_rules.push((
                        route.outbound_tag,
                        format!("auth.id == '{}'", safe_user),
                    ));
                }
            }
        }
    }
    if !has_users {
        out.push_str("    _disabled_placeholder: \"disabled\"\n");
    }
    out.push('\n');

    // Outbounds
    out.push_str("outbounds:\n");
    out.push_str("  - name: direct\n");
    out.push_str("    type: direct\n");
    out.push_str("    direct:\n");
    out.push_str(&format!("      mode: {}\n", hysteria_direct_mode(&g.ipv6_egress_mode)));
    let bridge_ports: std::collections::BTreeMap<String, u16> = if g.xray_enabled {
        hy2_xray_bridge_entries(cfg)
            .into_iter()
            .map(|(_, port, ob_tag)| (ob_tag, port))
            .collect()
    } else {
        std::collections::BTreeMap::new()
    };
    for node in cfg.exit_nodes.values() {
        if !node.enabled || node.host.is_empty() {
            continue;
        }
        let tag = outbound_tag(&node.tag);
        if node.protocol == "vless_reality" || node.protocol == "warp" {
            if let Some(bport) = bridge_ports.get(&tag) {
                out.push_str(&format!("  - name: {}\n", yaml_quote(&tag)));
                out.push_str("    type: socks5\n");
                out.push_str("    socks5:\n");
                out.push_str(&format!("      addr: {}\n", yaml_quote(&format!("127.0.0.1:{}", bport))));
            }
            continue;
        }
        let hp = format_host_port(&node.host, node.port);
        out.push_str(&format!("  - name: {}\n", yaml_quote(&tag)));
        if node.protocol == "http" {
            out.push_str("    type: http\n");
            out.push_str("    http:\n");
            let url = if !node.username.is_empty() {
                format!("http://{}:{}@{}", node.username, node.password, hp)
            } else {
                format!("http://{}", hp)
            };
            out.push_str(&format!("      url: {}\n", yaml_quote(&url)));
        } else {
            out.push_str("    type: socks5\n");
            out.push_str("    socks5:\n");
            out.push_str(&format!("      addr: {}\n", yaml_quote(&hp)));
            if !node.username.is_empty() {
                out.push_str(&format!("      username: {}\n", yaml_quote(&node.username)));
                out.push_str(&format!("      password: {}\n", yaml_quote(&node.password)));
            }
        }
    }
    out.push('\n');

    if !acl_rules.is_empty() {
        out.push_str("acl:\n");
        out.push_str("  rules:\n");
        for (ob, expr) in acl_rules {
            out.push_str(&format!("    - outbound: {}\n", yaml_quote(&ob)));
            out.push_str(&format!("      match: {}\n", yaml_quote(&expr)));
        }
    }

    out
}

/// Render AmneziaWG server config (`awg0.conf`).
/// Automatically excludes disabled, expired, and over-quota clients.
pub fn render_awg_conf(
    cfg: &PluginConfig,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> String {
    let g = &cfg.general;
    let mut out = String::new();
    out.push_str("# Managed by OPNsense Self-Service VPN\n");
    out.push_str("[Interface]\n");
    out.push_str(&format!("PrivateKey = {}\n", g.awg_private_key));
    if g.ipv6_enabled && !g.awg_subnet_v6.is_empty() {
        out.push_str(&format!("Address = {}, {}\n", g.awg_subnet, g.awg_subnet_v6));
    } else {
        out.push_str(&format!("Address = {}\n", g.awg_subnet));
    }
    out.push_str(&format!("ListenPort = {}\n", g.awg_port));
    out.push_str(&format!("Jc = {}\n", g.awg_jc));
    out.push_str(&format!("Jmin = {}\n", g.awg_jmin));
    out.push_str(&format!("Jmax = {}\n", g.awg_jmax));
    out.push_str(&format!("S1 = {}\n", g.awg_s1));
    out.push_str(&format!("S2 = {}\n", g.awg_s2));
    out.push_str(&format!("H1 = {}\n", g.awg_h1));
    out.push_str(&format!("H2 = {}\n", g.awg_h2));
    out.push_str(&format!("H3 = {}\n", g.awg_h3));
    out.push_str(&format!("H4 = {}\n", g.awg_h4));
    for (idx, val) in [
        ("I1", &g.awg_i1),
        ("I2", &g.awg_i2),
        ("I3", &g.awg_i3),
        ("I4", &g.awg_i4),
        ("I5", &g.awg_i5),
    ] {
        let t = val.trim();
        if !t.is_empty() {
            out.push_str(&format!("{} = {}\n", idx, t));
        }
    }

    for client in cfg.clients.values() {
        if client_block_reason_for_cfg(cfg, client, usage, now_secs).is_some()
            || !client.enable_awg
            || client.awg_public_key.is_empty()
            || client.awg_address.is_empty()
        {
            continue;
        }
        out.push_str(&format!("\n# Client: {}\n", client.name));
        out.push_str("[Peer]\n");
        out.push_str(&format!("PublicKey = {}\n", client.awg_public_key));
        if !client.awg_preshared_key.is_empty() {
            out.push_str(&format!("PresharedKey = {}\n", client.awg_preshared_key));
        }
        if g.ipv6_enabled && !client.awg_address_v6.is_empty() {
            out.push_str(&format!("AllowedIPs = {}, {}\n", client.awg_address, client.awg_address_v6));
        } else {
            out.push_str(&format!("AllowedIPs = {}\n", client.awg_address));
        }
    }

    out
}

fn is_safe_pf_iface(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 16
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_safe_pf_host(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 253
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b':')
}

fn parse_pf_port_range(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let (a, b) = trimmed.split_once('-').or_else(|| trimmed.split_once(':'))?;
    let p1: u16 = a.trim().parse().ok()?;
    let p2: u16 = b.trim().parse().ok()?;
    if p1 == 0 || p2 == 0 || p1 > p2 {
        return None;
    }
    Some(format!("{}:{}", p1, p2))
}

/// Render PF anchor rules for:
/// 1) Hysteria2 UDP port hopping (`hysteria_port_hopping`, e.g. `20000-50000` -> `hysteria_port`)
/// 2) Per-Exit-Node PF connection state caps (`max_connections` to protect against Proxy-Cheap 429s)
/// 3) AmneziaWG peers assigned to upstream Exit Nodes (TCP tproxy + local DNS allow + strict UDP leak guard)
///
/// NOTE: FreeBSD `pfctl` requires translation (`rdr`) rules strictly BEFORE filtering (`pass`/`block`) rules.
pub fn render_pf_anchor(
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> String {
    let g = &cfg.general;
    let mut rdr_rules: Vec<String> = Vec::new();
    let mut filter_rules: Vec<String> = Vec::new();

    // 1. Hysteria2 UDP port hopping redirect (e.g. "20000-50000" -> 20000:50000)
    if g.hysteria_enabled && g.hysteria_port > 0 {
        if let Some(pf_range) = parse_pf_port_range(&g.hysteria_port_hopping) {
            rdr_rules.push(format!(
                "# Hysteria2 UDP Port Hopping ({} -> {})",
                g.hysteria_port_hopping.trim(),
                g.hysteria_port
            ));
            rdr_rules.push(format!(
                "rdr pass inet proto udp from any to (self) port {} -> 127.0.0.1 port {}",
                pf_range, g.hysteria_port
            ));
            if g.ipv6_enabled {
                rdr_rules.push(format!(
                    "rdr pass inet6 proto udp from any to (self) port {} -> ::1 port {}",
                    pf_range, g.hysteria_port
                ));
            }
        }
    }

    // 1b. AmneziaWG IPv6 NAT/masquerade for direct IPv6 egress (must stay in translation section before filter rules)
    if g.ipv6_enabled && g.awg_enabled && !g.awg_subnet_v6.trim().is_empty() {
        let v6_net = g.awg_subnet_v6.trim();
        if v6_net.contains(':') && v6_net.bytes().all(|b| b.is_ascii_hexdigit() || b == b':' || b == b'/') {
            rdr_rules.push(format!("# AmneziaWG IPv6 egress NAT ({})", v6_net));
            rdr_rules.push(format!("nat on egress inet6 from {} to any -> (egress:0)", v6_net));
        }
    }

    // 2. Per-Exit-Node hard PF connection state cap (prevents provider 429 / suspension)
    for node in cfg.exit_nodes.values() {
        if !node.enabled || node.max_connections == 0 || node.port == 0 || !is_safe_pf_host(&node.host) {
            continue;
        }
        let fam = if node.host.contains(':') { "inet6" } else { "inet" };
        filter_rules.push(format!(
            "# Exit Node '{}' connection cap ({} max states)",
            node.tag, node.max_connections
        ));
        filter_rules.push(format!(
            "pass out quick {} proto tcp from any to {} port {} keep state (max {})",
            fam, node.host, node.port, node.max_connections
        ));
    }

    if g.awg_exit_bridge_enabled && is_safe_pf_iface(&g.awg_interface) {
        let awg_gw_v4 = g.awg_subnet.split('/').next().unwrap_or("10.66.66.1");
        let gw_ok = is_safe_pf_host(awg_gw_v4);
        for client in cfg.clients.values() {
            if client_block_reason_for_cfg(cfg, client, usage, now_secs).is_some()
                || !client.enable_awg
                || client.awg_address.is_empty()
            {
                continue;
            }
            let ip = client.awg_address.split('/').next().unwrap_or(&client.awg_address);
            if !is_safe_pf_host(ip) {
                continue;
            }
            let route = resolve_for_client(
                client,
                &cfg.exit_nodes,
                health,
                &g.exit_failover_policy,
            );
            let has_v6 = g.ipv6_enabled && !client.awg_address_v6.is_empty();
            let ip6 = client.awg_address_v6.split('/').next().unwrap_or(&client.awg_address_v6);
            let active_family = route
                .active_exit_uuid
                .as_ref()
                .and_then(|u| cfg.exit_nodes.get(u))
                .map(|n| n.ip_family.as_str())
                .unwrap_or("dual_stack");

            if route.mode == "block" {
                filter_rules.push(format!(
                    "block drop in quick on {} inet from {}/32 to any",
                    g.awg_interface, ip
                ));
                if has_v6 && is_safe_pf_host(ip6) {
                    filter_rules.push(format!(
                        "block drop in quick on {} inet6 from {}/128 to any",
                        g.awg_interface, ip6
                    ));
                }
            } else if route.mode == "exit_node" {
                // Allow local DNS to OPNsense Unbound on the AWG gateway before dropping direct UDP
                if gw_ok {
                    filter_rules.push(format!(
                        "pass in quick on {} inet proto udp from {}/32 to {} port 53 keep state",
                        g.awg_interface, ip, awg_gw_v4
                    ));
                }
                if active_family == "ipv6_only" {
                    // Reject IPv4 for IPv6-only exit nodes so traffic does not leak via direct WAN
                    filter_rules.push(format!(
                        "block drop in quick on {} inet from {}/32 to !{{ 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 }}",
                        g.awg_interface, ip
                    ));
                } else {
                    if g.awg_exit_tproxy_port > 0 {
                        rdr_rules.push(format!(
                            "rdr pass on {} inet proto tcp from {}/32 to !{{ 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 }} -> 127.0.0.1 port {}",
                            g.awg_interface, ip, g.awg_exit_tproxy_port
                        ));
                    }
                    filter_rules.push(format!(
                        "block drop in quick on {} inet proto udp from {}/32 to !{{ 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 }}",
                        g.awg_interface, ip
                    ));
                }
                if has_v6 && is_safe_pf_host(ip6) {
                    if active_family == "ipv4_only" {
                        // Reject IPv6 for IPv4-only exit nodes so clients fall back cleanly to IPv4
                        filter_rules.push(format!(
                            "block drop in quick on {} inet6 from {}/128 to !{{ fc00::/7, fe80::/10 }}",
                            g.awg_interface, ip6
                        ));
                    } else {
                        if g.awg_exit_tproxy_port > 0 {
                            rdr_rules.push(format!(
                                "rdr pass on {} inet6 proto tcp from {}/128 to !{{ fc00::/7, fe80::/10 }} -> ::1 port {}",
                                g.awg_interface, ip6, g.awg_exit_tproxy_port
                            ));
                        }
                        filter_rules.push(format!(
                            "block drop in quick on {} inet6 proto udp from {}/128 to !{{ fc00::/7, fe80::/10 }}",
                            g.awg_interface, ip6
                        ));
                    }
                }
            }
        }
    }

    let mut out = String::from("# Managed by OPNsense Self-Service VPN — PF Anchor\n");
    if !rdr_rules.is_empty() {
        out.push_str("# Translation rules (must precede filter rules on FreeBSD PF)\n");
        for line in rdr_rules {
            out.push_str(&line);
            out.push('\n');
        }
    }
    if !filter_rules.is_empty() {
        out.push_str("# Filtering rules\n");
        for line in filter_rules {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ClientConfig, ExitNodeConfig, PluginConfig};

    #[test]
    fn pf_anchor_emits_all_rdr_before_filter_rules_and_validates_tokens() {
        let mut cfg = PluginConfig::default();
        cfg.general.hysteria_enabled = true;
        cfg.general.hysteria_port = 8443;
        cfg.general.hysteria_port_hopping = "20000-50000".into();
        cfg.general.awg_exit_bridge_enabled = true;
        cfg.general.awg_interface = "awg0".into();
        cfg.general.awg_exit_tproxy_port = 12345;
        cfg.general.awg_subnet = "10.66.66.1/24".into();

        cfg.exit_nodes.insert(
            "en1".into(),
            ExitNodeConfig {
                uuid: "en1".into(),
                enabled: true,
                tag: "us-v6".into(),
                host: "2001:db8::1".into(),
                port: 1080,
                max_connections: 50,
                ip_family: "ipv6_only".into(),
                ..Default::default()
            },
        );
        cfg.exit_nodes.insert(
            "en-bad".into(),
            ExitNodeConfig {
                uuid: "en-bad".into(),
                enabled: true,
                tag: "bad".into(),
                host: "1.2.3.4; rm -rf /".into(),
                port: 1080,
                max_connections: 50,
                ..Default::default()
            },
        );
        cfg.clients.insert(
            "c1".into(),
            ClientConfig {
                uuid: "c1".into(),
                enabled: true,
                enable_awg: true,
                awg_address: "10.66.66.2/32".into(),
                exit_node: "en1".into(),
                ..Default::default()
            },
        );
        let mut health = BTreeMap::new();
        health.insert(
            "en1".into(),
            ExitNodeHealth {
                healthy: true,
                ..Default::default()
            },
        );

        let pf = render_pf_anchor(&cfg, &health, &BTreeMap::new(), 1_700_000_000);
        let mut seen_filter = false;
        for line in pf.lines() {
            let l = line.trim();
            if l.starts_with("pass ") || l.starts_with("block ") {
                seen_filter = true;
            }
            if l.starts_with("rdr ") {
                assert!(!seen_filter, "rdr appeared after filter rule: {}", l);
            }
        }
        assert!(!pf.contains("rm -rf"), "unsafe exit host was not filtered");
        assert!(
            pf.contains("block drop in quick on awg0 inet from 10.66.66.2/32"),
            "ipv6_only exit node must block IPv4 leak in PF"
        );
    }
}
