use crate::config::{ClientConfig, ExitNodeConfig, PluginConfig, RoutingRuleSpec};
use crate::exitnode::{outbound_tag, resolve_exit_target, resolve_for_client, ExitNodeHealth, ResolvedRoute};
use crate::lists::{parse_inline_entries, resolve_list_entries_ext, split_domain_entry, split_entries_by_type, DEFAULT_LISTS_DIR};
use crate::usage::{client_block_reason_for_cfg, ClientUsage};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Strip CR/LF and ASCII control characters so interpolated strings cannot inject
/// INI directives, PF rules, or log lines.
pub fn sanitize_single_line(s: &str) -> String {
    s.chars()
        .map(|c| if c == '\r' || c == '\n' || c.is_ascii_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Unique Xray client email incorporating UUID to avoid collisions when two clients
/// share the same display name. Preserves the `client:<name>` prefix.
pub fn xray_client_email(client: &ClientConfig) -> String {
    let name = sanitize_single_line(&client.name);
    if client.uuid.trim().is_empty() {
        format!("client:{}", name)
    } else {
        format!("client:{}#{}", name, client.uuid.trim())
    }
}

fn percent_encode_userinfo(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn cel_quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    })
}

/// Determine the effective ordered split-routing rules for a client:
/// per-client `custom_routes_json` first, followed by its assigned enabled `routing_profile` rules.
pub fn effective_rules_for_client(cfg: &PluginConfig, client: &ClientConfig) -> Vec<RoutingRuleSpec> {
    let mut rules = client.parsed_custom_routes();
    if !client.routing_profile.is_empty() {
        if let Some(profile) = cfg.routing_profiles.get(&client.routing_profile) {
            if profile.enabled {
                rules.extend(profile.parsed_rules());
            }
        }
    }
    rules
}

/// Group key for Hysteria2 loopback SOCKS5 bridge & Xray rule deduplication.
/// Clients sharing a `routing_profile` with no custom overrides share one key (`profile:<uuid>`).
pub fn client_route_group_key(cfg: &PluginConfig, client: &ClientConfig) -> Option<String> {
    let custom = client.parsed_custom_routes();
    let profile_enabled = !client.routing_profile.is_empty()
        && cfg
            .routing_profiles
            .get(&client.routing_profile)
            .map(|p| p.enabled)
            .unwrap_or(false);
    if !custom.is_empty() {
        Some(format!("client:{}", client.uuid))
    } else if profile_enabled {
        let p = &cfg.routing_profiles[&client.routing_profile];
        if !p.parsed_rules().is_empty() || (p.default_action != "client_default" && !p.default_action.is_empty()) {
            Some(format!("profile:{}", client.routing_profile))
        } else {
            None
        }
    } else {
        None
    }
}

pub fn client_has_split_routing(cfg: &PluginConfig, client: &ClientConfig) -> bool {
    !effective_rules_for_client(cfg, client).is_empty()
}

pub fn resolve_catchall_route(
    cfg: &PluginConfig,
    client: &ClientConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
) -> ResolvedRoute {
    let g = &cfg.general;
    if !client.routing_profile.is_empty() {
        if let Some(profile) = cfg.routing_profiles.get(&client.routing_profile) {
            if profile.enabled {
                match profile.default_action.as_str() {
                    "direct" => {
                        return ResolvedRoute {
                            mode: "direct".into(),
                            outbound_tag: "direct".into(),
                            active_exit_uuid: None,
                            failed_over: false,
                            policy: g.exit_failover_policy.clone(),
                            throttled: false,
                        };
                    }
                    "block" => {
                        return ResolvedRoute {
                            mode: "block".into(),
                            outbound_tag: "block".into(),
                            active_exit_uuid: None,
                            failed_over: false,
                            policy: g.exit_failover_policy.clone(),
                            throttled: false,
                        };
                    }
                    "exit_node" if !profile.default_exit_node.is_empty() => {
                        return resolve_exit_target(
                            &profile.default_exit_node,
                            &client.fallback_exit_node,
                            &g.exit_failover_policy,
                            &cfg.exit_nodes,
                            health,
                        );
                    }
                    _ => {}
                }
            }
        }
    }
    resolve_for_client(client, &cfg.exit_nodes, health, &g.exit_failover_policy)
}

fn sanitize_bridge_tag(key: &str, catchall: &str) -> String {
    let raw = if catchall == "direct" || catchall.is_empty() {
        key.to_string()
    } else {
        format!("{}-{}", key, catchall)
    };
    let clean: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    let trimmed = clean.trim_matches('-');
    let short: String = trimmed.chars().take(32).collect();
    format!("hy2-route-{}", short)
}

/// Deterministic loopback SOCKS5 bridge entries (127.0.0.1:10950+) so Hysteria2 clients
/// using a Routing Profile or per-client custom rules get full domain + CIDR split routing via Xray.
/// Keyed by `(group_key, catchall_outbound_tag)` so two clients sharing a profile with
/// `default_action = client_default` and different `client.exit_node` get distinct bridges.
pub fn hy2_profile_bridge_entries(
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
    now_secs: u64,
) -> Vec<(String, u16, String, String)> {
    let mut keys: BTreeSet<(String, String)> = BTreeSet::new();
    for client in cfg.clients.values() {
        if client_block_reason_for_cfg(cfg, client, usage, now_secs).is_some()
            || !client.enable_hysteria
            || client.hysteria_username.is_empty()
        {
            continue;
        }
        if let Some(key) = client_route_group_key(cfg, client) {
            let route = resolve_catchall_route(cfg, client, health);
            keys.insert((key, route.outbound_tag));
        }
    }
    let mut entries = Vec::new();
    for (idx, (key, catchall)) in keys.into_iter().enumerate() {
        let port = 10950u16.saturating_add(idx as u16);
        let tag = sanitize_bridge_tag(&key, &catchall);
        entries.push((tag, port, key, catchall));
    }
    entries
}

fn push_xray_target_rules(
    out: &mut Vec<Value>,
    match_key: &str,
    match_val: Value,
    domains: &[String],
    ips: &[String],
    route: &ResolvedRoute,
    exit_nodes: &BTreeMap<String, ExitNodeConfig>,
) {
    let active_node = route
        .active_exit_uuid
        .as_ref()
        .and_then(|u| exit_nodes.get(u));
    let active_family = active_node
        .map(|n| n.ip_family.as_str())
        .unwrap_or("dual_stack");
    let active_udp = active_node.map(|n| n.udp_enabled).unwrap_or(true);

    let emit_one = |out: &mut Vec<Value>, domain_list: Option<&[String]>, ip_list: Option<&[String]>| {
        if route.outbound_tag != "block" && route.outbound_tag != "direct" && !active_udp {
            let mut r = json!({
                "type": "field",
                "network": "udp",
                "outboundTag": "block"
            });
            r[match_key] = match_val.clone();
            if let Some(ds) = domain_list {
                r["domain"] = json!(ds);
            }
            if let Some(is) = ip_list {
                r["ip"] = json!(is);
            }
            out.push(r);
        }
        if route.outbound_tag != "block" && route.outbound_tag != "direct" && active_family == "ipv4_only" {
            let mut r_block = json!({
                "type": "field",
                "ip": ["::/0"],
                "outboundTag": "block"
            });
            r_block[match_key] = match_val.clone();
            if let Some(ds) = domain_list {
                r_block["domain"] = json!(ds);
                out.push(r_block);
            }
        } else if route.outbound_tag != "block" && route.outbound_tag != "direct" && active_family == "ipv6_only" {
            let mut r_block = json!({
                "type": "field",
                "ip": ["0.0.0.0/0"],
                "outboundTag": "block"
            });
            r_block[match_key] = match_val.clone();
            if let Some(ds) = domain_list {
                r_block["domain"] = json!(ds);
                out.push(r_block);
            }
        }
        let mut r = json!({
            "type": "field",
            "outboundTag": route.outbound_tag
        });
        r[match_key] = match_val.clone();
        if let Some(ds) = domain_list {
            r["domain"] = json!(ds);
        }
        if let Some(is) = ip_list {
            r["ip"] = json!(is);
        }
        out.push(r);
    };

    // Always emit domain and ip as separate Xray rules (Xray evaluates domain+ip in one rule as AND).
    if !domains.is_empty() {
        let ds: Vec<String> = domains
            .iter()
            .map(|d| {
                let (k, v) = split_domain_entry(d);
                format!("{}:{}", k, v)
            })
            .collect();
        emit_one(out, Some(&ds), None);
    }
    if !ips.is_empty() {
        emit_one(out, None, Some(ips));
    }
}

#[allow(clippy::too_many_arguments)]
fn push_xray_group_split_rules(
    out: &mut Vec<Value>,
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    rules: &[RoutingRuleSpec],
    vless_tags: &[&str],
    vless_emails: &[String],
    hy2_tags: &[String],
    awg_v4_sources: &[String],
    awg_v6_sources: &[String],
    has_cidr_split: &mut bool,
) {
    let lists_dir = DEFAULT_LISTS_DIR;
    for rule in rules {
        let entries = if rule.list == "manual" || !rule.entries.is_empty() {
            parse_inline_entries(&rule.entries.join("\n"))
        } else {
            resolve_list_entries_ext(cfg, lists_dir, &rule.list)
        };
        if entries.is_empty() {
            continue;
        }
        let (v4, v6, domains) = split_entries_by_type(&entries);
        let mut ips = Vec::with_capacity(v4.len() + v6.len());
        ips.extend(v4);
        ips.extend(v6);
        if !ips.is_empty() {
            *has_cidr_split = true;
        }
        if domains.is_empty() && ips.is_empty() {
            continue;
        }
        let policy = if rule.failover_policy.is_empty() || rule.failover_policy == "inherit" {
            cfg.general.exit_failover_policy.as_str()
        } else {
            rule.failover_policy.as_str()
        };
        let route = match rule.action.as_str() {
            "direct" | "client_direct" => ResolvedRoute {
                mode: "direct".into(),
                outbound_tag: "direct".into(),
                active_exit_uuid: None,
                failed_over: false,
                policy: policy.into(),
                throttled: false,
            },
            "block" | "reject" => ResolvedRoute {
                mode: "block".into(),
                outbound_tag: "block".into(),
                active_exit_uuid: None,
                failed_over: false,
                policy: policy.into(),
                throttled: false,
            },
            _ => resolve_exit_target(&rule.exit_node, "", policy, &cfg.exit_nodes, health),
        };

        if !vless_emails.is_empty() {
            let mut base_rules = Vec::new();
            push_xray_target_rules(
                &mut base_rules,
                "user",
                json!(vless_emails),
                &domains,
                &ips,
                &route,
                &cfg.exit_nodes,
            );
            for mut r in base_rules {
                r["inboundTag"] = json!(vless_tags);
                out.push(r);
            }
        }
        if !hy2_tags.is_empty() {
            push_xray_target_rules(
                out,
                "inboundTag",
                json!(hy2_tags),
                &domains,
                &ips,
                &route,
                &cfg.exit_nodes,
            );
        }
        if !awg_v4_sources.is_empty() {
            let mut base_rules = Vec::new();
            push_xray_target_rules(
                &mut base_rules,
                "source",
                json!(awg_v4_sources),
                &domains,
                &ips,
                &route,
                &cfg.exit_nodes,
            );
            for mut r in base_rules {
                r["inboundTag"] = json!(["awg-bridge"]);
                out.push(r);
            }
        }
        if !awg_v6_sources.is_empty() {
            let mut base_rules = Vec::new();
            push_xray_target_rules(
                &mut base_rules,
                "source",
                json!(awg_v6_sources),
                &domains,
                &ips,
                &route,
                &cfg.exit_nodes,
            );
            for mut r in base_rules {
                r["inboundTag"] = json!(["awg-bridge-v6"]);
                out.push(r);
            }
        }
    }
}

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

    // Top-priority Anti-Loop Rule: inbound mesh peer traffic cannot reach loopback, LAN,
    // or link-local hosts, and remaining traffic ALWAYS exits directly via WAN.
    if !mesh_emails.is_empty() {
        routing_rules.push(json!({
            "type": "field",
            "inboundTag": vless_tags,
            "user": mesh_emails,
            "ip": [
                "127.0.0.0/8",
                "10.0.0.0/8",
                "172.16.0.0/12",
                "192.168.0.0/16",
                "::1/128",
                "fc00::/7",
                "fe80::/10"
            ],
            "outboundTag": "block"
        }));
        routing_rules.push(json!({
            "type": "field",
            "inboundTag": vless_tags,
            "user": mesh_emails,
            "outboundTag": "direct"
        }));
    }

    // Block loopback destinations for all non-API inbounds to prevent SSRF to
    // local Xray API, self-service portal, mesh API, Hysteria stats, and bridges.
    let loopback_block_rule = json!({
        "type": "field",
        "ip": ["127.0.0.0/8", "::1/128"],
        "outboundTag": "block"
    });
    routing_rules.push(loopback_block_rule);

    // Anti-lockout rule: LAN and link-local destinations bypass external/WARP exit nodes
    // (loopback is already blocked above, and per-client "block" rules are prepended below).
    let lan_anti_lockout_idx = routing_rules.len();
    routing_rules.push(json!({
        "type": "field",
        "ip": [
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "fc00::/7",
            "fe80::/10"
        ],
        "outboundTag": "direct"
    }));

    let mut has_cidr_split = false;
    let mut xhttp_clients: Vec<Value> = Vec::new();
    let hy2_profile_bridges: BTreeMap<(String, String), (String, u16)> = if g.hysteria_enabled {
        hy2_profile_bridge_entries(cfg, health, usage, now_secs)
            .into_iter()
            .map(|(tag, port, key, catchall)| ((key, catchall), (tag, port)))
            .collect()
    } else {
        BTreeMap::new()
    };
    let mut hy2_catchall_emitted: BTreeSet<String> = BTreeSet::new();

    // Group active clients sharing the same routing_profile (no custom overrides) to avoid
    // duplicating large CIDR/domain arrays per client in Xray routing.rules.
    let mut group_vless: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut group_awg_v4: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut group_awg_v6: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut group_rules: BTreeMap<String, Vec<RoutingRuleSpec>> = BTreeMap::new();
    let mut catchall_rules: Vec<Value> = Vec::new();

    for client in cfg.clients.values() {
        if client_block_reason_for_cfg(cfg, client, usage, now_secs).is_some() {
            continue;
        }
        let route = resolve_catchall_route(cfg, client, health);
        let group_key = client_route_group_key(cfg, client);
        let eff_rules = effective_rules_for_client(cfg, client);
        if let Some(ref gk) = group_key {
            if !eff_rules.is_empty() {
                group_rules.entry(gk.clone()).or_insert(eff_rules);
            }
        }

        if client.enable_vless && !client.vless_uuid.is_empty() {
            let email = xray_client_email(client);
            vless_clients.push(json!({
                "id": client.vless_uuid,
                "flow": "xtls-rprx-vision",
                "email": email
            }));
            xhttp_clients.push(json!({
                "id": client.vless_uuid,
                "email": email
            }));
            if let Some(ref gk) = group_key {
                if group_rules.contains_key(gk) {
                    group_vless.entry(gk.clone()).or_default().push(email.clone());
                }
            }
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
                    catchall_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "network": "udp",
                        "outboundTag": "block"
                    }));
                }
                if route.outbound_tag != "block" && active_family == "ipv4_only" {
                    catchall_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["0.0.0.0/0"],
                        "outboundTag": route.outbound_tag
                    }));
                    // Reject IPv6 for IPv4-only exit nodes so clients immediately fall back to IPv4 via Happy Eyeballs
                    catchall_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["::/0"],
                        "outboundTag": "block"
                    }));
                } else if route.outbound_tag != "block" && active_family == "ipv6_only" {
                    catchall_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["::/0"],
                        "outboundTag": route.outbound_tag
                    }));
                    // Reject IPv4 for IPv6-only exit nodes so traffic does not leak via direct WAN
                    catchall_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "ip": ["0.0.0.0/0"],
                        "outboundTag": "block"
                    }));
                } else {
                    catchall_rules.push(json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": [email],
                        "outboundTag": route.outbound_tag
                    }));
                }
            }
        }

        if g.hysteria_enabled && client.enable_hysteria && !client.hysteria_username.is_empty() {
            if let Some(ref gk) = group_key {
                if let Some((ht, _)) = hy2_profile_bridges.get(&(gk.clone(), route.outbound_tag.clone())) {
                    if route.outbound_tag != "direct" && hy2_catchall_emitted.insert(ht.clone()) {
                        catchall_rules.push(json!({
                            "type": "field",
                            "inboundTag": [ht],
                            "outboundTag": route.outbound_tag
                        }));
                    }
                }
            }
        }

        if g.awg_exit_bridge_enabled && client.enable_awg && !client.awg_address.is_empty() {
            let ip = client.awg_address.split('/').next().unwrap_or(&client.awg_address);
            let src4 = format!("{}/32", ip);
            if let Some(ref gk) = group_key {
                if group_rules.contains_key(gk) {
                    group_awg_v4.entry(gk.clone()).or_default().push(src4.clone());
                }
            }
            if route.outbound_tag != "direct" {
                catchall_rules.push(json!({
                    "type": "field",
                    "inboundTag": ["awg-bridge"],
                    "source": [src4],
                    "outboundTag": route.outbound_tag
                }));
            }
            if g.ipv6_enabled && !client.awg_address_v6.is_empty() {
                let ip6 = client.awg_address_v6.split('/').next().unwrap_or(&client.awg_address_v6);
                let src6 = format!("{}/128", ip6);
                if let Some(ref gk) = group_key {
                    if group_rules.contains_key(gk) {
                        group_awg_v6.entry(gk.clone()).or_default().push(src6.clone());
                    }
                }
                if route.outbound_tag != "direct" {
                    catchall_rules.push(json!({
                        "type": "field",
                        "inboundTag": ["awg-bridge-v6"],
                        "source": [src6],
                        "outboundTag": route.outbound_tag
                    }));
                }
            }
        }
    }

    // Emit split-routing rules before catch-all rules
    for (gk, rules) in &group_rules {
        let v_emails = group_vless.get(gk).map(|v| v.as_slice()).unwrap_or(&[]);
        let h_tags: Vec<String> = hy2_profile_bridges
            .iter()
            .filter(|((k, _), _)| k == gk)
            .map(|(_, (t, _))| t.clone())
            .collect();
        let a4 = group_awg_v4.get(gk).map(|v| v.as_slice()).unwrap_or(&[]);
        let a6 = group_awg_v6.get(gk).map(|v| v.as_slice()).unwrap_or(&[]);
        push_xray_group_split_rules(
            &mut routing_rules,
            cfg,
            health,
            rules,
            &vless_tags,
            v_emails,
            &h_tags,
            a4,
            a6,
            &mut has_cidr_split,
        );
    }
    routing_rules.extend(catchall_rules);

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
                "destOverride": ["http", "tls", "quic"],
                "routeOnly": true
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
                "destOverride": ["http", "tls", "quic"],
                "routeOnly": true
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
                "destOverride": ["http", "tls", "quic"],
                "routeOnly": true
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
                "destOverride": ["http", "tls", "quic"],
                "routeOnly": true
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
                "destOverride": ["http", "tls", "quic"],
                "routeOnly": true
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
        outbounds.push(render_xray_exit_outbound(node, health.get(&node.uuid), &cfg.exit_nodes));
    }

    // Insert per-client "block" rules BEFORE the LAN anti-lockout rule so blocked clients
    // cannot reach LAN hosts (while staying after the mesh and loopback block rules).
    let mut blocked_rules = Vec::new();
    let mut kept_rules = Vec::with_capacity(routing_rules.len());
    for (idx, r) in routing_rules.into_iter().enumerate() {
        if idx > lan_anti_lockout_idx
            && r.get("outboundTag").and_then(|v| v.as_str()) == Some("block")
            && r.get("user").is_some()
        {
            blocked_rules.push(r);
        } else {
            kept_rules.push(r);
        }
    }
    routing_rules = kept_rules;
    for (offset, rule) in blocked_rules.into_iter().enumerate() {
        let idx = (lan_anti_lockout_idx + offset).min(routing_rules.len());
        routing_rules.insert(idx, rule);
    }

    // Optional VPN Ad-Blocking for opted-in VLESS clients when router ad-blocking is active.
    let adblock_status = crate::config::detect_router_adblock(g);
    if adblock_status.available && !vless_tags.is_empty() {
        let adblock_vless_emails: Vec<String> = cfg
            .clients
            .values()
            .filter(|c| {
                client_block_reason_for_cfg(cfg, c, usage, now_secs).is_none()
                    && c.enable_vless
                    && !c.vless_uuid.is_empty()
                    && crate::config::adblock_active_for_client(g, c, &adblock_status)
            })
            .map(xray_client_email)
            .collect();
        if !adblock_vless_emails.is_empty() {
            let entries =
                resolve_list_entries_ext(cfg, DEFAULT_LISTS_DIR, "adblock-privacy/ads-oisd-small");
            let (_, _, raw_domains) = split_entries_by_type(&entries);
            let domains: Vec<String> = raw_domains
                .into_iter()
                .filter_map(|e| {
                    let (kind, val) = split_domain_entry(&e);
                    if val.is_empty() {
                        None
                    } else if kind == "full" {
                        Some(format!("full:{}", val))
                    } else {
                        Some(format!("domain:{}", val))
                    }
                })
                .collect();
            if !domains.is_empty() {
                let insert_at = (lan_anti_lockout_idx + 1).min(routing_rules.len());
                routing_rules.insert(
                    insert_at,
                    json!({
                        "type": "field",
                        "inboundTag": vless_tags,
                        "user": adblock_vless_emails,
                        "domain": domains,
                        "outboundTag": "block"
                    }),
                );
            }
        }
    }

    // Loopback SOCKS5 bridges so Hysteria2 and end-to-end health probes can route through
    // Xray-managed exit nodes (vless_reality, warp, https, socks5_tls, or chained via_exit_node).
    for (tag, port, ob_tag) in hy2_xray_bridge_entries(cfg) {
        inbounds.push(json!({
            "tag": tag,
            "listen": "127.0.0.1",
            "port": port,
            "protocol": "socks",
            "settings": { "auth": "noauth", "udp": true }
        }));
        // Insert after the loopback block rule so bridges cannot reach 127.0.0.0/8 or ::1/128.
        let insert_at = lan_anti_lockout_idx.min(routing_rules.len());
        routing_rules.insert(
            insert_at,
            json!({
                "type": "field",
                "inboundTag": [tag],
                "outboundTag": ob_tag
            }),
        );
    }
    if g.hysteria_enabled {
        // Loopback SOCKS5 bridges for Hysteria2 clients using Routing Profiles or custom split rules
        for (tag, port) in hy2_profile_bridges.values() {
            inbounds.push(json!({
                "tag": tag,
                "listen": "127.0.0.1",
                "port": port,
                "protocol": "socks",
                "settings": { "auth": "noauth", "udp": true },
                "sniffing": {
                    "enabled": true,
                    "destOverride": ["http", "tls", "quic"],
                    "routeOnly": true
                }
            }));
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
            "domainStrategy": if has_cidr_split { "IPIfNonMatch" } else { "AsIs" },
            "rules": routing_rules
        }
    })
}

/// Returns true when an exit node requires Xray to dial (TLS proxy, VLESS+Reality, WireGuard/WARP,
/// or 2-hop chained via `via_exit_node`).
pub fn is_xray_bridged_exit(node: &ExitNodeConfig) -> bool {
    matches!(
        node.protocol.as_str(),
        "vless_reality" | "warp" | "https" | "socks5_tls"
    ) || !node.via_exit_node.trim().is_empty()
}

/// Deterministic loopback SOCKS5 bridge entries for exit nodes that Hysteria2 cannot speak directly
/// or that require end-to-end probing through Xray (`vless_reality`, `warp`, `https`, `socks5_tls`,
/// or chained `via_exit_node` outbounds).
pub fn hy2_xray_bridge_entries(cfg: &PluginConfig) -> Vec<(String, u16, String)> {
    let mut entries = Vec::new();
    let mut idx: u16 = 0;
    for node in cfg.exit_nodes.values() {
        if !node.enabled || node.host.is_empty() {
            continue;
        }
        if is_xray_bridged_exit(node) {
            let tag = format!("hy2-bridge-{}", node.tag);
            let port = 10900u16.saturating_add(idx);
            let ob_tag = outbound_tag(&node.tag);
            entries.push((tag, port, ob_tag));
            idx = idx.saturating_add(1);
        }
    }
    entries
}

fn resolve_dialer_proxy_tag(
    node: &ExitNodeConfig,
    all_nodes: &BTreeMap<String, ExitNodeConfig>,
) -> Option<String> {
    let via = node.via_exit_node.trim();
    if via.is_empty() || via == node.uuid {
        return None;
    }
    let underlay = all_nodes.get(via)?;
    if !underlay.enabled || underlay.host.trim().is_empty() {
        return None;
    }
    // Enforce max 2-hop chaining and prevent cycles.
    if !underlay.via_exit_node.trim().is_empty() {
        return None;
    }
    Some(outbound_tag(&underlay.tag))
}

fn render_xray_exit_outbound(
    node: &ExitNodeConfig,
    health: Option<&ExitNodeHealth>,
    all_nodes: &BTreeMap<String, ExitNodeConfig>,
) -> Value {
    let tag = outbound_tag(&node.tag);
    let dialer_tag = resolve_dialer_proxy_tag(node, all_nodes);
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
        let mut peer = json!({
            "publicKey": node.warp_peer_public_key,
            "endpoint": format_host_port(&node.host, node.port)
        });
        if !node.warp_preshared_key.trim().is_empty() {
            peer["preSharedKey"] = json!(node.warp_preshared_key.trim());
        }
        let mut settings = json!({
            "secretKey": node.warp_private_key,
            "address": addr_list,
            "peers": [peer],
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
        let mut ob = json!({
            "tag": tag,
            "protocol": "wireguard",
            "settings": settings
        });
        if let Some(dt) = dialer_tag {
            ob["streamSettings"] = json!({
                "sockopt": { "dialerProxy": dt }
            });
        }
        return ob;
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
        let mut stream = json!({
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
        });
        if let Some(dt) = dialer_tag {
            stream["sockopt"] = json!({ "dialerProxy": dt });
        }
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
            "streamSettings": stream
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
    let is_tls = matches!(node.protocol.as_str(), "https" | "socks5_tls");
    let proto = if matches!(node.protocol.as_str(), "http" | "https") {
        "http"
    } else {
        "socks"
    };
    let mut ob = json!({
        "tag": tag,
        "protocol": proto,
        "settings": {
            "servers": [server]
        }
    });
    if is_tls || dialer_tag.is_some() {
        let mut stream = serde_json::Map::new();
        if is_tls {
            let sni = if node.tls_sni.trim().is_empty() {
                node.host.trim()
            } else {
                node.tls_sni.trim()
            };
            stream.insert("network".into(), json!("tcp"));
            stream.insert("security".into(), json!("tls"));
            stream.insert(
                "tlsSettings".into(),
                json!({
                    "serverName": sni,
                    "allowInsecure": node.tls_insecure
                }),
            );
        }
        if let Some(dt) = dialer_tag {
            stream.insert("sockopt".into(), json!({ "dialerProxy": dt }));
        }
        ob["streamSettings"] = Value::Object(stream);
    }
    ob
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
    out.push_str("# Managed by OPNsense Stealth Tunnels\n");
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
    let mut acl_rules = vec![
        ("reject".to_string(), "dst.cidr('127.0.0.0/8')".to_string()),
        ("reject".to_string(), "dst.cidr('::1/128')".to_string()),
    ];
    let mut has_users = false;

    let hy2_profile_bridges: BTreeMap<(String, String), (String, u16)> = if g.xray_enabled {
        hy2_profile_bridge_entries(cfg, health, usage, now_secs)
            .into_iter()
            .map(|(tag, port, key, catchall)| ((key, catchall), (tag, port)))
            .collect()
    } else {
        BTreeMap::new()
    };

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

        let user_expr = format!("auth.id == {}", cel_quote(&client.hysteria_username));
        let route = resolve_catchall_route(cfg, client, health);
        if g.xray_enabled {
            if let Some(gk) = client_route_group_key(cfg, client) {
                if let Some((btag, _)) = hy2_profile_bridges.get(&(gk, route.outbound_tag.clone())) {
                    acl_rules.push((btag.clone(), user_expr));
                    continue;
                }
            }
        }
        if route.outbound_tag == "block" {
            acl_rules.push(("reject".to_string(), user_expr));
        } else if route.outbound_tag != "direct" {
            let active_node = route
                .active_exit_uuid
                .as_ref()
                .and_then(|u| cfg.exit_nodes.get(u));
            let is_xray_only = active_node.map(is_xray_bridged_exit).unwrap_or(false);
            if is_xray_only && !g.xray_enabled {
                if route.policy == "fallback_then_block" {
                    acl_rules.push(("reject".to_string(), user_expr));
                }
                continue;
            }
            let active_udp = active_node.map(|n| n.udp_enabled).unwrap_or(true);
            if !active_udp {
                acl_rules.push((
                    "reject".to_string(),
                    format!("{} && proto == 'udp'", user_expr),
                ));
            }
            let active_family = active_node
                .map(|n| n.ip_family.as_str())
                .unwrap_or("dual_stack");
            if active_family == "ipv4_only" {
                acl_rules.push((
                    route.outbound_tag,
                    format!("{} && dst.ipv4 != ''", user_expr),
                ));
                acl_rules.push((
                    "reject".to_string(),
                    format!("{} && dst.ipv6 != ''", user_expr),
                ));
            } else if active_family == "ipv6_only" {
                acl_rules.push((
                    route.outbound_tag,
                    format!("{} && dst.ipv6 != ''", user_expr),
                ));
                acl_rules.push((
                    "reject".to_string(),
                    format!("{} && dst.ipv4 != ''", user_expr),
                ));
            } else {
                acl_rules.push((route.outbound_tag, user_expr));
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
        if is_xray_bridged_exit(node) {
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
                format!(
                    "http://{}:{}@{}",
                    percent_encode_userinfo(&node.username),
                    percent_encode_userinfo(&node.password),
                    hp
                )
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
    for (btag, bport) in hy2_profile_bridges.values() {
        out.push_str(&format!("  - name: {}\n", yaml_quote(btag)));
        out.push_str("    type: socks5\n");
        out.push_str("    socks5:\n");
        out.push_str(&format!("      addr: {}\n", yaml_quote(&format!("127.0.0.1:{}", bport))));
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
    out.push_str("# Managed by OPNsense Stealth Tunnels\n");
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
        out.push_str(&format!("\n# Client: {}\n", sanitize_single_line(&client.name)));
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

    // 2. Per-Exit-Node hard PF connection state cap (prevents provider 429 / suspension)
    for node in cfg.exit_nodes.values() {
        if !node.enabled
            || node.max_connections == 0
            || node.port == 0
            || !node.via_exit_node.trim().is_empty()
            || !is_safe_pf_host(&node.host)
        {
            continue;
        }
        let proto = if node.protocol == "warp" { "udp" } else { "tcp" };
        let fam = match node.host.trim().parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V6(_)) => "inet6 ",
            Ok(std::net::IpAddr::V4(_)) => "inet ",
            Err(_) => "",
        };
        filter_rules.push(format!(
            "# Exit Node '{}' connection cap ({} max states)",
            sanitize_single_line(&node.tag),
            node.max_connections
        ));
        filter_rules.push(format!(
            "pass out quick {}proto {} from any to {} port {} keep state (max {})",
            fam, proto, node.host, node.port, node.max_connections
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
            let route = resolve_catchall_route(cfg, client, health);
            let has_split = client_has_split_routing(cfg, client);
            let has_v6 = g.ipv6_enabled && !client.awg_address_v6.is_empty();
            let ip6 = client.awg_address_v6.split('/').next().unwrap_or(&client.awg_address_v6);
            let active_family = route
                .active_exit_uuid
                .as_ref()
                .and_then(|u| cfg.exit_nodes.get(u))
                .map(|n| n.ip_family.as_str())
                .unwrap_or("dual_stack");

            if route.mode == "block" && !has_split {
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
            } else if route.mode == "exit_node" || has_split {
                // Allow local DNS (UDP + TCP) to OPNsense Unbound on the AWG gateway
                if gw_ok {
                    filter_rules.push(format!(
                        "pass in quick on {} inet proto udp from {}/32 to {} port 53 keep state",
                        g.awg_interface, ip, awg_gw_v4
                    ));
                    filter_rules.push(format!(
                        "pass in quick on {} inet proto tcp from {}/32 to {} port 53 keep state",
                        g.awg_interface, ip, awg_gw_v4
                    ));
                }
                if route.mode == "exit_node" && active_family == "ipv6_only" && !has_split {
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
                    if route.mode == "exit_node" {
                        filter_rules.push(format!(
                            "block drop in quick on {} inet proto udp from {}/32 to !{{ 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 }}",
                            g.awg_interface, ip
                        ));
                    } else {
                        // Split-routed with direct catch-all: drop QUIC UDP/443 so browsers fall back to TCP/443 TLS for SNI routing.
                        filter_rules.push(format!(
                            "block drop in quick on {} inet proto udp from {}/32 to !{{ 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16 }} port 443",
                            g.awg_interface, ip
                        ));
                    }
                }
                if has_v6 && is_safe_pf_host(ip6) {
                    if route.mode == "exit_node" && active_family == "ipv4_only" && !has_split {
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
                        if route.mode == "exit_node" {
                            filter_rules.push(format!(
                                "block drop in quick on {} inet6 proto udp from {}/128 to !{{ fc00::/7, fe80::/10 }}",
                                g.awg_interface, ip6
                            ));
                        } else {
                            filter_rules.push(format!(
                                "block drop in quick on {} inet6 proto udp from {}/128 to !{{ fc00::/7, fe80::/10 }} port 443",
                                g.awg_interface, ip6
                            ));
                        }
                    }
                }
            }
        }
    }

    // Allow DNS (UDP + TCP port 53) to the router ad-blocker IP for opted-in AWG peers.
    let adblock_status = crate::config::detect_router_adblock(g);
    if adblock_status.available
        && is_safe_pf_iface(&g.awg_interface)
        && is_safe_pf_host(&adblock_status.dns_ip)
    {
        for client in cfg.clients.values() {
            if client_block_reason_for_cfg(cfg, client, usage, now_secs).is_some()
                || !client.enable_awg
                || client.awg_address.is_empty()
                || !crate::config::adblock_active_for_client(g, client, &adblock_status)
            {
                continue;
            }
            let ip = client.awg_address.split('/').next().unwrap_or(&client.awg_address);
            if !is_safe_pf_host(ip) {
                continue;
            }
            let udp_rule = format!(
                "pass in quick on {} inet proto udp from {}/32 to {} port 53 keep state",
                g.awg_interface, ip, adblock_status.dns_ip
            );
            let tcp_rule = format!(
                "pass in quick on {} inet proto tcp from {}/32 to {} port 53 keep state",
                g.awg_interface, ip, adblock_status.dns_ip
            );
            if !filter_rules.contains(&udp_rule) {
                filter_rules.push(udp_rule);
            }
            if !filter_rules.contains(&tcp_rule) {
                filter_rules.push(tcp_rule);
            }
        }
    }

    let mut out = String::from("# Managed by OPNsense Stealth Tunnels — PF Anchor\n");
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

    #[test]
    fn split_routing_profile_multi_protocol_mixed_or_and_pf_quic_fallback() {
        use crate::config::{RoutingListConfig, RoutingProfileConfig};
        let mut cfg = PluginConfig::default();
        cfg.general.xray_enabled = true;
        cfg.general.hysteria_enabled = true;
        cfg.general.awg_enabled = true;
        cfg.general.awg_exit_bridge_enabled = true;
        cfg.general.awg_interface = "awg0".into();
        cfg.general.awg_exit_tproxy_port = 12345;
        cfg.general.awg_subnet = "10.66.66.1/24".into();

        cfg.exit_nodes.insert("en-us".into(), ExitNodeConfig {
            uuid: "en-us".into(), enabled: true, tag: "us-res".into(),
            protocol: "socks5".into(), host: "198.51.100.1".into(), port: 1080,
            udp_enabled: true, ip_family: "dual_stack".into(), ..Default::default()
        });
        cfg.exit_nodes.insert("en-jp".into(), ExitNodeConfig {
            uuid: "en-jp".into(), enabled: true, tag: "jp-tok".into(),
            protocol: "socks5".into(), host: "203.0.113.1".into(), port: 1080,
            udp_enabled: true, ip_family: "dual_stack".into(), ..Default::default()
        });
        cfg.exit_nodes.insert("en-sg".into(), ExitNodeConfig {
            uuid: "en-sg".into(), enabled: true, tag: "sg-def".into(),
            protocol: "socks5".into(), host: "192.0.2.1".into(), port: 1080,
            udp_enabled: true, ip_family: "dual_stack".into(), ..Default::default()
        });

        cfg.routing_lists.insert("rl-jp".into(), RoutingListConfig {
            uuid: "rl-jp".into(), enabled: true, name: "JP Test".into(), tag: "jp-test".into(),
            source_type: "inline".into(), inline_entries: "133.242.0.0/16\nyahoo.co.jp".into(),
            ..Default::default()
        });

        cfg.routing_profiles.insert("rp-1".into(), RoutingProfileConfig {
            uuid: "rp-1".into(), enabled: true, name: "AI US + JP Split".into(),
            default_action: "client_default".into(), allow_self_service: true,
            rules_json: serde_json::json!([
                { "enabled": true, "list": "ai/anthropic", "action": "exit_node", "exit_node": "en-us" },
                { "enabled": true, "list": "custom/jp-test", "action": "exit_node", "exit_node": "en-jp" },
                { "enabled": true, "list": "adblock-privacy/ads-oisd-small", "action": "block" }
            ]).to_string(),
            ..Default::default()
        });

        // Two clients share rp-1 with client_default but DIFFERENT default exit nodes
        cfg.clients.insert("c1".into(), ClientConfig {
            uuid: "c1".into(), enabled: true, name: "alice".into(),
            enable_vless: true, vless_uuid: "11111111-1111-1111-1111-111111111111".into(),
            enable_hysteria: true, hysteria_username: "alice".into(), hysteria_password: "pw".into(),
            enable_awg: true, awg_address: "10.66.66.2/32".into(),
            exit_node: "en-sg".into(), routing_profile: "rp-1".into(), ..Default::default()
        });
        cfg.clients.insert("c2".into(), ClientConfig {
            uuid: "c2".into(), enabled: true, name: "bob".into(),
            enable_vless: true, vless_uuid: "22222222-2222-2222-2222-222222222222".into(),
            enable_hysteria: true, hysteria_username: "bob".into(), hysteria_password: "pw".into(),
            enable_awg: true, awg_address: "10.66.66.3/32".into(),
            exit_node: "".into(), routing_profile: "rp-1".into(), ..Default::default()
        });

        let health = BTreeMap::new();
        let usage = BTreeMap::new();
        let now = 1_700_000_000;

        let xr = render_xray_config(&cfg, &health, &usage, now);
        assert_eq!(xr["routing"]["domainStrategy"], "IPIfNonMatch");
        let inbounds = xr["inbounds"].as_array().unwrap();
        let vless_in = inbounds.iter().find(|i| i["tag"] == "vless-reality").unwrap();
        assert_eq!(vless_in["sniffing"]["routeOnly"], true);
        let hy_inbounds: Vec<_> = inbounds
            .iter()
            .filter(|i| i["tag"].as_str().unwrap_or("").starts_with("hy2-route-"))
            .collect();
        assert_eq!(hy_inbounds.len(), 2, "distinct client_default catch-alls need distinct Hy2 bridges");

        let rules = xr["routing"]["rules"].as_array().unwrap();
        // Verify mixed list (custom/jp-test & ai/anthropic) emits separate domain and ip rules (never both in one rule)
        for r in rules {
            assert!(!(r.get("domain").is_some() && r.get("ip").is_some()),
                "Xray rule must not combine domain and ip (AND semantics): {}", r);
        }
        assert!(rules.iter().any(|r| r["outboundTag"] == "exit-us-res" && r.get("domain").is_some()));
        assert!(rules.iter().any(|r| r["outboundTag"] == "exit-jp-tok" && r.get("ip").is_some()));
        assert!(rules.iter().any(|r| r["outboundTag"] == "block" && r.get("domain").is_some()));

        // Hysteria2 YAML must declare outbounds for every hy2-route-* referenced by acl.rules
        let hy = render_hysteria_yaml(&cfg, &health, &usage, now);
        assert!(hy.contains("127.0.0.1:10950"));
        assert!(hy.contains("127.0.0.1:10951"));
        assert!(hy.contains("auth.id == \\\"alice\\\""));
        assert!(hy.contains("auth.id == \\\"bob\\\""));
        assert!(hy.contains("type: socks5"));

        // PF anchor: bob (split-routed with direct catch-all) gets TCP rdr + UDP/443 QUIC block, NOT full UDP block
        let pf = render_pf_anchor(&cfg, &health, &usage, now);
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
        assert!(pf.contains("rdr pass on awg0 inet proto tcp from 10.66.66.3/32"));
        assert!(pf.contains("proto udp from 10.66.66.3/32") && pf.contains("port 443"));
        assert!(pf.contains("pass in quick on awg0 inet proto tcp from 10.66.66.3/32 to 10.66.66.1 port 53"));
    }

    #[test]
    fn manual_inline_rule_renders_mixed_domain_and_ip_rules() {
        use crate::config::RoutingProfileConfig;
        let mut cfg = PluginConfig::default();
        cfg.general.xray_enabled = true;
        cfg.general.awg_subnet = "10.66.66.1/24".into();
        cfg.exit_nodes.insert("en-jp".into(), ExitNodeConfig {
            uuid: "en-jp".into(), enabled: true, name: "JP".into(), tag: "jp-tok".into(),
            protocol: "socks5".into(), host: "1.2.3.4".into(), port: 1080, ..Default::default()
        });
        cfg.routing_profiles.insert("rp-manual".into(), RoutingProfileConfig {
            uuid: "rp-manual".into(),
            enabled: true,
            name: "Manual Split".into(),
            default_action: "direct".into(),
            rules_json: serde_json::json!([
                {
                    "enabled": true,
                    "list": "manual",
                    "label": "My Custom Targets",
                    "entries": ["example.jp", "full:exact.jp", "203.0.113.0/24", "2001:db8::/32"],
                    "action": "exit_node",
                    "exit_node": "en-jp",
                    "failover_policy": "inherit"
                }
            ]).to_string(),
            ..Default::default()
        });
        cfg.clients.insert("c1".into(), ClientConfig {
            uuid: "c1".into(), enabled: true, name: "alice".into(),
            enable_vless: true, vless_uuid: "11111111-1111-1111-1111-111111111111".into(),
            routing_profile: "rp-manual".into(), ..Default::default()
        });

        let xr = render_xray_config(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        assert_eq!(xr["routing"]["domainStrategy"], "IPIfNonMatch");
        let rules = xr["routing"]["rules"].as_array().unwrap();
        let has_domain = rules.iter().any(|r| {
            r["outboundTag"] == "exit-jp-tok"
                && r["domain"].as_array().map(|a| {
                    a.iter().any(|v| v == "domain:example.jp") && a.iter().any(|v| v == "full:exact.jp")
                }).unwrap_or(false)
        });
        let has_ip = rules.iter().any(|r| {
            r["outboundTag"] == "exit-jp-tok"
                && r["ip"].as_array().map(|a| {
                    a.iter().any(|v| v == "203.0.113.0/24") && a.iter().any(|v| v == "2001:db8::/32")
                }).unwrap_or(false)
        });
        assert!(has_domain, "expected domain rule for manual inline entries");
        assert!(has_ip, "expected IP rule for manual inline entries");
        assert!(crate::lists_sync::referenced_list_refs(&cfg).is_empty(),
            "manual inline rules must not be added to remote sync refs");
    }

    #[test]
    fn optional_vpn_adblock_gating_and_enforcement() {
        let mut cfg = PluginConfig::default();
        cfg.general.public_host = "vpn.example.com".into();
        cfg.general.awg_enabled = true;
        cfg.general.awg_public_key = "server-pub".into();
        cfg.general.awg_subnet = "10.66.66.1/24".into();
        cfg.general.awg_dns = "1.1.1.1, 8.8.8.8".into();
        cfg.general.awg_interface = "awg0".into();
        cfg.general.xray_enabled = true;
        cfg.general.awg_exit_bridge_enabled = false;

        let c_on = ClientConfig {
            uuid: "c-on".into(),
            enabled: true,
            name: "adblock-on".into(),
            enable_vless: true,
            enable_awg: true,
            enable_adblock: true,
            vless_uuid: "11111111-1111-1111-1111-111111111111".into(),
            awg_private_key: "priv-on".into(),
            awg_address: "10.66.66.10/32".into(),
            ..Default::default()
        };
        let c_off = ClientConfig {
            uuid: "c-off".into(),
            enabled: true,
            name: "adblock-off".into(),
            enable_vless: true,
            enable_awg: true,
            enable_adblock: false,
            vless_uuid: "22222222-2222-2222-2222-222222222222".into(),
            awg_private_key: "priv-off".into(),
            awg_address: "10.66.66.11/32".into(),
            ..Default::default()
        };
        cfg.clients.insert("c-on".into(), c_on.clone());
        cfg.clients.insert("c-off".into(), c_off.clone());

        // 1) Disabled mode: no ad-block enforcement anywhere even for opted-in client
        cfg.general.adblock_mode = "disabled".into();
        let awg_dis = crate::exporter::build_awg_conf(&cfg.general, &c_on).unwrap();
        assert!(awg_dis.contains("DNS = 1.1.1.1, 8.8.8.8"));
        let pf_dis = render_pf_anchor(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        assert!(!pf_dis.contains("10.66.66.10/32 to 10.66.66.1 port 53"));
        let xr_dis = render_xray_config(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        let has_ab_rule_dis = xr_dis["routing"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["outboundTag"] == "block" && r.get("domain").is_some());
        assert!(!has_ab_rule_dis);
        let clash_dis = crate::exporter::build_clash_yaml(&cfg.general, &[(&c_on, None)], &[]);
        assert!(!clash_dis.contains("ads-oisd-small"));
        let sb_dis = crate::exporter::build_singbox_subscription(&cfg.general, &[(&c_on, None)], &[]);
        assert!(!sb_dis.to_string().contains("ads-oisd-small"));

        // 2) Enabled mode (default AWG gateway IP): applies only to opted-in client
        cfg.general.adblock_mode = "enabled".into();
        let awg_on = crate::exporter::build_awg_conf(&cfg.general, &c_on).unwrap();
        let awg_off = crate::exporter::build_awg_conf(&cfg.general, &c_off).unwrap();
        assert!(awg_on.contains("DNS = 10.66.66.1\n"));
        assert!(awg_off.contains("DNS = 1.1.1.1, 8.8.8.8\n"));

        let wg_on = crate::exporter::build_wg_plain_conf(&cfg.general, &c_on).unwrap();
        assert!(wg_on.contains("DNS = 10.66.66.1\n"));

        let pf_on = render_pf_anchor(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        assert!(pf_on.contains("pass in quick on awg0 inet proto udp from 10.66.66.10/32 to 10.66.66.1 port 53 keep state"));
        assert!(pf_on.contains("pass in quick on awg0 inet proto tcp from 10.66.66.10/32 to 10.66.66.1 port 53 keep state"));
        assert!(!pf_on.contains("10.66.66.11/32"));

        let clash_on = crate::exporter::build_clash_yaml(&cfg.general, &[(&c_on, None)], &[]);
        assert!(clash_on.contains("RULE-SET,ads-oisd-small,REJECT"));

        let sb_on = crate::exporter::build_singbox_subscription(&cfg.general, &[(&c_on, None)], &[]);
        let sb_rules = sb_on["route"]["rules"].as_array().unwrap();
        assert!(sb_rules.iter().any(|r| {
            r["action"] == "reject"
                && r["rule_set"].as_array().map(|a| a.iter().any(|v| v == "ads-oisd-small")).unwrap_or(false)
        }));

        let xr_on = render_xray_config(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        let on_email = xray_client_email(&c_on);
        let off_email = xray_client_email(&c_off);
        let ab_rule = xr_on["routing"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["outboundTag"] == "block" && r.get("domain").is_some())
            .expect("expected Xray adblock rule");
        let users = ab_rule["user"].as_array().unwrap();
        assert!(users.iter().any(|u| u == &on_email));
        assert!(!users.iter().any(|u| u == &off_email));

        // 3) Custom adblock_dns_server override
        cfg.general.adblock_dns_server = "192.168.30.1".into();
        let awg_custom = crate::exporter::build_awg_conf(&cfg.general, &c_on).unwrap();
        assert!(awg_custom.contains("DNS = 192.168.30.1\n"));
        let pf_custom = render_pf_anchor(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        assert!(pf_custom.contains("from 10.66.66.10/32 to 192.168.30.1 port 53"));
    }

    #[test]
    fn exit_node_tls_chaining_psk_and_pf_skip() {
        let mut cfg = PluginConfig::default();
        cfg.general.xray_enabled = true;
        cfg.general.hysteria_enabled = false;

        let underlay = ExitNodeConfig {
            uuid: "u-mesh".into(),
            enabled: true,
            tag: "mesh-uk".into(),
            protocol: "vless_reality".into(),
            host: "uk.example.com".into(),
            port: 443,
            vless_uuid: "11111111-1111-4111-8111-111111111111".into(),
            max_connections: 100,
            ..Default::default()
        };
        let overlay = ExitNodeConfig {
            uuid: "u-https".into(),
            enabled: true,
            tag: "pc-us".into(),
            protocol: "https".into(),
            host: "proxy.example.com".into(),
            port: 8443,
            tls_sni: "sni.example.com".into(),
            tls_insecure: true,
            via_exit_node: "u-mesh".into(),
            max_connections: 50,
            ..Default::default()
        };
        let socks_tls = ExitNodeConfig {
            uuid: "u-socks".into(),
            enabled: true,
            tag: "socks-tls".into(),
            protocol: "socks5_tls".into(),
            host: "s5.example.com".into(),
            port: 1081,
            ..Default::default()
        };
        let cycle_bad = ExitNodeConfig {
            uuid: "u-cycle".into(),
            enabled: true,
            tag: "cycle-bad".into(),
            protocol: "http".into(),
            host: "c.example.com".into(),
            port: 8080,
            via_exit_node: "u-https".into(), // 3rd hop rejected
            ..Default::default()
        };
        let wg = ExitNodeConfig {
            uuid: "u-wg".into(),
            enabled: true,
            tag: "wg-de".into(),
            protocol: "warp".into(),
            host: "162.159.192.1".into(),
            port: 2408,
            warp_private_key: "PRIV".into(),
            warp_peer_public_key: "PUB".into(),
            warp_preshared_key: "PSK123".into(),
            ..Default::default()
        };
        cfg.exit_nodes.insert("u-mesh".into(), underlay);
        cfg.exit_nodes.insert("u-https".into(), overlay);
        cfg.exit_nodes.insert("u-socks".into(), socks_tls);
        cfg.exit_nodes.insert("u-cycle".into(), cycle_bad);
        cfg.exit_nodes.insert("u-wg".into(), wg);

        let xray = render_xray_config(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        let obs = xray["outbounds"].as_array().unwrap();
        let ob_https = obs.iter().find(|o| o["tag"] == "exit-pc-us").unwrap();
        assert_eq!(ob_https["protocol"], "http");
        assert_eq!(ob_https["streamSettings"]["security"], "tls");
        assert_eq!(ob_https["streamSettings"]["tlsSettings"]["serverName"], "sni.example.com");
        assert_eq!(ob_https["streamSettings"]["tlsSettings"]["allowInsecure"], true);
        assert_eq!(ob_https["streamSettings"]["sockopt"]["dialerProxy"], "exit-mesh-uk");

        let ob_s5 = obs.iter().find(|o| o["tag"] == "exit-socks-tls").unwrap();
        assert_eq!(ob_s5["protocol"], "socks");
        assert_eq!(ob_s5["streamSettings"]["security"], "tls");
        assert_eq!(ob_s5["streamSettings"]["tlsSettings"]["serverName"], "s5.example.com");

        let ob_cycle = obs.iter().find(|o| o["tag"] == "exit-cycle-bad").unwrap();
        assert!(ob_cycle.get("streamSettings").is_none());

        let ob_wg = obs.iter().find(|o| o["tag"] == "exit-wg-de").unwrap();
        assert_eq!(ob_wg["settings"]["peers"][0]["preSharedKey"], "PSK123");

        // Bridges rendered even when Hysteria2 is disabled (for end-to-end probing).
        let inbs = xray["inbounds"].as_array().unwrap();
        assert!(inbs.iter().any(|i| i["tag"] == "hy2-bridge-pc-us"));
        assert!(inbs.iter().any(|i| i["tag"] == "hy2-bridge-socks-tls"));

        // PF anchor skips direct WAN state cap for chained overlay node, keeps underlay cap.
        let pf = render_pf_anchor(&cfg, &BTreeMap::new(), &BTreeMap::new(), 1_700_000_000);
        assert!(pf.contains("to uk.example.com port 443 keep state (max 100)"));
        assert!(!pf.contains("to proxy.example.com port 8443"));
    }
}
