//! Workspaces (filter + bulk move + create), catalogue CSV export.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::json;

#[tokio::test]
async fn workspaces_and_catalogue_csv() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (s, w) = t.post("/api/v1/workspaces", &o, json!({"name": "Sales EMEA"})).await; assert!(s.is_success(), "{w}"); let ws = w["id"].as_str().unwrap().to_string();
    let a = t.doc(&o).await; let b = t.doc(&o).await;
    let (_, c) = t.post("/api/v1/documents", &o, json!({"title": "Born in workspace", "workspace_id": ws})).await;
    let (_, r) = t.post("/api/v1/documents/bulk", &o, json!({"ids": [a], "action": "workspace", "workspace_id": ws})).await; assert_eq!(r["affected"], 1);
    let (_, l) = t.get(&format!("/api/v1/documents?workspace_id={ws}"), &o).await;
    let ids: Vec<&str> = l["items"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
    assert!(ids.contains(&a.as_str()) && ids.contains(&c["id"].as_str().unwrap()) && !ids.contains(&b.as_str()), "{ids:?}");
    let (o2, _, _) = t.org().await;
    let (s, _) = t.post("/api/v1/documents/bulk", &o2, json!({"ids": [b], "action": "workspace", "workspace_id": ws})).await; assert_eq!(s, StatusCode::NOT_FOUND, "foreign workspace");
    t.product(&o, "=EVIL", "one_time", "10.00", "2.00").await; t.product(&o, "SEAT", "recurring", "49.00", "10.00").await;
    let (s, body, h) = t.raw(Request::builder().uri("/api/v1/products/export.csv").header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert!(h["content-type"].to_str().unwrap().starts_with("text/csv"));
    let csv = String::from_utf8(body).unwrap(); assert!(csv.starts_with("sku,name,description,category,charge_type"));
    assert!(csv.contains("'=EVIL"), "formula injection neutralised: {csv}"); assert!(csv.contains("SEAT,"));
}
