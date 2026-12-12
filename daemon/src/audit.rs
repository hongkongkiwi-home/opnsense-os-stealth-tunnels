use crate::config::PluginConfig;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

fn bin_version(bin: &str, args: &[&str]) -> Option<String> {
    if !Path::new(bin).exists() {
        return None;
    }
    let out = Command::new(bin).args(args).output().ok()?;
    let text = if out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stderr).to_string()
    } else {
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    text.lines().next().map(|l| l.trim().to_string())
}

/// Run a GFW 2023–2026 anti-censorship, core binary, and exit-node safety audit.
pub fn run_audit(cfg: &PluginConfig) -> Value {
    let g = &cfg.general;
    let mut checks: Vec<Value> = Vec::new();
    let mut pass_count = 0usize;
    let mut warn_count = 0usize;
    let mut fail_count = 0usize;

    let mut add = |id: &str, status: &str, title: &str, detail: String| {
        match status {
            "pass" => pass_count += 1,
            "warn" => warn_count += 1,
            _ => fail_count += 1,
        }
        checks.push(json!({
            "id": id,
            "status": status,
            "title": title,
            "detail": detail
        }));
    };

    // 1. Core binary presence & versions
    let xray_ver = bin_version(&g.xray_binary, &["version"]);
    if let Some(ref v) = xray_ver {
        add("bin_xray", "pass", "Xray-core installed", v.clone());
    } else if g.xray_enabled {
        add("bin_xray", "fail", "Xray-core missing", format!("Binary not found at {}. Run 'Install / Update Cores'.", g.xray_binary));
    }

    let hy_ver = bin_version(&g.hysteria_binary, &["version"]);
    if let Some(ref v) = hy_ver {
        add("bin_hysteria", "pass", "Hysteria2 installed", v.clone());
    } else if g.hysteria_enabled {
        add("bin_hysteria", "fail", "Hysteria2 missing", format!("Binary not found at {}. Run 'Install / Update Cores'.", g.hysteria_binary));
    }

    let awg_ver = bin_version("/usr/local/bin/amneziawg-go", &["--version"])
        .or_else(|| bin_version("/usr/local/bin/awg", &["--version"]));
    if let Some(ref v) = awg_ver {
        add("bin_awg", "pass", "AmneziaWG installed", v.clone());
    } else if g.awg_enabled {
        add("bin_awg", "warn", "AmneziaWG binary missing", "Run 'Install / Update Cores' to install amneziawg-go & awg tools.".into());
    }

    // 2. USENIX '23 Fully Encrypted Traffic Defense: Hysteria2 Salamander obfuscation
    if g.hysteria_enabled {
        if g.hysteria_obfs_password.trim().is_empty() {
            add("gfw_salamander", "fail", "Hysteria2 Salamander obfuscation disabled", "Without Salamander, Hysteria2 exposes QUIC headers to GFW SNI/QUIC inspection. Click 'Generate Salamander Password'.".into());
        } else if g.hysteria_obfs_password.len() < 16 {
            add("gfw_salamander", "warn", "Short Salamander password", "Recommend at least 24 random characters.".into());
        } else {
            add("gfw_salamander", "pass", "Hysteria2 Salamander obfuscation enabled", format!("{} chars configured", g.hysteria_obfs_password.len()));
        }
    }

    // 3. USENIX '23 / DPI Defense: AmneziaWG non-textbook obfuscation parameters
    if g.awg_enabled {
        let textbook_s = g.awg_s1 == 0 && g.awg_s2 == 0;
        let textbook_h = g.awg_h1 == "1" && g.awg_h2 == "2" && g.awg_h3 == "3" && g.awg_h4 == "4";
        if textbook_s || textbook_h {
            add("gfw_awg_obfs", "warn", "Textbook AmneziaWG defaults detected (S1=0/S2=0 or H1..H4=1..4)", "Click 'Randomize AWG Obfuscation' so DPI cannot trivially fingerprint WireGuard magic headers.".into());
        } else {
            add("gfw_awg_obfs", "pass", "AmneziaWG obfuscation randomized", format!("Jc={}, S1={}, S2={}, custom 32-bit H1..H4", g.awg_jc, g.awg_s1, g.awg_s2));
        }
    }

    // 4. PETS '26 Unconditional TCP Port 443 Disruption: Non-443 VLESS fallback
    if g.xray_enabled {
        if g.xray_fallback_port == 0 || g.xray_fallback_port == g.xray_port {
            add("gfw_vless_fallback", "warn", "No non-443 VLESS fallback port configured", "Set VLESS Fallback Port (e.g. 2053 or 8443) to survive GFW TCP/443 blackouts.".into());
        } else {
            add("gfw_vless_fallback", "pass", "Non-443 VLESS fallback port active", format!("Primary TCP/{} + Fallback TCP/{}", g.xray_port, g.xray_fallback_port));
        }
        if g.xray_reality_private_key.is_empty() || g.xray_reality_public_key.is_empty() {
            add("gfw_reality_keys", "fail", "Reality X25519 keypair missing", "Click 'Generate Reality Keypair + ShortID' in Server & Portal Settings.".into());
        } else {
            add("gfw_reality_keys", "pass", "Reality X25519 keypair configured", format!("SNI: {}", g.xray_reality_sni));
        }
    }

    // 5. Hysteria2 UDP Port Hopping
    if g.hysteria_enabled {
        if g.hysteria_port_hopping.trim().is_empty() {
            add("gfw_hysteria_mport", "warn", "Hysteria2 UDP port hopping not configured", "Optional: set a UDP range like 20000-50000 to defeat per-port UDP throttling.".into());
        } else {
            add("gfw_hysteria_mport", "pass", "Hysteria2 UDP port hopping active", format!("UDP {} -> {}", g.hysteria_port_hopping, g.hysteria_port));
        }
    }

    // 6. S&P '25 Henan / Provincial Firewall + USENIX '25 QUIC SNI Blocking
    if g.sub_routing_profile == "cn_whitelist" && g.sub_block_quic {
        add("gfw_sub_routing", "pass", "CN-Whitelist + Split-Horizon DoH + QUIC blocking enabled", "Subscriptions route CN direct via AliDNS/DoH and block unproxied UDP/443 QUIC.".into());
    } else {
        add("gfw_sub_routing", "warn", "Subscription anti-censorship routing partial", format!("Profile: {}, Block QUIC: {}", g.sub_routing_profile, g.sub_block_quic));
    }

    // 7. Portal Exposure Safety
    if g.portal_enabled && (g.portal_listen_host == "0.0.0.0" || g.portal_listen_host == "::") {
        add("sec_portal_bind", "warn", "Self-Service Portal listening on public interface without TLS", "Bind portal to 127.0.0.1 behind a TLS reverse proxy (Caddy/HAProxy) or disable when not needed.".into());
    } else {
        add("sec_portal_bind", "pass", "Self-Service Portal exposure safe", if g.portal_enabled { format!("Bound to {}:{}", g.portal_listen_host, g.portal_listen_port) } else { "Disabled (Admin-GUI only)".into() });
    }

    // 8. Exit-Node IP Family & Connection Cap check
    let capped_nodes = cfg.exit_nodes.values().filter(|n| n.enabled && (n.max_connections > 0 || n.max_bandwidth_mbps > 0)).count();
    let total_nodes = cfg.exit_nodes.values().filter(|n| n.enabled).count();
    add(
        "exit_nodes_limits",
        "pass",
        "Exit Nodes & Provider Caps",
        format!("{} enabled exit node(s), {} with connection/bandwidth limits configured", total_nodes, capped_nodes),
    );

    // 9. Residential Mesh REST API Exposure (disabled by default for minimal attack surface)
    if g.mesh_enabled && (g.mesh_listen_host == "0.0.0.0" || g.mesh_listen_host == "::") {
        add(
            "sec_mesh_bind",
            "warn",
            "Mesh REST API listening on public interface without TLS",
            "Bind mesh_listen_host to 127.0.0.1 behind a TLS reverse proxy (Caddy/HAProxy) or disable mesh_enabled when not pairing/syncing.".into(),
        );
    } else {
        add(
            "sec_mesh_bind",
            "pass",
            "Residential Mesh REST API exposure safe",
            if g.mesh_enabled {
                format!("Mesh enabled on {}:{}", g.mesh_listen_host, g.mesh_listen_port)
            } else {
                "Disabled by default (minimal attack surface)".into()
            },
        );
    }

    // 10. Public Host configured check
    if g.public_host.trim().is_empty() || g.public_host.trim() == "home.starship.nexus" {
        add(
            "cfg_public_host",
            "warn",
            "Public Host not customized",
            "Set your router's public domain or IP under Server & Portal Settings before exporting client configs.".into(),
        );
    } else {
        add("cfg_public_host", "pass", "Public Host configured", g.public_host.clone());
    }

    // 11. Hysteria2 TLS cert/key existence check
    if g.hysteria_enabled {
        let cert_ok = !g.hysteria_cert_path.is_empty() && Path::new(&g.hysteria_cert_path).exists();
        let key_ok = !g.hysteria_key_path.is_empty() && Path::new(&g.hysteria_key_path).exists();
        if cert_ok && key_ok {
            add("hy2_tls_files", "pass", "Hysteria2 TLS cert & key present", g.hysteria_cert_path.clone());
        } else {
            add(
                "hy2_tls_files",
                "warn",
                "Hysteria2 TLS cert or key file not found",
                format!("Checked '{}' and '{}'.", g.hysteria_cert_path, g.hysteria_key_path),
            );
        }
    }

    // 12. PF anchor loaded check
    match Command::new("pfctl").args(["-a", "selfservicevpn", "-sr"]).output() {
        Ok(o) if o.status.success() => {
            let count = String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.trim().is_empty()).count();
            add("pf_anchor", "pass", "PF anchor loaded", format!("{} filter rule(s) active in anchor 'selfservicevpn'", count));
        }
        Ok(o) => {
            add("pf_anchor", "warn", "PF anchor check failed", String::from_utf8_lossy(&o.stderr).trim().to_string());
        }
        Err(_) => {}
    }

    json!({
        "status": "ok",
        "summary": {
            "pass": pass_count,
            "warn": warn_count,
            "fail": fail_count
        },
        "versions": {
            "xray": xray_ver.unwrap_or_else(|| "not installed".into()),
            "hysteria": hy_ver.unwrap_or_else(|| "not installed".into()),
            "amneziawg": awg_ver.unwrap_or_else(|| "not installed".into())
        },
        "checks": checks
    })
}
