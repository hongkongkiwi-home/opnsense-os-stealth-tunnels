use crate::config::{load_from_opnsense_xml, PluginConfig};
use crate::exitnode::{load_health_state, resolve_for_client, ExitNodeHealth};
use crate::exporter::{
    build_clash_yaml, build_loon_subscription, build_qx_subscription, build_singbox_subscription,
    build_surge_subscription, export_client_bundle, resolve_effective_backups,
};
use crate::usage::{
    client_block_reason, expiry_to_epoch, load_usage, now_epoch, ClientUsage, BYTES_PER_GB,
    DEFAULT_USAGE_FILE,
};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const MAX_CONCURRENT_CONNS: usize = 64;
const MAX_REQUEST_BYTES: usize = 65_536;
const LOGIN_MAX_FAILS: u32 = 5;
const LOGIN_WINDOW_SECS: u64 = 300;

const PORTAL_HTML: &str = r#"<!doctype html>
<html lang="en"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Self-Service VPN Portal</title>
<style>
  body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; background: #0f172a; color: #e2e8f0; margin: 0; padding: 24px; }
  .wrap { max-width: 960px; margin: 0 auto; }
  .card { background: #1e293b; border: 1px solid #334155; border-radius: 12px; padding: 20px; margin-bottom: 16px; }
  h1, h2 { margin-top: 0; }
  input, select { background: #0f172a; color: #f8fafc; border: 1px solid #475569; border-radius: 6px; padding: 8px 10px; font-size: 14px; }
  button { background: #2563eb; color: #fff; border: none; border-radius: 6px; padding: 8px 14px; cursor: pointer; font-weight: 600; font-size: 13px; }
  button:hover { background: #1d4ed8; }
  button.secondary { background: #334155; }
  button.secondary:hover { background: #475569; }
  button.danger { background: #b91c1c; }
  button.danger:hover { background: #991b1b; }
  .row { display: flex; gap: 10px; flex-wrap: wrap; align-items: center; }
  .between { justify-content: space-between; }
  .badge { display: inline-block; padding: 2px 8px; border-radius: 999px; font-size: 12px; background: #334155; }
  .badge.ok { background: #14532d; color: #86efac; }
  .badge.warn { background: #713f12; color: #fde047; }
  .badge.err { background: #7f1d1d; color: #fca5a5; }
  pre { background: #020617; padding: 10px; border-radius: 6px; overflow-x: auto; font-size: 12px; white-space: pre-wrap; word-break: break-all; margin: 6px 0; }
  .bar-bg { background: #0f172a; border-radius: 999px; height: 8px; width: 160px; overflow: hidden; display: inline-block; vertical-align: middle; }
  .bar-fill { background: #3b82f6; height: 100%; }
  .muted { color: #94a3b8; font-size: 12px; }
  .hidden { display: none; }
</style></head><body><div class="wrap">
  <h1>Self-Service VPN</h1>
  <div id="loginCard" class="card">
    <h2>Sign In (OPNsense Account + TOTP)</h2>
    <div class="row">
      <input id="u" placeholder="Username" autocomplete="username">
      <input id="p" type="password" placeholder="Password (+TOTP if enabled)" autocomplete="current-password">
      <button onclick="doLogin()">Sign In</button>
    </div>
    <p id="loginErr" style="color:#f87171"></p>
  </div>
  <div id="app" class="hidden">
    <div class="card row between">
      <div>Signed in as <strong id="meName"></strong></div>
      <button class="secondary" onclick="doLogout()">Sign Out</button>
    </div>
    <div id="createCard" class="card">
      <h2>Create VPN Client</h2>
      <div class="row">
        <input id="cName" placeholder="Device name (e.g. iphone-uk)">
        <select id="cExit"><option value="">Direct (Router)</option></select>
        <button onclick="createClient()">Create Client</button>
      </div>
      <p id="createMsg" class="muted"></p>
    </div>
    <div class="card">
      <h2>My VPN Clients</h2>
      <div id="clientsList">Loading...</div>
    </div>
  </div>
</div><script>
let EXIT_NODES = [];
let ALLOW_BACKUPS = false;
async function api(path, opts) {
  const r = await fetch(path, opts || {});
  return { ok: r.ok, status: r.status, data: await r.json().catch(() => ({})) };
}
function fmtBytes(b) {
  if (!b) return '0 B';
  const u = ['B','KB','MB','GB','TB'];
  let i = 0, v = b;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return v.toFixed(i >= 2 ? 2 : 0) + ' ' + u[i];
}
function el(tag, attrs, text) {
  const n = document.createElement(tag);
  if (attrs) Object.entries(attrs).forEach(([k,v]) => n.setAttribute(k, v));
  if (text !== undefined && text !== null) n.textContent = String(text);
  return n;
}
async function boot() {
  const res = await api('/api/me');
  if (res.ok && res.data.authenticated) {
    document.getElementById('loginCard').classList.add('hidden');
    document.getElementById('app').classList.remove('hidden');
    document.getElementById('meName').textContent = res.data.username;
    EXIT_NODES = res.data.exit_nodes || [];
    ALLOW_BACKUPS = !!res.data.allow_backup_servers;
    loadExitNodes(EXIT_NODES);
    renderClients(res.data.clients || []);
  }
}
function loadExitNodes(nodes) {
  const sel = document.getElementById('cExit');
  sel.innerHTML = '';
  sel.appendChild(el('option', { value: '' }, 'Direct (Router)'));
  nodes.forEach(n => {
    const label = '[' + n.country_code + '] ' + n.name + (n.healthy ? '' : ' (Down)');
    sel.appendChild(el('option', { value: n.uuid }, label));
  });
}
function renderClients(clients) {
  const box = document.getElementById('clientsList');
  box.innerHTML = '';
  if (!clients.length) { box.textContent = 'No clients yet.'; return; }
  clients.forEach(c => {
    const card = el('div', { class: 'card' });
    const top = el('div', { class: 'row between' });
    const left = el('div', { class: 'row' });
    left.appendChild(el('strong', null, c.name));
    left.appendChild(el('span', { class: 'badge ' + (c.online ? 'ok' : '') }, c.online ? 'Online' : 'Offline'));
    left.appendChild(el('span', { class: 'badge ' + (c.route_label.includes('Direct') ? 'warn' : 'ok') }, c.route_label));
    if (c.blocked_reason) left.appendChild(el('span', { class: 'badge err' }, 'Blocked: ' + c.blocked_reason));

    const right = el('div', { class: 'row' });
    if (EXIT_NODES.length) {
      const sel = el('select', { title: 'Switch Exit Node' });
      sel.appendChild(el('option', { value: '' }, 'Direct (Router)'));
      EXIT_NODES.forEach(n => {
        const opt = el('option', { value: n.uuid }, '[' + n.country_code + '] ' + n.name);
        if (n.uuid === c.exit_node_uuid) opt.selected = true;
        sel.appendChild(opt);
      });
      sel.onchange = () => switchExit(c.uuid, sel.value);
      right.appendChild(sel);
    }
    if (ALLOW_BACKUPS) {
      const bLbl = el('label', { class: 'muted', style: 'display:inline-flex;align-items:center;gap:4px;cursor:pointer;' });
      const bChk = el('input', { type: 'checkbox' });
      bChk.checked = !!c.enable_backup_servers;
      bChk.onchange = () => toggleBackup(c.uuid, bChk.checked);
      bLbl.appendChild(bChk);
      bLbl.appendChild(document.createTextNode('Emergency Backup'));
      right.appendChild(bLbl);
    }
    const expBtn = el('button', null, 'Configs & Sub');
    expBtn.onclick = () => showExport(c.uuid, expBox);
    right.appendChild(expBtn);
    const delBtn = el('button', { class: 'danger' }, 'Delete');
    delBtn.onclick = () => deleteClient(c.uuid, c.name);
    right.appendChild(delBtn);

    top.appendChild(left);
    top.appendChild(right);
    card.appendChild(top);

    const meta = el('div', { class: 'row muted', style: 'margin-top:8px;' });
    const total = (c.tx_bytes || 0) + (c.rx_bytes || 0);
    const quotaLabel = c.quota_gb > 0 ? (fmtBytes(total) + ' / ' + c.quota_gb + ' GB') : (fmtBytes(total) + ' / Unlimited');
    meta.appendChild(el('span', null, 'Traffic: ' + quotaLabel));
    if (c.quota_gb > 0) {
      const pct = Math.min(100, Math.round((total / (c.quota_gb * 1073741824)) * 100));
      const bg = el('span', { class: 'bar-bg' });
      bg.appendChild(el('span', { class: 'bar-fill', style: 'width:' + pct + '%' }));
      meta.appendChild(bg);
    }
    if (c.expiry_date) meta.appendChild(el('span', null, 'Expires: ' + c.expiry_date));
    card.appendChild(meta);

    const expBox = el('div', { class: 'hidden', style: 'margin-top:10px;' });
    card.appendChild(expBox);
    box.appendChild(card);
  });
}
function addCopyBlock(parent, title, content) {
  if (!content) return;
  const hdr = el('div', { class: 'row between', style: 'margin-top:8px;' });
  hdr.appendChild(el('strong', null, title));
  const btn = el('button', { class: 'secondary' }, 'Copy');
  btn.onclick = () => { navigator.clipboard.writeText(content); btn.textContent = 'Copied!'; setTimeout(() => btn.textContent = 'Copy', 1500); };
  hdr.appendChild(btn);
  parent.appendChild(hdr);
  parent.appendChild(el('pre', null, content));
}
async function showExport(uuid, box) {
  if (!box.classList.contains('hidden')) { box.classList.add('hidden'); return; }
  const res = await api('/api/clients/' + encodeURIComponent(uuid) + '/export');
  const d = res.data;
  box.innerHTML = '';
  if (d.sub_url) addCopyBlock(box, 'Smart Subscription URL (Shadowrocket / Clash / Mihomo / Sing-Box / Hiddify / Surge / Quantumult X / Loon / V2RayN)', d.sub_url);
  addCopyBlock(box, 'VLESS + Reality URI', d.vless_uri);
  addCopyBlock(box, 'Hysteria2 URI', d.hysteria2_uri);
  if (d.backup_uris && d.backup_uris.length) addCopyBlock(box, 'Emergency Backup Cloudflare URIs', d.backup_uris.join('\n'));
  addCopyBlock(box, 'AmneziaVPN (vpn://)', d.amnezia_vpn_uri);
  addCopyBlock(box, 'AmneziaWG (.conf)', d.awg_conf);
  box.classList.remove('hidden');
}
async function doLogin() {
  const res = await api('/api/login', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ username: document.getElementById('u').value, password: document.getElementById('p').value })
  });
  if (res.data.status === 'ok') location.reload();
  else document.getElementById('loginErr').textContent = res.data.message || 'Login failed';
}
async function doLogout() { await api('/api/logout', { method: 'POST' }); location.reload(); }
async function createClient() {
  const msg = document.getElementById('createMsg');
  msg.textContent = 'Creating & applying...';
  const res = await api('/api/clients', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ name: document.getElementById('cName').value, exit_node: document.getElementById('cExit').value })
  });
  msg.textContent = res.data.message || res.data.status || 'Done';
  if (res.data.status === 'ok') { document.getElementById('cName').value = ''; boot(); }
}
async function switchExit(uuid, exitNode) {
  const res = await api('/api/clients/' + encodeURIComponent(uuid) + '/exit', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ exit_node: exitNode })
  });
  if (res.data.status === 'ok') boot();
  else alert(res.data.message || 'Failed to update exit node');
}
async function toggleBackup(uuid, enabled) {
  const res = await api('/api/clients/' + encodeURIComponent(uuid) + '/backup', {
    method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ enabled: !!enabled })
  });
  if (res.data.status === 'ok') boot();
  else alert(res.data.message || 'Failed to update backup setting');
}
async function deleteClient(uuid, name) {
  if (!confirm('Delete VPN client "' + name + '"?')) return;
  const res = await api('/api/clients/' + encodeURIComponent(uuid), { method: 'DELETE' });
  if (res.data.status === 'ok') boot();
  else alert(res.data.message || 'Failed to delete client');
}
boot();
</script></body></html>"#;

#[derive(Clone)]
struct SessionStore {
    tokens: Arc<Mutex<HashMap<String, (String, u64)>>>,
    rate_limit: Arc<Mutex<HashMap<String, (u32, u64)>>>,
}

impl SessionStore {
    fn new() -> Self {
        Self {
            tokens: Arc::new(Mutex::new(HashMap::new())),
            rate_limit: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn create(&self, username: &str) -> String {
        let token = format!("{:016x}{:016x}", rand_u64(), rand_u64());
        let exp = now_epoch() + 86400;
        let mut map = self.tokens.lock().unwrap();
        let now = now_epoch();
        map.retain(|_, (_, e)| *e > now);
        map.insert(token.clone(), (username.to_string(), exp));
        token
    }

    fn get(&self, tok: &str) -> Option<String> {
        let now = now_epoch();
        let map = self.tokens.lock().unwrap();
        map.get(tok)
            .and_then(|(u, exp)| if *exp > now { Some(u.clone()) } else { None })
    }

    fn remove(&self, tok: &str) {
        self.tokens.lock().unwrap().remove(tok);
    }

    fn is_rate_limited(&self, ip: &str) -> bool {
        let now = now_epoch();
        let mut map = self.rate_limit.lock().unwrap();
        map.retain(|_, (_, ts)| now.saturating_sub(*ts) < LOGIN_WINDOW_SECS);
        if let Some((fails, _)) = map.get(ip) {
            *fails >= LOGIN_MAX_FAILS
        } else {
            false
        }
    }

    fn record_login_fail(&self, ip: &str) {
        let now = now_epoch();
        let mut map = self.rate_limit.lock().unwrap();
        let entry = map.entry(ip.to_string()).or_insert((0, now));
        if now.saturating_sub(entry.1) >= LOGIN_WINDOW_SECS {
            *entry = (1, now);
        } else {
            entry.0 = entry.0.saturating_add(1);
            entry.1 = now;
        }
    }

    fn clear_login_fail(&self, ip: &str) {
        self.rate_limit.lock().unwrap().remove(ip);
    }
}

fn rand_u64() -> u64 {
    let mut b = [0u8; 8];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut b);
    }
    u64::from_le_bytes(b)
}

fn audit_log(msg: &str) {
    let _ = Command::new("logger")
        .args(["-t", "selfservicevpn", "-p", "local0.info", msg])
        .status();
}

pub fn run_portal_server(
    config_xml: String,
    health_file: String,
    usage_file: String,
) -> Result<(), String> {
    let cfg = load_from_opnsense_xml(&config_xml)?;
    if !cfg.general.portal_enabled {
        return Err("portal_enabled is false; refusing to bind public HTTP listener".into());
    }
    let listener = TcpListener::bind((
        cfg.general.portal_listen_host.as_str(),
        cfg.general.portal_listen_port,
    ))
    .map_err(|e| {
        format!(
            "bind {}:{}: {}",
            cfg.general.portal_listen_host, cfg.general.portal_listen_port, e
        )
    })?;
    let sessions = SessionStore::new();
    let active_conns = Arc::new(AtomicUsize::new(0));

    for stream in listener.incoming().flatten() {
        let prev = active_conns.fetch_add(1, Ordering::SeqCst);
        if prev >= MAX_CONCURRENT_CONNS {
            active_conns.fetch_sub(1, Ordering::SeqCst);
            let mut s = stream;
            let _ = send_resp(&mut s, "503 Service Unavailable", "text/plain", b"busy", None);
            continue;
        }
        let peer_ip = stream
            .peer_addr()
            .map(|a: SocketAddr| a.ip().to_string())
            .unwrap_or_else(|_| "unknown".into());
        let xml_path = config_xml.clone();
        let h_path = health_file.clone();
        let u_path = usage_file.clone();
        let sess = sessions.clone();
        let counter = active_conns.clone();
        thread::spawn(move || {
            let _ = handle_conn(stream, &peer_ip, &xml_path, &h_path, &u_path, &sess);
            counter.fetch_sub(1, Ordering::SeqCst);
        });
    }
    Ok(())
}

fn handle_conn(
    mut stream: TcpStream,
    peer_ip: &str,
    config_xml: &str,
    health_file: &str,
    usage_file: &str,
    sessions: &SessionStore,
) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mut buf = vec![0u8; MAX_REQUEST_BYTES];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(());
    }
    let req = String::from_utf8_lossy(&buf[..n]);
    let mut lines = req.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_target = parts.next().unwrap_or("/");
    let (path, query_str) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };

    let mut cookie_tok: Option<String> = None;
    let mut user_agent = String::new();
    let mut is_https = false;
    let mut client_ip = peer_ip.to_string();

    for line in &mut lines {
        if line.is_empty() {
            break;
        }
        if let Some((hk, hv)) = line.split_once(':') {
            let hkl = hk.trim().to_ascii_lowercase();
            let hvv = hv.trim();
            match hkl.as_str() {
                "cookie" => {
                    for kv in hvv.split(';') {
                        if let Some((k, v)) = kv.trim().split_once('=') {
                            if k == "ssvpn_session" {
                                cookie_tok = Some(v.trim().to_string());
                            }
                        }
                    }
                }
                "user-agent" => user_agent = hvv.to_string(),
                "x-forwarded-proto" if hvv.eq_ignore_ascii_case("https") => is_https = true,
                "x-forwarded-for" => {
                    if let Some(first_ip) = hvv.split(',').next() {
                        if !first_ip.trim().is_empty() {
                            client_ip = first_ip.trim().to_string();
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let body = req.split("\r\n\r\n").nth(1).unwrap_or("");

    let cfg = load_from_opnsense_xml(config_xml).unwrap_or_default();
    let health = load_health_state(if health_file.is_empty() {
        crate::exitnode::DEFAULT_HEALTH_FILE
    } else {
        health_file
    });
    let usage = load_usage(if usage_file.is_empty() {
        DEFAULT_USAGE_FILE
    } else {
        usage_file
    });
    let now = now_epoch();

    // Public subscription endpoints by token (smart User-Agent auto-detect + explicit suffixes + ?format=)
    if method == "GET" && path.starts_with("/sub/") {
        let rest = &path[5..];
        let (tok, fmt_override) = if let Some(t) = rest.strip_suffix("/clash") {
            (t, Some("clash"))
        } else if let Some(t) = rest.strip_suffix("/singbox") {
            (t, Some("singbox"))
        } else if let Some(t) = rest.strip_suffix("/surge") {
            (t, Some("surge"))
        } else if let Some(t) = rest.strip_suffix("/qx") {
            (t, Some("qx"))
        } else if let Some(t) = rest.strip_suffix("/loon") {
            (t, Some("loon"))
        } else if let Some(t) = rest.strip_suffix("/base64") {
            (t, Some("base64"))
        } else {
            let mut qfmt: Option<&str> = None;
            for kv in query_str.split('&') {
                if let Some((k, v)) = kv.split_once('=') {
                    if k.eq_ignore_ascii_case("format") {
                        qfmt = match v.to_ascii_lowercase().as_str() {
                            "clash" | "mihomo" | "stash" => Some("clash"),
                            "singbox" | "sing-box" | "sfa" | "sfi" => Some("singbox"),
                            "surge" => Some("surge"),
                            "qx" | "quantumultx" => Some("qx"),
                            "loon" => Some("loon"),
                            "base64" | "v2ray" | "shadowrocket" => Some("base64"),
                            _ => None,
                        };
                    }
                }
            }
            (rest.trim_end_matches('/'), qfmt)
        };
        return handle_subscription(
            &mut stream,
            &cfg,
            &health,
            &usage,
            now,
            tok,
            fmt_override,
            &user_agent,
        );
    }

    if method == "GET" && path == "/" {
        return send_resp(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            PORTAL_HTML.as_bytes(),
            None,
        );
    }

    if method == "POST" && path == "/api/login" {
        if sessions.is_rate_limited(&client_ip) {
            audit_log(&format!("portal login rate-limited ip={}", client_ip));
            return send_json(
                &mut stream,
                "429 Too Many Requests",
                &json!({"status":"error","message":"Too many failed attempts. Try again in 5 minutes."}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let u = v.get("username").and_then(|x| x.as_str()).unwrap_or("");
        let p = v.get("password").and_then(|x| x.as_str()).unwrap_or("");
        if u.is_empty() || p.is_empty() {
            return send_json(
                &mut stream,
                "400 Bad Request",
                &json!({"status":"error","message":"Username and password required"}),
                None,
            );
        }
        if verify_opnsense_auth(&cfg.general.portal_auth_server, u, p) {
            sessions.clear_login_fail(&client_ip);
            let tok = sessions.create(u);
            let secure_flag = if is_https { "; Secure" } else { "" };
            let cookie = format!(
                "ssvpn_session={}; HttpOnly; SameSite=Strict; Path=/{}",
                tok, secure_flag
            );
            audit_log(&format!("portal login ok user={} ip={}", u, client_ip));
            return send_json(&mut stream, "200 OK", &json!({"status":"ok"}), Some(&cookie));
        }
        sessions.record_login_fail(&client_ip);
        audit_log(&format!("portal login failed user={} ip={}", u, client_ip));
        return send_json(
            &mut stream,
            "401 Unauthorized",
            &json!({"status":"error","message":"Invalid credentials"}),
            None,
        );
    }

    if method == "POST" && path == "/api/logout" {
        if let Some(tok) = cookie_tok {
            sessions.remove(&tok);
        }
        return send_json(
            &mut stream,
            "200 OK",
            &json!({"status":"ok"}),
            Some("ssvpn_session=; HttpOnly; Max-Age=0; Path=/"),
        );
    }

    let authed_user = cookie_tok.as_deref().and_then(|t| sessions.get(t));

    if method == "GET" && path == "/api/me" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "200 OK", &json!({"authenticated": false}), None);
        };
        let user_rec = cfg.users.values().find(|u| {
            u.enabled
                && (u.username.eq_ignore_ascii_case(&username)
                    || u.opnsense_user.eq_ignore_ascii_case(&username))
        });
        let user_uuid = user_rec.map(|u| u.uuid.as_str()).unwrap_or("");
        let mut clients_out = Vec::new();
        for c in cfg.clients.values() {
            if !c.enabled {
                continue;
            }
            if !user_uuid.is_empty() && c.owner_user != user_uuid {
                continue;
            }
            let route = resolve_for_client(c, &cfg.exit_nodes, &health, &cfg.general.exit_failover_policy);
            let label = route
                .active_exit_uuid
                .as_ref()
                .and_then(|id| cfg.exit_nodes.get(id))
                .map(|en| format!("[{}] {}", en.country_code, en.name))
                .unwrap_or_else(|| {
                    if route.mode == "block" {
                        "BLOCKED".into()
                    } else {
                        "Direct (Router)".into()
                    }
                });
            let ustat = usage.get(&c.uuid);
            let blocked_reason = client_block_reason(c, &usage, now);
            clients_out.push(json!({
                "uuid": c.uuid,
                "name": c.name,
                "exit_node_uuid": c.exit_node,
                "route_label": label,
                "tx_bytes": ustat.map(|u| u.tx_bytes).unwrap_or(0),
                "rx_bytes": ustat.map(|u| u.rx_bytes).unwrap_or(0),
                "online": ustat.map(|u| u.online).unwrap_or(false),
                "quota_gb": c.quota_gb,
                "expiry_date": c.expiry_date,
                "enable_backup_servers": c.enable_backup_servers,
                "blocked_reason": blocked_reason
            }));
        }
        let mut exits_out = Vec::new();
        for en in cfg.exit_nodes.values() {
            if !en.enabled || !en.allow_self_service {
                continue;
            }
            if let Some(ur) = user_rec {
                if !ur.allow_exit_nodes {
                    continue;
                }
                if !ur.allowed_exit_nodes.is_empty() && !ur.allowed_exit_nodes.contains(&en.uuid) {
                    continue;
                }
            }
            let healthy = health.get(&en.uuid).map(|h| h.healthy).unwrap_or(true);
            exits_out.push(json!({
                "uuid": en.uuid,
                "name": en.name,
                "country_code": en.country_code,
                "healthy": healthy
            }));
        }
        let allow_backup_servers = user_rec.map(|u| u.allow_backup_servers).unwrap_or(false)
            && cfg.backup_servers.values().any(|b| b.enabled);
        return send_json(
            &mut stream,
            "200 OK",
            &json!({
                "authenticated": true,
                "username": username,
                "clients": clients_out,
                "exit_nodes": exits_out,
                "allow_backup_servers": allow_backup_servers
            }),
            None,
        );
    }

    if method == "GET" && path.starts_with("/api/clients/") && path.ends_with("/export") {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let uuid = &path["/api/clients/".len()..path.len() - "/export".len()];
        if let Some(c) = cfg.clients.get(uuid) {
            if !user_owns_client(&cfg, &username, c) {
                return send_json(&mut stream, "403 Forbidden", &json!({"status":"forbidden"}), None);
            }
            let route = resolve_for_client(c, &cfg.exit_nodes, &health, &cfg.general.exit_failover_policy);
            let en = route.active_exit_uuid.as_ref().and_then(|id| cfg.exit_nodes.get(id));
            let backups = resolve_effective_backups(&cfg, c);
            let bundle = export_client_bundle(&cfg.general, c, en, &backups);
            let mut val = serde_json::to_value(bundle).unwrap_or_default();
            if !c.subscription_token.is_empty() && !cfg.general.portal_public_url.is_empty() {
                let base = cfg.general.portal_public_url.trim_end_matches('/');
                val["sub_url"] = json!(format!("{}/sub/{}", base, c.subscription_token));
            }
            return send_json(&mut stream, "200 OK", &val, None);
        }
        return send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None);
    }

    if method == "POST" && path == "/api/clients" {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        if !cfg.general.portal_allow_client_create {
            return send_json(
                &mut stream,
                "403 Forbidden",
                &json!({"status":"error","message":"Client self-creation is disabled by admin"}),
                None,
            );
        }
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
        let exit_node = v.get("exit_node").and_then(|x| x.as_str()).unwrap_or("").trim();
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/portal_client_create.php",
                &username,
                name,
                exit_node,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                audit_log(&format!("portal client_create user={} name={} exit={}", username, name, exit_node));
                // Immediately trigger reconfigure so the newly minted client works right away
                let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to create client"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/exit") {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let uuid = &path["/api/clients/".len()..path.len() - "/exit".len()];
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let exit_node = v.get("exit_node").and_then(|x| x.as_str()).unwrap_or("").trim();
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/portal_client_manage.php",
                "set_exit",
                &username,
                uuid,
                exit_node,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                audit_log(&format!("portal set_exit user={} client={} exit={}", username, uuid, exit_node));
                let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to update exit node"}),
                None,
            ),
        };
    }

    if method == "POST" && path.starts_with("/api/clients/") && path.ends_with("/backup") {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let uuid = &path["/api/clients/".len()..path.len() - "/backup".len()];
        let v: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
        let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
        let flag = if enabled { "1" } else { "0" };
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/portal_client_manage.php",
                "set_backup",
                &username,
                uuid,
                flag,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                audit_log(&format!(
                    "portal client set_backup user={} client={} enabled={}",
                    username, uuid, flag
                ));
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to update backup setting"}),
                None,
            ),
        };
    }

    if method == "DELETE" && path.starts_with("/api/clients/") {
        let Some(username) = authed_user else {
            return send_json(&mut stream, "401 Unauthorized", &json!({"status":"unauthorized"}), None);
        };
        let uuid = &path["/api/clients/".len()..];
        let out = Command::new("/usr/local/bin/php")
            .args([
                "/usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/portal_client_manage.php",
                "delete",
                &username,
                uuid,
            ])
            .output();
        return match out {
            Ok(o) if o.status.success() => {
                let raw = String::from_utf8_lossy(&o.stdout);
                audit_log(&format!("portal client_delete user={} client={}", username, uuid));
                let _ = crate::reconfigure_now(config_xml, health_file, usage_file);
                send_resp(&mut stream, "200 OK", "application/json", raw.as_bytes(), None)
            }
            _ => send_json(
                &mut stream,
                "500 Internal Server Error",
                &json!({"status":"error","message":"Failed to delete client"}),
                None,
            ),
        };
    }

    send_json(&mut stream, "404 Not Found", &json!({"status":"not_found"}), None)
}

fn user_owns_client(cfg: &PluginConfig, username: &str, client: &crate::config::ClientConfig) -> bool {
    let user_rec = cfg.users.values().find(|u| {
        u.enabled
            && (u.username.eq_ignore_ascii_case(username)
                || u.opnsense_user.eq_ignore_ascii_case(username))
    });
    match user_rec {
        Some(u) => client.owner_user == u.uuid,
        None => true,
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_subscription(
    stream: &mut TcpStream,
    cfg: &PluginConfig,
    health: &BTreeMap<String, ExitNodeHealth>,
    usage: &BTreeMap<String, ClientUsage>,
    now: u64,
    token: &str,
    fmt_override: Option<&str>,
    user_agent: &str,
) -> Result<(), String> {
    if token.is_empty() {
        return send_resp(stream, "404 Not Found", "text/plain", b"Not Found", None);
    }
    let mut matched = Vec::new();
    let mut upload_total: u64 = 0;
    let mut download_total: u64 = 0;
    let mut quota_total_bytes: u64 = 0;
    let mut expire_ts: u64 = 0;

    if let Some(c) = cfg
        .clients
        .values()
        .find(|c| client_block_reason(c, usage, now).is_none() && c.subscription_token == token)
    {
        let route = resolve_for_client(c, &cfg.exit_nodes, health, &cfg.general.exit_failover_policy);
        let en = route.active_exit_uuid.as_ref().and_then(|id| cfg.exit_nodes.get(id));
        if let Some(u) = usage.get(&c.uuid) {
            upload_total = u.tx_bytes;
            download_total = u.rx_bytes;
        }
        quota_total_bytes = c.quota_gb.saturating_mul(BYTES_PER_GB);
        expire_ts = expiry_to_epoch(&c.expiry_date).unwrap_or(0);
        matched.push((c, en));
    } else if let Some(u) = cfg
        .users
        .values()
        .find(|u| u.enabled && u.subscription_token == token)
    {
        let u_uuid = u.uuid.as_str();
        for c in cfg.clients.values() {
            if client_block_reason(c, usage, now).is_none() && c.owner_user == u_uuid {
                let route = resolve_for_client(c, &cfg.exit_nodes, health, &cfg.general.exit_failover_policy);
                let en = route.active_exit_uuid.as_ref().and_then(|id| cfg.exit_nodes.get(id));
                if let Some(us) = usage.get(&c.uuid) {
                    upload_total = upload_total.saturating_add(us.tx_bytes);
                    download_total = download_total.saturating_add(us.rx_bytes);
                }
                matched.push((c, en));
            }
        }
        quota_total_bytes = u.quota_gb.saturating_mul(BYTES_PER_GB);
    }

    if matched.is_empty() {
        return send_resp(stream, "404 Not Found", "text/plain", b"Subscription not found or expired", None);
    }

    // Merge effective backup servers across matched clients (deduped by uuid, priority-sorted)
    let mut backup_map: BTreeMap<&str, &crate::config::BackupServerConfig> = BTreeMap::new();
    for (c, _) in &matched {
        for bs in resolve_effective_backups(cfg, c) {
            backup_map.insert(bs.uuid.as_str(), bs);
        }
    }
    let effective_backups: Vec<&crate::config::BackupServerConfig> =
        backup_map.values().copied().collect();

    // Smart User-Agent auto-detection when no explicit format suffix or ?format= is given
    let ua = user_agent.to_ascii_lowercase();
    let format = fmt_override.unwrap_or_else(|| {
        if ua.contains("clash")
            || ua.contains("mihomo")
            || ua.contains("stash")
            || ua.contains("verge")
            || ua.contains("flclash")
        {
            "clash"
        } else if ua.contains("sing-box")
            || ua.contains("singbox")
            || ua.contains("sfa/")
            || ua.contains("sfi/")
            || ua.contains("hiddify")
            || ua.contains("karing")
        {
            "singbox"
        } else if ua.contains("surge") {
            "surge"
        } else if ua.contains("quantumult") {
            "qx"
        } else if ua.contains("loon") {
            "loon"
        } else {
            "base64"
        }
    });

    let userinfo = format!(
        "upload={}; download={}; total={}; expire={}",
        upload_total, download_total, quota_total_bytes, expire_ts
    );
    let extra_headers = [
        ("Subscription-Userinfo", userinfo.as_str()),
        ("Profile-Update-Interval", "12"),
        ("Profile-Title", "SelfService-VPN"),
    ];

    match format {
        "clash" => {
            let yaml = build_clash_yaml(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/yaml; charset=utf-8", yaml.as_bytes(), &extra_headers)
        }
        "singbox" => {
            let sb = build_singbox_subscription(&cfg.general, &matched, &effective_backups);
            let body = serde_json::to_string_pretty(&sb).unwrap_or_default();
            send_resp_headers(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes(), &extra_headers)
        }
        "surge" => {
            let surge = build_surge_subscription(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", surge.as_bytes(), &extra_headers)
        }
        "qx" => {
            let qx = build_qx_subscription(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", qx.as_bytes(), &extra_headers)
        }
        "loon" => {
            let loon = build_loon_subscription(&cfg.general, &matched, &effective_backups);
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", loon.as_bytes(), &extra_headers)
        }
        _ => {
            let mut uris = Vec::new();
            for (c, en) in &matched {
                let b = export_client_bundle(&cfg.general, c, *en, &[]);
                if let Some(u) = b.vless_uri {
                    uris.push(u);
                }
                if let Some(u) = b.hysteria2_uri {
                    uris.push(u);
                }
            }
            for bs in crate::exporter::sort_backup_servers(&effective_backups) {
                if let Some(u) = crate::exporter::build_backup_server_uri(bs) {
                    uris.push(u);
                }
            }
            let body = B64.encode(uris.join("\n"));
            send_resp_headers(stream, "200 OK", "text/plain; charset=utf-8", body.as_bytes(), &extra_headers)
        }
    }
}

fn verify_opnsense_auth(auth_server: &str, username: &str, password: &str) -> bool {
    let mut child = match Command::new("/usr/local/bin/php")
        .args([
            "/usr/local/opnsense/scripts/OPNsense/SelfServiceVPN/auth_check.php",
            auth_server,
            username,
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(password.as_bytes());
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

fn send_json(
    stream: &mut TcpStream,
    status: &str,
    val: &serde_json::Value,
    cookie: Option<&str>,
) -> Result<(), String> {
    let body = serde_json::to_string(val).unwrap_or_else(|_| "{}".into());
    send_resp(stream, status, "application/json; charset=utf-8", body.as_bytes(), cookie)
}

fn send_resp(
    stream: &mut TcpStream,
    status: &str,
    ctype: &str,
    body: &[u8],
    cookie: Option<&str>,
) -> Result<(), String> {
    let mut hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nConnection: close\r\n",
        status,
        ctype,
        body.len()
    );
    if let Some(c) = cookie {
        hdr.push_str(&format!("Set-Cookie: {}\r\n", c));
    }
    hdr.push_str("\r\n");
    stream.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())
}

fn send_resp_headers(
    stream: &mut TcpStream,
    status: &str,
    ctype: &str,
    body: &[u8],
    extra: &[(&str, &str)],
) -> Result<(), String> {
    let mut hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        status,
        ctype,
        body.len()
    );
    for (k, v) in extra {
        hdr.push_str(&format!("{}: {}\r\n", k, v));
    }
    hdr.push_str("\r\n");
    stream.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())
}
