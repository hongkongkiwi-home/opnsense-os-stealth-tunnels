use crate::config::PluginConfig;
use crate::exitnode::{load_health_state, DEFAULT_HEALTH_FILE};
use crate::usage::{load_usage, poll_and_update_usage, DEFAULT_USAGE_FILE};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;

fn is_process_running(pattern: &str) -> bool {
    let p = pattern.trim();
    if p.is_empty() {
        return false;
    }
    Command::new("pgrep")
        .args(["-f", p])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn is_awg_up(iface: &str) -> bool {
    Command::new("ifconfig")
        .arg(iface)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn format_bytes(b: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1_048_576.0;
    const GB: f64 = 1_073_741_824.0;
    let f = b as f64;
    if b < 1024 {
        format!("{} B", b)
    } else if b < 1_048_576 {
        format!("{:.1} KB", f / KB)
    } else if b < 1_073_741_824 {
        format!("{:.1} MB", f / MB)
    } else {
        format!("{:.2} GB", f / GB)
    }
}

fn last_nonempty_line(path: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    content
        .lines()
        .rev()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .map(|l| l.to_string())
}

fn find_certmagic_cert() -> Option<String> {
    let root = Path::new("/var/db/hysteria-acme/certificates");
    if !root.is_dir() {
        return None;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("crt") {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }
    None
}

/// Check X.509 cert expiry using openssl. Returns Some(true) if expired/expiring within `secs`,
/// Some(false) if valid past `secs`, or None if openssl is unavailable or file unreadable.
fn cert_expires_within(cert_path: &str, secs: u64) -> Option<bool> {
    let out = Command::new("openssl")
        .args(["x509", "-in", cert_path, "-noout", "-checkend", &secs.to_string()])
        .output()
        .ok()?;
    // openssl returns 0 if cert does NOT expire within secs, 1 if it DOES (or if file is corrupt/invalid).
    match out.status.code() {
        Some(0) => Some(false),
        Some(1) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if stdout.contains("Certificate will expire") && stderr.trim().is_empty() {
                Some(true)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn file_nonempty(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return false;
    }
    fs::metadata(trimmed).map(|m| m.len() > 0).unwrap_or(false)
}

fn push_issue(
    issues: &mut Vec<Value>,
    severity: &str,
    core: &str,
    title: &str,
    detail: String,
    recommendation: String,
    section: &str,
) {
    issues.push(json!({
        "severity": severity,
        "core": core,
        "title": title,
        "detail": detail,
        "recommendation": recommendation,
        "section": section
    }));
}

fn build_issues(
    cfg: &PluginConfig,
    xray_running: bool,
    hysteria_running: bool,
    awg_running: bool,
) -> (Vec<&'static str>, Vec<Value>) {
    let g = &cfg.general;
    let mut missing_setup: Vec<&'static str> = Vec::new();
    let mut issues: Vec<Value> = Vec::new();

    if g.public_host.trim().is_empty() {
        missing_setup.push("Public Host");
        push_issue(
            &mut issues,
            "warn",
            "general",
            "Public Host not set",
            "Client subscriptions and QR codes need a public domain or IP.".into(),
            "Set Public Host in Settings -> Server & Portal before sharing configs.".into(),
            "settings",
        );
    }

    let mut xray_blocked = false;
    if g.xray_enabled {
        if !Path::new(&g.xray_binary).exists() {
            xray_blocked = true;
            push_issue(
                &mut issues,
                "error",
                "xray",
                "Xray-core binary missing",
                format!("Not found at '{}'.", g.xray_binary),
                "Run Install / Update Core Binaries in Settings -> Maintenance.".into(),
                "settings",
            );
        }
        if g.xray_reality_public_key.trim().is_empty() || g.xray_reality_private_key.trim().is_empty() {
            missing_setup.push("Reality Keypair");
            xray_blocked = true;
            push_issue(
                &mut issues,
                "error",
                "xray",
                "Reality X25519 keypair missing",
                "VLESS Reality clients cannot connect without a keypair.".into(),
                "Click Generate Reality Keypair + ShortID in Settings -> Xray.".into(),
                "settings",
            );
        }
        if !xray_running && !xray_blocked {
            let detail = last_nonempty_line("/var/log/xray/error.log")
                .unwrap_or_else(|| "Xray service is enabled but not running.".into());
            push_issue(
                &mut issues,
                "error",
                "xray",
                "Xray is stopped",
                detail,
                "Click Start on the Xray card or inspect Diagnostics -> Live Logs (source: Xray).".into(),
                "diagnostics",
            );
        }
    }

    let mut hy_blocked = false;
    if g.hysteria_enabled {
        if !Path::new(&g.hysteria_binary).exists() {
            hy_blocked = true;
            push_issue(
                &mut issues,
                "error",
                "hysteria",
                "Hysteria2 binary missing",
                format!("Not found at '{}'.", g.hysteria_binary),
                "Run Install / Update Core Binaries in Settings -> Maintenance.".into(),
                "settings",
            );
        }
        let (hy_cert_path, hy_key_path) = if !g.hysteria_cert_ref.trim().is_empty() {
            ("/var/db/stealthtunnels_hysteria_cert.pem", "/var/db/stealthtunnels_hysteria_key.pem")
        } else {
            (g.hysteria_cert_path.as_str(), g.hysteria_key_path.as_str())
        };
        let cert_ok = file_nonempty(hy_cert_path);
        let key_ok = file_nonempty(hy_key_path);
        if !cert_ok || !key_ok {
            missing_setup.push("Hysteria2 TLS Certificate");
            hy_blocked = true;
            let rec = match find_certmagic_cert() {
                Some(found) => format!(
                    "Select a valid OPNsense Trust certificate or update TLS cert/key paths in Settings -> Hysteria2. Found CertMagic cert: {}",
                    found
                ),
                None => "Select a valid OPNsense Trust certificate or set existing TLS cert/key paths in Settings -> Hysteria2, then click Apply & Reload Services.".into(),
            };
            push_issue(
                &mut issues,
                "error",
                "hysteria",
                "Hysteria2 TLS certificate or key missing",
                format!("Checked '{}' and '{}'.", hy_cert_path, hy_key_path),
                rec,
                "settings",
            );
        } else if cert_expires_within(hy_cert_path, 0) == Some(true) {
            hy_blocked = true;
            push_issue(
                &mut issues,
                "error",
                "hysteria",
                "Hysteria2 TLS certificate expired",
                format!("Certificate '{}' is expired.", hy_cert_path),
                "Renew the certificate or select a valid OPNsense Trust certificate in Settings -> Hysteria2.".into(),
                "settings",
            );
        } else if cert_expires_within(hy_cert_path, 1_209_600) == Some(true) {
            push_issue(
                &mut issues,
                "warn",
                "hysteria",
                "Hysteria2 TLS certificate expires within 14 days",
                format!("Certificate '{}' will expire soon.", hy_cert_path),
                "Renew the certificate or switch to an auto-renewed OPNsense ACME certificate before it expires.".into(),
                "settings",
            );
        }
        if !hysteria_running && !hy_blocked {
            let detail = last_nonempty_line("/var/log/hysteria/hysteria.log")
                .unwrap_or_else(|| "Hysteria2 service is enabled but not running.".into());
            push_issue(
                &mut issues,
                "error",
                "hysteria",
                "Hysteria2 is stopped",
                detail,
                "Click Start on the Hysteria2 card or inspect Diagnostics -> Live Logs (source: Hysteria2).".into(),
                "diagnostics",
            );
        }
    }

    let mut awg_blocked = false;
    if g.awg_enabled {
        let has_awg_bin = Path::new("/usr/local/bin/amneziawg-go").exists()
            || Path::new("/usr/local/bin/awg").exists();
        if !has_awg_bin {
            awg_blocked = true;
            push_issue(
                &mut issues,
                "error",
                "awg",
                "AmneziaWG binary missing",
                "Neither amneziawg-go nor awg was found in /usr/local/bin.".into(),
                "Run Install / Update Core Binaries in Settings -> Maintenance.".into(),
                "settings",
            );
        }
        if g.awg_public_key.trim().is_empty() {
            missing_setup.push("AmneziaWG Keypair");
            awg_blocked = true;
            push_issue(
                &mut issues,
                "error",
                "awg",
                "AmneziaWG keypair missing",
                "AmneziaWG peers cannot connect without a server keypair.".into(),
                "Generate an AmneziaWG keypair in Settings -> AmneziaWG.".into(),
                "settings",
            );
        }
        if !awg_running && !awg_blocked {
            push_issue(
                &mut issues,
                "error",
                "awg",
                "AmneziaWG interface is down",
                format!("Interface '{}' is not active.", g.awg_interface),
                "Click Start on the AmneziaWG card or click Apply & Reload Services.".into(),
                "diagnostics",
            );
        }
    }

    (missing_setup, issues)
}

pub fn collect_stats(cfg: &PluginConfig, health_file: &str, usage_file: &str) -> Value {
    let g = &cfg.general;
    let health = load_health_state(if health_file.is_empty() {
        DEFAULT_HEALTH_FILE
    } else {
        health_file
    });

    let ufile = if usage_file.is_empty() {
        DEFAULT_USAGE_FILE
    } else {
        usage_file
    };
    let mut usage = load_usage(ufile);
    // Compute live deltas in memory without writing to disk, so the 60s serve loop
    // remains the single writer and never misses a newly_over_quota transition.
    let _ = poll_and_update_usage(cfg, &mut usage);

    let total_exit_nodes = cfg.exit_nodes.values().filter(|n| n.enabled).count();
    let healthy_exit_nodes = cfg
        .exit_nodes
        .iter()
        .filter(|(uuid, n)| n.enabled && health.get(*uuid).map(|h| h.healthy).unwrap_or(true))
        .count();
    let congested_exit_nodes = cfg
        .exit_nodes
        .iter()
        .filter(|(uuid, n)| n.enabled && health.get(*uuid).map(|h| h.congested).unwrap_or(false))
        .count();

    let xray_running = is_process_running(&g.xray_binary);
    let hysteria_running = is_process_running(&g.hysteria_binary);
    let awg_running = is_awg_up(&g.awg_interface);
    let daemon_running = is_process_running("stealthtunnels-daemon serve");
    let portal_running = g.portal_enabled && daemon_running;

    let total_clients = cfg.clients.values().filter(|c| c.enabled).count();
    let online_clients = cfg
        .clients
        .iter()
        .filter(|(id, c)| c.enabled && usage.get(*id).map(|u| u.online).unwrap_or(false))
        .count();
    let total_tx: u64 = cfg
        .clients
        .keys()
        .filter_map(|id| usage.get(id).map(|u| u.tx_bytes))
        .fold(0u64, |acc, v| acc.saturating_add(v));
    let total_rx: u64 = cfg
        .clients
        .keys()
        .filter_map(|id| usage.get(id).map(|u| u.rx_bytes))
        .fold(0u64, |acc, v| acc.saturating_add(v));

    let (missing_setup, issues) = build_issues(cfg, xray_running, hysteria_running, awg_running);

    json!({
        "status": "ok",
        "services": {
            "xray": xray_running,
            "hysteria": hysteria_running,
            "awg": awg_running,
            "daemon": daemon_running,
            "portal": portal_running
        },
        "total_clients": total_clients,
        "online_clients": online_clients,
        "total_exit_nodes": total_exit_nodes,
        "healthy_exit_nodes": healthy_exit_nodes,
        "total_tx_bytes": total_tx,
        "total_rx_bytes": total_rx,
        "traffic_human": format_bytes(total_tx.saturating_add(total_rx)),
        "clients": {
            "online": online_clients,
            "total": total_clients
        },
        "exit_nodes": {
            "healthy": healthy_exit_nodes,
            "total": total_exit_nodes,
            "congested": congested_exit_nodes
        },
        "issues": issues,
        "config": {
            "public_host": g.public_host,
            "xray_enabled": g.xray_enabled,
            "xray_port": g.xray_port,
            "xray_fallback_port": g.xray_fallback_port,
            "hysteria_enabled": g.hysteria_enabled,
            "hysteria_port": g.hysteria_port,
            "hysteria_port_hopping": g.hysteria_port_hopping,
            "awg_enabled": g.awg_enabled,
            "awg_port": g.awg_port,
            "awg_interface": g.awg_interface,
            "portal_enabled": g.portal_enabled,
            "portal_listen_port": g.portal_listen_port,
            "portal_public_url": g.portal_public_url,
            "mesh_enabled": g.mesh_enabled,
            "missing_setup": missing_setup
        },
        "client_usage": usage
    })
}
