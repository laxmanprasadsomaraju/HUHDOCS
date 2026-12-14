//! Security primitives. Only reviewed, widely used crates are used (argon2, sha2, hmac,
//! totp-rs). No custom cryptographic algorithms are implemented here.
use argon2::{password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use hmac::{Hmac, Mac};
use rand::{distributions::Alphanumeric, Rng};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, net::IpAddr, sync::Mutex, time::{Duration, Instant}};

pub fn hash_password(pw: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default().hash_password(pw.as_bytes(), &salt).map_err(|e| anyhow::anyhow!(e.to_string()))?.to_string())
}

pub fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash).map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok()).unwrap_or(false)
}

/// Password policy aligned with NIST SP 800-63B (length over composition rules).
pub fn validate_password(pw: &str) -> Result<(), String> {
    if pw.chars().count() < 10 { return Err("password must be at least 10 characters".into()); }
    if pw.len() > 256 { return Err("password too long".into()); }
    let common = ["password123", "1234567890", "qwertyuiop", "letmein123", "password1234"];
    if common.contains(&pw.to_lowercase().as_str()) { return Err("password is too common".into()); }
    Ok(())
}

pub fn random_token(len: usize) -> String {
    rand::thread_rng().sample_iter(&Alphanumeric).take(len).map(char::from).collect()
}

pub fn sha256_hex(data: &[u8]) -> String { hex::encode(Sha256::digest(data)) }

pub fn hmac_sha256_hex(secret: &[u8], payload: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("hmac key");
    mac.update(payload);
    hex::encode(mac.finalize().into_bytes())
}

/// Constant-time verification of a hex HMAC signature.
pub fn verify_hmac(secret: &[u8], payload: &[u8], sig_hex: &str) -> bool {
    let Ok(sig) = hex::decode(sig_hex) else { return false };
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("hmac key");
    mac.update(payload);
    mac.verify_slice(&sig).is_ok()
}

pub fn new_totp(secret_b32: &str, account: &str) -> anyhow::Result<totp_rs::TOTP> {
    let secret = totp_rs::Secret::Encoded(secret_b32.to_string()).to_bytes().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    totp_rs::TOTP::new(totp_rs::Algorithm::SHA1, 6, 1, 30, secret, Some("Wigmore Doc".into()), account.to_string())
        .map_err(|e| anyhow::anyhow!("{e}"))
}

/// SSRF guard (validation only). Prefer [`crate::net::guarded_client`], which also pins the
/// connection to the vetted addresses so DNS rebinding cannot change the destination.
pub async fn check_outbound_url(url: &str, allow_private: bool) -> Result<(), String> {
    crate::net::vet(url, &crate::net::Policy::from_env(allow_private)).await.map(|_| ())
}

pub fn is_private_ip(ip: IpAddr) -> bool { crate::net::is_blocked_ip(ip) }

/// Decompression-bomb limits for ZIP-based uploads (DOCX, migration archives).
#[derive(Clone, Copy, Debug)]
pub struct ZipLimits { pub max_entries: usize, pub max_total_bytes: u64, pub max_entry_bytes: u64, pub max_ratio: u64 }
impl ZipLimits {
    pub const DOCX: ZipLimits = ZipLimits { max_entries: 2_000, max_total_bytes: 200 * 1024 * 1024, max_entry_bytes: 50 * 1024 * 1024, max_ratio: 200 };
}

/// Check the central directory before decompressing anything: entry count, declared sizes,
/// compression ratio, and path traversal / absolute names. Declared sizes can lie, so
/// [`read_zip_entry_limited`] also caps the bytes actually inflated.
pub fn check_zip_archive<R: std::io::Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>, l: &ZipLimits) -> Result<(), String> {
    if zip.len() > l.max_entries { return Err(format!("archive has too many entries ({} > {})", zip.len(), l.max_entries)); }
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|_| "corrupt archive".to_string())?;
        let name = f.name().map_err(|_| "invalid entry name in archive".to_string())?.to_string();
        if name.starts_with('/') || name.starts_with('\\') || name.split(['/', '\\']).any(|c| c == "..") || name.contains(':') { return Err(format!("unsafe path in archive: {name}")); }
        let (u, c) = (f.size(), f.compressed_size());
        if u > l.max_entry_bytes { return Err(format!("archive entry too large: {name}")); }
        if u > 1024 * 1024 && c > 0 && u / c > l.max_ratio { return Err(format!("suspicious compression ratio in {name}")); }
        if u > 1024 * 1024 && c == 0 { return Err(format!("suspicious compression ratio in {name}")); }
        total = total.saturating_add(u);
        if total > l.max_total_bytes { return Err("archive expands beyond the size limit".into()); }
    }
    Ok(())
}

/// Inflate one entry, stopping as soon as `max` bytes are exceeded (does not trust headers).
pub fn read_zip_entry_limited<R: std::io::Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>, name: &str, max: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let f = zip.by_name(name).map_err(|_| format!("{name} missing"))?;
    let mut out = Vec::new();
    f.take(max + 1).read_to_end(&mut out).map_err(|e| format!("cannot read {name}: {e}"))?;
    if out.len() as u64 > max { return Err(format!("{name} expands beyond the size limit")); }
    Ok(out)
}

/// Fixed-window in-memory rate limiter (per process). In multi-instance deployments
/// swap for the Redis implementation behind the same interface.
pub struct RateLimiter { inner: Mutex<HashMap<String, (Instant, u32)>>, limit: u32, window: Duration }
impl RateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self { Self { inner: Mutex::new(HashMap::new()), limit, window } }
    pub fn check(&self, key: &str) -> bool {
        let mut m = self.inner.lock().unwrap();
        let now = Instant::now();
        let e = m.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(e.0) > self.window { *e = (now, 0); }
        e.1 += 1;
        e.1 <= self.limit
    }
}

/// Allowed upload types, validated by magic bytes (not the client-sent MIME type).
pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"%PDF-") { return Some("application/pdf"); }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { return Some("image/png"); }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) { return Some("image/jpeg"); }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") { return Some("image/gif"); }
    if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" { return Some("image/webp"); }
    if bytes.starts_with(b"PK\x03\x04") { return Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document"); }
    None
}

/// Malware scan provider interface. `ClamAvScanner` talks to clamd (docker-compose
/// service). `BasicScanner` is the local fallback and only blocks the EICAR test
/// string and embedded JavaScript in PDFs — it is NOT a substitute for an AV engine.
pub fn basic_scan(bytes: &[u8]) -> Result<(), String> {
    let eicar = b"X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-ANTIVIRUS-TEST-FILE!";
    if bytes.windows(eicar.len()).any(|w| w == eicar) { return Err("malware signature detected (EICAR)".into()); }
    if bytes.starts_with(b"%PDF-") && (bytes.windows(11).any(|w| w == b"/JavaScript") || bytes.windows(7).any(|w| w == b"/Launch")) {
        return Err("PDF contains active content (JavaScript/Launch) and was rejected".into());
    }
    Ok(())
}

/// ClamAV provider: streams the file to clamd (`INSTREAM`, TCP). Configured with
/// CLAMAV_ADDR=host:3310. Returns Err(reason) when infected, and Err when clamd is
/// unreachable *and* CLAMAV_REQUIRED=true (fail closed); otherwise falls back to `basic_scan`.
pub async fn clamd_scan(addr: &str, bytes: &[u8]) -> Result<Option<String>, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let fut = async {
        let mut s = tokio::net::TcpStream::connect(addr).await.map_err(|e| format!("clamd unreachable: {e}"))?;
        s.write_all(b"zINSTREAM\0").await.map_err(|e| e.to_string())?;
        for chunk in bytes.chunks(64 * 1024) {
            s.write_all(&(chunk.len() as u32).to_be_bytes()).await.map_err(|e| e.to_string())?;
            s.write_all(chunk).await.map_err(|e| e.to_string())?;
        }
        s.write_all(&0u32.to_be_bytes()).await.map_err(|e| e.to_string())?;
        let mut out = Vec::new(); s.read_to_end(&mut out).await.map_err(|e| e.to_string())?;
        Ok::<String, String>(String::from_utf8_lossy(&out).trim_end_matches('\0').trim().to_string())
    };
    let reply = tokio::time::timeout(std::time::Duration::from_secs(30), fut).await.map_err(|_| "clamd timeout".to_string())??;
    parse_clamd_reply(&reply)
}

/// `stream: OK` → Ok(None); `stream: Eicar-Signature FOUND` → Ok(Some(name)); anything else → Err.
pub fn parse_clamd_reply(reply: &str) -> Result<Option<String>, String> {
    let r = reply.trim();
    if r.ends_with(" OK") || r == "stream: OK" { return Ok(None); }
    if let Some(x) = r.strip_suffix(" FOUND") { return Ok(Some(x.trim_start_matches("stream:").trim().to_string())); }
    Err(format!("clamd error: {r}"))
}

/// Upload scanning entry point used by every upload path.
pub async fn scan_upload(bytes: &[u8]) -> Result<&'static str, String> {
    basic_scan(bytes)?;
    if let Some(addr) = std::env::var("CLAMAV_ADDR").ok().filter(|s| !s.is_empty()) {
        match clamd_scan(&addr, bytes).await {
            Ok(None) => return Ok("clamav"),
            Ok(Some(sig)) => return Err(format!("malware detected by ClamAV: {sig}")),
            Err(e) => {
                tracing::warn!(error=%e, "clamav scan failed");
                if std::env::var("CLAMAV_REQUIRED").map(|v| v == "true").unwrap_or(false) { return Err("virus scanner unavailable; upload rejected".into()); }
            }
        }
    }
    Ok("basic")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn password_roundtrip() { let h = hash_password("correct horse battery").unwrap(); assert!(verify_password("correct horse battery", &h)); assert!(!verify_password("wrong", &h)); }
    #[test] fn password_policy() { assert!(validate_password("short").is_err()); assert!(validate_password("password1234").is_err()); assert!(validate_password("a-long-passphrase").is_ok()); }
    #[test] fn hmac_verify() { let s = hmac_sha256_hex(b"k", b"body"); assert!(verify_hmac(b"k", b"body", &s)); assert!(!verify_hmac(b"k", b"body2", &s)); assert!(!verify_hmac(b"k", b"body", "zz")); }
    #[test] fn private_ips() {
        for ip in ["127.0.0.1", "10.0.0.1", "192.168.1.1", "172.16.0.1", "169.254.169.254", "::1", "100.64.0.1"] { assert!(is_private_ip(ip.parse().unwrap()), "{ip}"); }
        for ip in ["8.8.8.8", "1.1.1.1"] { assert!(!is_private_ip(ip.parse().unwrap())); }
    }
    #[tokio::test] async fn ssrf_rejects() {
        assert!(check_outbound_url("http://example.com", false).await.is_err());
        assert!(check_outbound_url("https://127.0.0.1/x", false).await.is_err());
        assert!(check_outbound_url("https://user:pw@example.com", false).await.is_err());
        assert!(check_outbound_url("ftp://x", false).await.is_err());
        assert!(check_outbound_url("https://169.254.169.254/latest", false).await.is_err());
    }
    fn mkzip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (n, d) in entries { w.start_file(*n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap(); w.write_all(d).unwrap(); }
        w.finish().unwrap().into_inner()
    }
    #[test] fn zip_bomb_ratio_rejected() {
        let z = mkzip(&[("word/document.xml", vec![b'a'; 30 * 1024 * 1024])]);
        assert!(z.len() < 200_000, "test bomb should compress well");
        let mut a = zip::ZipArchive::new(std::io::Cursor::new(z)).unwrap();
        assert!(check_zip_archive(&mut a, &ZipLimits::DOCX).unwrap_err().contains("ratio"));
    }
    #[test] fn zip_limits() {
        let many: Vec<(String, Vec<u8>)> = (0..2001).map(|i| (format!("f{i}"), vec![1u8])).collect();
        let refs: Vec<(&str, Vec<u8>)> = many.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
        let mut a = zip::ZipArchive::new(std::io::Cursor::new(mkzip(&refs))).unwrap();
        assert!(check_zip_archive(&mut a, &ZipLimits::DOCX).unwrap_err().contains("too many"));
        let mut a = zip::ZipArchive::new(std::io::Cursor::new(mkzip(&[("../../etc/x", vec![1])]))).unwrap();
        assert!(check_zip_archive(&mut a, &ZipLimits::DOCX).unwrap_err().contains("unsafe path"));
        let mut a = zip::ZipArchive::new(std::io::Cursor::new(mkzip(&[("word/document.xml", b"<w:document/>".to_vec())]))).unwrap();
        assert!(check_zip_archive(&mut a, &ZipLimits::DOCX).is_ok());
        assert!(read_zip_entry_limited(&mut a, "word/document.xml", 5).unwrap_err().contains("size limit"), "actual inflated bytes are capped");
        assert_eq!(read_zip_entry_limited(&mut a, "word/document.xml", 100).unwrap(), b"<w:document/>");
    }
    #[test] fn sniff() { assert_eq!(sniff_mime(b"%PDF-1.7"), Some("application/pdf")); assert_eq!(sniff_mime(b"MZ\x90"), None); }
    #[test] fn scan() { assert!(basic_scan(b"%PDF-1.4 /JavaScript (x)").is_err()); assert!(basic_scan(b"%PDF-1.4 hello").is_ok()); }
    #[test] fn clamd_replies() {
        assert_eq!(parse_clamd_reply("stream: OK"), Ok(None));
        assert_eq!(parse_clamd_reply("stream: Win.Test.EICAR_HDB-1 FOUND"), Ok(Some("Win.Test.EICAR_HDB-1".into())));
        assert!(parse_clamd_reply("INSTREAM size limit exceeded. ERROR").is_err());
    }
    #[tokio::test] async fn clamd_fake_server() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let addr = l.local_addr().unwrap().to_string();
        tokio::spawn(async move { for _ in 0..2 { let (mut s, _) = l.accept().await.unwrap(); let mut buf = vec![0u8; 4096]; let mut all = Vec::new();
            loop { let n = s.read(&mut buf).await.unwrap(); if n == 0 { break; } all.extend_from_slice(&buf[..n]); if all.ends_with(&[0,0,0,0]) { break; } }
            let infected = all.windows(5).any(|w| w == b"EICAR"); s.write_all(if infected { b"stream: Eicar-Test-Signature FOUND\0" } else { b"stream: OK\0" }).await.unwrap(); } });
        assert_eq!(clamd_scan(&addr, b"hello").await, Ok(None));
        assert_eq!(clamd_scan(&addr, b"xxEICARxx").await, Ok(Some("Eicar-Test-Signature".into())));
    }
    #[tokio::test] async fn clamd_live_if_configured() {
        let Ok(addr) = std::env::var("CLAMAV_TEST_ADDR") else { return };
        let eicar = [b"X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR".as_slice(), b"-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*"].concat();
        assert!(matches!(clamd_scan(&addr, &eicar).await, Ok(Some(_))));
        assert_eq!(clamd_scan(&addr, b"%PDF-1.7 clean").await, Ok(None));
    }
    #[test] fn rate_limit() { let r = RateLimiter::new(2, Duration::from_secs(60)); assert!(r.check("a")); assert!(r.check("a")); assert!(!r.check("a")); assert!(r.check("b")); }
    #[test] fn token_len() { assert_eq!(random_token(40).len(), 40); assert_ne!(random_token(20), random_token(20)); }
    #[test] fn totp() { let t = new_totp("JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP", "a@b.c").unwrap(); let c = t.generate_current().unwrap(); assert!(t.check_current(&c).unwrap()); }
}
