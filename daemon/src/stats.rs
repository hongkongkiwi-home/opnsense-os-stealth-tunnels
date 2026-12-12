use crate::config::PluginConfig;
use crate::exitnode::{load_health_state, DEFAULT_HEALTH_FILE};
use crate::usage::{load_usage, poll_and_update_usage, DEFAULT_USAGE_FILE};
use serde_json::{json, Value};
use std::process::Command;

fn is_process_running(pattern: &str) -> bool {
    Command::new("pgrep")
        .args(["-f", pattern])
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
    let daemon_running = is_process_running("selfservicevpn-daemon serve");
    let portal_running = g.portal_enabled && daemon_running;

    let total_clients = cfg.clients.values().filter(|c| c.enabled).count();
    let online_clients = usage.values().filter(|u| u.online).count();
    let total_tx: u64 = usage.values().map(|u| u.tx_bytes).sum();
    let total_rx: u64 = usage.values().map(|u| u.rx_bytes).sum();

    let mut missing_setup: Vec<&str> = Vec::new();
    if g.public_host.trim().is_empty() {
        missing_setup.push("Public Host");
    }
    if g.xray_enabled && g.xray_reality_public_key.trim().is_empty() {
        missing_setup.push("Reality Keypair");
    }
    if g.awg_enabled && g.awg_public_key.trim().is_empty() {
        missing_setup.push("AmneziaWG Keypair");
    }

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
        "traffic_human": format_bytes(total_tx + total_rx),
        "clients": {
            "online": online_clients,
            "total": total_clients
        },
        "exit_nodes": {
            "healthy": healthy_exit_nodes,
            "total": total_exit_nodes,
            "congested": congested_exit_nodes
        },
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
