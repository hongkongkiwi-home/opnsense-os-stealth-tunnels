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

/// Inspect existing live configs across both OPNsense/FreeBSD pkg paths
/// (`/usr/local/etc/xray-core`, `/usr/local/etc/amneziawg`) and plugin paths
/// (`/usr/local/etc/{xray,hysteria,amnezia}`) read-only.
pub fn scan_live_configs(xray_path: &str, hysteria_path: &str, awg_path: &str) -> LiveImportResult {
    let mut xray = parse_xray_file(xray_path);
    let xray_has_key = xray
        .get("reality_private_key")
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if !xray_has_key {
        for alt in [
            "/usr/local/etc/xray-core/config.json",
            "/usr/local/etc/xray/config.json",
        ] {
            if alt != xray_path {
                let cand = parse_xray_file(alt);
                let cand_ok = cand.get("found").and_then(|v| v.as_bool()).unwrap_or(false)
                    && (cand
                        .get("reality_private_key")
                        .and_then(|v| v.as_str())
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false)
                        || !xray.get("found").and_then(|v| v.as_bool()).unwrap_or(false));
                if cand_ok {
                    xray = cand;
                    break;
                }
            }
        }
    }

    let mut hysteria = parse_hysteria_file(hysteria_path);
    if !hysteria.get("found").and_then(|v| v.as_bool()).unwrap_or(false)
        && hysteria_path != "/usr/local/etc/hysteria/config.yaml"
    {
        let cand = parse_hysteria_file("/usr/local/etc/hysteria/config.yaml");
        if cand.get("found").and_then(|v| v.as_bool()).unwrap_or(false) {
            hysteria = cand;
        }
    }

    let mut awg = parse_awg_file(awg_path);
    let awg_has_key = awg
        .get("interface")
        .and_then(|i| i.get("PrivateKey"))
        .and_then(|v| v.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if !awg_has_key {
        for alt in [
            "/usr/local/etc/amneziawg/awg0.conf",
            "/usr/local/etc/amnezia/awg0.conf",
        ] {
            if alt != awg_path {
                let cand = parse_awg_file(alt);
                let cand_ok = cand.get("found").and_then(|v| v.as_bool()).unwrap_or(false)
                    && (cand
                        .get("interface")
                        .and_then(|i| i.get("PrivateKey"))
                        .and_then(|v| v.as_str())
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false)
                        || !awg.get("found").and_then(|v| v.as_bool()).unwrap_or(false));
                if cand_ok {
                    awg = cand;
                    break;
                }
            }
        }
    }

    LiveImportResult {
        xray,
        hysteria,
        awg,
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
    let mut fallback_port = 0u64;
    let mut saw_primary = false;
    let mut dest = String::new();
    let mut sni = String::new();
    let mut priv_key = String::new();
    let mut short_ids: Vec<String> = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    let mut clients = Vec::new();

    if let Some(inbounds) = v.get("inbounds").and_then(|x| x.as_array()) {
        for ib in inbounds {
            if ib.get("protocol").and_then(|p| p.as_str()) == Some("vless") {
                let net = ib
                    .get("streamSettings")
                    .and_then(|s| s.get("network"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("");
                if net != "xhttp" {
                    if let Some(p) = ib.get("port").and_then(|x| x.as_u64()) {
                        if !saw_primary {
                            port = p;
                            saw_primary = true;
                        } else if p != port && fallback_port == 0 {
                            fallback_port = p;
                        }
                    }
                }
                if dest.is_empty() {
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
                                    if !s.is_empty() && !short_ids.contains(&s.to_string()) {
                                        short_ids.push(s.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some(arr) = ib.get("settings").and_then(|s| s.get("clients")).and_then(|x| x.as_array()) {
                    for c in arr {
                        let Some(id) = c.get("id").and_then(|x| x.as_str()) else {
                            continue;
                        };
                        let email_raw = c.get("email").and_then(|x| x.as_str()).unwrap_or("");
                        if email_raw.starts_with("mesh:") || !seen_ids.insert(id.to_string()) {
                            continue;
                        }
                        let email = email_raw.split_once('#').map(|(base, _)| base).unwrap_or(email_raw);
                        clients.push(json!({
                            "id": id,
                            "email": email
                        }));
                    }
                }
            }
        }
    }

    json!({
        "found": true,
        "port": port,
        "fallback_port": fallback_port,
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
    let mut in_masquerade = false;
    let mut in_userpass = false;
    let mut userpass_indent: usize = 0;

    let parse_yaml_scalar = |raw_val: &str| -> String {
        let mut s = raw_val.trim();
        if let Some(rest) = s.strip_prefix('"') {
            if let Ok(unescaped) = serde_json::from_str::<String>(s) {
                return unescaped;
            }
            if let Some(end) = rest.find('"') {
                if let Ok(unescaped) = serde_json::from_str::<String>(&s[..end + 2]) {
                    return unescaped;
                }
            }
        }
        if let Some(rest) = s.strip_prefix('\'') {
            if let Some(end) = rest.find('\'') {
                return rest[..end].to_string();
            }
        }
        if let Some((before_comment, _)) = s.split_once(" #") {
            s = before_comment.trim();
        }
        s.to_string()
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            in_salamander = false;
            in_auth = trimmed.starts_with("auth:");
            in_masquerade = trimmed.starts_with("masquerade:");
            in_userpass = false;
        }
        if trimmed.starts_with("salamander:") {
            in_salamander = true;
            continue;
        }
        if in_auth && trimmed.starts_with("userpass:") {
            in_userpass = true;
            userpass_indent = indent;
            continue;
        }
        if in_userpass && indent <= userpass_indent && !trimmed.starts_with("userpass:") {
            in_userpass = false;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key_name = parse_yaml_scalar(k);
            let val = parse_yaml_scalar(v);
            if in_userpass && !key_name.is_empty() && !val.is_empty() && key_name != "_disabled_placeholder" {
                users.push(json!({ "username": key_name, "password": val }));
                continue;
            }
            match key_name.as_str() {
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
                "url" if in_masquerade && masq_url.is_empty() => masq_url = val,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_xray_file_keeps_primary_port_dedupes_and_skips_mesh() {
        let path = format!("/tmp/stealthtunnels_test_xray_{}.json", std::process::id());
        let doc = json!({
            "inbounds": [
                {
                    "protocol": "vless",
                    "port": 443,
                    "streamSettings": {
                        "realitySettings": {
                            "dest": "www.cloudflare.com:443",
                            "serverNames": ["www.cloudflare.com"],
                            "privateKey": "PRIV",
                            "shortIds": ["abcd1234"]
                        }
                    },
                    "settings": {
                        "clients": [
                            {"id": "uuid-1", "email": "client:alice"},
                            {"id": "uuid-m", "email": "mesh:peer-1"}
                        ]
                    }
                },
                {
                    "protocol": "vless",
                    "port": 2053,
                    "settings": {
                        "clients": [
                            {"id": "uuid-1", "email": "client:alice"},
                            {"id": "uuid-2", "email": "client:bob"}
                        ]
                    }
                }
            ]
        });
        fs::write(&path, doc.to_string()).unwrap();
        let res = parse_xray_file(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(res["port"], 443);
        assert_eq!(res["fallback_port"], 2053);
        let clients = res["clients"].as_array().unwrap();
        assert_eq!(clients.len(), 2);
        assert_eq!(clients[0]["id"], "uuid-1");
        assert_eq!(clients[1]["id"], "uuid-2");
    }
}
