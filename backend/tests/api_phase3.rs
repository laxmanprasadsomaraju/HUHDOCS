//! Phase 3: suggestions gate, anchored comments, version comparison / redline, negotiation history.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::json;

fn para(t: &str) -> serde_json::Value { json!({"type":"paragraph","content":[{"type":"text","text": t}]}) }

#[tokio::test]
async fn suggestions_block_sending_until_resolved() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (_, d) = t.post("/api/v1/documents", &o, json!({"title": "Negotiated MSA"})).await; let id = d["id"].as_str().unwrap();
    let content = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Fee "},{"type":"text","text":"120","marks":[{"type":"insertion","attrs":{"id":"c1","author":"Buyer","authorId":"x","at":""}}]},{"type":"text","text":"100","marks":[{"type":"deletion","attrs":{"id":"c2","author":"Buyer","authorId":"x","at":""}}]}]}, {"type":"signatureField","attrs":{"role":"Client"}}]});
    let (s, _) = t.put(&format!("/api/v1/documents/{id}"), &o, json!({"content": content})).await; assert_eq!(s, StatusCode::OK);
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients": [{"name": "Buyer", "email": format!("b-{}@x.dev", uniq())}]})).await;
    let (s, e) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT); assert!(e.to_string().contains("2 suggested change"), "{e}");
    // the PDF renders the redline marks
    let (_, h, _) = t.raw(Request::builder().uri(format!("/api/v1/documents/{id}/export.html")).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    let html = String::from_utf8_lossy(&h); assert!(html.contains("<ins class=\"tc-ins\"") && html.contains("<del class=\"tc-del\""));
    // resolve (accept insertion, accept deletion) → sendable
    let (s, _) = t.put(&format!("/api/v1/documents/{id}"), &o, json!({"content": {"type":"doc","content":[para("Fee 120"), {"type":"signatureField","attrs":{"role":"Client"}}]}})).await; assert_eq!(s, StatusCode::OK);
    let (s, e) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{e}");
}

#[tokio::test]
async fn compare_redline_and_negotiation_history() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (_, d) = t.post("/api/v1/documents", &o, json!({"title": "Redline me", "content": {"type":"doc","content":[para("Term: 12 months."), para("Fee is 100 EUR per month."), para("Governing law: Ireland.")]}})).await;
    let id = d["id"].as_str().unwrap();
    let (s, v) = t.put(&format!("/api/v1/documents/{id}"), &o, json!({"content": {"type":"doc","content":[para("Term: 24 months."), para("Fee is 100 EUR per month."), para("Governing law: Ireland."), para("Liability cap: 12 months of fees.")]}, "checkpoint": true})).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, c) = t.get(&format!("/api/v1/documents/{id}/compare?from=1"), &o).await; assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["stats"]["blocks_changed"], 1); assert_eq!(c["stats"]["blocks_added"], 1);
    let flat = c["doc"].to_string(); assert!(flat.contains("\"text\":\"12\"") && flat.contains("\"text\":\"24\""), "{flat}");
    let (s, pdf, hd) = t.raw(Request::builder().uri(format!("/api/v1/documents/{id}/redline.pdf?from=1")).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert!(pdf.starts_with(b"%PDF")); assert!(hd["content-disposition"].to_str().unwrap().contains("redline-v1"));
    for (action, text) in [("accepted", "24"), ("rejected", "12")] {
        let (s, _) = t.post(&format!("/api/v1/documents/{id}/negotiation"), &o, json!({"action": action, "change_id": "c1", "change_type": "insertion", "author": "Buyer", "text": text})).await; assert_eq!(s, StatusCode::CREATED);
    }
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/negotiation"), &o, json!({"action": "drop_table"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, n) = t.get(&format!("/api/v1/documents/{id}/negotiation"), &o).await;
    let acts: Vec<&str> = n["events"].as_array().unwrap().iter().map(|e| e["action"].as_str().unwrap()).collect();
    assert!(acts.contains(&"negotiation.accepted") && acts.contains(&"negotiation.rejected") && acts.contains(&"document.redline_exported"), "{acts:?}");
    assert!(n["versions"].as_array().unwrap().len() >= 1);
    // another tenant cannot compare
    let (other, _, _) = t.org().await; let (s, _) = t.get(&format!("/api/v1/documents/{id}/compare"), &other).await; assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn anchored_comments_keep_their_quote() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (_, d) = t.post("/api/v1/documents", &o, json!({"title": "Comments"})).await; let id = d["id"].as_str().unwrap();
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/comments"), &o, json!({"body": "Can we cap this?", "anchor": "a1b2c3", "anchor_text": "Liability is unlimited"})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, l) = t.get(&format!("/api/v1/documents/{id}/comments"), &o).await;
    let c = l.as_array().map(|a| a[0].clone()).unwrap_or_else(|| l["items"][0].clone());
    assert_eq!(c["anchor"], "a1b2c3"); assert_eq!(c["anchor_text"], "Liability is unlimited");
}
