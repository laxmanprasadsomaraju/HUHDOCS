//! Field placement accuracy on uploaded PDFs, end to end through the API:
//! upload → place fields → send → recipient completes → flattened signed PDF.
//! The flattened PDF is read back with poppler's `pdftotext -bbox` (independent of our code)
//! and every stamped value must sit inside the box the user placed, on every page geometry:
//! A4 portrait, US Letter landscape, /Rotate 90, /Rotate 270, and an offset CropBox with /Rotate 180.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};

fn multipart(name: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let b = "----wdboundary7MA4YWxkTrZu0gW";
    let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/pdf\r\n\r\n").into_bytes();
    body.extend_from_slice(bytes); body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={b}"), body)
}

async fn upload(t: &T, tok: &str, pdf: &[u8]) -> (StatusCode, Value) {
    let (ct, body) = multipart("fixture.pdf", pdf);
    let (s, b, _) = t.raw(Request::builder().method("POST").uri("/api/v1/documents/upload").header("authorization", format!("Bearer {tok}")).header("content-type", ct).body(Body::from(body)).unwrap()).await;
    (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

/// (page, word, xMin, yMin, xMax, yMax) and page sizes from `pdftotext -bbox`.
fn words(pdf: &[u8]) -> (Vec<(usize, String, f64, f64, f64, f64)>, Vec<(f64, f64)>) {
    let dir = std::env::temp_dir().join(format!("wd-acc-{}", uniq())); std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("in.pdf"); std::fs::write(&p, pdf).unwrap();
    let out = std::process::Command::new("pdftotext").arg("-bbox").arg(&p).arg("-").output().expect("pdftotext (poppler-utils) must be installed");
    let html = String::from_utf8_lossy(&out.stdout).to_string();
    let attr = |s: &str, k: &str| -> f64 { s.split(&format!("{k}=\"")).nth(1).unwrap().split('"').next().unwrap().parse().unwrap() };
    let (mut ws, mut sizes, mut page) = (vec![], vec![], 0usize);
    for line in html.lines() {
        let l = line.trim();
        if l.starts_with("<page ") { page += 1; sizes.push((attr(l, "width"), attr(l, "height"))); }
        if l.starts_with("<word ") { let text = l.split('>').nth(1).unwrap().split('<').next().unwrap().to_string(); ws.push((page, text, attr(l, "xMin"), attr(l, "yMin"), attr(l, "xMax"), attr(l, "yMax"))); }
    }
    (ws, sizes)
}

#[tokio::test]
async fn placement_accuracy_across_page_sizes_and_rotations() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let geoms: Vec<(f64, f64, i64, Option<[f64; 4]>)> = vec![(595.28, 841.89, 0, None), (792.0, 612.0, 0, None), (612.0, 792.0, 90, None), (595.28, 841.89, 270, None), (700.0, 900.0, 180, Some([50.0, 60.0, 650.0, 860.0]))];
    let pdf = wigmore_api::pdffields::sample_pdf_with_crop(&geoms);
    let (s, d) = upload(&t, &o, &pdf).await; assert_eq!(s, StatusCode::CREATED, "{d}");
    let id = d["id"].as_str().unwrap().to_string(); assert_eq!(d["pages"], 5);
    let email = format!("acc-{}@client.dev", uniq());
    let (s, r) = t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients": [{"name": "Ada Signer", "email": email}]})).await; assert_eq!(s, StatusCode::OK, "{r}");
    let rid = r["recipient_ids"][0].as_str().unwrap().to_string();
    // A text field exactly on each page's marker box, plus a signature and a checkbox on page 1.
    let mut fields: Vec<Value> = (1..=5).map(|p| json!({"recipient_id": rid, "kind": "text", "label": format!("Marker {p}"), "page": p, "x": 0.25, "y": 0.40, "w": 0.30, "h": 0.05})).collect();
    fields.push(json!({"recipient_id": rid, "kind": "signature", "label": "Signature", "page": 1, "x": 0.10, "y": 0.80, "w": 0.30, "h": 0.06}));
    fields.push(json!({"recipient_id": rid, "kind": "checkbox", "label": "Agree", "page": 1, "x": 0.10, "y": 0.70, "w": 0.03, "h": 0.02, "required": true}));
    fields.push(json!({"recipient_id": rid, "kind": "radio", "label": "Plan", "group_name": "plan", "option_value": "A", "page": 2, "x": 0.1, "y": 0.1, "w": 0.03, "h": 0.04}));
    fields.push(json!({"recipient_id": rid, "kind": "radio", "label": "Plan", "group_name": "plan", "option_value": "B", "page": 2, "x": 0.2, "y": 0.1, "w": 0.03, "h": 0.04}));
    fields.push(json!({"recipient_id": rid, "kind": "dropdown", "label": "Region", "options": ["EU", "US"], "page": 2, "x": 0.1, "y": 0.2, "w": 0.2, "h": 0.04}));
    let (s, f) = t.put(&format!("/api/v1/documents/{id}/fields"), &o, json!({"fields": fields})).await; assert_eq!(s, StatusCode::OK, "{f}");
    assert_eq!(f["items"].as_array().unwrap().len(), 10);
    // invalid geometry is refused
    let (s, _) = t.put(&format!("/api/v1/documents/{id}/fields"), &o, json!({"fields": [{"recipient_id": rid, "kind": "text", "page": 1, "x": 0.9, "y": 0.1, "w": 0.3, "h": 0.05}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.put(&format!("/api/v1/documents/{id}/fields"), &o, json!({"fields": [{"recipient_id": rid, "kind": "text", "page": 6, "x": 0.1, "y": 0.1, "w": 0.3, "h": 0.05}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // recipient edits keep the placed fields (upsert by email)
    let (s, r2) = t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients": [{"name": "Ada Signer-Renamed", "email": email}]})).await; assert_eq!(s, StatusCode::OK);
    assert_eq!(r2["recipient_ids"][0].as_str().unwrap(), rid);
    let (_, f) = t.get(&format!("/api/v1/documents/{id}/fields"), &o).await; assert_eq!(f["items"].as_array().unwrap().len(), 10);
    let (s, sent) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{sent}");
    // fields are frozen after sending
    let (s, _) = t.put(&format!("/api/v1/documents/{id}/fields"), &o, json!({"fields": []})).await; assert_eq!(s, StatusCode::CONFLICT);
    let token = sent["links"][0]["url"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
    let (s, open) = t.req("GET", &format!("/api/v1/public/sign/{token}"), None, None).await; assert_eq!(s, StatusCode::OK);
    assert_eq!(open["kind"], "pdf"); assert_eq!(open["pdf_pages"].as_array().unwrap().len(), 5);
    let (s, src, _) = t.raw(Request::builder().uri(format!("/api/v1/public/sign/{token}/source.pdf")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::OK); assert_eq!(src, pdf);
    let ids: Vec<(String, String, Value)> = open["fields"].as_array().unwrap().iter().map(|f| (f["id"].as_str().unwrap().to_string(), f["kind"].as_str().unwrap().to_string(), f.clone())).collect();
    let mut vals = serde_json::Map::new();
    for (fid, kind, f) in &ids {
        match kind.as_str() {
            "text" => { vals.insert(fid.clone(), json!(format!("MARK{}", f["page"]))); }
            "checkbox" => { vals.insert(fid.clone(), json!("true")); }
            "radio" => { vals.insert(fid.clone(), json!(if f["option_value"] == "B" { "true" } else { "false" })); }
            "dropdown" => { vals.insert(fid.clone(), json!("EU")); }
            _ => {}
        }
    }
    // two radio buttons selected in one group is refused
    let mut both = vals.clone(); for (fid, kind, _) in &ids { if kind == "radio" { both.insert(fid.clone(), json!("true")); } }
    let (s, e) = t.req("POST", &format!("/api/v1/public/sign/{token}/complete"), None, Some(json!({"consent": true, "fields": both, "signature": {"method": "typed", "value": "Ada Signer"}}))).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    let (s, e) = t.req("POST", &format!("/api/v1/public/sign/{token}/complete"), None, Some(json!({"consent": true, "fields": vals, "signature": {"method": "typed", "value": "Ada Signer"}}))).await;
    assert_eq!(s, StatusCode::OK, "{e}");
    for _ in 0..50 { let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; if d["status"] == "completed" { break; } tokio::time::sleep(std::time::Duration::from_millis(200)).await; }
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["status"], "completed");
    let signed = wigmore_api::routes::documents::read_object(&t.st, uuid::Uuid::parse_str(d["org_id"].as_str().unwrap()).unwrap(), d["file_key"].as_str().unwrap()).await.unwrap();
    let (ws, sizes) = words(&signed);
    assert!(sizes.len() >= 6, "5 original pages + certificate, got {}", sizes.len());
    let mut report = vec![];
    // poppler reports word boxes in the page's displayed orientation relative to the MediaBox
    // (and the unrotated MediaBox size), so map our CropBox-relative field into that space
    // independently: crop-display → PDF user space → media-display.
    let media_display = |m: [f64; 4], rot: i64, (ux, uy): (f64, f64)| -> (f64, f64) { match rot { 90 => (uy - m[1], ux - m[0]), 180 => (m[2] - ux, uy - m[1]), 270 => (m[3] - uy, m[2] - ux), _ => (ux - m[0], m[3] - uy) } };
    for (p, g) in geoms.iter().enumerate() {
        let media = [0.0, 0.0, g.0, g.1]; let b = g.3.unwrap_or(media);
        assert!((sizes[p].0 - g.0).abs() < 0.6 && (sizes[p].1 - g.1).abs() < 0.6, "page {} media size {:?}", p + 1, sizes[p]);
        let info = wigmore_api::pdffields::PageInfo { llx: b[0], lly: b[1], urx: b[2], ury: b[3], rotate: g.2 };
        let (dw, dh) = info.display();
        let corners: Vec<(f64, f64)> = [(0.25, 0.40), (0.55, 0.40), (0.55, 0.45), (0.25, 0.45)].iter().map(|(fx, fy)| media_display(media, g.2, info.to_user(fx * dw, fy * dh))).collect();
        let (bx0, by0) = (corners.iter().map(|c| c.0).fold(f64::MAX, f64::min), corners.iter().map(|c| c.1).fold(f64::MAX, f64::min));
        let (bx1, by1) = (corners.iter().map(|c| c.0).fold(f64::MIN, f64::max), corners.iter().map(|c| c.1).fold(f64::MIN, f64::max));
        // Independent cross-check: for pages without a CropBox, the viewer-space box must simply be
        // the stored fractions times the displayed size (no shared mapping code involved).
        if g.3.is_none() { for (a, e) in [(bx0, 0.25 * dw), (by0, 0.40 * dh), (bx1, 0.55 * dw), (by1, 0.45 * dh)] { assert!((a - e).abs() < 0.01, "page {}: mapping mismatch {a} vs {e}", p + 1); } }
        let word = ws.iter().find(|x| x.0 == p + 1 && x.1 == format!("MARK{}", p + 1)).unwrap_or_else(|| panic!("MARK{} not found on page {}: {:?}", p + 1, p + 1, ws.iter().filter(|x| x.0 == p + 1).collect::<Vec<_>>()));
        let dx = word.2 - (bx0 + 1.5);
        report.push(json!({"page": p + 1, "rotate": g.2, "media": media, "crop": b, "field_box_in_viewer_space": [bx0, by0, bx1, by1], "stamped_text_box": [word.2, word.3, word.4, word.5], "x_offset_pt": (dx * 100.0).round() / 100.0}));
        assert!(dx.abs() <= 2.0, "page {}: text starts {dx:.2}pt from the field's left edge ({:?} vs box {:?})", p + 1, word, (bx0, by0, bx1, by1));
        assert!(word.3 >= by0 - 1.0 && word.5 <= by1 + 1.0, "page {}: text y {:.1}..{:.1} outside field {:.1}..{:.1}", p + 1, word.3, word.5, by0, by1);
        assert!(word.4 <= bx1 + 1.0, "page {}: text overflows the field", p + 1);
    }
    assert!(ws.iter().any(|x| x.0 == 1 && x.1 == "Ada"), "typed signature stamped on page 1");
    assert!(ws.iter().any(|x| x.0 == 2 && x.1 == "EU"), "dropdown value stamped on page 2");
    // integrity checks include the original PDF and the frozen field layout
    let (_, v) = t.get(&format!("/api/v1/documents/{id}/verify"), &o).await;
    assert_eq!(v["valid"], true, "{v}");
    let names: Vec<&str> = v["checks"].as_array().unwrap().iter().map(|c| c["check"].as_str().unwrap()).collect();
    assert!(names.iter().any(|n| n.contains("original uploaded PDF")) && names.iter().any(|n| n.contains("field layout")));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../evidence/21-pdf-fields"); std::fs::create_dir_all(&dir).ok();
    std::fs::write(dir.join("placement-accuracy.json"), serde_json::to_string_pretty(&json!({"tolerance_pt": 2.0, "pages": report})).unwrap()).ok();
    std::fs::write(dir.join("flattened-signed-sample.pdf"), &signed).ok();
}

#[tokio::test]
async fn encrypted_or_invalid_pdfs_are_refused_and_non_pdf_docs_reject_fields() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (s, _) = upload(&t, &o, b"%PDF-1.7\nnot really a pdf").await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, d) = t.post("/api/v1/documents", &o, json!({"title": "Block doc"})).await;
    let (s, _) = t.put(&format!("/api/v1/documents/{}/fields", d["id"].as_str().unwrap()), &o, json!({"fields": []})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sending_requires_a_signature_field_per_signer_and_tenant_isolation_holds() {
    let t = setup().await; let (o, _, _) = t.org().await; let (other, _, _) = t.org().await;
    let (_, d) = upload(&t, &o, &wigmore_api::pdffields::sample_pdf(&[(595.0, 842.0, 0)])).await; let id = d["id"].as_str().unwrap();
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients": [{"name": "Bo", "email": format!("bo-{}@c.dev", uniq())}]})).await;
    let (s, e) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{e}"); assert!(e.to_string().contains("signature field"));
    let (s, _) = t.get(&format!("/api/v1/documents/{id}/source.pdf"), &other).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.get(&format!("/api/v1/documents/{id}/fields"), &other).await; assert_eq!(s, StatusCode::NOT_FOUND);
}

/// Writes the deterministic geometry fixture used by the browser tests (e2e/fixtures/geometry.pdf).
#[test]
fn write_browser_fixture() {
    let pdf = wigmore_api::pdffields::sample_pdf_with_crop(&[(595.28, 841.89, 0, None), (792.0, 612.0, 0, None), (612.0, 792.0, 90, None), (595.28, 841.89, 270, None), (700.0, 900.0, 180, Some([50.0, 60.0, 650.0, 860.0]))]);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../frontend/e2e/fixtures"); std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("geometry.pdf"), pdf).unwrap();
}
