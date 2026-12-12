use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::mesh::{constant_time_eq, sha256};

pub const DEFAULT_AUTH_STORE_FILE: &str = "/var/db/selfservicevpn_auth.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthStore {
    #[serde(default)]
    pub passkeys: Vec<PasskeyRecord>,
    #[serde(default)]
    pub totp: BTreeMap<String, TotpRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasskeyRecord {
    pub id: String,
    pub user_uuid: String,
    pub username: String,
    pub name: String,
    pub public_key_pem: String,
    #[serde(default)]
    pub sign_count: u32,
    pub created_at: u64,
    #[serde(default)]
    pub last_used_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpRecord {
    pub secret_base32: String,
    #[serde(default)]
    pub enabled: bool,
    pub created_at: u64,
    #[serde(default)]
    pub last_used_step: u64,
}

pub fn load_auth_store(path: &str) -> AuthStore {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<AuthStore>(&s).ok())
        .unwrap_or_default()
}

pub fn save_auth_store(path: &str, store: &AuthStore) -> Result<(), String> {
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = format!("{}.tmp.{}", path, std::process::id());
    let data = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// SHA-1 & HMAC-SHA1 (for RFC 6238 TOTP)
// ---------------------------------------------------------------------------

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

fn hmac_sha1(key: &[u8], msg: &[u8]) -> [u8; 20] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let kh = sha1(key);
        k[..20].copy_from_slice(&kh);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    let mut outer = Vec::with_capacity(64 + 20);
    for &b in &k {
        inner.push(b ^ 0x36);
        outer.push(b ^ 0x5c);
    }
    inner.extend_from_slice(msg);
    let inner_hash = sha1(&inner);
    outer.extend_from_slice(&inner_hash);
    sha1(&outer)
}

// ---------------------------------------------------------------------------
// RFC 4648 Base32 (no padding)
// ---------------------------------------------------------------------------

const B32_ALPHA: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

pub fn base32_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() * 8 + 4) / 5);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for &b in data {
        buf = (buf << 8) | (b as u32);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let idx = ((buf >> bits) & 0x1f) as usize;
            out.push(B32_ALPHA[idx] as char);
        }
    }
    if bits > 0 {
        let idx = ((buf << (5 - bits)) & 0x1f) as usize;
        out.push(B32_ALPHA[idx] as char);
    }
    out
}

pub fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for ch in s.chars() {
        if ch == '=' || ch == ' ' || ch == '-' {
            continue;
        }
        let val: u32 = match ch.to_ascii_uppercase() {
            'A'..='Z' => (ch.to_ascii_uppercase() as u8 - b'A') as u32,
            '2'..='7' => (ch as u8 - b'2' + 26) as u32,
            _ => return None,
        };
        buf = (buf << 5) | val;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// TOTP (RFC 6238 / RFC 4226)
// ---------------------------------------------------------------------------

fn rand_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    let mut f = fs::File::open("/dev/urandom").expect("failed to open /dev/urandom");
    f.read_exact(&mut b).expect("failed to read /dev/urandom");
    b
}

pub fn generate_totp_secret() -> String {
    base32_encode(&rand_bytes::<20>())
}

pub fn totp_code(secret: &[u8], step: u64) -> u32 {
    let mac = hmac_sha1(secret, &step.to_be_bytes());
    let offset = (mac[19] & 0x0f) as usize;
    let bin = ((mac[offset] as u32 & 0x7f) << 24)
        | ((mac[offset + 1] as u32) << 16)
        | ((mac[offset + 2] as u32) << 8)
        | (mac[offset + 3] as u32);
    bin % 1_000_000
}

pub fn verify_totp(
    secret_base32: &str,
    code: &str,
    now_secs: u64,
    last_used_step: u64,
) -> Option<u64> {
    let trimmed = code.trim();
    if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let secret = base32_decode(secret_base32)?;
    if secret.is_empty() {
        return None;
    }
    let cur_step = now_secs / 30;
    let start = cur_step.saturating_sub(1);
    let end = cur_step.saturating_add(1);
    for step in start..=end {
        if step <= last_used_step && last_used_step > 0 {
            continue;
        }
        let expected = format!("{:06}", totp_code(&secret, step));
        if constant_time_eq(expected.as_bytes(), trimmed.as_bytes()) {
            return Some(step);
        }
    }
    None
}

fn uri_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn totp_uri(issuer: &str, account: &str, secret_base32: &str) -> String {
    let ei = uri_encode(issuer);
    let ea = uri_encode(account);
    format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}&digits=6&period=30",
        ei, ea, secret_base32, ei
    )
}

// ---------------------------------------------------------------------------
// WebAuthn / Passkeys
// ---------------------------------------------------------------------------

pub fn gen_b64url_challenge() -> String {
    URL_SAFE_NO_PAD.encode(rand_bytes::<32>())
}

pub fn spki_der_to_pem(der: &[u8]) -> String {
    let b64 = STANDARD.encode(der);
    let mut out = String::from("-----BEGIN PUBLIC KEY-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str("-----END PUBLIC KEY-----\n");
    out
}

pub fn validate_spki_pem(pem: &str) -> Result<(), String> {
    let res = Command::new("openssl")
        .args(["pkey", "-pubin", "-inform", "PEM", "-noout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(pem.as_bytes());
            }
            child.wait_with_output()
        });
    match res {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(format!(
            "Invalid public key: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )),
        Err(e) => Err(format!("openssl unavailable: {}", e)),
    }
}

pub fn derive_rp_and_origin(
    portal_public_url: &str,
    host_header: &str,
    is_https: bool,
) -> (String, String) {
    let pub_url = portal_public_url.trim().trim_end_matches('/');
    let origin = if !pub_url.is_empty() {
        pub_url.to_string()
    } else {
        let scheme = if is_https { "https" } else { "http" };
        format!("{}://{}", scheme, host_header.trim())
    };
    let without_scheme = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .unwrap_or(&origin);
    let host_port = without_scheme.split('/').next().unwrap_or("");
    let rp_id = if host_port.starts_with('[') {
        host_port
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
            .to_lowercase()
    } else {
        host_port.split(':').next().unwrap_or("").to_lowercase()
    };
    (rp_id, origin)
}

pub fn parse_client_data(
    b64url: &str,
    expected_type: &str,
    expected_challenge: &str,
    expected_origin: &str,
) -> Result<Vec<u8>, String> {
    let raw = URL_SAFE_NO_PAD
        .decode(b64url.trim().trim_end_matches('='))
        .map_err(|_| "Invalid clientDataJSON base64url".to_string())?;
    let val: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| "Invalid clientDataJSON".to_string())?;
    let typ = val.get("type").and_then(|x| x.as_str()).unwrap_or("");
    if typ != expected_type {
        return Err(format!("Unexpected WebAuthn type: {}", typ));
    }
    let ch = val.get("challenge").and_then(|x| x.as_str()).unwrap_or("");
    if !constant_time_eq(ch.as_bytes(), expected_challenge.as_bytes()) {
        return Err("WebAuthn challenge mismatch".into());
    }
    let orig = val
        .get("origin")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim_end_matches('/');
    let exp_orig = expected_origin.trim().trim_end_matches('/');
    if !orig.eq_ignore_ascii_case(exp_orig) {
        return Err(format!("WebAuthn origin mismatch: {}", orig));
    }
    Ok(raw)
}

pub fn parse_and_verify_auth_data(b64url: &str, rp_id: &str) -> Result<(Vec<u8>, u32), String> {
    let raw = URL_SAFE_NO_PAD
        .decode(b64url.trim().trim_end_matches('='))
        .map_err(|_| "Invalid authenticatorData base64url".to_string())?;
    if raw.len() < 37 {
        return Err("authenticatorData too short".into());
    }
    let expected_hash = sha256(rp_id.as_bytes());
    if !constant_time_eq(&raw[0..32], &expected_hash) {
        return Err("WebAuthn RP ID hash mismatch".into());
    }
    if (raw[32] & 0x01) == 0 {
        return Err("WebAuthn user-present flag missing".into());
    }
    let sign_count = u32::from_be_bytes([raw[33], raw[34], raw[35], raw[36]]);
    Ok((raw, sign_count))
}

pub fn verify_webauthn_signature(
    public_key_pem: &str,
    auth_data: &[u8],
    client_data_raw: &[u8],
    signature_b64url: &str,
) -> Result<(), String> {
    let sig = URL_SAFE_NO_PAD
        .decode(signature_b64url.trim().trim_end_matches('='))
        .map_err(|_| "Invalid signature base64url".to_string())?;
    let client_hash = sha256(client_data_raw);
    let mut signed = Vec::with_capacity(auth_data.len() + 32);
    signed.extend_from_slice(auth_data);
    signed.extend_from_slice(&client_hash);

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let pub_path = format!("/tmp/ssvpn-wa-{}-{}-pub.pem", pid, nanos);
    let sig_path = format!("/tmp/ssvpn-wa-{}-{}-sig.der", pid, nanos);

    fs::write(&pub_path, public_key_pem.as_bytes()).map_err(|e| e.to_string())?;
    fs::write(&sig_path, &sig).map_err(|e| {
        let _ = fs::remove_file(&pub_path);
        e.to_string()
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&pub_path, fs::Permissions::from_mode(0o600));
        let _ = fs::set_permissions(&sig_path, fs::Permissions::from_mode(0o600));
    }

    let res = Command::new("openssl")
        .args([
            "dgst",
            "-sha256",
            "-verify",
            &pub_path,
            "-signature",
            &sig_path,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(&signed);
            }
            child.wait_with_output()
        });

    let _ = fs::remove_file(&pub_path);
    let _ = fs::remove_file(&sig_path);

    match res {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if out.status.success() && stdout.contains("Verified OK") {
                Ok(())
            } else {
                Err("Passkey signature verification failed".into())
            }
        }
        Err(e) => Err(format!("openssl unavailable: {}", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_totp_rfc6238_and_replay_protection() {
        let secret = b"12345678901234567890";
        assert_eq!(totp_code(secret, 59 / 30), 287082);
        assert_eq!(totp_code(secret, 1111111109 / 30), 81804);

        let b32 = base32_encode(secret);
        assert_eq!(base32_decode(&b32).unwrap(), secret.to_vec());

        let step = verify_totp(&b32, "287082", 59, 0).expect("valid totp");
        assert_eq!(step, 1);
        // Replay at same step rejected
        assert!(verify_totp(&b32, "287082", 59, step).is_none());
        // Invalid format rejected
        assert!(verify_totp(&b32, "28708", 59, 0).is_none());
        assert!(verify_totp(&b32, "abcdef", 59, 0).is_none());

        let uri = totp_uri("Self-Service VPN", "alice@example.com", &b32);
        assert!(uri.starts_with("otpauth://totp/Self-Service%20VPN:alice%40example.com?secret="));
    }

    #[test]
    fn test_webauthn_ecdsa_p256_roundtrip() {
        let pid = std::process::id();
        let priv_path = format!("/tmp/ssvpn-wa-test-{}-priv.pem", pid);
        let pub_path = format!("/tmp/ssvpn-wa-test-{}-pub.pem", pid);
        let sig_path = format!("/tmp/ssvpn-wa-test-{}-sig.der", pid);

        let gen = Command::new("openssl")
            .args([
                "ecparam",
                "-name",
                "prime256v1",
                "-genkey",
                "-noout",
                "-out",
                &priv_path,
            ])
            .status()
            .expect("openssl ecparam");
        assert!(gen.success());

        let pub_ok = Command::new("openssl")
            .args(["pkey", "-in", &priv_path, "-pubout", "-out", &pub_path])
            .status()
            .expect("openssl pkey");
        assert!(pub_ok.success());

        let pub_pem = fs::read_to_string(&pub_path).unwrap();
        assert!(validate_spki_pem(&pub_pem).is_ok());

        let (rp_id, origin) = derive_rp_and_origin("https://vpn.example.com:8443/", "ignored", false);
        assert_eq!(rp_id, "vpn.example.com");
        assert_eq!(origin, "https://vpn.example.com:8443");

        let challenge = "test-challenge-123";
        let cd_json = format!(
            r#"{{"type":"webauthn.get","challenge":"{}","origin":"{}"}}"#,
            challenge, origin
        );
        let cd_b64 = URL_SAFE_NO_PAD.encode(cd_json.as_bytes());
        let cd_raw = parse_client_data(&cd_b64, "webauthn.get", challenge, &origin).unwrap();
        assert!(parse_client_data(&cd_b64, "webauthn.get", challenge, "https://evil.example").is_err());

        let mut ad = Vec::new();
        ad.extend_from_slice(&sha256(rp_id.as_bytes()));
        ad.push(0x01); // UP flag
        ad.extend_from_slice(&7u32.to_be_bytes());
        let ad_b64 = URL_SAFE_NO_PAD.encode(&ad);
        let (ad_raw, cnt) = parse_and_verify_auth_data(&ad_b64, &rp_id).unwrap();
        assert_eq!(cnt, 7);
        assert!(parse_and_verify_auth_data(&ad_b64, "wrong.example.com").is_err());

        let mut signed = ad_raw.clone();
        signed.extend_from_slice(&sha256(&cd_raw));
        let sign_out = Command::new("openssl")
            .args(["dgst", "-sha256", "-sign", &priv_path, "-out", &sig_path])
            .stdin(Stdio::piped())
            .spawn()
            .and_then(|mut c| {
                c.stdin.take().unwrap().write_all(&signed).unwrap();
                c.wait()
            })
            .expect("openssl sign");
        assert!(sign_out.success());
        let sig_der = fs::read(&sig_path).unwrap();
        let sig_b64 = URL_SAFE_NO_PAD.encode(&sig_der);

        assert!(verify_webauthn_signature(&pub_pem, &ad_raw, &cd_raw, &sig_b64).is_ok());
        assert!(verify_webauthn_signature(&pub_pem, &ad_raw, b"tampered", &sig_b64).is_err());

        let _ = fs::remove_file(&priv_path);
        let _ = fs::remove_file(&pub_path);
        let _ = fs::remove_file(&sig_path);
    }

    #[test]
    fn test_auth_store_roundtrip() {
        let tmp = format!("/tmp/ssvpn-auth-store-test-{}.json", std::process::id());
        let mut store = AuthStore::default();
        store.passkeys.push(PasskeyRecord {
            id: "cred-1".into(),
            user_uuid: "u-1".into(),
            username: "alice".into(),
            name: "MacBook Touch ID".into(),
            public_key_pem: "-----BEGIN PUBLIC KEY-----\nTEST\n-----END PUBLIC KEY-----\n".into(),
            sign_count: 3,
            created_at: 100,
            last_used_at: 200,
        });
        store.totp.insert(
            "u-1".into(),
            TotpRecord {
                secret_base32: "JBSWY3DPEHPK3PXP".into(),
                enabled: true,
                created_at: 100,
                last_used_step: 42,
            },
        );
        save_auth_store(&tmp, &store).unwrap();
        let loaded = load_auth_store(&tmp);
        assert_eq!(loaded.passkeys.len(), 1);
        assert_eq!(loaded.passkeys[0].name, "MacBook Touch ID");
        assert!(loaded.totp.get("u-1").unwrap().enabled);
        let _ = fs::remove_file(&tmp);
    }
}
