mod audit;
mod config;
mod exitnode;
mod exporter;
mod import_live;
mod lists;
mod lists_sync;
mod mesh;
mod notify;
mod portal;
mod render;
mod stats;
mod usage;
mod webauthn;

use crate::audit::run_audit;
use crate::config::load_from_opnsense_xml;
use crate::exitnode::{
    apply_congestion_check, apply_hysteresis, compute_exit_mbps, load_health_state,
    probe_exit_node_with_bridge, save_health_state, DEFAULT_HEALTH_FILE,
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
use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const DEFAULT_CONFIG_XML: &str = "/conf/config.xml";
const DEFAULT_PF_ANCHOR: &str = "/var/etc/stealthtunnels_pf.conf";
const FAIL_THRESHOLD: u32 = 2;
const PASS_THRESHOLD: u32 = 2;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub(crate) fn reconfigure_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub(crate) fn temp_suffix() -> String {
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut rnd = [0u8; 8];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = f.read_exact(&mut rnd);
    }
    let hex: String = rnd.iter().map(|b| format!("{:02x}", b)).collect();
    format!("{}-{}-{}", std::process::id(), seq, hex)
}

pub(crate) fn private_temp_dir() -> PathBuf {
    let preferred = Path::new("/var/run/stealthtunnels/tmp");
    let mut ok = false;
    if fs::create_dir_all(preferred).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(preferred, fs::Permissions::from_mode(0o700));
        }
        if fs::metadata(preferred).map(|m| m.is_dir()).unwrap_or(false) {
            ok = true;
        }
    }
    if ok {
        preferred.to_path_buf()
    } else {
        std::env::temp_dir()
    }
}

pub(crate) fn create_private_temp_file(label: &str, ext: &str, content: &[u8], mode: u32) -> Result<PathBuf, String> {
    use std::io::Write;
    let dir = private_temp_dir();
    for _ in 0..8 {
        let path = dir.join(format!("stealthtunnels-{}-{}{}", label, temp_suffix(), ext));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(mode);
        }
        match opts.open(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(content) {
                    let _ = fs::remove_file(&path);
                    return Err(format!("write {}: {}", path.display(), e));
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("create {}: {}", path.display(), e)),
        }
    }
    Err("failed to allocate unique temp file".into())
}

pub(crate) fn write_atomic_bytes(path: &str, content: &[u8], mode: u32) -> Result<(), String> {
    use std::io::Write;
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    let tmp = format!("{}.tmp.{}", path, temp_suffix());
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(mode);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("create {}: {}", tmp, e))?;
    if let Err(e) = f.write_all(content) {
        drop(f);
        let _ = fs::remove_file(&tmp);
        return Err(format!("write {}: {}", tmp, e));
    }
    let _ = f.sync_all();
    drop(f);
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("rename {} -> {}: {}", tmp, path, e));
    }
    Ok(())
}

pub(crate) fn write_atomic(path: &str, content: &str, mode: u32) -> Result<(), String> {
    write_atomic_bytes(path, content.as_bytes(), mode)
}

fn is_service_running(name: &str) -> bool {
    Command::new("service")
        .args([name, "onestatus"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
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
                if let Ok(stage) = create_private_temp_file(&format!("awg-{}", iface), ".conf", &out.stdout, 0o600) {
                    let stage_str = stage.to_string_lossy().to_string();
                    let sync_ok = Command::new("awg")
                        .args(["syncconf", iface, &stage_str])
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false);
                    let _ = fs::remove_file(&stage);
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

const DEFAULT_HYSTERIA_CERT_SYNC: &str = "/var/db/stealthtunnels_hysteria_cert.pem";
const DEFAULT_HYSTERIA_KEY_SYNC: &str = "/var/db/stealthtunnels_hysteria_key.pem";

/// Extract `<cert>` matching `refid` from OPNsense `config.xml` (appending matching `<ca>` cert
/// to form a fullchain when available) and write PEM cert/key (mode 0600) only when changed.
/// Returns `Ok((found, changed))`.
fn sync_opnsense_cert(config_xml: &str, refid: &str) -> Result<(bool, bool), String> {
    sync_opnsense_cert_inner(config_xml, refid, true)
}

fn sync_opnsense_cert_inner(config_xml: &str, refid: &str, write_files: bool) -> Result<(bool, bool), String> {
    let target = refid.trim();
    if target.is_empty() {
        return Ok((false, false));
    }
    let xml = fs::read_to_string(config_xml).map_err(|e| e.to_string())?;
    let mut reader = quick_xml::Reader::from_str(&xml);
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    let mut in_cert = false;
    let mut in_ca = false;
    let mut cur_refid = String::new();
    let mut cur_crt = String::new();
    let mut cur_prv = String::new();
    let mut cur_caref = String::new();
    let mut found_cert: Option<(String, String, String)> = None;
    let mut cas: BTreeMap<String, String> = BTreeMap::new();
    let mut buf = Vec::new();
    use quick_xml::events::Event;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "cert" && stack.len() == 1 && stack[0] == "opnsense" {
                    in_cert = true;
                    cur_refid.clear();
                    cur_crt.clear();
                    cur_prv.clear();
                    cur_caref.clear();
                } else if name == "ca" && stack.len() == 1 && stack[0] == "opnsense" {
                    in_ca = true;
                    cur_refid.clear();
                    cur_crt.clear();
                }
                stack.push(name);
            }
            Ok(Event::Text(e)) if in_cert || in_ca => {
                let txt = e.unescape().unwrap_or_default().to_string();
                match stack.last().map(|s| s.as_str()) {
                    Some("refid") => cur_refid.push_str(&txt),
                    Some("crt") => cur_crt.push_str(&txt),
                    Some("prv") if in_cert => cur_prv.push_str(&txt),
                    Some("caref") if in_cert => cur_caref.push_str(&txt),
                    _ => {}
                }
            }
            Ok(Event::CData(e)) if in_cert || in_ca => {
                let txt = String::from_utf8_lossy(e.as_ref()).to_string();
                match stack.last().map(|s| s.as_str()) {
                    Some("refid") => cur_refid.push_str(&txt),
                    Some("crt") => cur_crt.push_str(&txt),
                    Some("prv") if in_cert => cur_prv.push_str(&txt),
                    Some("caref") if in_cert => cur_caref.push_str(&txt),
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if name == "cert" && in_cert {
                    in_cert = false;
                    if cur_refid.trim() == target
                        && !cur_crt.trim().is_empty()
                        && !cur_prv.trim().is_empty()
                    {
                        found_cert = Some((
                            cur_crt.trim().to_string(),
                            cur_prv.trim().to_string(),
                            cur_caref.trim().to_string(),
                        ));
                    }
                } else if name == "ca" && in_ca {
                    in_ca = false;
                    if !cur_refid.trim().is_empty() && !cur_crt.trim().is_empty() {
                        cas.insert(cur_refid.trim().to_string(), cur_crt.trim().to_string());
                    }
                }
                stack.pop();
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML cert parse error: {}", e)),
            _ => {}
        }
        buf.clear();
    }
    let Some((crt_b64, prv_b64, caref)) = found_cert else {
        return Ok((false, false));
    };
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    let crt_bytes = B64
        .decode(crt_b64.replace(['\r', '\n', ' '], ""))
        .map_err(|e| format!("decode cert {}: {}", target, e))?;
    let prv_bytes = B64
        .decode(prv_b64.replace(['\r', '\n', ' '], ""))
        .map_err(|e| format!("decode key {}: {}", target, e))?;
    let mut crt_pem = String::from_utf8_lossy(&crt_bytes).to_string();
    if !caref.is_empty() {
        if let Some(ca_b64) = cas.get(&caref) {
            if let Ok(ca_bytes) = B64.decode(ca_b64.replace(['\r', '\n', ' '], "")) {
                let ca_pem = String::from_utf8_lossy(&ca_bytes);
                if !crt_pem.ends_with('\n') {
                    crt_pem.push('\n');
                }
                crt_pem.push_str(&ca_pem);
            }
        }
    }
    let prv_pem = String::from_utf8_lossy(&prv_bytes).to_string();
    let old_crt = fs::read_to_string(DEFAULT_HYSTERIA_CERT_SYNC).unwrap_or_default();
    let old_prv = fs::read_to_string(DEFAULT_HYSTERIA_KEY_SYNC).unwrap_or_default();
    let mut changed = false;
    if write_files {
        if old_crt != crt_pem {
            write_atomic(DEFAULT_HYSTERIA_CERT_SYNC, &crt_pem, 0o600)?;
            changed = true;
        }
        if old_prv != prv_pem {
            write_atomic(DEFAULT_HYSTERIA_KEY_SYNC, &prv_pem, 0o600)?;
            changed = true;
        }
    } else {
        changed = old_crt != crt_pem || old_prv != prv_pem;
    }
    Ok((true, changed))
}

fn validate_with_stage_file(
    label: &str,
    ext: &str,
    content: &str,
    mode: u32,
    bin: &str,
    args_prefix: &[&str],
) -> Result<(), String> {
    let stage = create_private_temp_file(&format!("validate-{}", label), ext, content.as_bytes(), mode)?;
    let out = Command::new(bin).args(args_prefix).arg(&stage).output();
    let _ = fs::remove_file(&stage);
    match out {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => {
            let stderr = String::from_utf8_lossy(&o.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
            let detail = if !stderr.is_empty() { stderr } else { stdout };
            Err(format!("{} validation failed: {}", label, detail))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("{} validator '{}' not found; skipping pre-check", label, bin);
            Ok(())
        }
        Err(e) => Err(format!("{} validator exec failed: {}", label, e)),
    }
}

fn validate_xray_config(xray_bin: &str, content: &str) -> Result<(), String> {
    let bin = if xray_bin.trim().is_empty() {
        "xray"
    } else {
        xray_bin.trim()
    };
    validate_with_stage_file("xray", ".json", content, 0o600, bin, &["run", "-test", "-c"])
}

fn validate_pf_config(content: &str) -> Result<(), String> {
    validate_with_stage_file("pf", ".conf", content, 0o644, "pfctl", &["-nf"])
}

fn recommend_reconfigure_error(err: &str) -> &'static str {
    let lower = err.to_ascii_lowercase();
    if lower.contains("hysteria") && (lower.contains("cert") || lower.contains("key")) {
        "Select a valid OPNsense Trust certificate or set existing TLS cert/key paths in Settings -> Hysteria2, then click Apply & Reload Services."
    } else if lower.contains("xray") {
        "Review Xray settings (ports, Reality keys, SNI) in Settings -> Xray and check Diagnostics -> Live Logs for details."
    } else if lower.contains("pfctl") || lower.contains("pf ") {
        "Check PF anchor rules, port hopping range, and AmneziaWG subnet syntax in Settings, then click Apply & Reload Services."
    } else if lower.contains("config.xml") || lower.contains("xml") {
        "Verify OPNsense /conf/config.xml is readable and valid, then re-save Settings."
    } else {
        "Check Diagnostics -> Live Logs and run the Censorship & Core Audit for specific remediation steps."
    }
}

fn validate_hysteria_prereqs(cfg: &config::PluginConfig) -> Result<(), String> {
    let cert = cfg.general.hysteria_cert_path.trim();
    let key = cfg.general.hysteria_key_path.trim();
    if cert.is_empty() || key.is_empty() {
        return Err("hysteria cert/key path is empty".into());
    }
    for (kind, path) in [("cert", cert), ("key", key)] {
        let meta = fs::metadata(path)
            .map_err(|e| format!("hysteria {} '{}' unreadable: {}", kind, path, e))?;
        if meta.len() == 0 {
            return Err(format!("hysteria {} '{}' is empty", kind, path));
        }
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum XrayClientDelta {
    NoOp,
    ClientsOnly {
        /// (inbound_tag, emails_to_remove)
        to_remove: Vec<(String, Vec<String>)>,
        /// (inbound_tag, client_json_objects_to_add)
        to_add: Vec<(String, Vec<serde_json::Value>)>,
    },
}

fn strip_vless_clients(doc: &mut serde_json::Value) -> BTreeMap<String, Vec<serde_json::Value>> {
    let mut map = BTreeMap::new();
    if let Some(inbounds) = doc.get_mut("inbounds").and_then(|v| v.as_array_mut()) {
        for ib in inbounds {
            let tag = ib
                .get("tag")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if tag.starts_with("vless-") {
                let clients = ib
                    .get_mut("settings")
                    .and_then(|s| s.get_mut("clients"))
                    .and_then(|c| c.as_array_mut())
                    .map(std::mem::take)
                    .unwrap_or_default();
                map.insert(tag, clients);
            }
        }
    }
    map
}

fn compute_xray_client_delta(old_json: &str, new_json: &str) -> Option<XrayClientDelta> {
    if old_json == new_json {
        return Some(XrayClientDelta::NoOp);
    }
    let mut old_doc: serde_json::Value = serde_json::from_str(old_json).ok()?;
    let mut new_doc: serde_json::Value = serde_json::from_str(new_json).ok()?;
    let old_clients = strip_vless_clients(&mut old_doc);
    let new_clients = strip_vless_clients(&mut new_doc);
    if old_doc != new_doc {
        return None;
    }
    let mut to_remove = Vec::new();
    let mut to_add = Vec::new();
    for (tag, new_list) in &new_clients {
        let old_list = old_clients.get(tag).cloned().unwrap_or_default();
        let old_by_email: BTreeMap<String, &serde_json::Value> = old_list
            .iter()
            .filter_map(|c| c.get("email").and_then(|e| e.as_str()).map(|e| (e.to_string(), c)))
            .collect();
        let new_by_email: BTreeMap<String, &serde_json::Value> = new_list
            .iter()
            .filter_map(|c| c.get("email").and_then(|e| e.as_str()).map(|e| (e.to_string(), c)))
            .collect();
        let mut rm: Vec<String> = Vec::new();
        let mut ad: Vec<serde_json::Value> = Vec::new();
        for (email, old_val) in &old_by_email {
            match new_by_email.get(email) {
                None => rm.push(email.clone()),
                Some(new_val) if new_val != old_val => {
                    rm.push(email.clone());
                    ad.push((*new_val).clone());
                }
                _ => {}
            }
        }
        for (email, new_val) in &new_by_email {
            if !old_by_email.contains_key(email) {
                ad.push((*new_val).clone());
            }
        }
        if !rm.is_empty() {
            to_remove.push((tag.clone(), rm));
        }
        if !ad.is_empty() {
            to_add.push((tag.clone(), ad));
        }
    }
    if to_remove.is_empty() && to_add.is_empty() {
        Some(XrayClientDelta::NoOp)
    } else {
        Some(XrayClientDelta::ClientsOnly { to_remove, to_add })
    }
}

fn apply_xray_delta(
    xray_bin: &str,
    api_port: u16,
    to_remove: &[(String, Vec<String>)],
    to_add: &[(String, Vec<serde_json::Value>)],
) -> Result<(), String> {
    let bin = if xray_bin.trim().is_empty() {
        "xray"
    } else {
        xray_bin.trim()
    };
    let server = format!("127.0.0.1:{}", api_port);
    for (tag, emails) in to_remove {
        let mut cmd = Command::new(bin);
        cmd.args(["api", "rmu", &format!("--server={}", server), &format!("-tag={}", tag)]);
        for e in emails {
            cmd.arg(e);
        }
        let out = cmd.output().map_err(|e| format!("xray api rmu exec: {}", e))?;
        if !out.status.success() {
            return Err(format!(
                "xray api rmu failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    for (tag, clients) in to_add {
        let payload = json!({
            "inbounds": [{
                "tag": tag,
                "protocol": "vless",
                "settings": { "clients": clients }
            }]
        });
        let stage = create_private_temp_file(
            &format!("xray-adu-{}", tag.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_', "_")),
            ".json",
            payload.to_string().as_bytes(),
            0o600,
        )?;
        let stage_str = stage.to_string_lossy().to_string();
        let out = Command::new(bin)
            .args(["api", "adu", &format!("--server={}", server), &stage_str])
            .output();
        let _ = fs::remove_file(&stage);
        match out {
            Ok(o) if o.status.success() => {}
            Ok(o) => {
                return Err(format!(
                    "xray api adu failed: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                ));
            }
            Err(e) => return Err(format!("xray api adu exec: {}", e)),
        }
    }
    Ok(())
}

pub fn reconfigure_now(config_xml: &str, health_file: &str, usage_file: &str) -> Result<(), String> {
    apply_reconfigure(config_xml, health_file, usage_file).map(|_| ())
}

fn apply_reconfigure(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
) -> Result<Option<String>, String> {
    let _guard = reconfigure_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut cfg = load_from_opnsense_xml(config_xml)?;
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
        reload_service("pfctl", &["-a", "stealthtunnels", "-F", "all"]);
        return Ok(None);
    }

    let mut hy_cert_changed = false;
    if cfg.general.hysteria_enabled && !cfg.general.hysteria_cert_ref.is_empty() {
        match sync_opnsense_cert(config_xml, &cfg.general.hysteria_cert_ref) {
            Ok((true, changed)) => {
                cfg.general.hysteria_cert_path = DEFAULT_HYSTERIA_CERT_SYNC.to_string();
                cfg.general.hysteria_key_path = DEFAULT_HYSTERIA_KEY_SYNC.to_string();
                hy_cert_changed = changed;
            }
            Ok((false, _)) => {
                return Err(format!(
                    "hysteria certificate ref '{}' not found in config.xml",
                    cfg.general.hysteria_cert_ref
                ));
            }
            Err(e) => {
                return Err(format!("hysteria certificate sync failed: {}", e));
            }
        }
    }

    let health = load_health_state(health_file);
    let usage = load_usage(usage_file);
    let now = now_epoch();

    let xray_json = serde_json::to_string_pretty(&render_xray_config(&cfg, &health, &usage, now))
        .map_err(|e| e.to_string())?;
    let hy_yaml = render_hysteria_yaml(&cfg, &health, &usage, now);
    let awg_conf = render_awg_conf(&cfg, &usage, now);
    let pf_anchor = render_pf_anchor(&cfg, &health, &usage, now);

    // Validate all enabled services BEFORE mutating any config file or restarting services.
    if cfg.general.xray_enabled {
        validate_xray_config(&cfg.general.xray_binary, &xray_json)?;
    }
    if cfg.general.hysteria_enabled {
        validate_hysteria_prereqs(&cfg)?;
    }
    validate_pf_config(&pf_anchor)?;

    if cfg.general.xray_enabled {
        let old_xray = fs::read_to_string(&cfg.general.xray_config_path).unwrap_or_default();
        let delta = if old_xray.is_empty() {
            None
        } else {
            compute_xray_client_delta(&old_xray, &xray_json)
        };
        let xray_running = is_service_running("xray");
        match delta {
            Some(XrayClientDelta::NoOp) => {
                if !xray_running {
                    reload_service("service", &["xray", "start"]);
                }
            }
            Some(XrayClientDelta::ClientsOnly { to_remove, to_add }) => {
                write_atomic(&cfg.general.xray_config_path, &xray_json, 0o600)?;
                if !xray_running {
                    reload_service("service", &["xray", "start"]);
                } else if let Err(e) = apply_xray_delta(
                    &cfg.general.xray_binary,
                    cfg.general.xray_api_port,
                    &to_remove,
                    &to_add,
                ) {
                    eprintln!("xray live delta failed ({}); falling back to restart", e);
                    reload_service("service", &["xray", "restart"]);
                }
            }
            None => {
                write_atomic(&cfg.general.xray_config_path, &xray_json, 0o600)?;
                reload_service("service", &["xray", "restart"]);
            }
        }
    } else {
        reload_service("service", &["xray", "stop"]);
    }
    if cfg.general.hysteria_enabled {
        let old_hy = fs::read_to_string(&cfg.general.hysteria_config_path).unwrap_or_default();
        let hy_running = is_service_running("hysteria");
        if old_hy != hy_yaml || hy_cert_changed {
            if old_hy != hy_yaml {
                write_atomic(&cfg.general.hysteria_config_path, &hy_yaml, 0o600)?;
            }
            reload_service("service", &["hysteria", "restart"]);
        } else if !hy_running {
            reload_service("service", &["hysteria", "start"]);
        }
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
        .args(["-a", "stealthtunnels", "-f", DEFAULT_PF_ANCHOR])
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
        let mut cfg = load_from_opnsense_xml(config_xml)?;
        if cfg.general.hysteria_enabled && !cfg.general.hysteria_cert_ref.is_empty() {
            if let Ok((true, _)) = sync_opnsense_cert_inner(config_xml, &cfg.general.hysteria_cert_ref, false) {
                cfg.general.hysteria_cert_path = DEFAULT_HYSTERIA_CERT_SYNC.to_string();
                cfg.general.hysteria_key_path = DEFAULT_HYSTERIA_KEY_SYNC.to_string();
            }
        }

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
    cmd_healthcheck_with_mbps(config_xml, health_file, usage_file, auto_reconfigure, force_immediate, None)
}

fn cmd_healthcheck_with_mbps(
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    auto_reconfigure: bool,
    force_immediate: bool,
    mbps_map: Option<&std::collections::HashMap<String, f64>>,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let prev = load_health_state(health_file);
    let mut next = BTreeMap::new();
    let mut changed = false;

    let bridge_ports: BTreeMap<String, u16> = crate::render::hy2_xray_bridge_entries(&cfg)
        .into_iter()
        .map(|(_, port, ob_tag)| (ob_tag, port))
        .collect();

    for (uuid, node) in &cfg.exit_nodes {
        let bport = bridge_ports.get(&exitnode::outbound_tag(&node.tag)).copied();
        let raw_probe = probe_exit_node_with_bridge(node, bport, Duration::from_secs(6));
        let mut h = if force_immediate {
            raw_probe
        } else {
            apply_hysteresis(prev.get(uuid), raw_probe, FAIL_THRESHOLD, PASS_THRESHOLD)
        };
        if let Some(mbps) = mbps_map.and_then(|m| m.get(uuid)) {
            h.current_mbps = *mbps;
        }
        apply_congestion_check(prev.get(uuid), &mut h, node);
        if prev.get(uuid).map(|p| (p.healthy, p.congested, p.using_fallback_port))
            != Some((h.healthy, h.congested, h.using_fallback_port))
        {
            changed = true;
            if let Some(prev_h) = prev.get(uuid) {
                if prev_h.healthy && !h.healthy {
                    notify::notify_async(
                        cfg.general.clone(),
                        "failover".into(),
                        format!("Exit node down: {}", node.name),
                        format!("Exit node '{}' ({}) failed health check: {}", node.name, node.tag, h.error),
                    );
                } else if !prev_h.healthy && h.healthy {
                    notify::notify_async(
                        cfg.general.clone(),
                        "failover".into(),
                        format!("Exit node recovered: {}", node.name),
                        format!("Exit node '{}' ({}) is healthy again ({}ms).", node.name, node.tag, h.latency_ms.unwrap_or(0)),
                    );
                }
            }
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
    let bridge_ports: BTreeMap<String, u16> = crate::render::hy2_xray_bridge_entries(&cfg)
        .into_iter()
        .map(|(_, port, ob_tag)| (ob_tag, port))
        .collect();
    let bport = bridge_ports.get(&exitnode::outbound_tag(&node.tag)).copied();
    let res = probe_exit_node_with_bridge(node, bport, Duration::from_secs(8));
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

fn cmd_test_notify(config_xml: &str) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    notify::send_notification(
        &cfg.general,
        "test",
        "StealthTunnels Test Alert",
        "Notification delivery is working.",
    )?;
    println!("{}", json!({"status": "ok", "message": "Test notification sent"}));
    Ok(())
}

fn cmd_send_invite(config_xml: &str, uuid: &str) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let user = cfg
        .users
        .get(uuid)
        .ok_or_else(|| format!("User not found: {}", uuid))?;
    if !user.enabled {
        return Err("Cannot send invitation to a disabled user.".into());
    }
    let to_email = user.email.trim();
    if to_email.is_empty() {
        return Err("User has no email address set.".into());
    }
    let base = cfg.general.portal_public_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("Portal Public URL must be configured in General Settings before sending invitations".into());
    }
    notify::validate_smtp_config(&cfg.general)?;

    let ttl_hours = cfg.general.invite_ttl_hours.clamp(1, 720);
    let rec = portal::create_magic_link(
        portal::DEFAULT_MAGIC_LINKS_FILE,
        &user.uuid,
        &user.username,
        ttl_hours.saturating_mul(3600),
    )?;
    let name = if user.display_name.trim().is_empty() {
        user.username.trim()
    } else {
        user.display_name.trim()
    };
    let mut body = format!(
        "Hello {},\n\nYou have been invited to the Stealth Tunnels Portal.\n\nOne-time sign-in link (single-use, expires in {} hours):\n{}/?magic={}\n\nPortal URL:\n{}\n",
        name, ttl_hours, base, rec.token, base
    );
    if !user.subscription_token.trim().is_empty() {
        body.push_str(&format!(
            "\nBundle Subscription URL:\n{}/sub/{}\n",
            base,
            user.subscription_token.trim()
        ));
    }
    notify::send_smtp_email(
        &cfg.general,
        to_email,
        "Your Stealth Tunnels Portal Invitation",
        &body,
    )?;
    println!(
        "{}",
        json!({
            "status": "ok",
            "message": format!("Invitation email sent to {}", to_email),
            "email": to_email,
            "expires_at": rec.expires_at
        })
    );
    Ok(())
}

fn cmd_test_reality(config_xml: &str) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let res = audit::test_reality_target(&cfg.general.xray_reality_dest);
    println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
    Ok(())
}

fn cmd_serve(config_xml: &str, health_file: &str, usage_file: &str) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(config_xml)?;
    let xml_hc = config_xml.to_string();
    let hf_hc = health_file.to_string();
    let uf_hc = usage_file.to_string();

    // Background exit-node healthcheck loop (with hysteresis & live Mbps estimation)
    if cfg.general.exit_healthcheck_enabled {
        let interval = cfg.general.exit_healthcheck_interval.max(15);
        thread::spawn(move || {
            let mut prev_usage = load_usage(&uf_hc);
            let mut prev_ts = now_epoch();
            loop {
                let cur_usage = load_usage(&uf_hc);
                let cur_ts = now_epoch();
                let elapsed = cur_ts.saturating_sub(prev_ts);
                let mbps_map = if let Ok(live_cfg) = load_from_opnsense_xml(&xml_hc) {
                    let h = load_health_state(&hf_hc);
                    compute_exit_mbps(&live_cfg, &h, &prev_usage, &cur_usage, elapsed)
                } else {
                    std::collections::HashMap::new()
                };
                prev_usage = cur_usage;
                prev_ts = cur_ts;
                let _ = cmd_healthcheck_with_mbps(&xml_hc, &hf_hc, &uf_hc, true, false, Some(&mbps_map));
                thread::sleep(Duration::from_secs(interval));
            }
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
                let now = now_epoch();
                let reset_clients = usage::apply_scheduled_resets(&live_cfg, &mut usage, now);
                let _ = save_usage(&uf_usg, &usage);
                let cur_blocked: std::collections::BTreeSet<String> = live_cfg
                    .clients
                    .iter()
                    .filter(|(_, c)| usage::client_block_reason_for_cfg(&live_cfg, c, &usage, now).is_some())
                    .map(|(id, _)| id.clone())
                    .collect();
                for cid in cur_blocked.difference(&prev_blocked) {
                    if let Some(cl) = live_cfg.clients.get(cid) {
                        let reason = usage::client_block_reason_for_cfg(&live_cfg, cl, &usage, now)
                            .unwrap_or("blocked");
                        if reason == "over_quota" || reason == "user_over_quota" || reason == "expired" {
                            notify::notify_async(
                                live_cfg.general.clone(),
                                "quota".into(),
                                format!("Client blocked ({}): {}", reason, cl.name),
                                format!("Client '{}' (owner: {}) was disabled due to {}.", cl.name, cl.owner_user, reason),
                            );
                        }
                    }
                }
                let blocked_changed = cur_blocked != prev_blocked;
                prev_blocked = cur_blocked;
                if newly_over_quota || blocked_changed || !reset_clients.is_empty() {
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

    // Background list sync check (every 15 minutes) for subscribed custom & referenced preset lists
    {
        let xml_ls = config_xml.to_string();
        let hf_ls = health_file.to_string();
        let uf_ls = usage_file.to_string();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(900));
            if let Ok(c) = load_from_opnsense_xml(&xml_ls) {
                if c.general.lists_auto_sync_enabled {
                    let (_results, changed) =
                        lists_sync::sync_lists_for_config(&c, lists::DEFAULT_LISTS_DIR, None, false);
                    if changed {
                        let _ = apply_reconfigure(&xml_ls, &hf_ls, &uf_ls);
                    }
                }
            }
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

    let mut list_ref = String::new();
    let mut force_sync = false;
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
            "--list" if i + 1 < args.len() => {
                list_ref = args[i + 1].clone();
                i += 2;
            }
            "--force" => {
                force_sync = true;
                i += 1;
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
        "stats" => load_from_opnsense_xml(&config_xml).map(|cfg| {
            println!("{}", collect_stats(&cfg, &health_file, &usage_file));
        }),
        "import-live" => load_from_opnsense_xml(&config_xml).map(|cfg| {
            let res = scan_live_configs(
                &cfg.general.xray_config_path,
                &cfg.general.hysteria_config_path,
                &cfg.general.awg_config_path,
            );
            println!("{}", serde_json::to_string_pretty(&res).unwrap_or_default());
        }),
        "audit" => load_from_opnsense_xml(&config_xml).map(|cfg| {
            println!("{}", serde_json::to_string_pretty(&run_audit(&cfg)).unwrap_or_default());
        }),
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
        "mesh-revoke" => mesh::cmd_mesh_revoke(&config_xml, &health_file, &usage_file, &target_uuid),
        "test-notify" => cmd_test_notify(&config_xml),
        "test-reality" => cmd_test_reality(&config_xml),
        "send-invite" => cmd_send_invite(&config_xml, &target_uuid),
        "list-presets" => {
            let cfg = load_from_opnsense_xml(&config_xml).unwrap_or_default();
            let custom_lists: Vec<config::RoutingListConfig> = cfg.routing_lists.values().cloned().collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&lists::catalog_json_with_custom(
                    lists::DEFAULT_LISTS_DIR,
                    &custom_lists,
                ))
                .unwrap_or_default()
            );
            Ok(())
        }
        "sync-lists" => match load_from_opnsense_xml(&config_xml) {
            Err(e) => Err(e),
            Ok(cfg) => {
                let only = if !list_ref.is_empty() {
                    Some(list_ref.as_str())
                } else if !target_uuid.is_empty() {
                    Some(target_uuid.as_str())
                } else {
                    None
                };
                let (results, changed) = lists_sync::sync_lists_for_config(
                    &cfg,
                    lists::DEFAULT_LISTS_DIR,
                    only,
                    force_sync || only.is_some(),
                );
                if changed {
                    let _ = apply_reconfigure(&config_xml, &health_file, &usage_file);
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "ok": results.iter().all(|r| r.ok),
                        "changed": changed,
                        "results": results,
                    }))
                    .unwrap_or_default()
                );
                Ok(())
            }
        },
        "serve" => cmd_serve(&config_xml, &health_file, &usage_file),
        _ => {
            eprintln!("Usage: stealthtunnels-daemon <reconfigure|healthcheck|test-exit|reset-usage|stats|import-live|audit|mesh-invite|mesh-pair|mesh-sync|mesh-revoke|send-invite|list-presets|sync-lists|serve> [--config PATH] [--health-file PATH] [--usage-file PATH] [--uuid UUID] [--token TOKEN] [--list REF] [--force] [--dry-run]");
            exit(2);
        }
    };

    if let Err(err) = res {
        let payload = json!({
            "status": "error",
            "message": err,
            "recommendation": recommend_reconfigure_error(&err)
        });
        println!("{}", payload);
        eprintln!("{}", payload);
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
    <StealthTunnels>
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
    </StealthTunnels>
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
        assert!(hy.contains("auth.id == \\\"alice\\\""));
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
            using_fallback_port: false,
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
                using_fallback_port: false,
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
                ..Default::default()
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
        let mesh_rules: Vec<_> = rules
            .iter()
            .filter(|r| r["user"].to_string().contains("mesh:peer-uk01"))
            .collect();
        assert_eq!(mesh_rules.len(), 2);
        assert_eq!(mesh_rules[0]["outboundTag"], "block");
        assert_eq!(mesh_rules[1]["outboundTag"], "direct");

        // Hysteria2 routes vless_reality mesh exit-node clients via the loopback Xray SOCKS5 bridge when Xray is enabled
        let hy = render_hysteria_yaml(&cfg, &health, &usage, now);
        assert!(hy.contains("exit-mesh-peer-uk01") && hy.contains("127.0.0.1:10900"));
        assert!(hy.contains("auth.id == \\\"alice\\\""));

        // When Xray is disabled, Hysteria2 falls back to direct for vless_reality mesh peers
        let mut cfg_no_xr = cfg.clone();
        cfg_no_xr.general.xray_enabled = false;
        let hy_no_xr = render_hysteria_yaml(&cfg_no_xr, &health, &usage, now);
        assert!(!hy_no_xr.contains("exit-mesh"));
        assert!(!hy_no_xr.contains("auth.id == \\\"alice\\\""));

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
        assert!(surge.contains("Stealth-Tunnels = select"));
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

    #[test]
    fn test_p0_p1_exit_fields_and_stack_upgrades() {
        let mut cfg = parse_opnsense_xml(SAMPLE_XML).unwrap();
        cfg.general.xray_xhttp_enabled = true;
        cfg.general.xray_xhttp_path = "/myxhttp".into();
        cfg.general.hysteria_up_mbps = 100;
        cfg.general.hysteria_down_mbps = 300;
        cfg.general.awg_i1 = "<b 0xc0ffee>".into();
        cfg.general.ipv6_enabled = true;
        cfg.general.awg_subnet_v6 = "fd66:66::1/64".into();
        cfg.general.sub_preset_lists = "openai,adblock".into();

        // Exit node overload_action: block_new & throttle_only
        let en_us = cfg.exit_nodes.get_mut("en-us").unwrap();
        en_us.overload_action = "block_new".into();
        en_us.udp_enabled = false;
        en_us.protocol = "vless_reality".into();
        en_us.vless_fallback_port = 8445;

        let mut health = BTreeMap::new();
        health.insert(
            "en-us".into(),
            ExitNodeHealth {
                healthy: true,
                congested: true,
                using_fallback_port: true,
                ..Default::default()
            },
        );
        let client = cfg.clients.get("c-alice").unwrap();
        let r_block = resolve_for_client(client, &cfg.exit_nodes, &health, "fallback_then_direct");
        assert_eq!(r_block.mode, "block");
        assert!(r_block.failed_over);

        cfg.exit_nodes.get_mut("en-us").unwrap().overload_action = "throttle_only".into();
        let r_thr = resolve_for_client(cfg.clients.get("c-alice").unwrap(), &cfg.exit_nodes, &health, "fallback_then_direct");
        assert_eq!(r_thr.outbound_tag, "exit-us-res");
        assert!(r_thr.throttled);

        // Render Xray: XHTTP inbound, udp block rule, fallback port
        let xray = render_xray_config(&cfg, &health, &BTreeMap::new(), 1_700_000_000).to_string();
        assert!(xray.contains("vless-reality-xhttp"));
        assert!(xray.contains("/myxhttp"));
        assert!(xray.contains("\"network\":\"udp\""));
        assert!(xray.contains("\"port\":8445"));

        // Hysteria2 bandwidth & AWG CPS I1
        let hy = render_hysteria_yaml(&cfg, &health, &BTreeMap::new(), 1_700_000_000);
        assert!(hy.contains("up: 100 mbps") && hy.contains("down: 300 mbps"));
        let awg = render_awg_conf(&cfg, &BTreeMap::new(), 1_700_000_000);
        assert!(awg.contains("I1 = <b 0xc0ffee>"));

        // PF anchor: invalid FreeBSD `nat on egress inet6` must NOT be emitted
        let pf = render_pf_anchor(&cfg, &health, &BTreeMap::new(), 1_700_000_000);
        assert!(!pf.contains("nat on egress inet6"));

        // Plain WG export omits AWG obfuscation lines
        let c = cfg.clients.get("c-alice").unwrap();
        let wg_plain = crate::exporter::build_wg_plain_conf(&cfg.general, c).unwrap();
        assert!(wg_plain.contains("[Interface]") && !wg_plain.contains("Jc =") && !wg_plain.contains("I1 ="));

        // Preset lists attached in Clash & Sing-Box
        let clash = crate::exporter::build_clash_yaml(&cfg.general, &[(c, None)], &[]);
        assert!(clash.contains("rule-providers:") && clash.contains("RULE-SET,openai,Stealth-Tunnels") && clash.contains("RULE-SET,adblock,REJECT"));
        let sb = build_singbox_subscription(&cfg.general, &[(c, None)], &[]).to_string();
        assert!(sb.contains("ai/openai?format=singbox") && sb.contains("adblock?format=singbox"));

        // compute_exit_mbps: 10s, 1_250_000 bytes => 1.0 Mbps
        let prev_u = BTreeMap::new();
        let mut cur_u = BTreeMap::new();
        cur_u.insert("c-alice".into(), ClientUsage { tx_bytes: 750_000, rx_bytes: 500_000, ..Default::default() });
        let mbps = compute_exit_mbps(&cfg, &health, &prev_u, &cur_u, 10);
        assert!((mbps.get("en-us").copied().unwrap_or(0.0) - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_xray_client_delta_detection() {
        let base = json!({
            "inbounds": [{
                "tag": "vless-reality",
                "port": 443,
                "settings": {
                    "clients": [
                        {"id": "uuid-1", "flow": "xtls-rprx-vision", "email": "client:alice"}
                    ]
                }
            }]
        });
        let base_s = base.to_string();
        assert_eq!(compute_xray_client_delta(&base_s, &base_s), Some(XrayClientDelta::NoOp));

        let with_bob = json!({
            "inbounds": [{
                "tag": "vless-reality",
                "port": 443,
                "settings": {
                    "clients": [
                        {"id": "uuid-2", "flow": "xtls-rprx-vision", "email": "client:bob"}
                    ]
                }
            }]
        })
        .to_string();
        match compute_xray_client_delta(&base_s, &with_bob) {
            Some(XrayClientDelta::ClientsOnly { to_remove, to_add }) => {
                assert_eq!(to_remove.len(), 1);
                assert_eq!(to_remove[0].1, vec!["client:alice".to_string()]);
                assert_eq!(to_add.len(), 1);
                assert_eq!(to_add[0].1[0]["email"], "client:bob");
            }
            other => panic!("expected ClientsOnly delta, got {:?}", other),
        }

        let port_changed = json!({
            "inbounds": [{
                "tag": "vless-reality",
                "port": 8443,
                "settings": {
                    "clients": [
                        {"id": "uuid-1", "flow": "xtls-rprx-vision", "email": "client:alice"}
                    ]
                }
            }]
        })
        .to_string();
        assert_eq!(compute_xray_client_delta(&base_s, &port_changed), None);
    }

    #[test]
    fn test_warp_outbound_antilockout_and_hy2_bridge() {
        let mut cfg = crate::config::PluginConfig::default();
        cfg.general.xray_enabled = true;
        cfg.general.hysteria_enabled = true;
        cfg.exit_nodes.insert(
            "en-warp".into(),
            ExitNodeConfig {
                uuid: "en-warp".into(),
                enabled: true,
                name: "CF WARP".into(),
                tag: "cf-warp".into(),
                protocol: "warp".into(),
                host: "engage.cloudflareclient.com".into(),
                port: 2408,
                warp_private_key: "PRIVKEY".into(),
                warp_peer_public_key: "PEERPUBKEY".into(),
                warp_local_address: "172.16.0.2/32,2606:4700:110::2/128".into(),
                warp_reserved: "1,2,3".into(),
                warp_mtu: 1280,
                ..Default::default()
            },
        );
        cfg.clients.insert(
            "c1".into(),
            crate::config::ClientConfig {
                uuid: "c1".into(),
                enabled: true,
                name: "alice".into(),
                enable_vless: true,
                enable_hysteria: true,
                vless_uuid: "11111111-1111-4111-8111-111111111111".into(),
                hysteria_username: "alice".into(),
                hysteria_password: "pw".into(),
                exit_node: "en-warp".into(),
                ..Default::default()
            },
        );
        let health = BTreeMap::new();
        let usage = BTreeMap::new();
        let xr = render_xray_config(&cfg, &health, &usage, 1_700_000_000);
        assert!(xr["api"]["services"].as_array().unwrap().iter().any(|v| v == "HandlerService"));
        let warp_ob = xr["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["tag"] == "exit-cf-warp")
            .expect("missing warp outbound");
        assert_eq!(warp_ob["protocol"], "wireguard");
        assert_eq!(warp_ob["settings"]["reserved"], json!([1, 2, 3]));
        assert!(xr["routing"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["outboundTag"] == "direct" && r["ip"].is_array()));
        assert!(xr["inbounds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|ib| ib["tag"] == "hy2-bridge-cf-warp" && ib["listen"] == "127.0.0.1"));

        let hy = render_hysteria_yaml(&cfg, &health, &usage, 1_700_000_000);
        assert!(hy.contains("exit-cf-warp") && hy.contains("127.0.0.1:10900"));
    }

    #[test]
    fn test_unlimited_max_clients_parsing() {
        let xml_unlimited = r#"<opnsense>
  <OPNsense>
    <StealthTunnels>
      <general>
        <portal_default_max_clients>0</portal_default_max_clients>
      </general>
      <users>
        <users>
          <user uuid="u-unlim">
            <enabled>1</enabled>
            <username>alice</username>
            <max_clients>0</max_clients>
          </user>
        </users>
      </users>
    </StealthTunnels>
  </OPNsense>
</opnsense>"#;
        let cfg = parse_opnsense_xml(xml_unlimited).expect("parse unlimited xml");
        assert_eq!(cfg.general.portal_default_max_clients, 0);
        assert_eq!(cfg.users.get("u-unlim").unwrap().max_clients, 0);

        let xml_default = r#"<opnsense>
  <OPNsense>
    <StealthTunnels>
      <general></general>
      <users>
        <users>
          <user uuid="u-def">
            <enabled>1</enabled>
            <username>bob</username>
          </user>
        </users>
      </users>
    </StealthTunnels>
  </OPNsense>
</opnsense>"#;
        let cfg_def = parse_opnsense_xml(xml_default).expect("parse default xml");
        assert_eq!(cfg_def.general.portal_default_max_clients, 5);
        assert_eq!(cfg_def.users.get("u-def").unwrap().max_clients, 5);
    }
}
