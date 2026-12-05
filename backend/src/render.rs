//! Document rendering: ProseMirror/Tiptap JSON → resolved blocks → HTML (for Gotenberg,
//! previews, deal rooms) and → plain blocks for the built-in PDF writer.
//! Merge fields use `{{variable}}` in text and `variable` nodes. Conditional sections
//! (`conditional` node, attrs {variable, equals?}) are included only when the condition holds.
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, String),
    Paragraph(String),
    Bullet(String),
    Table(Vec<Vec<String>>),
    Signature(String),
    PageBreak,
    Rule,
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// Replace `{{ name }}` placeholders. Unknown variables are left visible as `[name]` so
/// a missing value is obvious in previews rather than silently blank.
pub fn substitute(text: &str, vars: &Map<String, Value>) -> String {
    let re = regex::Regex::new(r"\{\{\s*([a-zA-Z0-9_.]+)\s*\}\}").unwrap();
    re.replace_all(text, |c: &regex::Captures| match vars.get(&c[1]) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => format!("[{}]", &c[1]),
        Some(v) => v.to_string(),
    }).to_string()
}

pub fn extract_variables(content: &Value) -> Vec<String> {
    let re = regex::Regex::new(r"\{\{\s*([a-zA-Z0-9_.]+)\s*\}\}").unwrap();
    let mut out = vec![];
    fn walk(v: &Value, re: &regex::Regex, out: &mut Vec<String>) {
        if let Some(t) = v.get("text").and_then(|t| t.as_str()) { for c in re.captures_iter(t) { out.push(c[1].to_string()); } }
        if v.get("type").and_then(|t| t.as_str()) == Some("variable") { if let Some(n) = v.pointer("/attrs/name").and_then(|n| n.as_str()) { out.push(n.to_string()); } }
        if let Some(a) = v.get("content").and_then(|c| c.as_array()) { for c in a { walk(c, re, out); } }
    }
    walk(content, &re, &mut out);
    out.sort(); out.dedup(); out
}

fn cond_holds(attrs: &Value, vars: &Map<String, Value>) -> bool {
    let var = attrs.get("variable").and_then(|v| v.as_str()).unwrap_or("");
    let val = vars.get(var);
    match attrs.get("equals") {
        Some(Value::String(eq)) => val.map(|v| v.as_str().map(|s| s == eq).unwrap_or(&v.to_string() == eq)).unwrap_or(false),
        _ => match val { Some(Value::Bool(b)) => *b, Some(Value::String(s)) => !s.is_empty() && s != "false", Some(Value::Null) | None => false, Some(_) => true },
    }
}

fn inline_text(node: &Value, vars: &Map<String, Value>) -> String {
    let mut s = String::new();
    if let Some(arr) = node.get("content").and_then(|c| c.as_array()) {
        for n in arr {
            match n.get("type").and_then(|t| t.as_str()) {
                Some("text") => s.push_str(&substitute(n.get("text").and_then(|t| t.as_str()).unwrap_or(""), vars)),
                Some("variable") => { let name = n.pointer("/attrs/name").and_then(|x| x.as_str()).unwrap_or(""); s.push_str(&substitute(&format!("{{{{{name}}}}}"), vars)); }
                Some("hardBreak") => s.push('\n'),
                _ => s.push_str(&inline_text(n, vars)),
            }
        }
    }
    s
}

pub fn to_blocks(doc: &Value, vars: &Map<String, Value>) -> Vec<Block> {
    let mut out = vec![];
    fn walk(n: &Value, vars: &Map<String, Value>, out: &mut Vec<Block>) {
        let ty = n.get("type").and_then(|t| t.as_str()).unwrap_or("");
        match ty {
            "doc" | "column" | "columns" | "section" | "blockquote" => children(n, vars, out),
            "conditional" => { if cond_holds(n.get("attrs").unwrap_or(&Value::Null), vars) { children(n, vars, out) } }
            "heading" => out.push(Block::Heading(n.pointer("/attrs/level").and_then(|l| l.as_u64()).unwrap_or(2).min(4) as u8, inline_text(n, vars))),
            "paragraph" => { let t = inline_text(n, vars); out.push(Block::Paragraph(t)); }
            "bulletList" | "orderedList" | "taskList" => {
                if let Some(items) = n.get("content").and_then(|c| c.as_array()) {
                    for (i, it) in items.iter().enumerate() {
                        let mut sub = vec![]; children(it, vars, &mut sub);
                        let text = sub.iter().filter_map(|b| if let Block::Paragraph(p) = b { Some(p.clone()) } else { None }).collect::<Vec<_>>().join(" ");
                        out.push(Block::Bullet(if ty == "orderedList" { format!("{}. {}", i + 1, text) } else { text }));
                    }
                }
            }
            "table" => {
                let rows = n.get("content").and_then(|c| c.as_array()).map(|rows| rows.iter().map(|r| {
                    r.get("content").and_then(|c| c.as_array()).map(|cells| cells.iter().map(|c| { let mut sub = vec![]; children(c, vars, &mut sub); sub.iter().filter_map(|b| match b { Block::Paragraph(p) | Block::Heading(_, p) => Some(p.clone()), _ => None }).collect::<Vec<_>>().join(" ") }).collect()).unwrap_or_default()
                }).collect()).unwrap_or_default();
                out.push(Block::Table(rows));
            }
            "pricingTable" => {
                // attrs.rows: [[name, qty, price, total], ...] filled from the quote engine output
                let mut rows = vec![vec!["Item".to_string(), "Qty".into(), "Unit price".into(), "Amount".into()]];
                if let Some(r) = n.pointer("/attrs/rows").and_then(|r| r.as_array()) { for row in r { rows.push(row.as_array().map(|c| c.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect()).unwrap_or_default()); } }
                if let Some(t) = n.pointer("/attrs/total").and_then(|t| t.as_str()) { rows.push(vec!["Total".into(), "".into(), "".into(), t.into()]); }
                out.push(Block::Table(rows));
            }
            "signatureField" => {
                let role = substitute(n.pointer("/attrs/role").and_then(|r| r.as_str()).unwrap_or("Signer"), vars);
                match (n.pointer("/attrs/signedBy").and_then(|v| v.as_str()), n.pointer("/attrs/signedDetail").and_then(|v| v.as_str())) {
                    (Some(by), Some(det)) => out.push(Block::Signature(format!("{role}\u{1}{by}\u{1}{det}"))),
                    _ => out.push(Block::Signature(role)),
                }
            }
            "pageBreak" => out.push(Block::PageBreak),
            "horizontalRule" => out.push(Block::Rule),
            "image" | "video" | "paymentBlock" | "formField" => {
                let label = match ty { "image" => n.pointer("/attrs/alt").and_then(|a| a.as_str()).map(|a| format!("[Image: {a}]")).unwrap_or_else(|| "[Image]".into()),
                    "video" => format!("[Video: {}]", n.pointer("/attrs/src").and_then(|a| a.as_str()).unwrap_or("")),
                    "paymentBlock" => "[Payment collected online at signing]".into(),
                    _ => format!("[{}: ________]", n.pointer("/attrs/label").and_then(|a| a.as_str()).unwrap_or("Field")) };
                out.push(Block::Paragraph(label));
            }
            _ => children(n, vars, out),
        }
    }
    fn children(n: &Value, vars: &Map<String, Value>, out: &mut Vec<Block>) { if let Some(a) = n.get("content").and_then(|c| c.as_array()) { for c in a { walk(c, vars, out); } } }
    walk(doc, vars, &mut out);
    out
}

pub fn to_plain_text(doc: &Value, vars: &Map<String, Value>) -> String {
    to_blocks(doc, vars).into_iter().map(|b| match b {
        Block::Heading(_, t) | Block::Paragraph(t) => t,
        Block::Bullet(t) => format!("• {t}"),
        Block::Table(rows) => rows.into_iter().map(|r| r.join(" | ")).collect::<Vec<_>>().join("\n"),
        Block::Signature(r) => format!("[Signature: {}]", r.replace('\u{1}', " — ")),
        Block::PageBreak | Block::Rule => String::new(),
    }).collect::<Vec<_>>().join("\n")
}

pub fn to_html(title: &str, doc: &Value, vars: &Map<String, Value>, page: &Value, brand: &str, watermark: Option<&str>) -> String {
    let size = match page.get("size").and_then(|s| s.as_str()).unwrap_or("A4") { "Letter" => "8.5in 11in".to_string(), "A4" => "210mm 297mm".to_string(),
        _ => format!("{}mm {}mm", page.get("width_mm").and_then(|w| w.as_u64()).unwrap_or(210), page.get("height_mm").and_then(|w| w.as_u64()).unwrap_or(297)) };
    let margin = page.get("margin_mm").and_then(|m| m.as_u64()).unwrap_or(20);
    let mut body = String::new();
    for b in to_blocks(doc, vars) {
        match b {
            Block::Heading(l, t) => body.push_str(&format!("<h{l}>{}</h{l}>", esc(&t))),
            Block::Paragraph(t) => body.push_str(&format!("<p>{}</p>", esc(&t).replace('\n', "<br>"))),
            Block::Bullet(t) => body.push_str(&format!("<ul><li>{}</li></ul>", esc(&t))),
            Block::Table(rows) => { body.push_str("<table>"); for (i, r) in rows.iter().enumerate() { body.push_str("<tr>"); for c in r { if i == 0 { body.push_str(&format!("<th>{}</th>", esc(c))) } else { body.push_str(&format!("<td>{}</td>", esc(c))) } } body.push_str("</tr>"); } body.push_str("</table>"); }
            Block::Signature(r) => { let p: Vec<&str> = r.split('\u{1}').collect(); if p.len() == 3 { body.push_str(&format!("<div class=\"sig\"><div class=\"sig-name\">{}</div><span>{} — {}</span></div>", esc(p[1]), esc(p[0]), esc(p[2]))); } else { body.push_str(&format!("<div class=\"sig\"><span>{}</span></div>", esc(&r))); } }
            Block::PageBreak => body.push_str("<div style=\"page-break-after:always\"></div>"),
            Block::Rule => body.push_str("<hr>"),
        }
    }
    let wm = watermark.map(|w| format!("<div class=\"wm\">{}</div>", esc(w))).unwrap_or_default();
    format!(r#"<!doctype html><html><head><meta charset="utf-8"><title>{t}</title><style>
@page {{ size: {size}; margin: {margin}mm; @bottom-right {{ content: counter(page) " / " counter(pages); }} }}
body {{ font-family: 'Inter', Helvetica, Arial, sans-serif; color:#1b1d1c; font-size:10.5pt; line-height:1.55 }}
h1 {{ font-size:22pt; letter-spacing:-.01em; color:{brand} }} h2 {{ font-size:14pt; margin-top:18pt }} h3 {{ font-size:11.5pt }}
table {{ width:100%; border-collapse:collapse; margin:10pt 0; page-break-inside:auto }} tr {{ page-break-inside:avoid }}
th {{ text-align:left; font-weight:600; border-bottom:1.5px solid #1b1d1c; padding:5pt 4pt }} td {{ border-bottom:1px solid #e3e3df; padding:5pt 4pt }}
.sig {{ margin-top:28pt; border-top:1px solid #1b1d1c; width:60%; padding-top:4pt; font-size:9pt; color:#55595a }}
.sig .sig-name {{ font-family: "Brush Script MT","Segoe Script",cursive; font-size:17pt; color:#111; margin:-34pt 0 14pt; }}
.wm {{ position:fixed; top:40%; left:10%; font-size:48pt; color:rgba(0,0,0,.06); transform:rotate(-30deg) }}
</style></head><body>{wm}{body}</body></html>"#, t = esc(title))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn vars(v: Value) -> Map<String, Value> { v.as_object().unwrap().clone() }
    #[test] fn substitutes() { assert_eq!(substitute("Hi {{ client.name }}!", &vars(json!({"client.name":"Acme"}))), "Hi Acme!"); }
    #[test] fn missing_var_visible() { assert_eq!(substitute("{{x}}", &Map::new()), "[x]"); }
    #[test] fn numeric_var() { assert_eq!(substitute("{{n}}", &vars(json!({"n": 5}))), "5"); }
    #[test] fn xss_escaped_in_html() { let d = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"{{x}}"}]}]}); let h = to_html("t", &d, &vars(json!({"x":"<script>alert(1)</script>"})), &json!({}), "#000", None); assert!(!h.contains("<script>alert")); assert!(h.contains("&lt;script&gt;")); }
    #[test] fn title_escaped() { let h = to_html("<b>", &json!({"type":"doc"}), &Map::new(), &json!({}), "#000", None); assert!(h.contains("&lt;b&gt;")); }
    #[test] fn conditional_included() { let d = json!({"type":"doc","content":[{"type":"conditional","attrs":{"variable":"vip","equals":"yes"},"content":[{"type":"paragraph","content":[{"type":"text","text":"VIP"}]}]}]});
        assert_eq!(to_plain_text(&d, &vars(json!({"vip":"yes"}))), "VIP"); assert_eq!(to_plain_text(&d, &vars(json!({"vip":"no"}))), ""); assert_eq!(to_plain_text(&d, &Map::new()), ""); }
    #[test] fn conditional_truthy() { let d = json!({"type":"doc","content":[{"type":"conditional","attrs":{"variable":"f"},"content":[{"type":"paragraph","content":[{"type":"text","text":"Y"}]}]}]}); assert_eq!(to_plain_text(&d, &vars(json!({"f":true}))), "Y"); assert_eq!(to_plain_text(&d, &vars(json!({"f":false}))), ""); }
    #[test] fn extract_vars() { let d = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"{{a}} and {{ b }} {{a}}"},{"type":"variable","attrs":{"name":"c"}}]}]}); assert_eq!(extract_variables(&d), vec!["a","b","c"]); }
    #[test] fn lists_and_tables() { let d = json!({"type":"doc","content":[
        {"type":"orderedList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"one"}]}]}]},
        {"type":"table","content":[{"type":"tableRow","content":[{"type":"tableHeader","content":[{"type":"paragraph","content":[{"type":"text","text":"H"}]}]}]},{"type":"tableRow","content":[{"type":"tableCell","content":[{"type":"paragraph","content":[{"type":"text","text":"C"}]}]}]}]}]});
        let b = to_blocks(&d, &Map::new()); assert_eq!(b[0], Block::Bullet("1. one".into())); assert_eq!(b[1], Block::Table(vec![vec!["H".into()], vec!["C".into()]])); }
    #[test] fn signature_role_substituted_and_stamped() { let d = json!({"type":"doc","content":[{"type":"signatureField","attrs":{"role":"{{sender.company}} signature","signedBy":"Lena","signedDetail":"signed electronically (typed) 2026-12-03 12:00 UTC"}}]}); let b = to_blocks(&d, &vars(json!({"sender.company":"Wigmore"}))); assert_eq!(b, vec![Block::Signature("Wigmore signature\u{1}Lena\u{1}signed electronically (typed) 2026-12-03 12:00 UTC".into())]); assert!(to_html("t", &d, &vars(json!({})), &json!({}), "#000", None).contains("sig-name")); }
    #[test] fn signature_and_pagebreak() { let d = json!({"type":"doc","content":[{"type":"signatureField","attrs":{"role":"Client"}},{"type":"pageBreak"}]}); assert_eq!(to_blocks(&d, &Map::new()), vec![Block::Signature("Client".into()), Block::PageBreak]); }
    #[test] fn pricing_table() { let d = json!({"type":"doc","content":[{"type":"pricingTable","attrs":{"rows":[["Seat","10","€50.00","€500.00"]],"total":"€500.00"}}]}); if let Block::Table(r) = &to_blocks(&d, &Map::new())[0] { assert_eq!(r.len(), 3); } else { panic!() } }
    #[test] fn page_sizes() { assert!(to_html("t", &json!({}), &Map::new(), &json!({"size":"Letter"}), "#000", None).contains("8.5in 11in")); assert!(to_html("t", &json!({}), &Map::new(), &json!({"size":"custom","width_mm":100,"height_mm":150}), "#000", None).contains("100mm 150mm")); }
    #[test] fn watermark() { assert!(to_html("t", &json!({}), &Map::new(), &json!({}), "#000", Some("jane@x.com")).contains("jane@x.com")); }
}
