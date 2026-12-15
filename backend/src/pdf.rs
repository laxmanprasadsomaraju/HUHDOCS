//! PDF output.
//!
//! * `GotenbergRenderer` (production): posts the rendered HTML to a Gotenberg container
//!   (headless Chromium, isolated in its own container with no network egress) which
//!   embeds fonts and honours CSS pagination. Configured with `GOTENBERG_URL`.
//! * `builtin_pdf` (fallback, zero dependencies): a small PDF 1.4 writer that lays out the
//!   same resolved blocks with base-14 Helvetica, word-wrapping, table rows, automatic
//!   pagination, headers/footers and page numbers. Limitations: no custom font embedding,
//!   no images, WinAnsi characters only. Documented in KNOWN_LIMITATIONS.md.
use crate::render::Block;

pub struct PageSpec { pub width_pt: f32, pub height_pt: f32, pub margin_pt: f32 }
impl PageSpec {
    pub fn from_settings(v: &serde_json::Value) -> Self {
        let mm = |x: f32| x * 72.0 / 25.4;
        let (w, h) = match v.get("size").and_then(|s| s.as_str()).unwrap_or("A4") {
            "Letter" => (612.0, 792.0),
            "A4" => (595.28, 841.89),
            _ => (mm(v.get("width_mm").and_then(|x| x.as_f64()).unwrap_or(210.0) as f32), mm(v.get("height_mm").and_then(|x| x.as_f64()).unwrap_or(297.0) as f32)),
        };
        PageSpec { width_pt: w, height_pt: h, margin_pt: mm(v.get("margin_mm").and_then(|x| x.as_f64()).unwrap_or(20.0) as f32) }
    }
}

fn winansi(s: &str) -> Vec<u8> {
    let mut out = vec![];
    for c in s.chars() {
        let b: u8 = match c {
            '€' => 0x80, '•' => 0x95, '–' => 0x96, '—' => 0x97, '‘' => 0x91, '’' => 0x92, '“' => 0x93, '”' => 0x94, '…' => 0x85, '™' => 0x99,
            c if (c as u32) < 256 => c as u32 as u8,
            _ => b'?',
        };
        match b { b'(' | b')' | b'\\' => { out.push(b'\\'); out.push(b) } b'\n' | b'\r' => out.push(b' '), _ => out.push(b) }
    }
    out
}

fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    // Approximate Helvetica advance widths (per 1000 em) by character class.
    s.chars().map(|c| {
        let w = match c { 'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 260.0, 'f' | 't' | 'r' | ' ' | 'I' | '(' | ')' | '-' => 320.0,
            'm' | 'w' | 'M' | 'W' => 850.0, 'A'..='Z' => 680.0, '0'..='9' => 556.0, _ => 520.0 };
        w * if bold { 1.06 } else { 1.0 }
    }).sum::<f32>() * size / 1000.0
}

fn wrap(s: &str, size: f32, bold: bool, max: f32) -> Vec<String> {
    let mut lines = vec![]; let mut cur = String::new();
    for word0 in s.split_whitespace() {
        // hard-break words wider than the column so table cells never overlap
        let mut word = word0.to_string();
        while text_width(&word, size, bold) > max && word.chars().count() > 1 {
            let mut n = word.chars().count() - 1; while n > 1 && text_width(&word.chars().take(n).collect::<String>(), size, bold) > max { n -= 1; }
            let head: String = word.chars().take(n).collect(); let tail: String = word.chars().skip(n).collect();
            if !cur.is_empty() { lines.push(std::mem::take(&mut cur)); }
            lines.push(head); word = tail;
        }
        let word = word.as_str();
        let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if text_width(&cand, size, bold) > max && !cur.is_empty() { lines.push(std::mem::take(&mut cur)); cur = word.to_string(); } else { cur = cand; }
    }
    if !cur.is_empty() || lines.is_empty() { lines.push(cur); }
    lines
}

struct Layout { pages: Vec<Vec<u8>>, cur: Vec<u8>, y: f32, spec: PageSpec }
impl Layout {
    fn top(&self) -> f32 { self.spec.height_pt - self.spec.margin_pt }
    fn ensure(&mut self, h: f32) { if self.y - h < self.spec.margin_pt + 18.0 { self.new_page(); } }
    fn new_page(&mut self) { let c = std::mem::take(&mut self.cur); self.pages.push(c); self.y = self.top(); }
    fn text(&mut self, x: f32, s: &str, size: f32, bold: bool, gray: f32) {
        self.cur.extend_from_slice(format!("BT /{} {size} Tf {gray} {gray} {gray} rg {x:.2} {:.2} Td (", if bold { "F2" } else { "F1" }, self.y).as_bytes());
        self.cur.extend(winansi(s)); self.cur.extend_from_slice(b") Tj ET\n");
    }
    fn line(&mut self, x1: f32, x2: f32, y: f32, w: f32, gray: f32) { self.cur.extend_from_slice(format!("{gray} {gray} {gray} RG {w} w {x1:.2} {y:.2} m {x2:.2} {y:.2} l S\n").as_bytes()); }
    fn para(&mut self, s: &str, size: f32, bold: bool, indent: f32, after: f32) {
        let width = self.spec.width_pt - 2.0 * self.spec.margin_pt - indent;
        for l in wrap(s, size, bold, width) { self.ensure(size * 1.45); self.y -= size * 1.45; let m = self.spec.margin_pt; self.text(m + indent, &l, size, bold, 0.1); }
        self.y -= after;
    }
}

pub fn builtin_pdf(title: &str, blocks: &[Block], spec: PageSpec, header: &str, footer_note: &str) -> Vec<u8> {
    let y0 = spec.height_pt - spec.margin_pt;
    let mut l = Layout { pages: vec![], cur: vec![], y: y0, spec };
    let content_w = l.spec.width_pt - 2.0 * l.spec.margin_pt;
    for b in blocks {
        match b {
            Block::Heading(level, t) => { let size = match level { 1 => 20.0, 2 => 14.0, 3 => 12.0, _ => 11.0 }; l.y -= 6.0; l.para(t, size, true, 0.0, 4.0); }
            Block::Paragraph(t) => { if t.trim().is_empty() { l.y -= 6.0; } else { l.para(t, 10.0, false, 0.0, 5.0); } }
            Block::Bullet(t) => { l.ensure(14.5); let m = l.spec.margin_pt; let yy = l.y - 14.5; let saved = l.y; l.y = yy; l.text(m + 4.0, "•", 10.0, false, 0.1); l.y = saved; l.para(t, 10.0, false, 16.0, 2.0); }
            Block::Table(rows) => {
                let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                let cw = content_w / cols as f32;
                for (ri, r) in rows.iter().enumerate() {
                    let bold = ri == 0;
                    let wrapped: Vec<Vec<String>> = (0..cols).map(|ci| wrap(r.get(ci).map(|s| s.as_str()).unwrap_or(""), 9.0, bold, cw - 6.0)).collect();
                    let h = wrapped.iter().map(|w| w.len()).max().unwrap_or(1) as f32 * 12.0 + 6.0;
                    l.ensure(h);
                    let top = l.y;
                    for (ci, lines) in wrapped.iter().enumerate() {
                        for (li, s) in lines.iter().enumerate() { l.y = top - 12.0 * (li as f32 + 1.0); let x = l.spec.margin_pt + cw * ci as f32 + 3.0; l.text(x, s, 9.0, bold, 0.1); }
                    }
                    l.y = top - h;
                    let m = l.spec.margin_pt; let yy = l.y + 2.0;
                    l.line(m, m + content_w, yy, if bold { 1.0 } else { 0.4 }, if bold { 0.1 } else { 0.8 });
                }
                l.y -= 8.0;
            }
            Block::Signature(role) => {
                l.ensure(52.0); let parts: Vec<&str> = role.split('\u{1}').collect(); let m = l.spec.margin_pt;
                if parts.len() == 3 { l.y -= 22.0; l.text(m + 2.0, parts[1], 15.0, false, 0.05); l.y -= 18.0; } else { l.y -= 40.0; }
                let yy = l.y; l.line(m, m + content_w * 0.55, yy, 0.6, 0.1); l.y -= 11.0;
                let label = if parts.len() == 3 { format!("{} - {}", parts[0], parts[2]) } else { role.clone() };
                l.text(m, &label, 8.5, false, 0.4); l.y -= 6.0; }
            Block::PageBreak => l.new_page(),
            Block::Rule => { l.ensure(12.0); l.y -= 6.0; let m = l.spec.margin_pt; let yy = l.y; l.line(m, m + content_w, yy, 0.5, 0.8); l.y -= 6.0; }
        }
    }
    l.new_page();
    let total = l.pages.len();
    let (w, h, m) = (l.spec.width_pt, l.spec.height_pt, l.spec.margin_pt);
    // header/footer + page numbers on every page
    let pages: Vec<Vec<u8>> = l.pages.into_iter().enumerate().map(|(i, mut c)| {
        let foot = format!("Page {} of {}", i + 1, total);
        c.extend_from_slice(format!("BT /F1 7.5 Tf 0.45 0.45 0.45 rg {m:.2} {:.2} Td (", h - m / 2.0).as_bytes()); c.extend(winansi(header)); c.extend_from_slice(b") Tj ET\n");
        c.extend_from_slice(format!("BT /F1 7.5 Tf 0.45 0.45 0.45 rg {m:.2} {:.2} Td (", m / 2.0).as_bytes()); c.extend(winansi(footer_note)); c.extend_from_slice(b") Tj ET\n");
        c.extend_from_slice(format!("BT /F1 7.5 Tf 0.45 0.45 0.45 rg {:.2} {:.2} Td (", w - m - text_width(&foot, 7.5, false), m / 2.0).as_bytes()); c.extend(winansi(&foot)); c.extend_from_slice(b") Tj ET\n");
        c
    }).collect();
    assemble(title, &pages, w, h)
}

fn assemble(title: &str, pages: &[Vec<u8>], w: f32, h: f32) -> Vec<u8> {
    let mut objs: Vec<Vec<u8>> = vec![];
    let n = pages.len();
    // 1 catalog, 2 pages, 3 F1, 4 F2, 5 info, then (page, content) pairs
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: String = (0..n).map(|i| format!("{} 0 R", 6 + i * 2)).collect::<Vec<_>>().join(" ");
    objs.push(format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>").into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    let mut info = b"<< /Producer (Wigmore Doc) /Title (".to_vec(); info.extend(winansi(title)); info.extend_from_slice(b") >>"); objs.push(info);
    for (i, c) in pages.iter().enumerate() {
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>", 7 + i * 2).into_bytes());
        let mut s = format!("<< /Length {} >>\nstream\n", c.len()).into_bytes(); s.extend_from_slice(c); s.extend_from_slice(b"\nendstream"); objs.push(s);
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() { offsets.push(out.len()); out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes()); out.extend_from_slice(o); out.extend_from_slice(b"\nendobj\n"); }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets { out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes()); }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

pub async fn gotenberg_pdf(base: &str, html: &str) -> anyhow::Result<Vec<u8>> {
    let form = reqwest::multipart::Form::new().part("files", reqwest::multipart::Part::text(html.to_string()).file_name("index.html").mime_str("text/html")?)
        .text("printBackground", "true").text("preferCssPageSize", "true");
    let res = reqwest::Client::new().post(format!("{base}/forms/chromium/convert/html")).multipart(form).timeout(std::time::Duration::from_secs(60)).send().await?;
    if !res.status().is_success() { anyhow::bail!("gotenberg returned {}", res.status()); }
    Ok(res.bytes().await?.to_vec())
}

/// Number of pages. Parses the page tree (lopdf); falls back to scanning for page objects in any
/// whitespace form ("/Type /Page", "/Type/Page\n", …) — Chromium 156 changed the serialisation.
pub fn page_count(pdf: &[u8]) -> usize {
    if let Ok(d) = lopdf::Document::load_mem(pdf) { let n = d.get_pages().len(); if n > 0 { return n; } }
    let re = regex::bytes::Regex::new(r"/Type\s*/Page(?:[^s]|$)").unwrap();
    re.find_iter(pdf).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec() -> PageSpec { PageSpec::from_settings(&serde_json::json!({"size":"A4","margin_mm":20})) }
    #[test] fn valid_header_trailer() { let p = builtin_pdf("T", &[Block::Paragraph("Hello".into())], spec(), "h", "f"); assert!(p.starts_with(b"%PDF-1.4")); assert!(p.ends_with(b"%%EOF\n")); assert_eq!(page_count(&p), 1); }
    #[test] fn paginates_long_content() { let blocks: Vec<Block> = (0..300).map(|i| Block::Paragraph(format!("Paragraph {i} with enough words to wrap across the line width of the page nicely and then some"))).collect(); let p = builtin_pdf("T", &blocks, spec(), "", ""); assert!(page_count(&p) > 5); }
    #[test] fn long_table_paginates() { let rows: Vec<Vec<String>> = (0..200).map(|i| vec![format!("Item {i}"), "1".into(), "€10.00".into()]).collect(); let p = builtin_pdf("T", &[Block::Table(rows)], spec(), "", ""); assert!(page_count(&p) >= 4); }
    #[test] fn explicit_page_break() { let p = builtin_pdf("T", &[Block::Paragraph("a".into()), Block::PageBreak, Block::Paragraph("b".into())], spec(), "", ""); assert_eq!(page_count(&p), 2); }
    #[test] fn letter_size() { let s = PageSpec::from_settings(&serde_json::json!({"size":"Letter"})); let p = builtin_pdf("T", &[], s, "", ""); assert!(String::from_utf8_lossy(&p).contains("612.00 792.00")); }
    #[test] fn escapes_parens() { assert_eq!(winansi("a(b)\\"), b"a\\(b\\)\\\\".to_vec()); assert_eq!(winansi("€"), vec![0x80]); }
    #[test] fn xref_offsets_valid() { let p = builtin_pdf("T", &[Block::Heading(1, "X".into())], spec(), "", ""); let s = String::from_utf8_lossy(&p); let sx: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap(); assert_eq!(&p[sx..sx + 4], b"xref"); }
    #[test] fn wrap_breaks_long_words() { for l in wrap("marco@contoso.example", 9.0, false, 60.0) { assert!(text_width(&l, 9.0, false) <= 60.0); } }
    #[test] fn wrap_respects_width() { for l in wrap(&"word ".repeat(100), 10.0, false, 200.0) { assert!(text_width(&l, 10.0, false) <= 200.0 || !l.contains(' ')); } }
}
