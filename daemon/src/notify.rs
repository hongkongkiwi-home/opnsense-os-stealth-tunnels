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
}
