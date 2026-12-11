use serde::Serialize;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Default)]
pub struct LiveImportResult {
    pub xray: Value,
    pub hysteria: Value,
    pub awg: Value,
}

/// Inspect existing live configs in `/usr/local/etc/{xray,hysteria,amnezia}` (read-only)
/// and return structured JSON so the OPNsense PHP helper can import them into config.xml.
pub fn scan_live_configs(xray_path: &str, hysteria_path: &str, awg_path: &str) -> LiveImportResult {
    LiveImportResult {
        xray: parse_xray_file(xray_path),
        hysteria: parse_hysteria_file(hysteria_path),
        awg: parse_awg_file(awg_path),
    }
}

fn parse_xray_file(path: &str) -> Value {
    let raw = match fs::read_to_string(Path::new(path)) {
        Ok(s) => s,
        Err(_) => return json!({ "found": false }),
    };
    let v: Value = match serde_json::from_str(&raw) {
        Ok(val) => val,
        Err(e) => return json!({ "found": false, "error": e.to_string() }),
    };

    let mut port = 443u64;
    let mut dest = String::new();
    let mut sni = String::new();
    let mut priv_key = String::new();
    let mut short_ids = Vec::new();
    let mut clients = Vec::new();

    if let Some(inbounds) = v.get("inbounds").and_then(|x| x.as_array()) {
        for ib in inbounds {
            if ib.get("protocol").and_then(|p| p.as_str()) == Some("vless") {
                if let Some(p) = ib.get("port").and_then(|x| x.as_u64()) {
                    port = p;
                }
                if let Some(rs) = ib
                    .get("streamSettings")
                    .and_then(|s| s.get("realitySettings"))
                {
                    dest = rs.get("dest").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    priv_key = rs.get("privateKey").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if let Some(arr) = rs.get("serverNames").and_then(|x| x.as_array()) {
                        if let Some(first) = arr.first().and_then(|x| x.as_str()) {
                            sni = first.to_string();
                        }
                    }
                    if let Some(arr) = rs.get("shortIds").and_then(|x| x.as_array()) {
                        for sid in arr {
                            if let Some(s) = sid.as_str() {
                                if !s.is_empty() {
                                    short_ids.push(s.to_string());
                                }
                            }
                        }
                    }
                }
                if let Some(arr) = ib.get("settings").and_then(|s| s.get("clients")).and_then(|x| x.as_array()) {
                    for c in arr {
                        if let Some(id) = c.get("id").and_then(|x| x.as_str()) {
                            clients.push(json!({
                                "id": id,
                                "email": c.get("email").and_then(|x| x.as_str()).unwrap_or("")
                            }));
                        }
                    }
                }
            }
        }
    }

    json!({
        "found": true,
        "port": port,
        "reality_dest": dest,
        "reality_sni": sni,
        "reality_private_key": priv_key,
        "reality_short_ids": short_ids.join(","),
        "clients": clients
    })
}

fn parse_hysteria_file(path: &str) -> Value {
    let raw = match fs::read_to_string(Path::new(path)) {
        Ok(s) => s,
        Err(_) => return json!({ "found": false }),
    };

    let mut port: u16 = 8443;
    let mut cert = String::new();
    let mut key = String::new();
    let mut obfs_pw = String::new();
    let mut masq_url = String::new();
    let mut users: Vec<Value> = Vec::new();
    let mut in_salamander = false;
    let mut in_auth = false;
    let mut in_userpass = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            in_salamander = false;
            in_auth = trimmed.starts_with("auth:");
            in_userpass = false;
        }
        if trimmed.starts_with("salamander:") {
            in_salamander = true;
            continue;
        }
        if in_auth && trimmed.starts_with("userpass:") {
            in_userpass = true;
            continue;
        }
        if in_userpass && indent <= 2 && !trimmed.starts_with("userpass:") {
            in_userpass = false;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key_name = k.trim().trim_matches('"').trim_matches('\'');
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if in_userpass && !key_name.is_empty() && !val.is_empty() && key_name != "_disabled_placeholder" {
                users.push(json!({ "username": key_name, "password": val }));
                continue;
            }
            match key_name {
                "listen" => {
                    if let Some(p) = val.rsplit(':').next().and_then(|s| s.parse::<u16>().ok()) {
                        port = p;
                    }
                }
                "cert" => cert = val,
                "key" => key = val,
                "password" if in_salamander => obfs_pw = val,
                "password" if in_auth && !in_userpass && !val.is_empty() => {
                    users.push(json!({ "username": "default", "password": val }));
                }
                "url" if masq_url.is_empty() => masq_url = val,
                _ => {}
            }
        }
    }

    json!({
        "found": true,
        "port": port,
        "cert_path": cert,
        "key_path": key,
        "obfs_password": obfs_pw,
        "masquerade_url": masq_url,
        "users": users
    })
}

fn parse_awg_file(path: &str) -> Value {
    let raw = match fs::read_to_string(Path::new(path)) {
        Ok(s) => s,
        Err(_) => return json!({ "found": false }),
    };

    let mut section = String::new();
    let mut iface = serde_json::Map::new();
    let mut peers: Vec<Value> = Vec::new();
    let mut cur_peer = serde_json::Map::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if section == "Peer" && !cur_peer.is_empty() {
                peers.push(Value::Object(cur_peer.clone()));
                cur_peer.clear();
            }
            section = trimmed[1..trimmed.len() - 1].to_string();
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim().to_string();
            let val = Value::String(v.trim().to_string());
            if section == "Interface" {
                iface.insert(key, val);
            } else if section == "Peer" {
                cur_peer.insert(key, val);
            }
        }
    }
    if section == "Peer" && !cur_peer.is_empty() {
        peers.push(Value::Object(cur_peer));
    }

    json!({
        "found": true,
        "interface": Value::Object(iface),
        "peers": peers
    })
}
