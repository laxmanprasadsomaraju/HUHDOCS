//! Outbound HTTP policy (SSRF / DNS-rebinding defence).
//!
//! Every request to a URL that a tenant, an admin or a third party can influence
//! (webhook endpoints, Slack/Teams/Zapier/Make webhook URLs, OIDC issuer + discovered
//! token/JWKS endpoints, self-hosted AI endpoints, workflow `send_webhook`) must go through
//! [`guarded_client`]. It:
//!
//! 1. parses the URL with the WHATWG parser (so `http://2130706433/`, `http://0x7f.1/`
//!    and `http://[::ffff:127.0.0.1]/` normalise to the IPs they really are),
//! 2. allows `https` only (plain `http` only when private destinations are allowed in dev),
//! 3. rejects embedded credentials,
//! 4. resolves the host **once**, rejects the URL if *any* resolved address is private,
//!    loopback, link-local, CGNAT, multicast, reserved, documentation, metadata, IPv4-mapped
//!    or NAT64-embedded private, and
//! 5. builds a client **pinned** to the vetted addresses (`resolve_to_addrs`), with redirects
//!    disabled, no ambient proxy and bounded timeouts — so a second DNS answer (rebinding)
//!    can never be used for the connection.
//!
//! Exceptions are explicit: `OUTBOUND_ALLOW_HOSTS` (comma-separated `host` or `host:port`)
//! lets an operator reach a self-hosted endpoint on a private network, and the provider
//! contract mock (`MOCK_PROVIDERS`) base URL is allowed because the operator configured it.
//! Production preflight refuses `ALLOW_PRIVATE_WEBHOOKS=true` and `MOCK_PROVIDERS`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

/// Hard cap on outbound response bodies we read into memory.
pub const MAX_RESPONSE_BYTES: usize = 5 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Policy {
    /// Dev only: allow http and private destinations (production preflight refuses it).
    pub allow_private: bool,
    /// Operator allow-list of `host` / `host:port` that may resolve to private addresses.
    pub allow_hosts: Vec<String>,
}

impl Policy {
    pub fn from_env(allow_private: bool) -> Self {
        let allow_hosts = std::env::var("OUTBOUND_ALLOW_HOSTS").unwrap_or_default().split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
        Policy { allow_private, allow_hosts }
    }
    fn host_allowed(&self, host: &str, port: u16) -> bool {
        let h = host.to_lowercase();
        self.allow_hosts.iter().any(|a| *a == h || *a == format!("{h}:{port}"))
    }
}

/// Is this address unsafe as an outbound destination?
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => blocked_v4(v4),
        IpAddr::V6(v6) => blocked_v6(v6),
    }
}

fn blocked_v4(v4: Ipv4Addr) -> bool {
    let o = v4.octets();
    v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_broadcast() || v4.is_multicast() || v4.is_documentation()
        || o[0] == 0                                   // 0.0.0.0/8 "this network"
        || (o[0] == 100 && (o[1] & 0xC0) == 64)        // 100.64.0.0/10 CGNAT
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)     // 192.0.0.0/24 IETF protocol assignments
        || (o[0] == 198 && (o[1] & 0xFE) == 18)        // 198.18.0.0/15 benchmarking
        || o[0] >= 240                                 // 240.0.0.0/4 reserved
}

fn blocked_v6(v6: Ipv6Addr) -> bool {
    let s = v6.segments();
    if let Some(v4) = v6.to_ipv4_mapped() { return blocked_v4(v4); }        // ::ffff:a.b.c.d
    if s[0..6] == [0, 0, 0, 0, 0, 0] && !(s[6] == 0 && s[7] <= 1) {        // deprecated ::a.b.c.d
        return blocked_v4(Ipv4Addr::new((s[6] >> 8) as u8, s[6] as u8, (s[7] >> 8) as u8, s[7] as u8));
    }
    if s[0] == 0x64 && s[1] == 0xff9b {                                      // NAT64 64:ff9b::/96 (and /48 local use)
        return blocked_v4(Ipv4Addr::new((s[6] >> 8) as u8, s[6] as u8, (s[7] >> 8) as u8, s[7] as u8)) || s[1..6] != [0xff9b, 0, 0, 0, 0];
    }
    if s[0] == 0x2002 {                                                      // 6to4 embeds an IPv4
        return blocked_v4(Ipv4Addr::new((s[1] >> 8) as u8, s[1] as u8, (s[2] >> 8) as u8, s[2] as u8));
    }
    v6.is_loopback() || v6.is_unspecified() || v6.is_multicast()
        || (s[0] & 0xfe00) == 0xfc00                                         // fc00::/7 unique local
        || (s[0] & 0xffc0) == 0xfe80                                         // fe80::/10 link local
        || (s[0] & 0xffc0) == 0xfec0                                         // fec0::/10 site local (deprecated)
        || (s[0] == 0x2001 && s[1] == 0x0db8)                                // documentation
        || (s[0] == 0x2001 && s[1] < 0x0200)                                 // 2001::/23 IETF special (Teredo, ORCHIDv2…)
        || (s[0] == 0x0100 && s[1..4] == [0, 0, 0])                          // 100::/64 discard
}

/// A URL that passed the policy, with the addresses the connection is pinned to.
#[derive(Debug, Clone)]
pub struct Vetted { pub url: url::Url, pub host: String, pub addrs: Vec<SocketAddr> }

/// Validate `raw` and resolve it with `resolve` (injectable for tests). Resolves exactly once.
pub async fn vet_with<R, Fut>(raw: &str, policy: &Policy, resolve: R) -> Result<Vetted, String>
where R: FnOnce(String, u16) -> Fut, Fut: std::future::Future<Output = std::io::Result<Vec<SocketAddr>>> {
    let url = url::Url::parse(raw.trim()).map_err(|_| "invalid URL".to_string())?;
    let mock = crate::connectors::mock_base().and_then(|m| url::Url::parse(&m).ok());
    let is_mock = mock.as_ref().is_some_and(|m| m.host_str() == url.host_str() && m.port_or_known_default() == url.port_or_known_default());
    match url.scheme() {
        "https" => {}
        "http" if policy.allow_private || is_mock => {}
        "http" => return Err("only https URLs are allowed".into()),
        _ => return Err("invalid URL scheme".into()),
    }
    if !url.username().is_empty() || url.password().is_some() { return Err("credentials in URL are not allowed".into()); }
    let host = match url.host() { Some(h) => h.to_string(), None => return Err("missing host".into()) };
    let port = url.port_or_known_default().ok_or("missing port")?;
    let bare = host.trim_matches(|c| c == '[' || c == ']').to_string();
    let exempt = policy.allow_private || is_mock || policy.host_allowed(&bare, port);
    let addrs: Vec<SocketAddr> = match bare.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => {
            let lh = bare.to_lowercase();
            if (lh == "localhost" || lh.ends_with(".localhost") || lh.ends_with(".internal") || lh.ends_with(".local")) && !exempt {
                return Err("destination is a local hostname".into());
            }
            resolve(bare.clone(), port).await.map_err(|_| "host does not resolve".to_string())?
        }
    };
    if addrs.is_empty() { return Err("host does not resolve".into()); }
    if !exempt && addrs.iter().any(|a| is_blocked_ip(a.ip())) { return Err("destination resolves to a private or reserved address".into()); }
    Ok(Vetted { url, host: bare, addrs })
}

async fn system_resolve(host: String, port: u16) -> std::io::Result<Vec<SocketAddr>> {
    Ok(tokio::net::lookup_host((host.as_str(), port)).await?.collect())
}

pub async fn vet(raw: &str, policy: &Policy) -> Result<Vetted, String> { vet_with(raw, policy, system_resolve).await }

/// A client whose connections can only go to the vetted addresses.
pub fn pinned_client(v: &Vetted, timeout: Duration) -> Result<reqwest::Client, String> {
    let mut b = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(timeout)
        .user_agent("WigmoreDoc/1.0 (+outbound)");
    if v.host.parse::<IpAddr>().is_err() { b = b.resolve_to_addrs(&v.host, &v.addrs); }
    b.build().map_err(|e| format!("client: {e}"))
}

/// Validate + resolve once + pin. Use the returned client for exactly this URL.
pub async fn guarded_client(raw: &str, policy: &Policy) -> Result<reqwest::Client, String> {
    let v = vet(raw, policy).await?;
    pinned_client(&v, Duration::from_secs(20))
}

/// Read a response body with a size cap (Content-Length is not trusted).
pub async fn read_limited(mut r: reqwest::Response, max: usize) -> Result<Vec<u8>, String> {
    if r.content_length().is_some_and(|n| n as usize > max) { return Err(format!("response larger than {max} bytes")); }
    let mut out = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(|e| format!("read: {e}"))? {
        if out.len() + chunk.len() > max { return Err(format!("response larger than {max} bytes")); }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

    fn deny() -> Policy { Policy::default() }

    #[test]
    fn blocks_special_ranges() {
        for ip in ["127.0.0.1", "10.1.2.3", "172.16.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1", "0.1.2.3", "198.18.0.1", "240.0.0.1",
                   "255.255.255.255", "224.0.0.1", "192.0.0.170", "203.0.113.5", "::1", "::", "fd00::1", "fe80::1", "fec0::1", "::ffff:127.0.0.1",
                   "::ffff:169.254.169.254", "64:ff9b::a9fe:a9fe", "2002:7f00:1::", "2001:db8::1", "ff02::1", "::127.0.0.1"] {
            assert!(is_blocked_ip(ip.parse().unwrap()), "{ip} should be blocked");
        }
        for ip in ["8.8.8.8", "1.1.1.1", "151.101.1.69", "2606:4700:4700::1111", "64:ff9b::808:808", "2002:808:808::"] {
            assert!(!is_blocked_ip(ip.parse().unwrap()), "{ip} should be allowed");
        }
    }

    #[tokio::test]
    async fn rejects_obfuscated_literals_and_credentials() {
        for u in ["https://2130706433/", "https://0x7f.0.0.1/", "https://0177.0.0.1/", "https://[::ffff:7f00:1]/", "https://127.1/", "https://[::1]:8443/x",
                  "https://169.254.169.254/latest/meta-data/", "https://localhost/", "https://metadata.google.internal/"] {
            assert!(vet(u, &deny()).await.is_err(), "{u} should be rejected");
        }
        assert_eq!(vet("https://user:pw@example.com/", &deny()).await.unwrap_err(), "credentials in URL are not allowed");
        assert_eq!(vet("http://example.com/", &deny()).await.unwrap_err(), "only https URLs are allowed");
        assert_eq!(vet("file:///etc/passwd", &deny()).await.unwrap_err(), "invalid URL scheme");
        assert_eq!(vet("gopher://x/", &deny()).await.unwrap_err(), "invalid URL scheme");
    }

    #[tokio::test]
    async fn any_private_answer_rejects() {
        let r = |_h: String, p: u16| async move { Ok(vec![SocketAddr::new("93.184.215.14".parse().unwrap(), p), SocketAddr::new("10.0.0.5".parse().unwrap(), p)]) };
        assert!(vet_with("https://mixed.example/", &deny(), r).await.is_err());
    }

    #[tokio::test]
    async fn allow_list_is_exact() {
        let p = Policy { allow_private: false, allow_hosts: vec!["llm.corp:8090".into()] };
        let r = |_h: String, p: u16| async move { Ok(vec![SocketAddr::new("10.0.0.9".parse().unwrap(), p)]) };
        assert!(vet_with("https://llm.corp:8090/v1", &p, r).await.is_ok());
        let r2 = |_h: String, p: u16| async move { Ok(vec![SocketAddr::new("10.0.0.9".parse().unwrap(), p)]) };
        assert!(vet_with("https://llm.corp:9000/v1", &p, r2).await.is_err(), "other port not allowed");
    }

    /// DNS rebinding: the resolver answers public first and private afterwards. The vetted
    /// address is pinned into the client, so the resolver is consulted exactly once and the
    /// connection goes to the pinned address — never to a second (rebound) answer.
    #[tokio::test]
    async fn dns_rebinding_cannot_switch_destination() {
        // local server standing in for the "public" address; the test policy permits loopback
        // only so we can observe where the connection actually lands.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut b = [0u8; 1024]; let _ = s.read(&mut b).await;
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 6\r\nconnection: close\r\n\r\npinned").await;
                });
            }
        });
        let calls = Arc::new(AtomicUsize::new(0));
        let c2 = calls.clone();
        let rebinding = move |_h: String, p: u16| { let n = c2.fetch_add(1, Ordering::SeqCst); async move {
            // first answer = the address we vetted; any later answer would be "evil"
            let ip: IpAddr = if n == 0 { "127.0.0.1".parse().unwrap() } else { "10.66.66.66".parse().unwrap() };
            Ok(vec![SocketAddr::new(ip, p)])
        } };
        let policy = Policy { allow_private: true, allow_hosts: vec![] };
        let v = vet_with(&format!("http://rebind.attacker.test:{port}/hook"), &policy, rebinding).await.unwrap();
        let client = pinned_client(&v, Duration::from_secs(5)).unwrap();
        for _ in 0..3 {
            let body = client.get(v.url.clone()).send().await.unwrap().text().await.unwrap();
            assert_eq!(body, "pinned");
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1, "resolver must be consulted exactly once");
    }

    /// Without the allow flag the same rebinding host is refused because its (first) answer is
    /// private; with a public first answer and a private second answer, the private one is
    /// never used because the client is pinned (asserted above).
    #[tokio::test]
    async fn rebinding_host_with_private_answer_is_refused() {
        let r = |_h: String, p: u16| async move { Ok(vec![SocketAddr::new("127.0.0.1".parse().unwrap(), p)]) };
        assert!(vet_with("https://rebind.attacker.test/", &deny(), r).await.is_err());
    }

    #[tokio::test]
    async fn redirects_are_not_followed() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut b = [0u8; 1024]; let _ = s.read(&mut b).await;
            let _ = s.write_all(b"HTTP/1.1 302 Found\r\nlocation: http://169.254.169.254/latest/meta-data/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").await;
        });
        let policy = Policy { allow_private: true, allow_hosts: vec![] };
        let v = vet(&format!("http://127.0.0.1:{port}/"), &policy).await.unwrap();
        let r = pinned_client(&v, Duration::from_secs(5)).unwrap().get(v.url.clone()).send().await.unwrap();
        assert_eq!(r.status().as_u16(), 302, "redirect must be returned, not followed");
    }

    #[tokio::test]
    async fn body_cap_enforced() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut b = [0u8; 1024]; let _ = s.read(&mut b).await;
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n").await;
            let chunk = vec![b'a'; 4096];
            for _ in 0..64 { let _ = s.write_all(format!("{:x}\r\n", chunk.len()).as_bytes()).await; let _ = s.write_all(&chunk).await; let _ = s.write_all(b"\r\n").await; }
            let _ = s.write_all(b"0\r\n\r\n").await;
        });
        let policy = Policy { allow_private: true, allow_hosts: vec![] };
        let v = vet(&format!("http://127.0.0.1:{port}/"), &policy).await.unwrap();
        let r = pinned_client(&v, Duration::from_secs(5)).unwrap().get(v.url.clone()).send().await.unwrap();
        assert!(read_limited(r, 64 * 1024).await.is_err());
    }
}
