use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PluginConfig {
    pub general: GeneralConfig,
    pub exit_nodes: BTreeMap<String, ExitNodeConfig>,
    pub users: BTreeMap<String, UserConfig>,
    pub clients: BTreeMap<String, ClientConfig>,
    pub mesh_peers: BTreeMap<String, MeshPeerConfig>,
    pub backup_servers: BTreeMap<String, BackupServerConfig>,
    #[serde(default)]
    pub routing_lists: BTreeMap<String, RoutingListConfig>,
    #[serde(default)]
    pub routing_profiles: BTreeMap<String, RoutingProfileConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub enabled: bool,
    pub public_host: String,
    // Xray VLESS + Reality
    pub xray_enabled: bool,
    pub xray_binary: String,
    pub xray_config_path: String,
    pub xray_port: u16,
    pub xray_fallback_port: u16,
    pub xray_api_port: u16,
    pub xray_reality_dest: String,
    pub xray_reality_sni: String,
    pub xray_reality_private_key: String,
    pub xray_reality_public_key: String,
    pub xray_reality_short_ids: String,
    pub xray_fingerprint: String,
    pub xray_xhttp_enabled: bool,
    pub xray_xhttp_path: String,
    // Hysteria2
    pub hysteria_enabled: bool,
    pub hysteria_binary: String,
    pub hysteria_config_path: String,
    pub hysteria_port: u16,
    pub hysteria_port_hopping: String,
    pub hysteria_cert_path: String,
    pub hysteria_key_path: String,
    pub hysteria_cert_ref: String,
    pub hysteria_up_mbps: u32,
    pub hysteria_down_mbps: u32,
    pub hysteria_obfs_password: String,
    pub hysteria_masquerade_url: String,
    pub hysteria_stats_listen: String,
    pub hysteria_stats_secret: String,
    // AmneziaWG
    pub awg_enabled: bool,
    pub awg_interface: String,
    pub awg_config_path: String,
    pub awg_port: u16,
    pub awg_subnet: String,
    pub awg_subnet_v6: String,
    pub ipv6_enabled: bool,
    pub ipv6_egress_mode: String,
    pub sub_routing_profile: String,
    pub sub_block_quic: bool,
    pub sub_preset_lists: String,
    #[serde(default)]
    pub lists_auto_sync_enabled: bool,
    #[serde(default)]
    pub portal_allow_routing_profile_pick: bool,
    #[serde(default = "default_adblock_mode")]
    pub adblock_mode: String,
    #[serde(default)]
    pub adblock_dns_server: String,
    #[serde(default)]
    pub adblock_default_enabled: bool,
    pub awg_dns: String,
    pub awg_mtu: u16,
    pub awg_private_key: String,
    pub awg_public_key: String,
    pub awg_jc: u32,
    pub awg_jmin: u32,
    pub awg_jmax: u32,
    pub awg_s1: u32,
    pub awg_s2: u32,
    pub awg_h1: String,
    pub awg_h2: String,
    pub awg_h3: String,
    pub awg_h4: String,
    pub awg_i1: String,
    pub awg_i2: String,
    pub awg_i3: String,
    pub awg_i4: String,
    pub awg_i5: String,
    // Exit Node Failover & Bridge
    pub exit_healthcheck_enabled: bool,
    pub exit_healthcheck_interval: u64,
    pub exit_failover_policy: String,
    pub awg_exit_bridge_enabled: bool,
    pub awg_exit_tproxy_port: u16,
    // Self-Service Portal
    pub portal_enabled: bool,
    pub portal_listen_host: String,
    pub portal_listen_port: u16,
    pub portal_public_url: String,
    pub portal_auth_server: String,
    pub portal_allow_client_create: bool,
    pub portal_allow_exit_node_pick: bool,
    pub portal_default_max_clients: u32,
    pub portal_forward_auth_enabled: bool,
    pub portal_forward_auth_header: String,
    // Residential Router Mesh
    pub mesh_enabled: bool,
    pub mesh_listen_host: String,
    pub mesh_listen_port: u16,
    pub mesh_public_url: String,
    pub mesh_node_name: String,
    pub mesh_country_code: String,
    pub mesh_city: String,
    pub mesh_ip_family: String,
    pub mesh_max_connections: u32,
    pub mesh_max_bandwidth_mbps: u32,
    pub mesh_sync_interval: u64,
    // Notifications & Observability
    pub notify_webhook_url: String,
    pub notify_telegram_bot_token: String,
    pub notify_telegram_chat_id: String,
    pub notify_on_failover: bool,
    pub notify_on_quota: bool,
    pub notify_on_auth_alert: bool,
    pub metrics_enabled: bool,
    // Email / SMTP (User Invitations)
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_security: String,
    pub smtp_username: String,
    pub smtp_password: String,
    pub smtp_from: String,
    pub invite_ttl_hours: u64,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            public_host: String::new(),
            xray_enabled: true,
            xray_binary: "/usr/local/bin/xray".into(),
            xray_config_path: "/usr/local/etc/xray/config.json".into(),
            xray_port: 443,
            xray_fallback_port: 2053,
            xray_api_port: 10085,
            xray_reality_dest: "www.cloudflare.com:443".into(),
            xray_reality_sni: "www.cloudflare.com".into(),
            xray_reality_private_key: String::new(),
            xray_reality_public_key: String::new(),
            xray_reality_short_ids: "a1b2c3d4".into(),
            xray_fingerprint: "chrome".into(),
            xray_xhttp_enabled: false,
            xray_xhttp_path: "/xhttp".into(),
            hysteria_enabled: true,
            hysteria_binary: "/usr/local/bin/hysteria".into(),
            hysteria_config_path: "/usr/local/etc/hysteria/config.yaml".into(),
            hysteria_port: 8443,
            hysteria_port_hopping: String::new(),
            hysteria_cert_path: "/var/db/hysteria-acme/fullchain.pem".into(),
            hysteria_key_path: "/var/db/hysteria-acme/privkey.pem".into(),
            hysteria_cert_ref: String::new(),
            hysteria_up_mbps: 0,
            hysteria_down_mbps: 0,
            hysteria_obfs_password: String::new(),
            hysteria_masquerade_url: "https://www.cloudflare.com".into(),
            hysteria_stats_listen: "127.0.0.1:9999".into(),
            hysteria_stats_secret: String::new(),
            awg_enabled: true,
            awg_interface: "awg0".into(),
            awg_config_path: "/usr/local/etc/amnezia/awg0.conf".into(),
            awg_port: 443,
            awg_subnet: "10.66.66.1/24".into(),
            awg_subnet_v6: String::new(),
            ipv6_enabled: false,
            ipv6_egress_mode: "ipv4_only".into(),
            sub_routing_profile: "cn_whitelist".into(),
            sub_block_quic: true,
            sub_preset_lists: String::new(),
            lists_auto_sync_enabled: true,
            portal_allow_routing_profile_pick: true,
            adblock_mode: default_adblock_mode(),
            adblock_dns_server: String::new(),
            adblock_default_enabled: false,
            awg_dns: "1.1.1.1, 8.8.8.8".into(),
            awg_mtu: 1280,
            awg_private_key: String::new(),
            awg_public_key: String::new(),
            awg_jc: 4,
            awg_jmin: 40,
            awg_jmax: 70,
            awg_s1: 0,
            awg_s2: 0,
            awg_h1: "1".into(),
            awg_h2: "2".into(),
            awg_h3: "3".into(),
            awg_h4: "4".into(),
            awg_i1: String::new(),
            awg_i2: String::new(),
            awg_i3: String::new(),
            awg_i4: String::new(),
            awg_i5: String::new(),
            exit_healthcheck_enabled: true,
            exit_healthcheck_interval: 60,
            exit_failover_policy: "fallback_then_direct".into(),
            awg_exit_bridge_enabled: true,
            awg_exit_tproxy_port: 12345,
            portal_enabled: false,
            portal_listen_host: "127.0.0.1".into(),
            portal_listen_port: 8444,
            portal_public_url: String::new(),
            portal_auth_server: "Local Database".into(),
            portal_allow_client_create: true,
            portal_allow_exit_node_pick: true,
            portal_default_max_clients: 5,
            portal_forward_auth_enabled: false,
            portal_forward_auth_header: "Remote-User".into(),
            mesh_enabled: false,
            mesh_listen_host: "127.0.0.1".into(),
            mesh_listen_port: 8445,
            mesh_public_url: String::new(),
            mesh_node_name: String::new(),
            mesh_country_code: "US".into(),
            mesh_city: String::new(),
            mesh_ip_family: "ipv4_only".into(),
            mesh_max_connections: 0,
            mesh_max_bandwidth_mbps: 0,
            mesh_sync_interval: 60,
            notify_webhook_url: String::new(),
            notify_telegram_bot_token: String::new(),
            notify_telegram_chat_id: String::new(),
            notify_on_failover: true,
            notify_on_quota: true,
            notify_on_auth_alert: true,
            metrics_enabled: false,
            smtp_host: String::new(),
            smtp_port: 587,
            smtp_security: "starttls".into(),
            smtp_username: String::new(),
            smtp_password: String::new(),
            smtp_from: String::new(),
            invite_ttl_hours: 72,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExitNodeConfig {
    pub uuid: String,
    pub enabled: bool,
    pub name: String,
    pub tag: String,
    pub country_code: String,
    pub country_name: String,
    pub city: String,
    pub provider_type: String,
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub udp_enabled: bool,
    pub ip_family: String,
    pub max_bandwidth_mbps: u32,
    pub max_connections: u32,
    pub overload_action: String,
    pub fallback_exit_node: String,
    #[serde(default)]
    pub via_exit_node: String,
    #[serde(default)]
    pub tls_sni: String,
    #[serde(default)]
    pub tls_insecure: bool,
    #[serde(default)]
    pub external_source: String,
    #[serde(default)]
    pub external_ref: String,
    pub priority: u32,
    pub allow_self_service: bool,
    pub health_check_url: String,
    // Residential Router Mesh & VLESS+Reality outbound fields
    pub mesh_peer_id: String,
    pub mesh_api_url: String,
    pub mesh_api_secret: String,
    pub vless_uuid: String,
    pub vless_reality_public_key: String,
    pub vless_reality_sni: String,
    pub vless_reality_short_id: String,
    pub vless_fingerprint: String,
    pub vless_fallback_port: u16,
    // Cloudflare WARP (WireGuard) outbound fields
    pub warp_private_key: String,
    pub warp_peer_public_key: String,
    #[serde(default)]
    pub warp_preshared_key: String,
    pub warp_local_address: String,
    pub warp_reserved: String,
    pub warp_mtu: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MeshPeerConfig {
    pub uuid: String,
    pub enabled: bool,
    pub peer_id: String,
    pub peer_name: String,
    pub peer_api_url: String,
    pub shared_secret: String,
    pub vless_uuid: String,
    pub max_connections: u32,
    pub max_bandwidth_mbps: u32,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BackupServerConfig {
    pub uuid: String,
    pub enabled: bool,
    pub name: String,
    pub provider_type: String,
    pub address: String,
    pub port: u16,
    pub host: String,
    pub path: String,
    pub uuid_secret: String,
    pub tls: bool,
    pub fingerprint: String,
    pub alpn: String,
    pub custom_uri: String,
    pub priority: u32,
    pub allow_self_service: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserConfig {
    pub uuid: String,
    pub enabled: bool,
    pub username: String,
    pub display_name: String,
    pub email: String,
    pub opnsense_user: String,
    pub max_clients: u32,
    pub quota_gb: u64,
    pub quota_reset_period: String,
    pub quota_reset_day: u32,
    pub max_sub_devices: u32,
    pub allow_exit_nodes: bool,
    pub allowed_exit_nodes: Vec<String>,
    pub allow_backup_servers: bool,
    pub allowed_backup_servers: Vec<String>,
    pub expiry_date: String,
    pub default_exit_node: String,
    pub subscription_token: String,
    #[serde(default)]
    pub allow_routing_profiles: bool,
    #[serde(default)]
    pub allowed_routing_profiles: Vec<String>,
    #[serde(default)]
    pub default_routing_profile: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoutingListConfig {
    pub uuid: String,
    pub enabled: bool,
    pub name: String,
    pub tag: String,
    pub source_type: String,
    pub source_url: String,
    pub format_parser: String,
    pub refresh_interval_hours: u32,
    pub inline_entries: String,
    pub exclude_entries: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoutingRuleSpec {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub list: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub entries: Vec<String>,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub exit_node: String,
    #[serde(default)]
    pub failover_policy: String,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RoutingProfileConfig {
    pub uuid: String,
    pub enabled: bool,
    pub name: String,
    pub description: String,
    pub rules_json: String,
    pub default_action: String,
    pub default_exit_node: String,
    pub allow_self_service: bool,
}

impl RoutingProfileConfig {
    pub fn parsed_rules(&self) -> Vec<RoutingRuleSpec> {
        parse_routing_rules(&self.rules_json)
    }
}

pub fn parse_routing_rules(raw: &str) -> Vec<RoutingRuleSpec> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<RoutingRuleSpec>>(trimmed)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.enabled && !r.list.trim().is_empty())
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClientConfig {
    pub uuid: String,
    pub enabled: bool,
    pub name: String,
    pub owner_user: String,
    pub enable_vless: bool,
    pub enable_hysteria: bool,
    pub enable_awg: bool,
    #[serde(default)]
    pub enable_adblock: bool,
    pub vless_uuid: String,
    pub hysteria_username: String,
    pub hysteria_password: String,
    pub awg_private_key: String,
    pub awg_public_key: String,
    pub awg_preshared_key: String,
    pub awg_address: String,
    pub awg_address_v6: String,
    pub exit_node: String,
    pub fallback_exit_node: String,
    pub exit_failover_override: String,
    pub enable_backup_servers: bool,
    pub backup_servers: Vec<String>,
    pub quota_gb: u64,
    pub quota_reset_period: String,
    pub quota_reset_day: u32,
    pub max_sub_devices: u32,
    pub expiry_date: String,
    pub subscription_token: String,
    #[serde(default)]
    pub routing_profile: String,
    #[serde(default)]
    pub custom_routes_json: String,
}

impl ClientConfig {
    pub fn parsed_custom_routes(&self) -> Vec<RoutingRuleSpec> {
        parse_routing_rules(&self.custom_routes_json)
    }
}

fn as_bool(val: Option<&String>, default: bool) -> bool {
    match val.map(|s| s.trim()) {
        Some("1") | Some("true") | Some("yes") => true,
        Some("0") | Some("false") | Some("no") => false,
        _ => default,
    }
}

fn as_u16(val: Option<&String>, default: u16) -> u16 {
    val.and_then(|s| s.trim().parse::<u16>().ok()).unwrap_or(default)
}

fn as_u32(val: Option<&String>, default: u32) -> u32 {
    val.and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(default)
}

fn as_u64(val: Option<&String>, default: u64) -> u64 {
    val.and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(default)
}

fn as_str(val: Option<&String>, default: &str) -> String {
    val.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Parse OPNsense `/conf/config.xml` and extract `<OPNsense><StealthTunnels>...</StealthTunnels></OPNsense>`.
pub fn load_from_opnsense_xml<P: AsRef<Path>>(path: P) -> Result<PluginConfig, String> {
    let xml = fs::read_to_string(path.as_ref())
        .map_err(|e| format!("failed to read {}: {}", path.as_ref().display(), e))?;
    parse_opnsense_xml(&xml)
}

pub fn parse_opnsense_xml(xml: &str) -> Result<PluginConfig, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut cfg = PluginConfig::default();
    let mut stack: Vec<String> = Vec::new();
    let mut cur_uuid: Option<String> = None;
    let mut cur_map: BTreeMap<String, String> = BTreeMap::new();
    let mut general_map: BTreeMap<String, String> = BTreeMap::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let mut uuid_attr = None;
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == b"uuid" {
                        uuid_attr = Some(String::from_utf8_lossy(&attr.value).to_string());
                    }
                }
                stack.push(name.clone());
                let path = stack.join("/");
                if path.ends_with("OPNsense/StealthTunnels/exitnodes/exitnodes/exitnode")
                    || path.ends_with("OPNsense/StealthTunnels/users/users/user")
                    || path.ends_with("OPNsense/StealthTunnels/clients/clients/client")
                    || path.ends_with("OPNsense/StealthTunnels/meshpeers/meshpeers/peer")
                    || path.ends_with("OPNsense/StealthTunnels/backupservers/backupservers/backupserver")
                    || path.ends_with("OPNsense/StealthTunnels/routinglists/lists/list")
                    || path.ends_with("OPNsense/StealthTunnels/routingprofiles/profiles/profile")
                {
                    cur_uuid = uuid_attr;
                    cur_map.clear();
                }
            }
            Ok(Event::Text(e)) => {
                let text = e.unescape().unwrap_or_default().to_string();
                let path = stack.join("/");
                if let Some(leaf) = stack.last() {
                    if path.contains("OPNsense/StealthTunnels/general/") && stack.len() >= 4 {
                        general_map.entry(leaf.clone()).or_default().push_str(&text);
                    } else if cur_uuid.is_some() {
                        cur_map.entry(leaf.clone()).or_default().push_str(&text);
                    }
                }
            }
            Ok(Event::CData(e)) => {
                let text = String::from_utf8_lossy(e.as_ref()).to_string();
                let path = stack.join("/");
                if let Some(leaf) = stack.last() {
                    if path.contains("OPNsense/StealthTunnels/general/") && stack.len() >= 4 {
                        general_map.entry(leaf.clone()).or_default().push_str(&text);
                    } else if cur_uuid.is_some() {
                        cur_map.entry(leaf.clone()).or_default().push_str(&text);
                    }
                }
            }
            Ok(Event::End(_)) => {
                let path = stack.join("/");
                if path.ends_with("OPNsense/StealthTunnels/exitnodes/exitnodes/exitnode") {
                    if let Some(uuid) = cur_uuid.take() {
                        let node = ExitNodeConfig {
                            uuid: uuid.clone(),
                            enabled: as_bool(cur_map.get("enabled"), true),
                            name: as_str(cur_map.get("name"), &uuid),
                            tag: as_str(cur_map.get("tag"), &uuid),
                            country_code: as_str(cur_map.get("country_code"), "US").to_uppercase(),
                            country_name: as_str(cur_map.get("country_name"), ""),
                            city: as_str(cur_map.get("city"), ""),
                            provider_type: as_str(cur_map.get("provider_type"), "residential"),
                            protocol: as_str(cur_map.get("protocol"), "socks5").to_lowercase(),
                            host: as_str(cur_map.get("host"), ""),
                            port: as_u16(cur_map.get("port"), 1080),
                            username: as_str(cur_map.get("username"), ""),
                            password: as_str(cur_map.get("password"), ""),
                            udp_enabled: as_bool(cur_map.get("udp_enabled"), true),
                            ip_family: as_str(cur_map.get("ip_family"), "ipv4_only"),
                            max_bandwidth_mbps: as_u32(cur_map.get("max_bandwidth_mbps"), 0),
                            max_connections: as_u32(cur_map.get("max_connections"), 0),
                            overload_action: as_str(cur_map.get("overload_action"), "failover_next"),
                            fallback_exit_node: as_str(cur_map.get("fallback_exit_node"), ""),
                            via_exit_node: as_str(cur_map.get("via_exit_node"), ""),
                            tls_sni: as_str(cur_map.get("tls_sni"), ""),
                            tls_insecure: as_bool(cur_map.get("tls_insecure"), false),
                            external_source: as_str(cur_map.get("external_source"), "manual"),
                            external_ref: as_str(cur_map.get("external_ref"), ""),
                            priority: as_u32(cur_map.get("priority"), 100),
                            allow_self_service: as_bool(cur_map.get("allow_self_service"), true),
                            health_check_url: as_str(
                                cur_map.get("health_check_url"),
                                "https://1.1.1.1/cdn-cgi/trace",
                            ),
                            mesh_peer_id: as_str(cur_map.get("mesh_peer_id"), ""),
                            mesh_api_url: as_str(cur_map.get("mesh_api_url"), ""),
                            mesh_api_secret: as_str(cur_map.get("mesh_api_secret"), ""),
                            vless_uuid: as_str(cur_map.get("vless_uuid"), ""),
                            vless_reality_public_key: as_str(cur_map.get("vless_reality_public_key"), ""),
                            vless_reality_sni: as_str(cur_map.get("vless_reality_sni"), "www.cloudflare.com"),
                            vless_reality_short_id: as_str(cur_map.get("vless_reality_short_id"), ""),
                            vless_fingerprint: as_str(cur_map.get("vless_fingerprint"), "chrome"),
                            vless_fallback_port: as_u16(cur_map.get("vless_fallback_port"), 0),
                            warp_private_key: as_str(cur_map.get("warp_private_key"), ""),
                            warp_peer_public_key: as_str(cur_map.get("warp_peer_public_key"), ""),
                            warp_preshared_key: as_str(cur_map.get("warp_preshared_key"), ""),
                            warp_local_address: as_str(cur_map.get("warp_local_address"), "172.16.0.2/32"),
                            warp_reserved: as_str(cur_map.get("warp_reserved"), "0,0,0"),
                            warp_mtu: as_u16(cur_map.get("warp_mtu"), 1280),
                        };
                        cfg.exit_nodes.insert(uuid, node);
                    }
                    cur_map.clear();
                } else if path.ends_with("OPNsense/StealthTunnels/users/users/user") {
                    if let Some(uuid) = cur_uuid.take() {
                        let allowed = as_str(cur_map.get("allowed_exit_nodes"), "")
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let allowed_backups = as_str(cur_map.get("allowed_backup_servers"), "")
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let allowed_profiles = as_str(cur_map.get("allowed_routing_profiles"), "")
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let user = UserConfig {
                            uuid: uuid.clone(),
                            enabled: as_bool(cur_map.get("enabled"), true),
                            username: as_str(cur_map.get("username"), ""),
                            display_name: as_str(cur_map.get("display_name"), ""),
                            email: as_str(cur_map.get("email"), ""),
                            opnsense_user: as_str(cur_map.get("opnsense_user"), ""),
                            max_clients: as_u32(cur_map.get("max_clients"), 5),
                            quota_gb: as_u64(cur_map.get("quota_gb"), 0),
                            quota_reset_period: as_str(cur_map.get("quota_reset_period"), "none").to_lowercase(),
                            quota_reset_day: as_u32(cur_map.get("quota_reset_day"), 1),
                            max_sub_devices: as_u32(cur_map.get("max_sub_devices"), 0),
                            allow_exit_nodes: as_bool(cur_map.get("allow_exit_nodes"), true),
                            allowed_exit_nodes: allowed,
                            allow_backup_servers: as_bool(cur_map.get("allow_backup_servers"), false),
                            allowed_backup_servers: allowed_backups,
                            expiry_date: as_str(cur_map.get("expiry_date"), ""),
                            default_exit_node: as_str(cur_map.get("default_exit_node"), ""),
                            subscription_token: as_str(cur_map.get("subscription_token"), ""),
                            allow_routing_profiles: as_bool(cur_map.get("allow_routing_profiles"), true),
                            allowed_routing_profiles: allowed_profiles,
                            default_routing_profile: as_str(cur_map.get("default_routing_profile"), ""),
                        };
                        cfg.users.insert(uuid, user);
                    }
                    cur_map.clear();
                } else if path.ends_with("OPNsense/StealthTunnels/clients/clients/client") {
                    if let Some(uuid) = cur_uuid.take() {
                        let client_backups = as_str(cur_map.get("backup_servers"), "")
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        let client = ClientConfig {
                            uuid: uuid.clone(),
                            enabled: as_bool(cur_map.get("enabled"), true),
                            name: as_str(cur_map.get("name"), &uuid),
                            owner_user: as_str(cur_map.get("owner_user"), ""),
                            enable_vless: as_bool(cur_map.get("enable_vless"), true),
                            enable_hysteria: as_bool(cur_map.get("enable_hysteria"), true),
                            enable_awg: as_bool(cur_map.get("enable_awg"), true),
                            enable_adblock: as_bool(cur_map.get("enable_adblock"), false),
                            vless_uuid: as_str(cur_map.get("vless_uuid"), ""),
                            hysteria_username: as_str(cur_map.get("hysteria_username"), ""),
                            hysteria_password: as_str(cur_map.get("hysteria_password"), ""),
                            awg_private_key: as_str(cur_map.get("awg_private_key"), ""),
                            awg_public_key: as_str(cur_map.get("awg_public_key"), ""),
                            awg_preshared_key: as_str(cur_map.get("awg_preshared_key"), ""),
                            awg_address: as_str(cur_map.get("awg_address"), ""),
                            awg_address_v6: as_str(cur_map.get("awg_address_v6"), ""),
                            exit_node: as_str(cur_map.get("exit_node"), ""),
                            fallback_exit_node: as_str(cur_map.get("fallback_exit_node"), ""),
                            exit_failover_override: as_str(
                                cur_map.get("exit_failover_override"),
                                "inherit",
                            ),
                            enable_backup_servers: as_bool(cur_map.get("enable_backup_servers"), false),
                            backup_servers: client_backups,
                            quota_gb: as_u64(cur_map.get("quota_gb"), 0),
                            quota_reset_period: as_str(cur_map.get("quota_reset_period"), "none").to_lowercase(),
                            quota_reset_day: as_u32(cur_map.get("quota_reset_day"), 1),
                            max_sub_devices: as_u32(cur_map.get("max_sub_devices"), 0),
                            expiry_date: as_str(cur_map.get("expiry_date"), ""),
                            subscription_token: as_str(cur_map.get("subscription_token"), ""),
                            routing_profile: as_str(cur_map.get("routing_profile"), ""),
                            custom_routes_json: as_str(cur_map.get("custom_routes_json"), ""),
                        };
                        cfg.clients.insert(uuid, client);
                    }
                    cur_map.clear();
                } else if path.ends_with("OPNsense/StealthTunnels/meshpeers/meshpeers/peer") {
                    if let Some(uuid) = cur_uuid.take() {
                        let peer = MeshPeerConfig {
                            uuid: uuid.clone(),
                            enabled: as_bool(cur_map.get("enabled"), true),
                            peer_id: as_str(cur_map.get("peer_id"), &uuid),
                            peer_name: as_str(cur_map.get("peer_name"), &uuid),
                            peer_api_url: as_str(cur_map.get("peer_api_url"), ""),
                            shared_secret: as_str(cur_map.get("shared_secret"), ""),
                            vless_uuid: as_str(cur_map.get("vless_uuid"), ""),
                            max_connections: as_u32(cur_map.get("max_connections"), 0),
                            max_bandwidth_mbps: as_u32(cur_map.get("max_bandwidth_mbps"), 0),
                            notes: as_str(cur_map.get("notes"), ""),
                        };
                        cfg.mesh_peers.insert(uuid, peer);
                    }
                    cur_map.clear();
                } else if path.ends_with("OPNsense/StealthTunnels/backupservers/backupservers/backupserver") {
                    if let Some(uuid) = cur_uuid.take() {
                        let bs = BackupServerConfig {
                            uuid: uuid.clone(),
                            enabled: as_bool(cur_map.get("enabled"), true),
                            name: as_str(cur_map.get("name"), &uuid),
                            provider_type: as_str(cur_map.get("provider_type"), "cloudflare_ws"),
                            address: as_str(cur_map.get("address"), ""),
                            port: as_u16(cur_map.get("port"), 443),
                            host: as_str(cur_map.get("host"), ""),
                            path: as_str(cur_map.get("path"), "/?ed=2048"),
                            uuid_secret: as_str(cur_map.get("uuid"), ""),
                            tls: as_bool(cur_map.get("tls"), true),
                            fingerprint: as_str(cur_map.get("fingerprint"), "chrome"),
                            alpn: as_str(cur_map.get("alpn"), "h2,http/1.1"),
                            custom_uri: as_str(cur_map.get("custom_uri"), ""),
                            priority: as_u32(cur_map.get("priority"), 900),
                            allow_self_service: as_bool(cur_map.get("allow_self_service"), true),
                            notes: as_str(cur_map.get("notes"), ""),
                        };
                        cfg.backup_servers.insert(uuid, bs);
                    }
                    cur_map.clear();
                } else if path.ends_with("OPNsense/StealthTunnels/routinglists/lists/list") {
                    if let Some(uuid) = cur_uuid.take() {
                        let rl = RoutingListConfig {
                            uuid: uuid.clone(),
                            enabled: as_bool(cur_map.get("enabled"), true),
                            name: as_str(cur_map.get("name"), &uuid),
                            tag: as_str(cur_map.get("tag"), "").to_ascii_lowercase(),
                            source_type: as_str(cur_map.get("source_type"), "inline").to_lowercase(),
                            source_url: as_str(cur_map.get("source_url"), ""),
                            format_parser: as_str(cur_map.get("format_parser"), "auto").to_lowercase(),
                            refresh_interval_hours: as_u32(cur_map.get("refresh_interval_hours"), 24),
                            inline_entries: as_str(cur_map.get("inline_entries"), ""),
                            exclude_entries: as_str(cur_map.get("exclude_entries"), ""),
                            notes: as_str(cur_map.get("notes"), ""),
                        };
                        cfg.routing_lists.insert(uuid, rl);
                    }
                    cur_map.clear();
                } else if path.ends_with("OPNsense/StealthTunnels/routingprofiles/profiles/profile") {
                    if let Some(uuid) = cur_uuid.take() {
                        let rp = RoutingProfileConfig {
                            uuid: uuid.clone(),
                            enabled: as_bool(cur_map.get("enabled"), true),
                            name: as_str(cur_map.get("name"), &uuid),
                            description: as_str(cur_map.get("description"), ""),
                            rules_json: as_str(cur_map.get("rules_json"), ""),
                            default_action: as_str(cur_map.get("default_action"), "client_default").to_lowercase(),
                            default_exit_node: as_str(cur_map.get("default_exit_node"), ""),
                            allow_self_service: as_bool(cur_map.get("allow_self_service"), true),
                        };
                        cfg.routing_profiles.insert(uuid, rp);
                    }
                    cur_map.clear();
                }
                stack.pop();
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parse error: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    let d = GeneralConfig::default();
    cfg.general = GeneralConfig {
        enabled: as_bool(general_map.get("enabled"), d.enabled),
        public_host: as_str(general_map.get("public_host"), &d.public_host),
        xray_enabled: as_bool(general_map.get("xray_enabled"), d.xray_enabled),
        xray_binary: as_str(general_map.get("xray_binary"), &d.xray_binary),
        xray_config_path: as_str(general_map.get("xray_config_path"), &d.xray_config_path),
        xray_port: as_u16(general_map.get("xray_port"), d.xray_port),
        xray_fallback_port: as_u16(general_map.get("xray_fallback_port"), d.xray_fallback_port),
        xray_api_port: as_u16(general_map.get("xray_api_port"), d.xray_api_port),
        xray_reality_dest: as_str(general_map.get("xray_reality_dest"), &d.xray_reality_dest),
        xray_reality_sni: as_str(general_map.get("xray_reality_sni"), &d.xray_reality_sni),
        xray_reality_private_key: as_str(general_map.get("xray_reality_private_key"), ""),
        xray_reality_public_key: as_str(general_map.get("xray_reality_public_key"), ""),
        xray_reality_short_ids: as_str(
            general_map.get("xray_reality_short_ids"),
            &d.xray_reality_short_ids,
        ),
        xray_fingerprint: as_str(general_map.get("xray_fingerprint"), &d.xray_fingerprint),
        xray_xhttp_enabled: as_bool(general_map.get("xray_xhttp_enabled"), d.xray_xhttp_enabled),
        xray_xhttp_path: as_str(general_map.get("xray_xhttp_path"), &d.xray_xhttp_path),
        hysteria_enabled: as_bool(general_map.get("hysteria_enabled"), d.hysteria_enabled),
        hysteria_binary: as_str(general_map.get("hysteria_binary"), &d.hysteria_binary),
        hysteria_config_path: as_str(
            general_map.get("hysteria_config_path"),
            &d.hysteria_config_path,
        ),
        hysteria_port: as_u16(general_map.get("hysteria_port"), d.hysteria_port),
        hysteria_port_hopping: as_str(
            general_map.get("hysteria_port_hopping"),
            &d.hysteria_port_hopping,
        ),
        hysteria_cert_path: as_str(general_map.get("hysteria_cert_path"), &d.hysteria_cert_path),
        hysteria_key_path: as_str(general_map.get("hysteria_key_path"), &d.hysteria_key_path),
        hysteria_cert_ref: as_str(general_map.get("hysteria_cert_ref"), ""),
        hysteria_up_mbps: as_u32(general_map.get("hysteria_up_mbps"), d.hysteria_up_mbps),
        hysteria_down_mbps: as_u32(general_map.get("hysteria_down_mbps"), d.hysteria_down_mbps),
        hysteria_obfs_password: as_str(general_map.get("hysteria_obfs_password"), ""),
        hysteria_masquerade_url: as_str(
            general_map.get("hysteria_masquerade_url"),
            &d.hysteria_masquerade_url,
        ),
        hysteria_stats_listen: as_str(
            general_map.get("hysteria_stats_listen"),
            &d.hysteria_stats_listen,
        ),
        hysteria_stats_secret: as_str(general_map.get("hysteria_stats_secret"), ""),
        awg_enabled: as_bool(general_map.get("awg_enabled"), d.awg_enabled),
        awg_interface: as_str(general_map.get("awg_interface"), &d.awg_interface),
        awg_config_path: as_str(general_map.get("awg_config_path"), &d.awg_config_path),
        awg_port: as_u16(general_map.get("awg_port"), d.awg_port),
        awg_subnet: as_str(general_map.get("awg_subnet"), &d.awg_subnet),
        awg_subnet_v6: as_str(general_map.get("awg_subnet_v6"), &d.awg_subnet_v6),
        ipv6_enabled: as_bool(general_map.get("ipv6_enabled"), d.ipv6_enabled),
        ipv6_egress_mode: as_str(general_map.get("ipv6_egress_mode"), &d.ipv6_egress_mode),
        sub_routing_profile: as_str(
            general_map.get("sub_routing_profile"),
            &d.sub_routing_profile,
        ),
        sub_block_quic: as_bool(general_map.get("sub_block_quic"), d.sub_block_quic),
        sub_preset_lists: as_str(general_map.get("sub_preset_lists"), ""),
        lists_auto_sync_enabled: as_bool(
            general_map.get("lists_auto_sync_enabled"),
            d.lists_auto_sync_enabled,
        ),
        portal_allow_routing_profile_pick: as_bool(
            general_map.get("portal_allow_routing_profile_pick"),
            d.portal_allow_routing_profile_pick,
        ),
        adblock_mode: as_str(general_map.get("adblock_mode"), &d.adblock_mode).to_lowercase(),
        adblock_dns_server: as_str(general_map.get("adblock_dns_server"), ""),
        adblock_default_enabled: as_bool(
            general_map.get("adblock_default_enabled"),
            d.adblock_default_enabled,
        ),
        awg_dns: as_str(general_map.get("awg_dns"), &d.awg_dns),
        awg_mtu: as_u16(general_map.get("awg_mtu"), d.awg_mtu),
        awg_private_key: as_str(general_map.get("awg_private_key"), ""),
        awg_public_key: as_str(general_map.get("awg_public_key"), ""),
        awg_jc: as_u32(general_map.get("awg_jc"), d.awg_jc),
        awg_jmin: as_u32(general_map.get("awg_jmin"), d.awg_jmin),
        awg_jmax: as_u32(general_map.get("awg_jmax"), d.awg_jmax),
        awg_s1: as_u32(general_map.get("awg_s1"), d.awg_s1),
        awg_s2: as_u32(general_map.get("awg_s2"), d.awg_s2),
        awg_h1: as_str(general_map.get("awg_h1"), &d.awg_h1),
        awg_h2: as_str(general_map.get("awg_h2"), &d.awg_h2),
        awg_h3: as_str(general_map.get("awg_h3"), &d.awg_h3),
        awg_h4: as_str(general_map.get("awg_h4"), &d.awg_h4),
        awg_i1: as_str(general_map.get("awg_i1"), ""),
        awg_i2: as_str(general_map.get("awg_i2"), ""),
        awg_i3: as_str(general_map.get("awg_i3"), ""),
        awg_i4: as_str(general_map.get("awg_i4"), ""),
        awg_i5: as_str(general_map.get("awg_i5"), ""),
        exit_healthcheck_enabled: as_bool(
            general_map.get("exit_healthcheck_enabled"),
            d.exit_healthcheck_enabled,
        ),
        exit_healthcheck_interval: as_u64(
            general_map.get("exit_healthcheck_interval"),
            d.exit_healthcheck_interval,
        ),
        exit_failover_policy: as_str(
            general_map.get("exit_failover_policy"),
            &d.exit_failover_policy,
        ),
        awg_exit_bridge_enabled: as_bool(
            general_map.get("awg_exit_bridge_enabled"),
            d.awg_exit_bridge_enabled,
        ),
        awg_exit_tproxy_port: as_u16(
            general_map.get("awg_exit_tproxy_port"),
            d.awg_exit_tproxy_port,
        ),
        portal_enabled: as_bool(general_map.get("portal_enabled"), d.portal_enabled),
        portal_listen_host: as_str(general_map.get("portal_listen_host"), &d.portal_listen_host),
        portal_listen_port: as_u16(general_map.get("portal_listen_port"), d.portal_listen_port),
        portal_public_url: as_str(general_map.get("portal_public_url"), ""),
        portal_auth_server: as_str(general_map.get("portal_auth_server"), &d.portal_auth_server),
        portal_allow_client_create: as_bool(
            general_map.get("portal_allow_client_create"),
            d.portal_allow_client_create,
        ),
        portal_allow_exit_node_pick: as_bool(
            general_map.get("portal_allow_exit_node_pick"),
            d.portal_allow_exit_node_pick,
        ),
        portal_default_max_clients: as_u32(
            general_map.get("portal_default_max_clients"),
            d.portal_default_max_clients,
        ),
        portal_forward_auth_enabled: as_bool(
            general_map.get("portal_forward_auth_enabled"),
            d.portal_forward_auth_enabled,
        ),
        portal_forward_auth_header: as_str(
            general_map.get("portal_forward_auth_header"),
            &d.portal_forward_auth_header,
        ),
        mesh_enabled: as_bool(general_map.get("mesh_enabled"), d.mesh_enabled),
        mesh_listen_host: as_str(general_map.get("mesh_listen_host"), &d.mesh_listen_host),
        mesh_listen_port: as_u16(general_map.get("mesh_listen_port"), d.mesh_listen_port),
        mesh_public_url: as_str(general_map.get("mesh_public_url"), ""),
        mesh_node_name: as_str(general_map.get("mesh_node_name"), ""),
        mesh_country_code: as_str(general_map.get("mesh_country_code"), &d.mesh_country_code).to_uppercase(),
        mesh_city: as_str(general_map.get("mesh_city"), ""),
        mesh_ip_family: as_str(general_map.get("mesh_ip_family"), &d.mesh_ip_family),
        mesh_max_connections: as_u32(general_map.get("mesh_max_connections"), d.mesh_max_connections),
        mesh_max_bandwidth_mbps: as_u32(
            general_map.get("mesh_max_bandwidth_mbps"),
            d.mesh_max_bandwidth_mbps,
        ),
        mesh_sync_interval: as_u64(general_map.get("mesh_sync_interval"), d.mesh_sync_interval),
        notify_webhook_url: as_str(general_map.get("notify_webhook_url"), ""),
        notify_telegram_bot_token: as_str(general_map.get("notify_telegram_bot_token"), ""),
        notify_telegram_chat_id: as_str(general_map.get("notify_telegram_chat_id"), ""),
        notify_on_failover: as_bool(general_map.get("notify_on_failover"), d.notify_on_failover),
        notify_on_quota: as_bool(general_map.get("notify_on_quota"), d.notify_on_quota),
        notify_on_auth_alert: as_bool(general_map.get("notify_on_auth_alert"), d.notify_on_auth_alert),
        metrics_enabled: as_bool(general_map.get("metrics_enabled"), d.metrics_enabled),
        smtp_host: as_str(general_map.get("smtp_host"), ""),
        smtp_port: as_u16(general_map.get("smtp_port"), d.smtp_port),
        smtp_security: as_str(general_map.get("smtp_security"), &d.smtp_security).to_lowercase(),
        smtp_username: as_str(general_map.get("smtp_username"), ""),
        smtp_password: as_str(general_map.get("smtp_password"), ""),
        smtp_from: as_str(general_map.get("smtp_from"), ""),
        invite_ttl_hours: as_u64(general_map.get("invite_ttl_hours"), d.invite_ttl_hours).clamp(1, 720),
    };

    Ok(cfg)
}

fn default_adblock_mode() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdblockStatus {
    pub available: bool,
    pub provider: String,
    pub dns_ip: String,
}

fn process_running(name: &str, pid_file: &str) -> bool {
    if let Ok(pid_str) = std::fs::read_to_string(pid_file) {
        let pid = pid_str.trim();
        if !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()) {
            if std::path::Path::new(&format!("/proc/{}", pid)).exists() {
                return true;
            }
            if let Ok(status) = std::process::Command::new("kill")
                .args(["-0", pid])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
            {
                if status.success() {
                    return true;
                }
            }
        }
    }
    std::process::Command::new("pgrep")
        .args(["-x", name])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn probe_router_adblock_provider() -> Option<String> {
    if let Ok(yaml) = std::fs::read_to_string("/usr/local/AdGuardHome/AdGuardHome.yaml") {
        let filtering_on = yaml.lines().any(|l| l.trim() == "filtering_enabled: true");
        let protection_on = yaml.lines().any(|l| l.trim() == "protection_enabled: true");
        if filtering_on && protection_on && process_running("AdGuardHome", "/var/run/adguardhome.pid") {
            return Some("AdGuard Home".to_string());
        }
    }
    if let Ok(xml) = std::fs::read_to_string("/conf/config.xml") {
        let has_unbound_dnsbl = xml
            .find("<dnsbl>")
            .and_then(|start| xml[start..].find("</dnsbl>").map(|end| &xml[start..start + end]))
            .map(|seg| seg.contains("<enabled>1</enabled>"))
            .unwrap_or(false);
        if has_unbound_dnsbl && process_running("unbound", "/var/unbound/unbound.pid") {
            return Some("Unbound DNSBL".to_string());
        }
    }
    None
}

pub fn detect_router_adblock(g: &GeneralConfig) -> AdblockStatus {
    let custom_dns = g.adblock_dns_server.trim();
    let dns_ip = if !custom_dns.is_empty() {
        custom_dns.to_string()
    } else {
        g.awg_subnet
            .split('/')
            .next()
            .unwrap_or("10.66.66.1")
            .trim()
            .to_string()
    };
    match g.adblock_mode.trim().to_ascii_lowercase().as_str() {
        "disabled" => AdblockStatus {
            available: false,
            provider: String::new(),
            dns_ip,
        },
        "enabled" => AdblockStatus {
            available: true,
            provider: probe_router_adblock_provider().unwrap_or_else(|| "Custom DNS".to_string()),
            dns_ip,
        },
        _ => {
            let provider = probe_router_adblock_provider();
            AdblockStatus {
                available: provider.is_some(),
                provider: provider.unwrap_or_default(),
                dns_ip,
            }
        }
    }
}

pub fn adblock_active_for_client(
    _g: &GeneralConfig,
    c: &ClientConfig,
    status: &AdblockStatus,
) -> bool {
    status.available && c.enable_adblock
}
