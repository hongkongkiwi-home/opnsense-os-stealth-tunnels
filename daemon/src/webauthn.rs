use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

use crate::mesh::{constant_time_eq, sha256};

pub const DEFAULT_AUTH_STORE_FILE: &str = "/var/db/stealthtunnels_auth.json";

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

pub fn auth_store_lock() -> &'static std::sync::Mutex<()> {
    use std::sync::{Mutex, OnceLock};
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub fn load_auth_store(path: &str) -> AuthStore {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<AuthStore>(&s).ok())
        .unwrap_or_default()
}

pub fn save_auth_store(path: &str, store: &AuthStore) -> Result<(), String> {
    let data = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    crate::write_atomic(path, &data, 0o600)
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
    let mut out = String::with_capacity((data.len() * 8).div_ceil(5));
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

fn rand_bytes_res<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    let mut f = fs::File::open("/dev/urandom").map_err(|e| format!("open /dev/urandom: {}", e))?;
    f.read_exact(&mut b).map_err(|e| format!("read /dev/urandom: {}", e))?;
    Ok(b)
}

fn rand_bytes<const N: usize>() -> [u8; N] {
    rand_bytes_res::<N>().unwrap_or_else(|e| panic!("{}", e))
}

pub fn try_generate_totp_secret() -> Result<String, String> {
    Ok(base32_encode(&rand_bytes_res::<20>()?))
}

#[allow(dead_code)]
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
        .args(["pkey", "-pubin", "-inform", "PEM", "-text", "-noout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(pem.as_bytes());
            }
            child.wait_with_output()
        });
    match res {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let is_p256 = text.contains("prime256v1") || text.contains("secp256r1") || text.contains("NIST CURVE: P-256");
            let is_rsa_ok = if text.contains("RSA Public-Key:") || text.contains("Public-Key:") && text.contains("RSA") {
                text.lines()
                    .find(|l| l.contains("Public-Key:"))
                    .and_then(|l| l.split('(').nth(1))
                    .and_then(|s| s.split_whitespace().next())
                    .and_then(|n| n.parse::<u32>().ok())
                    .map(|bits| bits >= 2048)
                    .unwrap_or(false)
            } else {
                false
            };
            if is_p256 || is_rsa_ok {
                Ok(())
            } else {
                Err("Unsupported WebAuthn key algorithm or key size (only P-256 or RSA >= 2048 allowed)".into())
            }
        }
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
    let raw_origin = if !pub_url.is_empty() {
        pub_url.to_string()
    } else {
        let scheme = if is_https { "https" } else { "http" };
        format!("{}://{}", scheme, host_header.trim())
    };
    let (scheme, without_scheme) = if let Some(rest) = raw_origin.strip_prefix("https://") {
        ("https", rest)
    } else if let Some(rest) = raw_origin.strip_prefix("http://") {
        ("http", rest)
    } else {
        ("", raw_origin.as_str())
    };
    let host_port = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("");
    let origin = if !scheme.is_empty() {
        format!("{}://{}", scheme, host_port)
    } else {
        host_port.to_string()
    };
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
    if val.get("crossOrigin").and_then(|x| x.as_bool()) == Some(true) {
        return Err("Cross-origin WebAuthn ceremonies are not allowed".into());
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

fn cbor_read_uint(data: &[u8], pos: &mut usize, addl: u8) -> Result<u64, String> {
    match addl {
        0..=23 => Ok(addl as u64),
        24 => {
            if *pos >= data.len() { return Err("CBOR EOF".into()); }
            let v = data[*pos] as u64;
            *pos += 1;
            Ok(v)
        }
        25 => {
            if *pos + 2 > data.len() { return Err("CBOR EOF".into()); }
            let v = u16::from_be_bytes([data[*pos], data[*pos + 1]]) as u64;
            *pos += 2;
            Ok(v)
        }
        26 => {
            if *pos + 4 > data.len() { return Err("CBOR EOF".into()); }
            let v = u32::from_be_bytes([data[*pos], data[*pos + 1], data[*pos + 2], data[*pos + 3]]) as u64;
            *pos += 4;
            Ok(v)
        }
        27 => {
            if *pos + 8 > data.len() { return Err("CBOR EOF".into()); }
            let v = u64::from_be_bytes([
                data[*pos], data[*pos + 1], data[*pos + 2], data[*pos + 3],
                data[*pos + 4], data[*pos + 5], data[*pos + 6], data[*pos + 7],
            ]);
            *pos += 8;
            Ok(v)
        }
        _ => Err("Unsupported CBOR integer encoding".into()),
    }
}

fn cbor_skip(data: &[u8], pos: &mut usize) -> Result<(), String> {
    if *pos >= data.len() { return Err("CBOR EOF".into()); }
    let initial = data[*pos];
    *pos += 1;
    let major = initial >> 5;
    let addl = initial & 0x1f;
    match major {
        0 | 1 | 7 => {
            if major != 7 || addl >= 24 {
                let _ = cbor_read_uint(data, pos, addl)?;
            }
            Ok(())
        }
        2 | 3 => {
            let n = cbor_read_uint(data, pos, addl)? as usize;
            if *pos + n > data.len() { return Err("CBOR EOF".into()); }
            *pos += n;
            Ok(())
        }
        4 => {
            let n = cbor_read_uint(data, pos, addl)? as usize;
            for _ in 0..n { cbor_skip(data, pos)?; }
            Ok(())
        }
        5 => {
            let n = cbor_read_uint(data, pos, addl)? as usize;
            for _ in 0..n {
                cbor_skip(data, pos)?;
                cbor_skip(data, pos)?;
            }
            Ok(())
        }
        6 => {
            let _ = cbor_read_uint(data, pos, addl)?;
            cbor_skip(data, pos)
        }
        _ => Err("Unsupported CBOR major type".into()),
    }
}

fn der_len(len: usize) -> Vec<u8> {
    if len < 0x80 {
        vec![len as u8]
    } else if len <= 0xff {
        vec![0x81, len as u8]
    } else {
        vec![0x82, (len >> 8) as u8, (len & 0xff) as u8]
    }
}

fn der_wrap(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + content.len());
    out.push(tag);
    out.extend_from_slice(&der_len(content.len()));
    out.extend_from_slice(content);
    out
}

fn der_int_unsigned(bytes: &[u8]) -> Vec<u8> {
    let mut s = bytes;
    while s.len() > 1 && s[0] == 0 {
        s = &s[1..];
    }
    if s.is_empty() {
        return der_wrap(0x02, &[0]);
    }
    if s[0] & 0x80 != 0 {
        let mut v = Vec::with_capacity(1 + s.len());
        v.push(0);
        v.extend_from_slice(s);
        der_wrap(0x02, &v)
    } else {
        der_wrap(0x02, s)
    }
}

fn cose_to_spki_der(cose: &[u8]) -> Result<Vec<u8>, String> {
    let mut pos = 0usize;
    if pos >= cose.len() {
        return Err("Empty COSE key".into());
    }
    let initial = cose[pos];
    pos += 1;
    if (initial >> 5) != 5 {
        return Err("COSE key must be a CBOR map".into());
    }
    let count = cbor_read_uint(cose, &mut pos, initial & 0x1f)? as usize;
    let mut kty: Option<i64> = None;
    let mut alg: Option<i64> = None;
    let mut crv: Option<i64> = None;
    let mut x: Option<Vec<u8>> = None;
    let mut y: Option<Vec<u8>> = None;
    let mut n: Option<Vec<u8>> = None;
    let mut e: Option<Vec<u8>> = None;

    for _ in 0..count {
        if pos >= cose.len() {
            return Err("Truncated COSE map".into());
        }
        let ki = cose[pos];
        pos += 1;
        let km = ki >> 5;
        let ka = ki & 0x1f;
        let key: i64 = match km {
            0 => cbor_read_uint(cose, &mut pos, ka)? as i64,
            1 => -1 - (cbor_read_uint(cose, &mut pos, ka)? as i64),
            _ => {
                cbor_skip(cose, &mut pos)?;
                continue;
            }
        };
        if pos >= cose.len() {
            return Err("Truncated COSE map value".into());
        }
        match key {
            1 | 3 | -1 if (cose[pos] >> 5) == 0 || (cose[pos] >> 5) == 1 => {
                let vi = cose[pos];
                pos += 1;
                let val = if (vi >> 5) == 0 {
                    cbor_read_uint(cose, &mut pos, vi & 0x1f)? as i64
                } else {
                    -1 - (cbor_read_uint(cose, &mut pos, vi & 0x1f)? as i64)
                };
                match key {
                    1 => kty = Some(val),
                    3 => alg = Some(val),
                    -1 => crv = Some(val),
                    _ => {}
                }
            }
            -2 | -3 if (cose[pos] >> 5) == 2 => {
                let vi = cose[pos];
                pos += 1;
                let len = cbor_read_uint(cose, &mut pos, vi & 0x1f)? as usize;
                if pos + len > cose.len() {
                    return Err("Truncated COSE byte string".into());
                }
                let bs = cose[pos..pos + len].to_vec();
                pos += len;
                if key == -2 {
                    if kty == Some(3) {
                        e = Some(bs);
                    } else {
                        x = Some(bs);
                    }
                } else {
                    y = Some(bs);
                }
            }
            -1 if (cose[pos] >> 5) == 2 => {
                let vi = cose[pos];
                pos += 1;
                let len = cbor_read_uint(cose, &mut pos, vi & 0x1f)? as usize;
                if pos + len > cose.len() {
                    return Err("Truncated COSE RSA modulus".into());
                }
                n = Some(cose[pos..pos + len].to_vec());
                pos += len;
            }
            _ => cbor_skip(cose, &mut pos)?,
        }
    }

    match (kty, alg) {
        (Some(2), Some(-7)) if crv == Some(1) => {
            let (Some(xb), Some(yb)) = (x, y) else {
                return Err("COSE EC2 key missing x/y".into());
            };
            if xb.len() != 32 || yb.len() != 32 {
                return Err("COSE P-256 coordinates must be 32 bytes".into());
            }
            let mut alg_id = Vec::new();
            alg_id.extend_from_slice(&[0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]); // id-ecPublicKey
            alg_id.extend_from_slice(&[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07]); // prime256v1
            let alg_seq = der_wrap(0x30, &alg_id);
            let mut pt = Vec::with_capacity(66);
            pt.push(0x00); // unused bits
            pt.push(0x04); // uncompressed point
            pt.extend_from_slice(&xb);
            pt.extend_from_slice(&yb);
            let bit_str = der_wrap(0x03, &pt);
            let mut body = alg_seq;
            body.extend_from_slice(&bit_str);
            Ok(der_wrap(0x30, &body))
        }
        (Some(3), Some(-257)) => {
            let (Some(nb), Some(eb)) = (n, e) else {
                return Err("COSE RSA key missing n/e".into());
            };
            let n_trimmed = nb.iter().skip_while(|&&b| b == 0).count();
            if n_trimmed < 256 {
                return Err("COSE RSA key must be >= 2048 bits".into());
            }
            let mut rsa_seq_body = der_int_unsigned(&nb);
            rsa_seq_body.extend_from_slice(&der_int_unsigned(&eb));
            let rsa_seq = der_wrap(0x30, &rsa_seq_body);
            let mut bit_body = Vec::with_capacity(1 + rsa_seq.len());
            bit_body.push(0x00);
            bit_body.extend_from_slice(&rsa_seq);
            let bit_str = der_wrap(0x03, &bit_body);
            // rsaEncryption OID + NULL
            let alg_seq = der_wrap(
                0x30,
                &[0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00],
            );
            let mut body = alg_seq;
            body.extend_from_slice(&bit_str);
            Ok(der_wrap(0x30, &body))
        }
        _ => Err("Unsupported COSE public key type/algorithm".into()),
    }
}

/// Verify registration `authenticatorData`, ensuring `AT` flag is set and both `credential_id`
/// and the COSE public key inside `authenticatorData` match the submitted values.
pub fn parse_registration_auth_data(
    b64url: &str,
    rp_id: &str,
    submitted_cred_id: &str,
    submitted_spki_der: Option<&[u8]>,
) -> Result<(Vec<u8>, u32, Vec<u8>), String> {
    let (raw, sign_count) = parse_and_verify_auth_data(b64url, rp_id)?;
    if (raw[32] & 0x40) == 0 {
        return Err("WebAuthn attested credential data flag (AT) missing".into());
    }
    if raw.len() < 55 {
        return Err("WebAuthn authenticatorData too short for attested credential".into());
    }
    let cred_len = u16::from_be_bytes([raw[53], raw[54]]) as usize;
    let cred_end = 55usize
        .checked_add(cred_len)
        .ok_or_else(|| "Invalid credential ID length".to_string())?;
    if raw.len() < cred_end {
        return Err("WebAuthn authenticatorData truncated in credential ID".into());
    }
    let attested_cred_id = &raw[55..cred_end];
    let encoded_cred_id = URL_SAFE_NO_PAD.encode(attested_cred_id);
    if !constant_time_eq(
        encoded_cred_id.as_bytes(),
        submitted_cred_id.trim().trim_end_matches('=').as_bytes(),
    ) {
        return Err("WebAuthn credential_id does not match authenticatorData".into());
    }
    let derived_spki = cose_to_spki_der(&raw[cred_end..])?;
    if let Some(sub) = submitted_spki_der {
        if !constant_time_eq(sub, &derived_spki) {
            return Err("WebAuthn public_key_spki does not match authenticatorData COSE key".into());
        }
    }
    Ok((raw, sign_count, derived_spki))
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

    let pub_path = crate::create_private_temp_file("wa-pub", ".pem", public_key_pem.as_bytes(), 0o600)?;
    let sig_path = match crate::create_private_temp_file("wa-sig", ".der", &sig, 0o600) {
        Ok(p) => p,
        Err(e) => {
            let _ = fs::remove_file(&pub_path);
            return Err(e);
        }
    };
    let pub_str = pub_path.to_string_lossy().to_string();
    let sig_str = sig_path.to_string_lossy().to_string();

    let res = Command::new("openssl")
        .args([
            "dgst",
            "-sha256",
            "-verify",
            &pub_str,
            "-signature",
            &sig_str,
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

        let uri = totp_uri("Stealth Tunnels", "alice@example.com", &b32);
        assert!(uri.starts_with("otpauth://totp/Stealth%20Tunnels:alice%40example.com?secret="));
    }

    #[test]
    fn test_webauthn_ecdsa_p256_roundtrip() {
        let pid = std::process::id();
        let priv_path = format!("/tmp/stealthtunnels-wa-test-{}-priv.pem", pid);
        let pub_path = format!("/tmp/stealthtunnels-wa-test-{}-pub.pem", pid);
        let sig_path = format!("/tmp/stealthtunnels-wa-test-{}-sig.der", pid);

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
        let tmp = format!("/tmp/stealthtunnels-auth-store-test-{}.json", std::process::id());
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

    #[test]
    fn derive_rp_strips_path_and_client_data_rejects_cross_origin() {
        let (rp, orig) = derive_rp_and_origin("https://vpn.example.com/portal/", "ignored", true);
        assert_eq!(rp, "vpn.example.com");
        assert_eq!(orig, "https://vpn.example.com");

        let cd = serde_json::json!({
            "type": "webauthn.get",
            "challenge": "abc",
            "origin": "https://vpn.example.com",
            "crossOrigin": true
        })
        .to_string();
        let b64 = URL_SAFE_NO_PAD.encode(cd.as_bytes());
        assert!(parse_client_data(&b64, "webauthn.get", "abc", "https://vpn.example.com").is_err());
    }

    #[test]
    fn registration_auth_data_binds_cred_id_and_cose_p256() {
        let rp_id = "vpn.example.com";
        let mut ad = Vec::new();
        ad.extend_from_slice(&sha256(rp_id.as_bytes()));
        ad.push(0x41); // UP | AT
        ad.extend_from_slice(&1u32.to_be_bytes()); // sign_count
        ad.extend_from_slice(&[0u8; 16]); // aaguid
        let cred_id = b"test-cred-id";
        ad.extend_from_slice(&(cred_id.len() as u16).to_be_bytes());
        ad.extend_from_slice(cred_id);
        // Minimal COSE EC2 P-256 map: {1: 2, 3: -7, -1: 1, -2: h'01'*32, -3: h'02'*32}
        ad.push(0xa5); // map(5)
        ad.extend_from_slice(&[0x01, 0x02]); // kty: EC2
        ad.extend_from_slice(&[0x03, 0x26]); // alg: -7 (ES256)
        ad.extend_from_slice(&[0x20, 0x01]); // crv: P-256
        ad.extend_from_slice(&[0x21, 0x58, 0x20]); // -2: bytes(32)
        ad.extend_from_slice(&[0x01; 32]);
        ad.extend_from_slice(&[0x22, 0x58, 0x20]); // -3: bytes(32)
        ad.extend_from_slice(&[0x02; 32]);

        let ad_b64 = URL_SAFE_NO_PAD.encode(&ad);
        let cred_b64 = URL_SAFE_NO_PAD.encode(cred_id);
        let (_raw, sc, spki) =
            parse_registration_auth_data(&ad_b64, rp_id, &cred_b64, None).unwrap();
        assert_eq!(sc, 1);
        assert!(spki.len() > 64);

        let wrong_cred = URL_SAFE_NO_PAD.encode(b"other-cred");
        assert!(parse_registration_auth_data(&ad_b64, rp_id, &wrong_cred, None).is_err());
        assert!(parse_registration_auth_data(&ad_b64, rp_id, &cred_b64, Some(b"wrong")).is_err());
    }
}
