mod audit;
mod config;
mod exitnode;
mod exporter;
mod import_live;
mod lists;
mod mesh;
mod portal;
mod render;
mod stats;
mod usage;

use crate::audit::run_audit;
use crate::config::load_from_opnsense_xml;
use crate::exitnode::{
    apply_congestion_check, apply_hysteresis, load_health_state, probe_exit_node,
    save_health_state, DEFAULT_HEALTH_FILE,
};
use crate::import_live::scan_live_configs;
use crate::portal::run_portal_server;
use crate::render::{render_awg_conf, render_hysteria_yaml, render_pf_anchor, render_xray_config};
use crate::stats::collect_stats;
use crate::usage::{
    load_usage, now_epoch, poll_and_update_usage, save_usage, DEFAULT_USAGE_FILE,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;
use std::process::{exit, Command};
use std::thread;
use std::time::Duration;

const DEFAULT_CONFIG_XML: &str = "/conf/config.xml";
const DEFAULT_PF_ANCHOR: &str = "/var/etc/selfservicevpn_pf.conf";
const FAIL_THRESHOLD: u32 = 2;
const PASS_THRESHOLD: u32 = 2;

fn write_atomic(path: &str, content: &str, mode: u32) -> Result<(), String> {
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = format!("{}.tmp.{}", path, std::process::id());
    fs::write(&tmp, content).map_err(|e| format!("write {}: {}", tmp, e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(mode));
    }
    fs::rename(&tmp, path).map_err(|e| format!("rename {} -> {}: {}", tmp, path, e))
}

fn reload_service(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd).args(args).status();
}

/// Zero-downtime AmneziaWG reload: uses `awg syncconf` if interface is already up,
/// falling back to `awg-quick up` only when the interface doesn't exist yet.
fn sync_or_start_awg(iface: &str, conf_path: &str) {
    let is_up = Command::new("ifconfig")
        .arg(iface)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if is_up {
        let strip = Command::new("awg-quick").args(["strip", conf_path]).output();
        if let Ok(out) = strip {
            if out.status.success() {
                let tmp_stripped = format!("/tmp/ssvpn_{}_strip.conf", iface);
                if write_atomic(&tmp_stripped, &String::from_utf8_lossy(&out.stdout), 0o600).is_ok() {
                    let sync_ok = Command::new("awg")
                        .args(["syncconf", iface, &tmp_stripped])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    let _ = fs::remove_file(&tmp_stripped);
                    if sync_ok {
                        return;
                    }
                }
            }
        }
    }
    reload_service("awg-quick", &["down", conf_path]);
    reload_service("awg-quick", &["up", conf_path]);
}

pub fn reconfigure_now(config_xml: &str, health_file: &str, usage_file: &str) -> Result<(), String> {
    apply_reconfigure(config_xml, health_file, usage_file).map(|_| ())
}

fn apply_reconfigure(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
) -> Result<Option<String>, String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    if !cfg.general.enabled {
        reload_service("service", &["xray", "stop"]);
        reload_service("service", &["hysteria", "stop"]);
        if Command::new("ifconfig")
            .arg(&cfg.general.awg_interface)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            reload_service("awg-quick", &["down", &cfg.general.awg_config_path]);
        }
        reload_service("pfctl", &["-a", "selfservicevpn", "-F", "all"]);
        return Ok(None);
    }

    let health = load_health_state(health_file);
    let usage = load_usage(usage_file);
    let now = now_epoch();

    let xray_json = serde_json::to_string_pretty(&render_xray_config(&cfg, &health, &usage, now))
        .map_err(|e| e.to_string())?;
    let hy_yaml = render_hysteria_yaml(&cfg, &health, &usage, now);
    let awg_conf = render_awg_conf(&cfg, &usage, now);
    let pf_anchor = render_pf_anchor(&cfg, &health, &usage, now);

    if cfg.general.xray_enabled {
        write_atomic(&cfg.general.xray_config_path, &xray_json, 0o600)?;
        reload_service("service", &["xray", "restart"]);
    } else {
        reload_service("service", &["xray", "stop"]);
    }
    if cfg.general.hysteria_enabled {
        write_atomic(&cfg.general.hysteria_config_path, &hy_yaml, 0o600)?;
        reload_service("service", &["hysteria", "restart"]);
    } else {
        reload_service("service", &["hysteria", "stop"]);
    }
    if cfg.general.awg_enabled {
        write_atomic(&cfg.general.awg_config_path, &awg_conf, 0o600)?;
        sync_or_start_awg(&cfg.general.awg_interface, &cfg.general.awg_config_path);
    } else if Command::new("ifconfig")
        .arg(&cfg.general.awg_interface)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        reload_service("awg-quick", &["down", &cfg.general.awg_config_path]);
    }
    write_atomic(DEFAULT_PF_ANCHOR, &pf_anchor, 0o644)?;
    let pf_warning = match Command::new("pfctl")
        .args(["-a", "selfservicevpn", "-f", DEFAULT_PF_ANCHOR])
        .output()
    {
        Ok(o) if o.status.success() => None,
        Ok(o) => {
            let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
            eprintln!("pfctl anchor load warning: {}", err);
            Some(err)
        }
        Err(e) => {
            let err = e.to_string();
            eprintln!("pfctl exec warning: {}", err);
            Some(err)
        }
    };
    Ok(pf_warning)
}

fn cmd_reconfigure(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    dry_run: bool,
) -> Result<(), String> {
    if dry_run {
        let cfg = load_from_opnsense_xml(config_xml)?;
        let health = load_health_state(health_file);
        let usage = load_usage(usage_file);
        let now = now_epoch();

        let xray_json = serde_json::to_string_pretty(&render_xray_config(&cfg, &health, &usage, now))
            .map_err(|e| e.to_string())?;
        let hy_yaml = render_hysteria_yaml(&cfg, &health, &usage, now);
        let awg_conf = render_awg_conf(&cfg, &usage, now);
        let pf_anchor = render_pf_anchor(&cfg, &health, &usage, now);
        println!(
            "{}",
            json!({
                "status": "ok",
                "dry_run": true,
                "xray_bytes": xray_json.len(),
                "hysteria_bytes": hy_yaml.len(),
                "awg_bytes": awg_conf.len(),
                "pf_bytes": pf_anchor.len()
            })
        );
        return Ok(());
    }

    let pf_warning = apply_reconfigure(config_xml, health_file, usage_file)?;
    let mut resp = json!({"status": "ok", "reconfigured": true});
    if let Some(w) = pf_warning {
        resp["pf_warning"] = json!(w);
    }
    println!("{}", resp);
    Ok(())
}

fn cmd_healthcheck(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    auto_reconfigure: bool,
    force_immediate: bool,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let prev = load_health_state(health_file);
    let mut next = BTreeMap::new();
    let mut changed = false;

    for (uuid, node) in &cfg.exit_nodes {
        let raw_probe = probe_exit_node(node, Duration::from_secs(6));
        let mut h = if force_immediate {
            raw_probe
        } else {
            apply_hysteresis(prev.get(uuid), raw_probe, FAIL_THRESHOLD, PASS_THRESHOLD)
        };
        apply_congestion_check(prev.get(uuid), &mut h, node);
        if prev.get(uuid).map(|p| (p.healthy, p.congested)) != Some((h.healthy, h.congested)) {
            changed = true;
        }
        next.insert(uuid.clone(), h);
    }

    save_health_state(health_file, &next)?;
    if changed && auto_reconfigure {
        let _ = apply_reconfigure(config_xml, health_file, usage_file);
    }
    println!(
        "{}",
        json!({"status": "ok", "changed": changed, "nodes": next})
    );
    Ok(())
}

fn cmd_test_exit(config_xml: &str, exit_uuid: &str) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let Some(node) = cfg.exit_nodes.get(exit_uuid) else {
        return Err(format!("Exit node '{}' not found", exit_uuid));
    };
    let res = probe_exit_node(node, Duration::from_secs(8));
    println!("{}", json!({"status": "ok", "uuid": exit_uuid, "result": res}));
    Ok(())
}

fn cmd_reset_usage(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    client_uuid: &str,
) -> Result<(), String> {
    let mut usage = load_usage(usage_file);
    if let Some(u) = usage.get_mut(client_uuid) {
        u.tx_bytes = 0;
        u.rx_bytes = 0;
    }
    save_usage(usage_file, &usage)?;
    let _ = apply_reconfigure(config_xml, health_file, usage_file);
    println!("{}", json!({"status": "ok", "reset": client_uuid}));
    Ok(())
}

fn cmd_serve(config_xml: &str, health_file: &str, usage_file: &str) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let xml_hc = config_xml.to_string();
    let hf_hc = health_file.to_string();
    let uf_hc = usage_file.to_string();

    // Background exit-node healthcheck loop (with hysteresis)
    if cfg.general.exit_healthcheck_enabled {
        let interval = cfg.general.exit_healthcheck_interval.max(15);
        thread::spawn(move || loop {
            let _ = cmd_healthcheck(&xml_hc, &hf_hc, &uf_hc, true, false);
            thread::sleep(Duration::from_secs(interval));
        });
    }

    // Background traffic usage & quota/expiry enforcement loop (every 60s)
    let xml_usg = config_xml.to_string();
    let hf_usg = health_file.to_string();
    let uf_usg = usage_file.to_string();
    thread::spawn(move || {
        let initial_usage = load_usage(&uf_usg);
        let initial_now = now_epoch();
        let mut prev_blocked: std::collections::BTreeSet<String> = load_from_opnsense_xml(&xml_usg)
            .map(|c| {
                c.clients
                    .iter()
                    .filter(|(_, cl)| usage::client_block_reason_for_cfg(&c, cl, &initial_usage, initial_now).is_some())
                    .map(|(id, _)| id.clone())
                    .collect()
            })
            .unwrap_or_default();
        loop {
            thread::sleep(Duration::from_secs(60));
            if let Ok(live_cfg) = load_from_opnsense_xml(&xml_usg) {
                let mut usage = load_usage(&uf_usg);
                let newly_over_quota = poll_and_update_usage(&live_cfg, &mut usage);
                let _ = save_usage(&uf_usg, &usage);
                let now = now_epoch();
                let cur_blocked: std::collections::BTreeSet<String> = live_cfg
                    .clients
                    .iter()
                    .filter(|(_, c)| usage::client_block_reason_for_cfg(&live_cfg, c, &usage, now).is_some())
                    .map(|(id, _)| id.clone())
                    .collect();
                let blocked_changed = cur_blocked != prev_blocked;
                prev_blocked = cur_blocked;
                if newly_over_quota || blocked_changed {
                    let _ = apply_reconfigure(&xml_usg, &hf_usg, &uf_usg);
                }
            }
        }
    });

    // Start Residential Router Mesh REST server + periodic heartbeat sync ONLY when mesh_enabled == true
    if cfg.general.mesh_enabled {
        let xml_m = config_xml.to_string();
        let hf_m = health_file.to_string();
        let uf_m = usage_file.to_string();
        thread::spawn(move || {
            if let Err(e) = mesh::run_mesh_server(xml_m, hf_m, uf_m) {
                eprintln!("mesh server error: {}", e);
            }
        });
        let xml_ms = config_xml.to_string();
        let hf_ms = health_file.to_string();
        let uf_ms = usage_file.to_string();
        let sync_interval = cfg.general.mesh_sync_interval.max(15);
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(sync_interval));
            let _ = mesh::cmd_mesh_sync(&xml_ms, &hf_ms, &uf_ms, true);
        });
    }

    if cfg.general.portal_enabled {
        run_portal_server(
            config_xml.to_string(),
            health_file.to_string(),
            usage_file.to_string(),
        )
    } else {
        // Keep background loops alive with minimal footprint (~2 MB RSS) if portal is disabled
        loop {
            thread::sleep(Duration::from_secs(3600));
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let sub = args.get(1).map(|s| s.as_str()).unwrap_or("help");

    let mut config_xml = DEFAULT_CONFIG_XML.to_string();
    let mut health_file = DEFAULT_HEALTH_FILE.to_string();
    let mut usage_file = DEFAULT_USAGE_FILE.to_string();
    let mut target_uuid = String::new();
    let mut mesh_token = String::new();
    let mut dry_run = false;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--config" if i + 1 < args.len() => {
                config_xml = args[i + 1].clone();
                i += 2;
            }
            "--health-file" if i + 1 < args.len() => {
                health_file = args[i + 1].clone();
                i += 2;
            }
            "--usage-file" if i + 1 < args.len() => {
                usage_file = args[i + 1].clone();
                i += 2;
            }
            "--uuid" if i + 1 < args.len() => {
                target_uuid = args[i + 1].clone();
                i += 2;
            }
            "--token" if i + 1 < args.len() => {
                mesh_token = args[i + 1].clone();
                i += 2;
            }
            "--dry-run" => {
                dry_run = true;
                i += 1;
            }
            other if target_uuid.is_empty() && !other.starts_with('-') => {
                target_uuid = other.to_string();
                i += 1;
            }
            _ => i += 1,
        }
    }

    let res = match sub {
        "reconfigure" => cmd_reconfigure(&config_xml, &health_file, &usage_file, dry_run),
        "healthcheck" => cmd_healthcheck(&config_xml, &health_file, &usage_file, true, true),
        "test-exit" => cmd_test_exit(&config_xml, &target_uuid),
        "reset-usage" => cmd_reset_usage(&config_xml, &health_file, &usage_file, &target_uuid),
        "stats" => {
            let cfg = load_from_opnsense_xml(&config_xml).unwrap_or_default();
            println!("{}", collect_stats(&cfg, &health_file, &usage_file));
            Ok(())
        }
        "import-live" => {
            let cfg = load_from_opnsense_xml(&config_xml).unwrap_or_default();
            let res = scan_live_configs(
                &cfg.general.xray_config_path,
                &cfg.general.hysteria_config_path,
                &cfg.general.awg_config_path,
            );
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
            Ok(())
        }
        "audit" => {
            let cfg = load_from_opnsense_xml(&config_xml).unwrap_or_default();
            println!("{}", serde_json::to_string_pretty(&run_audit(&cfg)).unwrap_or_default());
            Ok(())
        }
        "mesh-invite" => mesh::cmd_mesh_invite(&config_xml),
        "mesh-pair" => {
            let tok = if !mesh_token.is_empty() {
                mesh_token.as_str()
            } else {
                target_uuid.as_str()
            };
            mesh::cmd_mesh_pair(&config_xml, &health_file, &usage_file, tok)
        }
        "mesh-sync" => mesh::cmd_mesh_sync(&config_xml, &health_file, &usage_file, false),
        "list-presets" => {
            println!("{}", serde_json::to_string_pretty(&lists::catalog_json(lists::DEFAULT_LISTS_DIR)).unwrap_or_default());
            Ok(())
        }
        "serve" => cmd_serve(&config_xml, &health_file, &usage_file),
        _ => {
            eprintln!("Usage: selfservicevpn-daemon <reconfigure|healthcheck|test-exit|reset-usage|stats|import-live|audit|mesh-invite|mesh-pair|mesh-sync|list-presets|serve> [--config PATH] [--health-file PATH] [--usage-file PATH] [--uuid UUID] [--token TOKEN] [--dry-run]");
            exit(2);
        }
    };

    if let Err(err) = res {
        eprintln!("{}", json!({"status": "error", "message": err}));
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        parse_opnsense_xml, BackupServerConfig, ExitNodeConfig, MeshPeerConfig,
    };
    use crate::exitnode::{apply_hysteresis, resolve_for_client, ExitNodeHealth};
    use crate::exporter::{build_singbox_subscription, decode_amnezia_vpn_uri, export_client_bundle};
    use crate::usage::{client_block_reason, expiry_to_epoch, ClientUsage, BYTES_PER_GB};

    const SAMPLE_XML: &str = r#"<?xml version="1.0"?>
<opnsense>
  <OPNsense>
    <SelfServiceVPN>
      <general>
        <enabled>1</enabled>
        <public_host>home.starship.nexus</public_host>
        <xray_enabled>1</xray_enabled>
        <xray_port>443</xray_port>
        <xray_reality_sni>www.cloudflare.com</xray_reality_sni>
        <xray_reality_public_key>PUBKEY_XRAY</xray_reality_public_key>
        <xray_reality_short_ids>a1b2c3d4</xray_reality_short_ids>
        <hysteria_enabled>1</hysteria_enabled>
        <hysteria_port>8443</hysteria_port>
        <hysteria_obfs_password>SALAMANDER_PW</hysteria_obfs_password>
        <awg_enabled>1</awg_enabled>
        <awg_port>443</awg_port>
        <awg_private_key>AWG_SRV_PRIV</awg_private_key>
        <awg_public_key>AWG_SRV_PUB</awg_public_key>
        <exit_failover_policy>fallback_then_direct</exit_failover_policy>
      </general>
      <exitnodes><exitnodes>
        <exitnode uuid="en-us">
          <enabled>1</enabled>
          <name>US Residential</name>
          <tag>us-res</tag>
          <country_code>US</country_code>
          <protocol>socks5</protocol>
          <host>198.51.100.10</host>
          <port>1080</port>
          <username>u1</username>
          <password>p1</password>
          <fallback_exit_node>en-uk</fallback_exit_node>
        </exitnode>
        <exitnode uuid="en-uk">
          <enabled>1</enabled>
          <name>UK Residential</name>
          <tag>uk-res</tag>
          <country_code>GB</country_code>
          <protocol>http</protocol>
          <host>198.51.100.20</host>
          <port>8080</port>
        </exitnode>
      </exitnodes></exitnodes>
      <clients><clients>
        <client uuid="c-alice">
          <enabled>1</enabled>
          <name>alice-iphone</name>
          <enable_vless>1</enable_vless>
          <enable_hysteria>1</enable_hysteria>
          <enable_awg>1</enable_awg>
          <vless_uuid>11111111-2222-4333-8444-555555555555</vless_uuid>
          <hysteria_username>alice</hysteria_username>
          <hysteria_password>secretPW</hysteria_password>
          <awg_private_key>ALICE_PRIV</awg_private_key>
          <awg_public_key>ALICE_PUB</awg_public_key>
          <awg_address>10.66.66.2/32</awg_address>
          <exit_node>en-us</exit_node>
          <exit_failover_override>inherit</exit_failover_override>
          <quota_gb>10</quota_gb>
          <expiry_date>2030-01-01</expiry_date>
        </client>
      </clients></clients>
    </SelfServiceVPN>
  </OPNsense>
</opnsense>"#;

    #[test]
    fn test_xml_parse_and_failover_chain() {
        let cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        let client = cfg.clients.get("c-alice").expect("alice");
        let mut health = BTreeMap::new();
        health.insert(
            "en-us".into(),
            ExitNodeHealth {
                healthy: true,
                latency_ms: Some(12),
                exit_ip: "1.2.3.4".into(),
                checked_at: 1,
                error: "".into(),
                consecutive_fails: 0,
                consecutive_passes: 2,
                ..Default::default()
            },
        );
        health.insert(
            "en-uk".into(),
            ExitNodeHealth {
                healthy: true,
                latency_ms: Some(20),
                exit_ip: "5.6.7.8".into(),
                checked_at: 1,
                error: "".into(),
                consecutive_fails: 0,
                consecutive_passes: 2,
                ..Default::default()
            },
        );
        let r1 = resolve_for_client(client, &cfg.exit_nodes, &health, "fallback_then_direct");
        assert_eq!(r1.outbound_tag, "exit-us-res");
        assert!(!r1.failed_over);

        health.get_mut("en-us").unwrap().healthy = false;
        let r2 = resolve_for_client(client, &cfg.exit_nodes, &health, "fallback_then_direct");
        assert_eq!(r2.outbound_tag, "exit-uk-res");
        assert!(r2.failed_over);

        health.get_mut("en-uk").unwrap().healthy = false;
        let r3 = resolve_for_client(client, &cfg.exit_nodes, &health, "fallback_then_block");
        assert_eq!(r3.mode, "block");
        assert_eq!(r3.outbound_tag, "block");
    }

    #[test]
    fn test_hysteresis_prevents_flapping() {
        let prev = ExitNodeHealth {
            healthy: true,
            latency_ms: Some(15),
            exit_ip: "1.1.1.1".into(),
            checked_at: 100,
            error: "".into(),
            consecutive_fails: 0,
            consecutive_passes: 2,
            ..Default::default()
        };
        let fail1 = ExitNodeHealth {
            healthy: false,
            latency_ms: None,
            exit_ip: "".into(),
            checked_at: 160,
            error: "timeout".into(),
            consecutive_fails: 1,
            consecutive_passes: 0,
            ..Default::default()
        };
        // First failure keeps node healthy (debounce)
        let after1 = apply_hysteresis(Some(&prev), fail1.clone(), 2, 2);
        assert!(after1.healthy);
        assert_eq!(after1.consecutive_fails, 1);

        // Second consecutive failure flips to unhealthy
        let after2 = apply_hysteresis(Some(&after1), fail1, 2, 2);
        assert!(!after2.healthy);
        assert_eq!(after2.consecutive_fails, 2);
    }

    #[test]
    fn test_render_configs_with_exit_nodes_and_udp_guard() {
        let cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        let health = BTreeMap::new();
        let usage = BTreeMap::new();
        let now = 1_700_000_000; // 2023 (before 2030-01-01)

        let xray = render_xray_config(&cfg, &health, &usage, now);
        let xray_str = xray.to_string();
        assert!(xray_str.contains("exit-us-res"));
        assert!(xray_str.contains("client:alice-iphone"));

        let hy = render_hysteria_yaml(&cfg, &health, &usage, now);
        assert!(hy.contains("auth.id == 'alice'"));
        assert!(hy.contains("outbound: \"exit-us-res\""));
        assert!(hy.contains("type: salamander"));

        let awg = render_awg_conf(&cfg, &usage, now);
        assert!(awg.contains("PublicKey = ALICE_PUB"));

        let pf = render_pf_anchor(&cfg, &health, &usage, now);
        assert!(pf.contains("rdr pass on awg0 inet proto tcp from 10.66.66.2/32"));
        assert!(pf.contains("block drop in quick on awg0 inet proto udp from 10.66.66.2/32"));
    }

    #[test]
    fn test_quota_and_expiry_enforcement() {
        let cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        let client = cfg.clients.get("c-alice").unwrap();
        let health = BTreeMap::new();
        let mut usage = BTreeMap::new();

        // Over-quota blocks client across all renderers
        usage.insert(
            "c-alice".into(),
            ClientUsage {
                tx_bytes: 6 * BYTES_PER_GB,
                rx_bytes: 5 * BYTES_PER_GB,
                ..Default::default()
            },
        );
        let now_2025 = 1_750_000_000;
        assert_eq!(client_block_reason(client, &usage, now_2025), Some("over_quota"));
        let xray = render_xray_config(&cfg, &health, &usage, now_2025).to_string();
        assert!(!xray.contains("alice-iphone"));
        let awg = render_awg_conf(&cfg, &usage, now_2025);
        assert!(!awg.contains("ALICE_PUB"));

        // Expired date blocks client even with 0 usage
        let empty_usage = BTreeMap::new();
        let after_2030 = expiry_to_epoch("2030-01-01").unwrap() + 10;
        assert_eq!(client_block_reason(client, &empty_usage, after_2030), Some("expired"));
    }

    #[test]
    fn test_export_bundle_and_singbox() {
        let cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        let client = cfg.clients.get("c-alice").unwrap();
        let en = cfg.exit_nodes.get("en-us");
        let bundle = export_client_bundle(&cfg.general, client, en, &[]);

        let vless = bundle.vless_uri.expect("vless uri");
        assert!(vless.starts_with("vless://11111111-2222-4333-8444-555555555555@home.starship.nexus:443?"));
        let hy = bundle.hysteria2_uri.expect("hysteria2 uri");
        assert!(hy.starts_with("hysteria2://alice:secretPW@home.starship.nexus:8443?"));
        let vpn_uri = bundle.amnezia_vpn_uri.expect("amnezia vpn uri");
        let decoded = decode_amnezia_vpn_uri(&vpn_uri).expect("decode vpn://");
        assert_eq!(decoded["defaultContainer"], "amnezia-awg");

        let sb = build_singbox_subscription(&cfg.general, &[(client, en)], &[]);
        let sb_str = sb.to_string();
        assert!(sb_str.contains("\"type\":\"vless\""));
        assert!(sb_str.contains("\"type\":\"hysteria2\""));
        assert!(sb_str.contains("\"type\":\"salamander\""));
    }

    #[test]
    fn test_ipv4_safe_default_and_dual_stack_ipv6() {
        let mut cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        let health = BTreeMap::new();
        let usage = BTreeMap::new();
        let now = 1_700_000_000;

        // Default (ipv6_enabled=false, ipv6_egress_mode=ipv4_only): safe when router lacks IPv6
        assert!(!cfg.general.ipv6_enabled);
        assert_eq!(cfg.general.ipv6_egress_mode, "ipv4_only");

        let xray_v4 = render_xray_config(&cfg, &health, &usage, now).to_string();
        assert!(xray_v4.contains("\"listen\":\"0.0.0.0\""));
        assert!(!xray_v4.contains("vless-reality-v6"));
        assert!(xray_v4.contains("\"domainStrategy\":\"UseIPv4\""));

        let hy_v4 = render_hysteria_yaml(&cfg, &health, &usage, now);
        assert!(hy_v4.contains("listen: 0.0.0.0:8443"));
        assert!(hy_v4.contains("mode: 4\n"));

        let c_v4 = cfg.clients.get("c-alice").unwrap();
        let awg_client_v4 = export_client_bundle(&cfg.general, c_v4, None, &[]).awg_conf.unwrap();
        assert!(awg_client_v4.contains("AllowedIPs = 0.0.0.0/0\n"));
        assert!(!awg_client_v4.contains("::/0"));

        // Enable Dual-Stack IPv4 + IPv6 (prefer IPv4, fallback IPv6)
        cfg.general.ipv6_enabled = true;
        cfg.general.ipv6_egress_mode = "prefer_ipv4".into();
        cfg.general.awg_subnet_v6 = "fd66:66:66::1/64".into();
        cfg.exit_nodes.get_mut("en-us").unwrap().ip_family = "dual_stack".into();
        cfg.clients.get_mut("c-alice").unwrap().awg_address_v6 = "fd66:66:66::2/128".into();

        let xray_ds = render_xray_config(&cfg, &health, &usage, now).to_string();
        assert!(xray_ds.contains("\"listen\":\"0.0.0.0\""));
        assert!(xray_ds.contains("\"tag\":\"vless-reality-v6\""));
        assert!(xray_ds.contains("\"listen\":\"::\""));
        assert!(xray_ds.contains("\"tag\":\"awg-bridge-v6\""));
        assert!(xray_ds.contains("\"domainStrategy\":\"UseIPv4v6\""));

        let hy_ds = render_hysteria_yaml(&cfg, &health, &usage, now);
        assert!(hy_ds.contains("listen: :8443"));
        assert!(hy_ds.contains("mode: 46\n"));

        let awg_srv_ds = render_awg_conf(&cfg, &usage, now);
        assert!(awg_srv_ds.contains("Address = 10.66.66.1/24, fd66:66:66::1/64"));
        assert!(awg_srv_ds.contains("AllowedIPs = 10.66.66.2/32, fd66:66:66::2/128"));

        let pf_ds = render_pf_anchor(&cfg, &health, &usage, now);
        assert!(pf_ds.contains("rdr pass on awg0 inet6 proto tcp from fd66:66:66::2/128 to !{ fc00::/7, fe80::/10 } -> ::1 port 12345"));
        assert!(pf_ds.contains("block drop in quick on awg0 inet6 proto udp from fd66:66:66::2/128"));

        // Raw IPv6 public_host gets RFC 3986 brackets in exported URIs & AWG Endpoint
        cfg.general.public_host = "2001:db8::1".into();
        let c_ds = cfg.clients.get("c-alice").unwrap();
        let bundle_ds = export_client_bundle(&cfg.general, c_ds, None, &[]);
        assert!(bundle_ds.vless_uri.unwrap().contains("@[2001:db8::1]:443?"));
        assert!(bundle_ds.hysteria2_uri.unwrap().contains("@[2001:db8::1]:8443?"));
        let awg_cli_ds = bundle_ds.awg_conf.unwrap();
        assert!(awg_cli_ds.contains("Address = 10.66.66.2/32, fd66:66:66::2/128"));
        assert!(awg_cli_ds.contains("AllowedIPs = 0.0.0.0/0, ::/0"));
        assert!(awg_cli_ds.contains("Endpoint = [2001:db8::1]:443"));
    }

    #[test]
    fn test_gfw_2026_and_exit_node_limits_and_ip_family() {
        let mut cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        cfg.general.xray_fallback_port = 2053;
        cfg.general.hysteria_port_hopping = "20000-50000".into();
        cfg.general.sub_routing_profile = "cn_whitelist".into();
        cfg.general.sub_block_quic = true;
        cfg.general.ipv6_enabled = true;
        cfg.general.awg_subnet_v6 = "fd66:66:66::1/64".into();
        cfg.exit_nodes.get_mut("en-us").unwrap().ip_family = "dual_stack".into();
        cfg.clients.get_mut("c-alice").unwrap().awg_address_v6 = "fd66:66:66::2/128".into();

        // Configure en-us as IPv4-only with 100-conn cap and failover_next
        {
            let us = cfg.exit_nodes.get_mut("en-us").unwrap();
            us.ip_family = "ipv4_only".into();
            us.max_connections = 100;
            us.max_bandwidth_mbps = 100;
            us.overload_action = "failover_next".into();
        }
        {
            let uk = cfg.exit_nodes.get_mut("en-uk").unwrap();
            uk.ip_family = "dual_stack".into();
        }

        let mut health = BTreeMap::new();
        let mut us_h = ExitNodeHealth {
            healthy: true,
            latency_ms: Some(12),
            exit_ip: "1.2.3.4".into(),
            exit_ip_v4: "1.2.3.4".into(),
            exit_ip_v6: String::new(),
            checked_at: 1,
            error: String::new(),
            consecutive_fails: 0,
            consecutive_passes: 2,
            active_connections: 92, // 92% of 100 -> congested!
            current_mbps: 10.0,
            congested: false,
        };
        apply_congestion_check(None, &mut us_h, cfg.exit_nodes.get("en-us").unwrap());
        assert!(us_h.congested, "92/100 connections must trigger congestion");
        health.insert("en-us".into(), us_h);
        health.insert(
            "en-uk".into(),
            ExitNodeHealth {
                healthy: true,
                latency_ms: Some(20),
                exit_ip: "5.6.7.8".into(),
                exit_ip_v4: "5.6.7.8".into(),
                exit_ip_v6: "2001:db8::5".into(),
                checked_at: 1,
                error: String::new(),
                consecutive_fails: 0,
                consecutive_passes: 2,
                active_connections: 10,
                current_mbps: 5.0,
                congested: false,
            },
        );

        let client = cfg.clients.get("c-alice").unwrap();
        // Graceful spillover: en-us is congested -> routes to en-uk!
        let r_spill = resolve_for_client(client, &cfg.exit_nodes, &health, "fallback_then_direct");
        assert_eq!(r_spill.outbound_tag, "exit-uk-res");
        assert!(r_spill.failed_over);

        // When en-us is NOT congested (active_connections=20), it stays on en-us and enforces IPv4-only routing + PF caps
        health.get_mut("en-us").unwrap().congested = false;
        let usage = BTreeMap::new();
        let now = 1_700_000_000;
        let xray = render_xray_config(&cfg, &health, &usage, now).to_string();
        assert!(xray.contains("\"tag\":\"vless-reality-fb\""));
        assert!(xray.contains("\"port\":2053"));
        assert!(xray.contains("\"ip\":[\"::/0\"]"), "ipv4_only exit node must block IPv6 to prevent blackholing");

        let hy = render_hysteria_yaml(&cfg, &health, &usage, now);
        assert!(hy.contains("dst.ipv4"));
        assert!(hy.contains("dst.ipv6"));

        let pf = render_pf_anchor(&cfg, &health, &usage, now);
        assert!(pf.contains("rdr pass inet proto udp from any to (self) port 20000:50000 -> 127.0.0.1 port 8443"));
        assert!(pf.contains("keep state (max 100)"));
        assert!(pf.contains("pass in quick on awg0 inet proto udp from 10.66.66.2/32 to 10.66.66.1 port 53"));

        // Exported Clash, Sing-Box, Hysteria2 URI, and AWG client DNS
        let en_us = cfg.exit_nodes.get("en-us");
        let bundle = export_client_bundle(&cfg.general, client, en_us, &[]);
        assert!(bundle.hysteria2_uri.unwrap().contains("mport=20000-50000"));
        assert!(bundle.awg_conf.unwrap().contains("DNS = 10.66.66.1\n"));

        let clash = crate::exporter::build_clash_yaml(&cfg.general, &[(client, en_us)], &[]);
        assert!(clash.contains("Auto-Failover"));
        assert!(clash.contains("GEOSITE,CN,DIRECT"));
        assert!(clash.contains("DST-PORT,443)),REJECT"));
        assert!(clash.contains("ports: \"20000-50000\""));
        assert!(clash.contains("port: 2053"));

        let sb = build_singbox_subscription(&cfg.general, &[(client, en_us)], &[]).to_string();
        assert!(sb.contains("\"Auto-Failover\""));
        assert!(sb.contains("\"geosite-cn\""));
        assert!(sb.contains("\"protocol\":\"quic\""));
        assert!(sb.contains("20000:50000"));

        // Audit runs cleanly
        let audit_res = run_audit(&cfg);
        assert_eq!(audit_res["status"], "ok");
    }

    #[test]
    fn test_mesh_hmac_and_gating_and_anti_loop() {
        let mut cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        assert!(!cfg.general.mesh_enabled, "mesh_enabled must default to false");

        // Audit reports sec_mesh_bind pass when disabled, warn when enabled on 0.0.0.0
        let a_off = run_audit(&cfg);
        let c_off = a_off["checks"].as_array().unwrap().iter().find(|c| c["id"] == "sec_mesh_bind").unwrap();
        assert_eq!(c_off["status"], "pass");

        // Add an enabled mesh peer + a vless_reality exit node
        cfg.mesh_peers.insert(
            "mp-1".into(),
            MeshPeerConfig {
                uuid: "mp-1".into(),
                enabled: true,
                peer_id: "peer-uk01".into(),
                peer_name: "UK Router".into(),
                peer_api_url: "https://uk.example.com:8445".into(),
                shared_secret: "super-secret-mesh-key-32bytes-ok".into(),
                vless_uuid: "99999999-8888-4777-8666-555555555555".into(),
                max_connections: 10,
                max_bandwidth_mbps: 50,
                notes: String::new(),
            },
        );
        cfg.exit_nodes.insert(
            "en-mesh".into(),
            ExitNodeConfig {
                uuid: "en-mesh".into(),
                enabled: true,
                name: "UK Mesh".into(),
                tag: "mesh-peer-uk01".into(),
                country_code: "GB".into(),
                country_name: "United Kingdom".into(),
                city: "London".into(),
                provider_type: "mesh_peer".into(),
                protocol: "vless_reality".into(),
                host: "uk.example.com".into(),
                port: 443,
                username: String::new(),
                password: String::new(),
                udp_enabled: true,
                ip_family: "ipv4_only".into(),
                max_connections: 0,
                max_bandwidth_mbps: 0,
                overload_action: "failover_next".into(),
                fallback_exit_node: String::new(),
                priority: 10,
                allow_self_service: true,
                health_check_url: String::new(),
                mesh_api_url: "https://uk.example.com:8445".into(),
                mesh_api_secret: "secret".into(),
                mesh_peer_id: "peer-uk01".into(),
                vless_uuid: "99999999-8888-4777-8666-555555555555".into(),
                vless_reality_sni: "www.cloudflare.com".into(),
                vless_reality_public_key: "MESH_PUBKEY".into(),
                vless_reality_short_id: "a1b2c3d4".into(),
                vless_fingerprint: "chrome".into(),
                vless_fallback_port: 2053,
            },
        );
        cfg.clients.get_mut("c-alice").unwrap().exit_node = "en-mesh".into();

        let health = BTreeMap::new();
        let usage = BTreeMap::new();
        let now = 1_700_000_000;

        // When mesh_enabled == false, inbound mesh:<peer_id> must NOT be rendered
        let xray_off = render_xray_config(&cfg, &health, &usage, now).to_string();
        assert!(!xray_off.contains("mesh:peer-uk01"));
        assert!(xray_off.contains("\"protocol\":\"vless\""));
        assert!(xray_off.contains("MESH_PUBKEY"));

        // When mesh_enabled == true, inbound mesh:<peer_id> + anti-loop direct rule ARE rendered
        cfg.general.mesh_enabled = true;
        cfg.general.mesh_listen_host = "0.0.0.0".into();
        let a_on = run_audit(&cfg);
        let c_on = a_on["checks"].as_array().unwrap().iter().find(|c| c["id"] == "sec_mesh_bind").unwrap();
        assert_eq!(c_on["status"], "warn");

        let xray_on = render_xray_config(&cfg, &health, &usage, now);
        let xray_on_str = xray_on.to_string();
        assert!(xray_on_str.contains("mesh:peer-uk01"));
        let rules = xray_on["routing"]["rules"].as_array().unwrap();
        let mesh_rule = rules.iter().find(|r| r["user"].to_string().contains("mesh:peer-uk01")).unwrap();
        assert_eq!(mesh_rule["outboundTag"], "direct");

        // Hysteria2 keeps vless_reality mesh exit-node clients routed direct
        let hy = render_hysteria_yaml(&cfg, &health, &usage, now);
        assert!(!hy.contains("exit-mesh"));
        assert!(!hy.contains("auth.id == 'alice'"));

        // HMAC-SHA256 signing + verification + tamper + replay drift rejection
        let secret = "test-shared-secret";
        let ts = 1_700_000_000u64;
        let sig = crate::mesh::sign_mesh_request(secret, "POST", "/api/mesh/revoke", ts, b"{}");
        assert!(crate::mesh::verify_mesh_signature(secret, "POST", "/api/mesh/revoke", ts, b"{}", &sig, ts + 10).is_ok());
        assert!(crate::mesh::verify_mesh_signature(secret, "POST", "/api/mesh/revoke", ts, b"{\"x\":1}", &sig, ts + 10).is_err());
        assert!(crate::mesh::verify_mesh_signature(secret, "GET", "/api/mesh/revoke", ts, b"{}", &sig, ts + 10).is_err());
        assert!(crate::mesh::verify_mesh_signature(secret, "POST", "/api/mesh/revoke", ts, b"{}", &sig, ts + 120).is_err());
    }

    #[test]
    fn test_backup_servers_and_multi_client_exporters() {
        let cfg = parse_opnsense_xml(SAMPLE_XML).expect("parse xml");
        let client = cfg.clients.get("c-alice").unwrap();
        let en = cfg.exit_nodes.get("en-us");
        let bs1 = BackupServerConfig {
            uuid: "bs-1".into(),
            enabled: true,
            name: "CF-Backup-1".into(),
            provider_type: "cloudflare_ws".into(),
            address: "cf1.example.com".into(),
            port: 443,
            host: "cf1.example.com".into(),
            path: "/ws".into(),
            tls: true,
            uuid_secret: "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee".into(),
            fingerprint: "chrome".into(),
            alpn: "http/1.1".into(),
            custom_uri: String::new(),
            priority: 100,
            allow_self_service: true,
            notes: String::new(),
        };
        let bs2 = BackupServerConfig {
            uuid: "bs-2".into(),
            enabled: true,
            name: "CF-Backup-2".into(),
            provider_type: "trojan_ws".into(),
            address: "cf2.example.com".into(),
            port: 443,
            host: "cf2.example.com".into(),
            path: "/trojan".into(),
            tls: true,
            uuid_secret: "trojan-secret".into(),
            fingerprint: "chrome".into(),
            alpn: "http/1.1".into(),
            custom_uri: String::new(),
            priority: 200,
            allow_self_service: true,
            notes: String::new(),
        };
        let backups = vec![&bs2, &bs1]; // unsorted input

        let bundle = export_client_bundle(&cfg.general, client, en, &backups);
        assert_eq!(bundle.backup_uris.len(), 2);
        assert!(bundle.backup_uris[0].contains("CF-Backup-1"));
        assert!(bundle.backup_uris[1].contains("CF-Backup-2"));

        let clash = crate::exporter::build_clash_yaml(&cfg.general, &[(client, en)], &backups);
        let pos_primary = clash.find("alice-iphone-VLESS").unwrap();
        let pos_backup = clash.find("CF-Backup-1 [Emergency Backup]").unwrap();
        assert!(pos_primary < pos_backup, "primary must precede backup in Clash proxies/Auto-Failover");
        assert!(clash.contains("Emergency-Backup"));

        let sb = build_singbox_subscription(&cfg.general, &[(client, en)], &backups).to_string();
        assert!(sb.contains("\"Emergency-Backup\""));
        assert!(sb.contains("CF-Backup-1 [Emergency Backup]"));

        let surge = crate::exporter::build_surge_subscription(&cfg.general, &[(client, en)], &backups);
        assert!(surge.contains("SelfService-VPN = select"));
        assert!(surge.contains("Auto-Fastest = url-test"));
        assert!(surge.contains("Emergency-Backup = fallback"));
        assert!(surge.contains("CF-Backup-1 [Emergency Backup] = trojan") || surge.contains("CF-Backup-2 [Emergency Backup] = trojan"));

        let qx = crate::exporter::build_qx_subscription(&cfg.general, &[(client, en)], &backups);
        assert!(qx.contains("vless="));
        assert!(qx.contains("trojan="));

        let loon = crate::exporter::build_loon_subscription(&cfg.general, &[(client, en)], &backups);
        assert!(loon.contains("VLESS,"));
        assert!(loon.contains("Trojan,"));
    }
}
