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

    let xray_running = is_process_running(&g.xray_binary);
    let hysteria_running = is_process_running(&g.hysteria_binary);
    let awg_running = is_awg_up(&g.awg_interface);
    let portal_running = g.portal_enabled && is_process_running("selfservicevpn-daemon serve");

    let online_clients = usage.values().filter(|u| u.online).count();
    let total_tx: u64 = usage.values().map(|u| u.tx_bytes).sum();
    let total_rx: u64 = usage.values().map(|u| u.rx_bytes).sum();

    json!({
        "status": "ok",
        "services": {
            "xray": xray_running,
            "hysteria": hysteria_running,
            "awg": awg_running,
            "portal": portal_running
        },
        "total_clients": cfg.clients.values().filter(|c| c.enabled).count(),
        "online_clients": online_clients,
        "total_exit_nodes": total_exit_nodes,
        "healthy_exit_nodes": healthy_exit_nodes,
        "total_tx_bytes": total_tx,
        "total_rx_bytes": total_rx,
        "client_usage": usage
    })
}
