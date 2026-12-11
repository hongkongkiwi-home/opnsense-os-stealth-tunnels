use crate::config::{ExitNodeConfig, PluginConfig};
use crate::exitnode::{outbound_tag, resolve_for_client, ExitNodeHealth};
use crate::usage::{client_block_reason, ClientUsage};
use serde_json::{json, Value};
use std::collections::BTreeMap;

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

    for client in cfg.clients.values() {
        if client_block_reason(client, usage, now_secs).is_some() {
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
            if route.outbound_tag != "direct" {
                routing_rules.push(json!({
                    "type": "field",
                    "inboundTag": ["vless-reality"],
                    "user": [email],
                    "outboundTag": route.outbound_tag
                }));
            }
        }

        if g.awg_exit_bridge_enabled && client.enable_awg && !client.awg_address.is_empty() {
            if route.outbound_tag != "direct" {
                let ip = client.awg_address.split('/').next().unwrap_or(&client.awg_address);
                routing_rules.push(json!({
                    "type": "field",
                    "inboundTag": ["awg-bridge"],
                    "source": [format!("{}/32", ip)],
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

    let mut inbounds = vec![
        json!({
            "tag": "api",
            "listen": "127.0.0.1",
            "port": g.xray_api_port,
            "protocol": "dokodemo-door",
            "settings": { "address": "127.0.0.1" }
        }),
        json!({
            "tag": "vless-reality",
            "listen": "::",
            "port": g.xray_port,
            "protocol": "vless",
            "settings": {
                "clients": vless_clients,
                "decryption": "none"
            },
            "streamSettings": {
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
            },
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"]
            }
        }),
    ];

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
    }

    let mut outbounds = vec![
        json!({ "tag": "direct", "protocol": "freedom" }),
        json!({ "tag": "block", "protocol": "blackhole" }),
    ];

    for node in cfg.exit_nodes.values() {
        if !node.enabled || node.host.is_empty() {
            continue;
        }
        outbounds.push(render_xray_exit_outbound(node));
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
            "services": ["StatsService"]
        },
        "policy": {
            "levels": {
                "0": {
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

fn render_xray_exit_outbound(node: &ExitNodeConfig) -> Value {
    let tag = outbound_tag(&node.tag);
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
    out.push_str(&format!("listen: :{}\n\n", g.hysteria_port));
    out.push_str("tls:\n");
    out.push_str(&format!("  cert: {}\n", yaml_quote(&g.hysteria_cert_path)));
    out.push_str(&format!("  key: {}\n\n", yaml_quote(&g.hysteria_key_path)));

    if !g.hysteria_obfs_password.is_empty() {
        out.push_str("obfs:\n");
        out.push_str("  type: salamander\n");
        out.push_str("  salamander:\n");
        out.push_str(&format!("    password: {}\n\n", yaml_quote(&g.hysteria_obfs_password)));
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
        if client_block_reason(client, usage, now_secs).is_some()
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
            let safe_user = client.hysteria_username.replace('\'', "");
            acl_rules.push((
                route.outbound_tag,
                format!("auth.id == '{}'", safe_user),
            ));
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
    for node in cfg.exit_nodes.values() {
        if !node.enabled || node.host.is_empty() {
            continue;
        }
        let tag = outbound_tag(&node.tag);
        out.push_str(&format!("  - name: {}\n", yaml_quote(&tag)));
        if node.protocol == "http" {
            out.push_str("    type: http\n");
            out.push_str("    http:\n");
            let url = if !node.username.is_empty() {
                format!("http://{}:{}@{}:{}", node.username, node.password, node.host, node.port)
            } else {
                format!("http://{}:{}", node.host, node.port)
            };
            out.push_str(&format!("      url: {}\n", yaml_quote(&url)));
        } else {
            out.push_str("    type: socks5\n");
            out.push_str("    socks5:\n");
            out.push_str(&format!("      addr: {}\n", yaml_quote(&format!("{}:{}", node.host, node.port))));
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
    out.push_str(&format!("Address = {}\n", g.awg_subnet));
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

    for client in cfg.clients.values() {
        if client_block_reason(client, usage, now_secs).is_some()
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
        out.push_str(&format!("AllowedIPs = {}\n", client.awg_address));
    }

    out
}

/// Render PF anchor rules for AmneziaWG peers assigned to upstream Exit Nodes (or kill-switched).
/// Includes strict UDP leak protection so QUIC/WebRTC/DNS cannot bypass the residential proxy over WAN.
pub fn render_pf_anchor(
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> String {
    let g = &cfg.general;
    let mut out = String::from("# Managed by OPNsense Self-Service VPN — AWG Exit Node Bridge\n");
    if !g.awg_exit_bridge_enabled {
        return out;
    }
    for client in cfg.clients.values() {
        if client_block_reason(client, usage, now_secs).is_some()
            || !client.enable_awg
            || client.awg_address.is_empty()
        {
            continue;
        }
        let ip = client.awg_address.split('/').next().unwrap_or(&client.awg_address);
        let route = resolve_for_client(
            client,
            &cfg.exit_nodes,
            health,
            &g.exit_failover_policy,
        );
        if route.mode == "block" {
            out.push_str(&format!(
                "block drop in quick on {} inet from {}/32 to any\n",
                g.awg_interface, ip
            ));
        } else if route.mode == "exit_node" {
            out.push_str(&format!(
                "rdr pass on {} inet proto tcp from {}/32 to !{{ 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 }} -> 127.0.0.1 port {}\n",
                g.awg_interface, ip, g.awg_exit_tproxy_port
            ));
            // Strict UDP leak guard: prevent QUIC/WebRTC/DNS from bypassing the TCP exit-node proxy over direct WAN
            out.push_str(&format!(
                "block drop in quick on {} inet proto udp from {}/32 to !{{ 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 }}\n",
                g.awg_interface, ip
            ));
        }
    }
    out
}
