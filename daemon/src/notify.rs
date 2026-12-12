use crate::config::GeneralConfig;
use crate::usage::now_epoch;
use serde_json::json;
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

/// Check whether an event is enabled by the configured notification flags.
pub fn event_enabled(general: &GeneralConfig, event: &str) -> bool {
    match event {
        "failover" => general.notify_on_failover,
        "quota" => general.notify_on_quota,
        "auth" => general.notify_on_auth_alert,
        "test" => true,
        _ => true,
    }
}

/// Validate that a webhook URL uses http:// or https:// and contains no control characters.
pub fn is_valid_webhook_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() || u.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return false;
    }
    u.starts_with("https://") || u.starts_with("http://")
}

pub fn has_any_channel(general: &GeneralConfig) -> bool {
    is_valid_webhook_url(&general.notify_webhook_url)
        || (!general.notify_telegram_bot_token.trim().is_empty()
            && !general.notify_telegram_chat_id.trim().is_empty())
}

fn post_json_curl_stdin_url(url: &str, body: &str) -> Result<(), String> {
    // Pass URL via `-K -` config on stdin and body via temp file? No — keep zero temp files:
    // Use `curl -K -` with both `url = "..."` and `data-raw = "..."`? Safer for arbitrary JSON:
    // write body via stdin (`-d @-`) when URL has no secret (webhook), or write Telegram payload
    // to a 0600 temp file and pass URL via `-K -` stdin so neither token nor payload hits argv.
    let stage = format!(
        "/tmp/ssvpn-notify-{}-{}",
        std::process::id(),
        now_epoch()
    );
    std::fs::write(&stage, body).map_err(|e| format!("write notify payload: {}", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&stage, std::fs::Permissions::from_mode(0o600));
    }
    let escaped_url = url.replace('\\', "\\\\").replace('"', "\\\"");
    let curl_cfg = format!("url = \"{}\"\n", escaped_url);

    let res = Command::new("curl")
        .args([
            "-sS",
            "-f",
            "--max-time",
            "10",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "-d",
            &format!("@{}", stage),
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(curl_cfg.as_bytes());
            }
            child.wait_with_output()
        });
    let _ = std::fs::remove_file(&stage);

    match res {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!(
            "curl failed ({}): {}",
            o.status,
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(format!("curl exec failed: {}", e)),
    }
}

/// Synchronously dispatch a notification to all configured channels.
pub fn send_notification(
    general: &GeneralConfig,
    event: &str,
    title: &str,
    body: &str,
) -> Result<(), String> {
    if !event_enabled(general, event) {
        return Ok(());
    }
    let mut errors = Vec::new();
    let mut sent = 0u32;

    if is_valid_webhook_url(&general.notify_webhook_url) {
        let payload = json!({
            "event": event,
            "title": title,
            "message": body,
            "timestamp": now_epoch()
        })
        .to_string();
        match post_json_curl_stdin_url(general.notify_webhook_url.trim(), &payload) {
            Ok(()) => sent += 1,
            Err(e) => errors.push(format!("webhook: {}", e)),
        }
    }

    let tg_token = general.notify_telegram_bot_token.trim();
    let tg_chat = general.notify_telegram_chat_id.trim();
    if !tg_token.is_empty() && !tg_chat.is_empty() {
        let url = format!("https://api.telegram.org/bot{}/sendMessage", tg_token);
        let text = format!("[{}] {}\n{}", event.to_uppercase(), title, body);
        let payload = json!({
            "chat_id": tg_chat,
            "text": text,
            "disable_web_page_preview": true
        })
        .to_string();
        match post_json_curl_stdin_url(&url, &payload) {
            Ok(()) => sent += 1,
            Err(e) => errors.push(format!("telegram: {}", e)),
        }
    }

    if sent == 0 && errors.is_empty() {
        return Err("No notification channels configured (set Webhook URL or Telegram token/chat ID)".into());
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(())
}

/// Non-blocking fire-and-forget notification helper.
fn is_valid_email_addr(addr: &str) -> bool {
    let a = addr.trim();
    if a.is_empty()
        || a.bytes()
            .any(|b| b <= 0x20 || b == 0x7f || b == b'"' || b == b'\\')
    {
        return false;
    }
    match a.split_once('@') {
        Some((local, domain)) => !local.is_empty() && !domain.is_empty() && !domain.contains('@'),
        None => false,
    }
}

fn is_valid_smtp_host(host: &str) -> bool {
    let h = host.trim();
    if h.is_empty() {
        return false;
    }
    !h.bytes().any(|b| {
        b <= 0x20
            || b == 0x7f
            || b == b'/'
            || b == b':'
            || b == b'@'
            || b == b'"'
            || b == b'\\'
    })
}

fn strip_crlf(s: &str) -> String {
    s.chars().filter(|&c| c != '\r' && c != '\n').collect()
}

fn curl_escape(s: &str) -> String {
    strip_crlf(s).replace('\\', "\\\\").replace('"', "\\\"")
}

/// Validate SMTP configuration before attempting to send an email.
pub fn validate_smtp_config(general: &GeneralConfig) -> Result<(), String> {
    if !is_valid_smtp_host(&general.smtp_host) {
        return Err("SMTP Host is not configured or invalid (configure it under General Settings -> SMTP Email).".into());
    }
    if general.smtp_port == 0 {
        return Err("SMTP Port must be between 1 and 65535.".into());
    }
    if !is_valid_email_addr(&general.smtp_from) {
        return Err("SMTP From Address is not configured or invalid.".into());
    }
    let sec = general.smtp_security.trim().to_lowercase();
    if !matches!(sec.as_str(), "" | "starttls" | "smtps" | "none") {
        return Err(format!("Unsupported SMTP security mode: {}", sec));
    }
    Ok(())
}

/// Build an RFC 5322 plain-text message with CR/LF stripped from header values.
fn build_rfc5322_message(from: &str, to: &str, subject: &str, body_text: &str) -> String {
    let clean_from = strip_crlf(from.trim());
    let clean_to = strip_crlf(to.trim());
    let clean_subj = strip_crlf(subject.trim());
    format!(
        "From: {}\r\nTo: {}\r\nSubject: {}\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{}",
        clean_from, clean_to, clean_subj, body_text
    )
}

/// Send a plain-text email via SMTP using `curl -K -` so credentials never appear in argv.
pub fn send_smtp_email(
    general: &GeneralConfig,
    to_email: &str,
    subject: &str,
    body_text: &str,
) -> Result<(), String> {
    validate_smtp_config(general)?;
    if !is_valid_email_addr(to_email) {
        return Err("Recipient email address is invalid.".into());
    }

    let sec = general.smtp_security.trim().to_lowercase();
    let scheme = if sec == "smtps" { "smtps" } else { "smtp" };
    let url = format!(
        "{}://{}:{}",
        scheme,
        general.smtp_host.trim(),
        general.smtp_port
    );

    let msg = build_rfc5322_message(&general.smtp_from, to_email, subject, body_text);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let stage = format!(
        "/tmp/ssvpn-mail-{}-{}-{}",
        std::process::id(),
        now_epoch(),
        nanos
    );
    std::fs::write(&stage, msg.as_bytes()).map_err(|e| format!("write mail payload: {}", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&stage, std::fs::Permissions::from_mode(0o600));
    }

    let mut curl_cfg = format!(
        "url = \"{}\"\nmail-from = \"{}\"\nmail-rcpt = \"{}\"\n",
        curl_escape(&url),
        curl_escape(general.smtp_from.trim()),
        curl_escape(to_email.trim()),
    );
    if !general.smtp_username.trim().is_empty() {
        let userpass = format!("{}:{}", general.smtp_username.trim(), general.smtp_password);
        curl_cfg.push_str(&format!("user = \"{}\"\n", curl_escape(&userpass)));
    }

    let mut args = vec!["-sS", "--max-time", "15"];
    if sec == "starttls" || sec.is_empty() {
        args.push("--ssl-reqd");
    }
    args.extend(["--upload-file", stage.as_str(), "-K", "-"]);

    let res = Command::new("curl")
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(curl_cfg.as_bytes());
            }
            child.wait_with_output()
        });
    let _ = std::fs::remove_file(&stage);

    match res {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("SMTP curl exited with status {}", out.status)
            } else {
                format!("SMTP send failed: {}", err)
            })
        }
        Err(e) => Err(format!("Failed to execute curl for SMTP: {}", e)),
    }
}

pub fn notify_async(general: GeneralConfig, event: String, title: String, body: String) {
    if !event_enabled(&general, &event) || !has_any_channel(&general) {
        return;
    }
    thread::spawn(move || {
        if let Err(e) = send_notification(&general, &event, &title, &body) {
            eprintln!("notify warning ({}): {}", event, e);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_webhook_url_validation() {
        assert!(is_valid_webhook_url("https://hooks.example.com/alert"));
        assert!(is_valid_webhook_url("http://127.0.0.1:8080/hook"));
        assert!(!is_valid_webhook_url(""));
        assert!(!is_valid_webhook_url("ftp://example.com/hook"));
        assert!(!is_valid_webhook_url("https://example.com/\nnewline"));
    }

    #[test]
    fn test_event_gating() {
        let mut g = GeneralConfig::default();
        assert!(event_enabled(&g, "failover"));
        assert!(event_enabled(&g, "quota"));
        assert!(event_enabled(&g, "auth"));
        assert!(event_enabled(&g, "test"));
        g.notify_on_failover = false;
        g.notify_on_quota = false;
        g.notify_on_auth_alert = false;
        assert!(!event_enabled(&g, "failover"));
        assert!(!event_enabled(&g, "quota"));
        assert!(!event_enabled(&g, "auth"));
        assert!(event_enabled(&g, "test"));
    }

    #[test]
    fn test_validate_smtp_config() {
        let mut g = GeneralConfig::default();
        assert!(validate_smtp_config(&g).is_err());

        g.smtp_host = "smtp.example.com".into();
        g.smtp_port = 587;
        g.smtp_security = "starttls".into();
        g.smtp_from = "vpn@example.com".into();
        assert!(validate_smtp_config(&g).is_ok());

        g.smtp_host = "smtp.example.com:25".into();
        assert!(validate_smtp_config(&g).is_err());
        g.smtp_host = "smtp.example.com\r\nBcc: x@y".into();
        assert!(validate_smtp_config(&g).is_err());
        g.smtp_host = "smtp.example.com".into();

        g.smtp_from = "bad-email".into();
        assert!(validate_smtp_config(&g).is_err());
        g.smtp_from = "vpn@example.com".into();

        g.smtp_security = "invalid".into();
        assert!(validate_smtp_config(&g).is_err());
    }

    #[test]
    fn test_rfc5322_header_sanitization() {
        let msg = build_rfc5322_message(
            "vpn@example.com\r\nBcc: evil@example.com",
            "alice@example.com\nCc: mallory@example.com",
            "Invite\r\nX-Injected: yes",
            "Hello\nWorld",
        );
        let (headers, body) = msg.split_once("\r\n\r\n").unwrap();
        assert!(!headers.contains("\nBcc:"));
        assert!(!headers.contains("\nCc:"));
        assert!(!headers.contains("\nX-Injected:"));
        assert_eq!(headers.lines().count(), 5);
        assert_eq!(body, "Hello\nWorld");
    }
}
