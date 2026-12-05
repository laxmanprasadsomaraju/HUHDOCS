//! Object storage provider. `Local` writes under STORAGE_DIR; `S3` speaks the S3 REST API
//! (MinIO, Cloudflare R2, AWS S3) using AWS Signature Version 4 built from the reviewed
//! `sha2`/`hmac` crates — no custom cryptographic primitives.
//!
//! Selected by env: S3_ENDPOINT + S3_BUCKET + S3_ACCESS_KEY + S3_SECRET_KEY (+ S3_REGION,
//! default "auto" for R2 / "us-east-1" works for MinIO). Path-style addressing.
use anyhow::{bail, Context, Result};
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug)]
pub struct S3Config { pub endpoint: String, pub bucket: String, pub access_key: String, pub secret_key: String, pub region: String }

#[derive(Clone, Debug)]
pub enum Storage { Local(String), S3(S3Config) }

impl Storage {
    pub fn from_env(storage_dir: &str) -> Self {
        let v = |k: &str| std::env::var(k).ok().filter(|s| !s.is_empty());
        match (v("S3_ENDPOINT"), v("S3_BUCKET"), v("S3_ACCESS_KEY"), v("S3_SECRET_KEY")) {
            (Some(endpoint), Some(bucket), Some(access_key), Some(secret_key)) => Storage::S3(S3Config {
                endpoint: endpoint.trim_end_matches('/').to_string(), bucket, access_key, secret_key, region: v("S3_REGION").unwrap_or_else(|| "us-east-1".into()) }),
            _ => Storage::Local(storage_dir.to_string()),
        }
    }
    pub fn kind(&self) -> &'static str { match self { Storage::Local(_) => "local", Storage::S3(_) => "s3" } }

    pub async fn put(&self, key: &str, bytes: &[u8], mime: &str) -> Result<()> {
        check_key(key)?;
        match self {
            Storage::Local(dir) => { let p = std::path::Path::new(dir).join(key); tokio::fs::create_dir_all(p.parent().unwrap()).await?; tokio::fs::write(&p, bytes).await?; Ok(()) }
            Storage::S3(c) => { let r = s3_request(c, "PUT", key, bytes, Some(mime)).await?; if !r.status().is_success() { bail!("s3 put {} → {}", key, r.status()); } Ok(()) }
        }
    }
    pub async fn get(&self, key: &str) -> Result<Vec<u8>> {
        check_key(key)?;
        match self {
            Storage::Local(dir) => Ok(tokio::fs::read(std::path::Path::new(dir).join(key)).await?),
            Storage::S3(c) => { let r = s3_request(c, "GET", key, b"", None).await?; if !r.status().is_success() { bail!("s3 get {} → {}", key, r.status()); } Ok(r.bytes().await?.to_vec()) }
        }
    }
    pub async fn delete(&self, key: &str) -> Result<()> {
        check_key(key)?;
        match self {
            Storage::Local(dir) => { let _ = tokio::fs::remove_file(std::path::Path::new(dir).join(key)).await; Ok(()) }
            Storage::S3(c) => { let r = s3_request(c, "DELETE", key, b"", None).await?; if !r.status().is_success() && r.status().as_u16() != 404 { bail!("s3 delete → {}", r.status()); } Ok(()) }
        }
    }
    /// Startup / health probe: creates the bucket if missing (MinIO dev), verifies access.
    pub async fn ensure_ready(&self) -> Result<()> {
        match self {
            Storage::Local(dir) => { tokio::fs::create_dir_all(dir).await?; Ok(()) }
            Storage::S3(c) => {
                let head = s3_request(c, "HEAD", "", b"", None).await.context("s3 unreachable")?;
                if head.status().as_u16() == 404 { let r = s3_request(c, "PUT", "", b"", None).await?; if !r.status().is_success() { bail!("create bucket → {}", r.status()); } }
                else if !head.status().is_success() { bail!("s3 bucket check → {}", head.status()); }
                Ok(())
            }
        }
    }
}

fn check_key(key: &str) -> Result<()> {
    if key.contains("..") || key.starts_with('/') || key.contains('\\') { bail!("invalid storage key"); }
    Ok(())
}

fn sha_hex(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }
fn hmac(k: &[u8], m: &[u8]) -> Vec<u8> { let mut h = <Hmac<Sha256>>::new_from_slice(k).expect("hmac key"); h.update(m); h.finalize().into_bytes().to_vec() }
fn uri_encode_path(p: &str) -> String { p.split('/').map(|s| urlencoding::encode(s).into_owned()).collect::<Vec<_>>().join("/") }

/// Builds the SigV4 Authorization header. Exposed for the AWS documented test vector.
pub fn sigv4(method: &str, host: &str, canonical_uri: &str, query: &str, payload_hash: &str, amz_date: &str, region: &str, service: &str, access: &str, secret: &str) -> String {
    let date = &amz_date[..8];
    let canonical_headers = format!("host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n");
    let signed = "host;x-amz-content-sha256;x-amz-date";
    let creq = format!("{method}\n{canonical_uri}\n{query}\n{canonical_headers}\n{signed}\n{payload_hash}");
    let scope = format!("{date}/{region}/{service}/aws4_request");
    let sts = format!("AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}", sha_hex(creq.as_bytes()));
    let k = hmac(&hmac(&hmac(&hmac(format!("AWS4{secret}").as_bytes(), date.as_bytes()), region.as_bytes()), service.as_bytes()), b"aws4_request");
    let sig = hex::encode(hmac(&k, sts.as_bytes()));
    format!("AWS4-HMAC-SHA256 Credential={access}/{scope}, SignedHeaders={signed}, Signature={sig}")
}

async fn s3_request(c: &S3Config, method: &str, key: &str, body: &[u8], mime: Option<&str>) -> Result<reqwest::Response> {
    let url = reqwest::Url::parse(&c.endpoint)?;
    let host = match url.port() { Some(p) => format!("{}:{p}", url.host_str().unwrap_or("")), None => url.host_str().unwrap_or("").to_string() };
    let path = if key.is_empty() { format!("/{}", c.bucket) } else { format!("/{}/{}", c.bucket, key) };
    let canonical_uri = uri_encode_path(&path);
    let amz_date = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let ph = sha_hex(body);
    let auth = sigv4(method, &host, &canonical_uri, "", &ph, &amz_date, &c.region, "s3", &c.access_key, &c.secret_key);
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(60)).build()?;
    let mut rb = client.request(reqwest::Method::from_bytes(method.as_bytes())?, format!("{}{}", c.endpoint, canonical_uri))
        .header("x-amz-date", &amz_date).header("x-amz-content-sha256", &ph).header("authorization", auth);
    if let Some(m) = mime { rb = rb.header("content-type", m); }
    if !body.is_empty() || method == "PUT" { rb = rb.body(body.to_vec()); }
    Ok(rb.send().await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    // Signing-key derivation example from the AWS SigV4 documentation ("Examples of how to
    // derive a signing key"): secret wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY, 20120215, us-east-1, iam.
    #[test] fn signing_key_matches_aws_example() {
        let k = hmac(&hmac(&hmac(&hmac(b"AWS4wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY", b"20120215"), b"us-east-1"), b"iam"), b"aws4_request");
        assert_eq!(hex::encode(k), "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d");
    }
    #[test] fn header_shape() {
        let h = sigv4("GET", "localhost:9000", "/b/k", "", &sha_hex(b""), "20261203T120000Z", "us-east-1", "s3", "AK", "SK");
        assert!(h.starts_with("AWS4-HMAC-SHA256 Credential=AK/20261203/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature="));
        assert_eq!(h.rsplit('=').next().unwrap().len(), 64);
    }
    #[test] fn rejects_traversal() { assert!(check_key("../etc/passwd").is_err()); assert!(check_key("/abs").is_err()); assert!(check_key("org/123").is_ok()); }
    #[test] fn path_encoding() { assert_eq!(uri_encode_path("/b/a b/ü"), "/b/a%20b/%C3%BC"); }
    #[tokio::test] async fn local_roundtrip() {
        let d = std::env::temp_dir().join(format!("wst-{}", uuid::Uuid::new_v4()));
        let s = Storage::Local(d.to_string_lossy().into()); s.ensure_ready().await.unwrap();
        s.put("o/1", b"hello", "text/plain").await.unwrap(); assert_eq!(s.get("o/1").await.unwrap(), b"hello");
        s.delete("o/1").await.unwrap(); assert!(s.get("o/1").await.is_err());
    }
    /// Live MinIO check, only when S3_TEST_ENDPOINT is set (docker compose --profile s3).
    #[tokio::test] async fn s3_live_roundtrip_if_configured() {
        let Ok(ep) = std::env::var("S3_TEST_ENDPOINT") else { return };
        let s = Storage::S3(S3Config { endpoint: ep, bucket: "wigmore-test".into(), access_key: std::env::var("S3_TEST_ACCESS_KEY").unwrap_or("wigmore".into()), secret_key: std::env::var("S3_TEST_SECRET_KEY").unwrap_or("wigmore-dev-secret".into()), region: "us-east-1".into() });
        s.ensure_ready().await.unwrap();
        let k = format!("t/{}", uuid::Uuid::new_v4());
        s.put(&k, b"%PDF-1.7 x", "application/pdf").await.unwrap();
        assert_eq!(s.get(&k).await.unwrap(), b"%PDF-1.7 x");
        s.delete(&k).await.unwrap();
        assert!(s.get(&k).await.is_err());
    }
}
