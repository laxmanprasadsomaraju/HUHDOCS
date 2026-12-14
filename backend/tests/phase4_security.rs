//! Phase 4 security regressions through the real HTTP routes.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::json;
use std::io::Write;

fn multipart(name: &str, bytes: &[u8]) -> (String, Vec<u8>) { let b = "XBOUNDARYX"; let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes(); body.extend_from_slice(bytes); body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes()); (format!("multipart/form-data; boundary={b}"), body) }

fn docx(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (n, d) in entries { w.start_file(*n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap(); w.write_all(d).unwrap(); }
    w.finish().unwrap().into_inner()
}

/// With the production policy (no private destinations), webhook endpoints pointing at
/// loopback, metadata, obfuscated loopback literals or plain http are refused by the API.
#[tokio::test]
async fn webhook_endpoints_refuse_internal_destinations() {
    let mut t = setup().await;
    t.st.cfg.allow_private_webhooks = false;
    t.app = wigmore_api::app(t.st.clone());
    let (o, _, _) = t.org().await;
    for url in ["https://127.0.0.1/hook", "https://169.254.169.254/latest/meta-data/", "https://2130706433/", "https://[::ffff:127.0.0.1]/", "https://localhost/x", "http://example.com/hook", "https://user:pw@example.com/"] {
        let (s, v) = t.post("/api/v1/webhook-endpoints", &o, json!({"url": url, "events": ["*"]})).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{url} → {v}");
    }
}

#[tokio::test]
async fn docx_decompression_bomb_is_rejected() {
    let t = setup().await;
    let (o, _, _) = t.org().await;
    let bomb = docx(&[("[Content_Types].xml", b"<Types/>".to_vec()), ("word/document.xml", vec![b' '; 60 * 1024 * 1024])]);
    assert!(bomb.len() < 1_000_000);
    let (ct, body) = multipart("bomb.docx", &bomb);
    let (s, b, _) = t.raw(Request::builder().method("POST").uri("/api/v1/documents/upload").header("authorization", format!("Bearer {o}")).header("content-type", ct).body(Body::from(body)).unwrap()).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{}", String::from_utf8_lossy(&b));
    let msg = String::from_utf8_lossy(&b);
    assert!(msg.contains("too large") || msg.contains("ratio") || msg.contains("limit"), "{msg}");
    // a normal small DOCX still imports
    let ok = docx(&[("[Content_Types].xml", b"<Types/>".to_vec()), ("word/document.xml", br#"<w:document><w:body><w:p><w:r><w:t>Hello</w:t></w:r></w:p></w:body></w:document>"#.to_vec())]);
    let (ct, body) = multipart("ok.docx", &ok);
    let (s, b, _) = t.raw(Request::builder().method("POST").uri("/api/v1/documents/upload").header("authorization", format!("Bearer {o}")).header("content-type", ct).body(Body::from(body)).unwrap()).await;
    assert_eq!(s, StatusCode::CREATED, "{}", String::from_utf8_lossy(&b));
}

/// MCP human mode: an agent (API key) can request but never grant approval; an approval is
/// single-use, bound to the exact payload, and isolated per organisation.
#[tokio::test]
async fn agent_approvals_need_a_person_and_bind_payload() {
    let t = setup().await;
    let (o, _, _) = t.org().await;
    let (_, k) = t.post("/api/v1/api-keys", &o, json!({"name": "agent"})).await;
    let key = k["key"].as_str().unwrap().to_string();
    let h1 = "a".repeat(64); let h2 = "b".repeat(64);
    let (s, r) = t.post("/api/v1/agent-approvals", &key, json!({"tool": "send_document", "summary": "Send 'Proposal' to client@x.ie", "payload_hash": h1})).await;
    assert_eq!(s, StatusCode::CREATED, "{r}");
    let id = r["id"].as_str().unwrap().to_string();
    // not yet approved → cannot be consumed
    let (s, _) = t.post(&format!("/api/v1/agent-approvals/{id}/consume"), &key, json!({"payload_hash": h1})).await; assert_eq!(s, StatusCode::CONFLICT);
    // the agent cannot approve itself
    let (s, _) = t.post(&format!("/api/v1/agent-approvals/{id}/decision"), &key, json!({"decision": "approved"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    // another organisation cannot see or decide it
    let (o2, _, _) = t.org().await;
    let (s, _) = t.get(&format!("/api/v1/agent-approvals/{id}"), &o2).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.post(&format!("/api/v1/agent-approvals/{id}/decision"), &o2, json!({"decision": "approved"})).await; assert_eq!(s, StatusCode::CONFLICT);
    // a person approves in the app
    let (s, _) = t.post(&format!("/api/v1/agent-approvals/{id}/decision"), &o, json!({"decision": "approved"})).await; assert_eq!(s, StatusCode::OK);
    // different arguments are refused; exact arguments succeed once
    let (s, v) = t.post(&format!("/api/v1/agent-approvals/{id}/consume"), &key, json!({"payload_hash": h2})).await; assert_eq!(s, StatusCode::CONFLICT); assert!(v["message"].as_str().unwrap().contains("differ"));
    let (s, _) = t.post(&format!("/api/v1/agent-approvals/{id}/consume"), &key, json!({"payload_hash": h1})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.post(&format!("/api/v1/agent-approvals/{id}/consume"), &key, json!({"payload_hash": h1})).await; assert_eq!(s, StatusCode::CONFLICT, "single use");
    // expired approvals cannot be decided
    let (_, r) = t.post("/api/v1/agent-approvals", &key, json!({"tool": "decide_quote", "summary": "Approve Q-1", "payload_hash": h2})).await;
    let id2 = r["id"].as_str().unwrap().to_string();
    sqlx::query("UPDATE agent_approvals SET expires_at = now() - interval '1 second' WHERE id=$1::uuid").bind(&id2).execute(&t.st.pool).await.unwrap();
    let (s, _) = t.post(&format!("/api/v1/agent-approvals/{id2}/decision"), &o, json!({"decision": "approved"})).await; assert_eq!(s, StatusCode::CONFLICT);
}
