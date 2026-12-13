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

/// Run a censorship-resistance, core binary, and exit-node safety audit.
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
        let recommendation = if status == "pass" {
            ""
        } else {
            match id {
                "bin_xray" | "bin_hysteria" | "bin_awg" => {
                    "Run 'Install / Update Core Binaries' in Settings -> Maintenance."
                }
                "gfw_salamander" => {
                    "Click 'Generate Salamander Password' in Settings -> Hysteria2 and apply."
                }
                "gfw_awg_obfs" => {
                    "Click 'Randomize AWG Obfuscation' in Settings -> AmneziaWG."
                }
                "gfw_vless_fallback" => {
                    "Set VLESS Fallback Port (e.g. 2053 or 8443) in Settings -> Xray."
                }
                "gfw_reality_keys" => {
                    "Click 'Generate Reality Keypair + ShortID' in Settings -> Xray."
                }
                "gfw_hysteria_mport" => {
                    "Set a UDP port hopping range like 20000-50000 in Settings -> Hysteria2."
                }
                "gfw_sub_routing" => {
                    "Switch subscription routing profile to 'cn_whitelist' and enable QUIC blocking."
                }
                "sec_portal_bind" => {
                    "Bind portal_listen_host to 127.0.0.1 behind a TLS reverse proxy or disable the portal."
                }
                "sec_mesh_bind" => {
                    "Bind mesh_listen_host to 127.0.0.1 behind a TLS reverse proxy or disable mesh_enabled."
                }
                "cfg_public_host" => {
                    "Set your router's public domain or IP in Settings -> Server & Portal."
                }
                "hy2_tls_files" => {
                    "Select a valid OPNsense Trust certificate or set existing TLS cert/key paths in Settings -> Hysteria2."
                }
                "pf_anchor" => {
                    "Click 'Apply & Reload Services' to reload the PF anchor and check Diagnostics -> Live Logs."
                }
                "reality_target" => {
                    "Choose a reachable TLS 1.3 + HTTP/2 destination domain (e.g. www.cloudflare.com:443) in Settings -> Xray."
                }
                _ => "Inspect Diagnostics -> Live Logs for more details.",
            }
        };
        let mut obj = json!({
            "id": id,
            "status": status,
            "title": title,
            "detail": detail
        });
        if !recommendation.is_empty() {
            obj["recommendation"] = json!(recommendation);
        }
        checks.push(obj);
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
    let ph = g.public_host.trim();
    if ph.is_empty() || ph.eq_ignore_ascii_case("example.com") || ph.ends_with(".example.com") {
        add(
            "cfg_public_host",
            "warn",
            "Public Host not customized",
            "Set your router's public domain or IP under Server & Portal Settings before exporting client configs.".into(),
        );
    } else {
        add("cfg_public_host", "pass", "Public Host configured", g.public_host.clone());
    }

    // 11. Hysteria2 TLS cert/key existence & expiry check
    if g.hysteria_enabled {
        let (hy_cert_path, hy_key_path) = if !g.hysteria_cert_ref.trim().is_empty() {
            ("/var/db/stealthtunnels_hysteria_cert.pem", "/var/db/stealthtunnels_hysteria_key.pem")
        } else {
            (g.hysteria_cert_path.as_str(), g.hysteria_key_path.as_str())
        };
        let cert_ok = !hy_cert_path.is_empty() && Path::new(hy_cert_path).exists();
        let key_ok = !hy_key_path.is_empty() && Path::new(hy_key_path).exists();
        if !cert_ok || !key_ok {
            add(
                "hy2_tls_files",
                "fail",
                "Hysteria2 TLS cert or key file not found",
                format!("Checked '{}' and '{}'.", hy_cert_path, hy_key_path),
            );
        } else {
            let check_expiry = |secs: &str| -> Option<bool> {
                let out = Command::new("openssl")
                    .args(["x509", "-in", hy_cert_path, "-noout", "-checkend", secs])
                    .output()
                    .ok()?;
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
            };
            let expired_state = check_expiry("0");
            let expired = expired_state == Some(true);
            let expiring_soon = expired_state == Some(false) && check_expiry("1209600") == Some(true);
            if expired_state.is_none() {
                add(
                    "hy2_tls_files",
                    "fail",
                    "Hysteria2 TLS certificate is invalid or unreadable",
                    format!("Could not parse X.509 certificate at '{}'.", hy_cert_path),
                );
            } else if expired {
                add(
                    "hy2_tls_files",
                    "fail",
                    "Hysteria2 TLS certificate expired",
                    format!("Certificate '{}' has expired.", hy_cert_path),
                );
            } else if expiring_soon {
                add(
                    "hy2_tls_files",
                    "warn",
                    "Hysteria2 TLS certificate expires within 14 days",
                    format!("Certificate '{}' will expire soon.", hy_cert_path),
                );
            } else {
                add("hy2_tls_files", "pass", "Hysteria2 TLS cert & key present", hy_cert_path.to_string());
            }
        }
    }

    // 12. PF anchor loaded check
    match Command::new("pfctl").args(["-a", "stealthtunnels", "-sr"]).output() {
        Ok(o) if o.status.success() => {
            let count = String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.trim().is_empty()).count();
            add("pf_anchor", "pass", "PF anchor loaded", format!("{} filter rule(s) active in anchor 'stealthtunnels'", count));
        }
        Ok(o) => {
            add("pf_anchor", "warn", "PF anchor check failed", String::from_utf8_lossy(&o.stderr).trim().to_string());
        }
        Err(_) => {}
    }

    // 13. Reality target TLS 1.3 + HTTP/2 reachability check
    if g.xray_enabled && !g.xray_reality_dest.trim().is_empty() {
        let rt = test_reality_target(&g.xray_reality_dest);
        if rt["ok"].as_bool().unwrap_or(false) {
            add(
                "reality_target",
                "pass",
                "Reality target reachable over TLS 1.3 + H2",
                format!(
                    "{} (HTTP {} via v{}, TLS {}ms)",
                    g.xray_reality_dest,
                    rt["http_code"].as_str().unwrap_or("?"),
                    rt["http_version"].as_str().unwrap_or("?"),
                    rt["tls_ms"].as_u64().unwrap_or(0)
                ),
            );
        } else {
            add(
                "reality_target",
                "warn",
                "Reality target probe failed",
                rt["error"].as_str().unwrap_or("unreachable").to_string(),
            );
        }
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

/// Parse a `host:port` Reality destination string into `(host, port)`. Defaults port to 443.
fn parse_reality_dest(dest: &str) -> Result<(String, u16), String> {
    let trimmed = dest.trim();
    if trimmed.is_empty() {
        return Err("Reality destination is empty".into());
    }
    let (host, port) = if let Some(rest) = trimmed.strip_prefix('[') {
        let end = rest.find(']').ok_or_else(|| "Malformed IPv6 destination".to_string())?;
        let h = &rest[..end];
        let after = &rest[end + 1..];
        let p = if let Some(ps) = after.strip_prefix(':') {
            ps.parse::<u16>().map_err(|_| "Invalid port".to_string())?
        } else {
            443
        };
        (h.to_string(), p)
    } else if let Some((h, ps)) = trimmed.rsplit_once(':') {
        if h.contains(':') {
            return Err("Unbracketed IPv6 Reality destination; use [addr]:port".into());
        }
        let p = ps.parse::<u16>().map_err(|_| "Invalid port".to_string())?;
        (h.to_string(), p)
    } else {
        (trimmed.to_string(), 443)
    };
    if port == 0 {
        return Err("Reality destination port must be 1..=65535".into());
    }
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'_'))
    {
        return Err(format!("Invalid host characters in '{}'", dest));
    }
    Ok((host, port))
}

/// Probe a Reality `dest` target for TLS 1.3 + HTTP/2 support and measure connect/TLS handshake latency.
pub fn test_reality_target(dest: &str) -> Value {
    let (host, port) = match parse_reality_dest(dest) {
        Ok(hp) => hp,
        Err(e) => {
            return json!({
                "ok": false,
                "dest": dest,
                "http_code": "",
                "http_version": "",
                "connect_ms": 0,
                "tls_ms": 0,
                "error": e
            });
        }
    };
    let url = if host.contains(':') {
        format!("https://[{}]:{}/", host, port)
    } else {
        format!("https://{}:{}/", host, port)
    };
    let out = Command::new("curl")
        .args([
            "-sS",
            "-o",
            "/dev/null",
            "--tlsv1.3",
            "--http2",
            "--max-time",
            "8",
            "-w",
            "%{http_code} %{time_connect} %{time_appconnect} %{http_version}",
            &url,
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            let txt = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let parts: Vec<&str> = txt.split_whitespace().collect();
            let http_code = parts.first().copied().unwrap_or("").to_string();
            let connect_ms = parts
                .get(1)
                .and_then(|s| s.parse::<f64>().ok())
                .map(|s| (s * 1000.0).round() as u64)
                .unwrap_or(0);
            let tls_ms = parts
                .get(2)
                .and_then(|s| s.parse::<f64>().ok())
                .map(|s| (s * 1000.0).round() as u64)
                .unwrap_or(0);
            let http_version = parts.get(3).copied().unwrap_or("").to_string();
            let ok = !http_code.is_empty() && http_code != "000" && http_version == "2";
            let error = if ok {
                String::new()
            } else {
                format!(
                    "Expected HTTP/2 over TLS 1.3 (got HTTP {} / v{})",
                    http_code, http_version
                )
            };
            json!({
                "ok": ok,
                "dest": dest,
                "http_code": http_code,
                "http_version": http_version,
                "connect_ms": connect_ms,
                "tls_ms": tls_ms,
                "error": error
            })
        }
        Ok(o) => {
            let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
            json!({
                "ok": false,
                "dest": dest,
                "http_code": "",
                "http_version": "",
                "connect_ms": 0,
                "tls_ms": 0,
                "error": if stderr.is_empty() { format!("curl exit {}", o.status) } else { stderr }
            })
        }
        Err(e) => json!({
            "ok": false,
            "dest": dest,
            "http_code": "",
            "http_version": "",
            "connect_ms": 0,
            "tls_ms": 0,
            "error": format!("curl exec failed: {}", e)
        }),
    }
}
