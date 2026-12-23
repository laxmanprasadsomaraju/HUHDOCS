//! Field placement on uploaded PDFs (DocuSign-style) and flattening of signed values.
//!
//! Coordinate model (shared with the PDF.js editor and the signing page):
//! every field is stored as fractions `x, y, w, h` (0..1) of the page **as displayed** —
//! i.e. after the page's `/Rotate` is applied and relative to its CropBox (MediaBox if absent),
//! with the origin at the top-left. This makes placement independent of zoom, device,
//! page size and rotation. `stamp()` maps those fractions back into PDF user space and
//! draws each value upright in the displayed orientation, so what the signer saw is what
//! the flattened PDF shows.
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use std::io::Write;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct PageInfo { pub llx: f64, pub lly: f64, pub urx: f64, pub ury: f64, pub rotate: i64 }
impl PageInfo {
    pub fn width(&self) -> f64 { self.urx - self.llx }
    pub fn height(&self) -> f64 { self.ury - self.lly }
    /// Displayed (rotated) size in points.
    pub fn display(&self) -> (f64, f64) { if self.rotate % 180 == 0 { (self.width(), self.height()) } else { (self.height(), self.width()) } }
    /// Maps a displayed point (points, origin top-left, y down) to PDF user space.
    pub fn to_user(&self, dx: f64, dy: f64) -> (f64, f64) {
        match self.rotate {
            90 => (self.llx + dy, self.lly + dx),
            180 => (self.urx - dx, self.lly + dy),
            270 => (self.urx - dy, self.ury - dx),
            _ => (self.llx + dx, self.ury - dy),
        }
    }
    /// Affine matrix [a b c d e f] for a local box whose origin is the field's displayed
    /// bottom-left corner, x to the right and y up *as displayed*.
    pub fn field_matrix(&self, fx: f64, fy: f64, fh: f64) -> [f64; 6] {
        let (dw, dh) = self.display();
        let (e, f) = self.to_user(fx * dw, (fy + fh) * dh);
        let (x1, y1) = self.to_user(fx * dw + 1.0, (fy + fh) * dh);
        let (x2, y2) = self.to_user(fx * dw, (fy + fh) * dh - 1.0);
        [x1 - e, y1 - f, x2 - e, y2 - f, e, f]
    }
}

#[derive(Debug, Clone)]
pub enum Value { Text(String), Signature { typed: Option<String>, png: Option<Vec<u8>> }, Check(bool) }

#[derive(Debug, Clone)]
pub struct Stamp { pub page: u32, pub x: f64, pub y: f64, pub w: f64, pub h: f64, pub kind: String, pub value: Value, pub font_size: f64, /// paint the box white first (hides {{tag}} text)
    pub mask: bool }

fn num(o: &Object) -> Option<f64> { match o { Object::Integer(i) => Some(*i as f64), Object::Real(r) => Some(*r), _ => None } }

/// Walks /Parent for inheritable page attributes.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut id = Some(page);
    for _ in 0..32 {
        let d = doc.get_dictionary(id?).ok()?;
        if let Ok(v) = d.get(key) { return Some(match v { Object::Reference(r) => doc.get_object(*r).ok()?.clone(), o => o.clone() }); }
        id = d.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
    }
    None
}

fn rect(o: &Object) -> Option<[f64; 4]> {
    let a = o.as_array().ok()?; if a.len() != 4 { return None; }
    let v: Vec<f64> = a.iter().filter_map(num).collect(); if v.len() != 4 { return None; }
    Some([v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])
}

pub fn load(pdf: &[u8]) -> Result<Document, String> {
    let doc = Document::load_mem(pdf).map_err(|e| format!("not a readable PDF: {e}"))?;
    if doc.trailer.get(b"Encrypt").is_ok() { return Err("password-protected or encrypted PDFs are not supported; remove the protection and upload again".into()); }
    Ok(doc)
}

pub fn inspect(pdf: &[u8]) -> Result<Vec<PageInfo>, String> {
    let doc = load(pdf)?;
    let mut out = vec![];
    for (_, id) in doc.get_pages() {
        let media = inherited(&doc, id, b"MediaBox").and_then(|o| rect(&o)).unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let b = inherited(&doc, id, b"CropBox").and_then(|o| rect(&o)).map(|c| [c[0].max(media[0]), c[1].max(media[1]), c[2].min(media[2]), c[3].min(media[3])]).unwrap_or(media);
        let rot = inherited(&doc, id, b"Rotate").and_then(|o| num(&o)).unwrap_or(0.0) as i64;
        out.push(PageInfo { llx: b[0], lly: b[1], urx: b[2], ury: b[3], rotate: rot.rem_euclid(360) / 90 * 90 });
    }
    if out.is_empty() { return Err("the PDF has no pages".into()); }
    Ok(out)
}

/// Standard Helvetica advance widths (1/1000 em) for ASCII 32..=126.
const HELV: [u16; 95] = [278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278,556,556,556,556,556,556,556,556,556,556,278,278,584,584,584,556,1015,667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,667,778,722,667,611,722,667,944,667,667,611,278,278,278,469,556,333,556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,556,556,333,500,278,556,500,722,500,500,500,334,260,334,584];
pub fn text_width(s: &str, size: f64) -> f64 { s.chars().map(|c| { let i = c as u32; if (32..=126).contains(&i) { HELV[(i - 32) as usize] as f64 } else { 556.0 } }).sum::<f64>() * size / 1000.0 }

/// WinAnsi-encodes text for a standard Type 1 font and escapes it as a PDF literal string.
fn pdf_string(s: &str) -> String {
    let mut out = String::from("(");
    for c in s.chars() {
        let b: u8 = match c { '€' => 0x80, '‘' => 0x91, '’' => 0x92, '“' => 0x93, '”' => 0x94, '–' => 0x96, '—' => 0x97, c if (c as u32) < 0x100 && (c as u32) >= 0x20 => c as u32 as u8, _ => b'?' };
        match b { b'(' | b')' | b'\\' => { out.push('\\'); out.push(b as char); } 0x20..=0x7e => out.push(b as char), _ => out.push_str(&format!("\\{:03o}", b)) }
    }
    out.push(')'); out
}

fn fit(text: &str, w: f64, h: f64, max: f64) -> f64 { let mut size = max.min(h * 0.72).max(4.0); while size > 4.0 && text_width(text, size) > w - 2.0 { size -= 0.25; } size }

fn png_xobject(doc: &mut Document, png_bytes: &[u8]) -> Result<(ObjectId, f64, f64), String> {
    let dec = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut r = dec.read_info().map_err(|e| format!("signature image: {e}"))?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("signature image too large")?];
    let info = r.next_frame(&mut buf).map_err(|e| format!("signature image: {e}"))?;
    if info.bit_depth != png::BitDepth::Eight { return Err("signature image must be 8-bit".into()); }
    let (w, h) = (info.width as usize, info.height as usize);
    if w * h > 4_000_000 { return Err("signature image too large".into()); }
    let ch = match info.color_type { png::ColorType::Rgba => 4, png::ColorType::Rgb => 3, png::ColorType::GrayscaleAlpha => 2, png::ColorType::Grayscale => 1, _ => return Err("unsupported signature image colour type".into()) };
    let (mut rgb, mut alpha) = (Vec::with_capacity(w * h * 3), Vec::with_capacity(w * h));
    for px in buf[..w * h * ch].chunks(ch) {
        match ch { 4 => { rgb.extend_from_slice(&px[..3]); alpha.push(px[3]); } 3 => { rgb.extend_from_slice(px); alpha.push(255); } 2 => { rgb.extend_from_slice(&[px[0]; 3]); alpha.push(px[1]); } _ => { rgb.extend_from_slice(&[px[0]; 3]); alpha.push(255); } }
    }
    let z = |d: &[u8]| { let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default()); e.write_all(d).unwrap(); e.finish().unwrap() };
    let smask = doc.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, z(&alpha)));
    let img = doc.add_object(Stream::new(dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "FlateDecode", "SMask" => smask }, z(&rgb)));
    Ok((img, w as f64, h as f64))
}

/// Draws the values onto the original PDF and returns the flattened file. The original page
/// content is wrapped in q/Q so its graphics state cannot displace the stamps.
pub fn stamp(pdf: &[u8], stamps: &[Stamp]) -> Result<Vec<u8>, String> {
    let infos = inspect(pdf)?;
    let mut doc = load(pdf)?;
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
    let sigfont = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Times-Italic", "Encoding" => "WinAnsiEncoding" });
    for (pi, pid) in pages.iter().enumerate() {
        let on_page: Vec<&Stamp> = stamps.iter().filter(|s| s.page as usize == pi + 1).collect();
        if on_page.is_empty() { continue; }
        let info = infos[pi]; let (dw, dh) = info.display();
        let mut ops = String::new(); let mut images: Vec<(String, ObjectId)> = vec![];
        for (n, s) in on_page.iter().enumerate() {
            let (bw, bh) = (s.w * dw, s.h * dh);
            let m = info.field_matrix(s.x, s.y, s.h);
            ops.push_str(&format!("q {:.6} {:.6} {:.6} {:.6} {:.4} {:.4} cm\n", m[0], m[1], m[2], m[3], m[4], m[5]));
            if s.mask { ops.push_str(&format!("q 1 1 1 rg 0 0 {:.3} {:.3} re f Q\n", bw, bh)); }
            match &s.value {
                Value::Check(on) => {
                    let side = bw.min(bh); let ox = if s.mask { 0.0 } else { (bw - side) / 2.0 }; let oy = (bh - side) / 2.0; // masked (tag) boxes: tick at the start, like the tag
                    if s.kind == "radio" {
                        let (cx, cy, r) = (ox + side / 2.0, oy + side / 2.0, side * 0.42); let k = 0.5523 * r;
                        let circle = |r: f64, k: f64| format!("{:.3} {:.3} m {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c {:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c ",
                            cx + r, cy, cx + r, cy + k, cx + k, cy + r, cx, cy + r, cx - k, cy + r, cx - r, cy + k, cx - r, cy, cx - r, cy - k, cx - k, cy - r, cx, cy - r, cx + k, cy - r, cx + r, cy - k, cx + r, cy);
                        ops.push_str(&format!("0.15 0.15 0.15 RG 0.8 w {}S\n", circle(r, k)));
                        if *on { ops.push_str(&format!("0.1 0.1 0.1 rg {}f\n", circle(r * 0.5, k * 0.5))); }
                    } else {
                        ops.push_str(&format!("0.15 0.15 0.15 RG 0.8 w {:.3} {:.3} {:.3} {:.3} re S\n", ox + 0.5, oy + 0.5, side - 1.0, side - 1.0));
                        if *on { ops.push_str(&format!("0.1 0.1 0.1 RG {:.3} w 1 J 1 j {:.3} {:.3} m {:.3} {:.3} l {:.3} {:.3} l S\n", (side * 0.12).max(1.0), ox + side * 0.2, oy + side * 0.52, ox + side * 0.42, oy + side * 0.28, ox + side * 0.8, oy + side * 0.76)); }
                    }
                }
                Value::Signature { png: Some(bytes), .. } => {
                    let (img, iw, ih) = png_xobject(&mut doc, bytes)?;
                    let scale = (bw / iw).min(bh / ih); let (w, h) = (iw * scale, ih * scale);
                    let name = format!("WDSig{n}"); images.push((name.clone(), img));
                    ops.push_str(&format!("q {:.4} 0 0 {:.4} {:.4} {:.4} cm /{} Do Q\n", w, h, (bw - w) / 2.0, (bh - h) / 2.0, name));
                }
                Value::Signature { typed, .. } => {
                    let t = typed.clone().unwrap_or_default(); let size = fit(&t, bw * 0.95, bh, bh * 0.75);
                    ops.push_str(&format!("BT /WDSign {:.2} Tf 0.05 0.12 0.35 rg {:.3} {:.3} Td {} Tj ET\n", size, 2.0, (bh - size * 0.7) / 2.0, pdf_string(&t)));
                }
                Value::Text(t) if t.is_empty() => {}
                Value::Text(t) => {
                    let size = fit(t, bw, bh, s.font_size);
                    ops.push_str(&format!("BT /WDHelv {:.2} Tf 0.08 0.08 0.08 rg {:.3} {:.3} Td {} Tj ET\n", size, 1.5, (bh - size * 0.72) / 2.0, pdf_string(t)));
                }
            }
            ops.push_str("Q\n");
        }
        // Resources: copy (inherited or indirect) into the page so we can add our names.
        let mut res = match inherited(&doc, *pid, b"Resources") { Some(Object::Dictionary(d)) => d, _ => lopdf::Dictionary::new() };
        let mut fonts = match res.get(b"Font") { Ok(Object::Dictionary(d)) => d.clone(), Ok(Object::Reference(r)) => doc.get_dictionary(*r).map(|d| d.clone()).unwrap_or_default(), _ => lopdf::Dictionary::new() };
        fonts.set("WDHelv", font); fonts.set("WDSign", sigfont); res.set("Font", fonts);
        if !images.is_empty() {
            let mut xo = match res.get(b"XObject") { Ok(Object::Dictionary(d)) => d.clone(), Ok(Object::Reference(r)) => doc.get_dictionary(*r).map(|d| d.clone()).unwrap_or_default(), _ => lopdf::Dictionary::new() };
            for (n, id) in &images { xo.set(n.as_bytes().to_vec(), *id); } res.set("XObject", xo);
        }
        let pre = doc.add_object(Stream::new(lopdf::Dictionary::new(), b"q\n".to_vec()));
        let post = doc.add_object(Stream::new(lopdf::Dictionary::new(), format!("Q\n{ops}").into_bytes()));
        let page = doc.get_dictionary_mut(*pid).map_err(|e| e.to_string())?;
        let mut contents = vec![Object::Reference(pre)];
        match page.get(b"Contents") { Ok(Object::Array(a)) => contents.extend(a.iter().cloned()), Ok(o @ Object::Reference(_)) => contents.push(o.clone()), _ => {} }
        contents.push(Object::Reference(post));
        page.set("Contents", Object::Array(contents)); page.set("Resources", res);
    }
    let mut out = Vec::new(); doc.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Appends the pages of `extra` (e.g. the completion certificate) to `base`.
pub fn append(base: &[u8], extra: &[u8]) -> Result<Vec<u8>, String> {
    let mut a = load(base)?; let mut b = load(extra)?;
    b.renumber_objects_with(a.max_id + 1);
    let b_pages: Vec<ObjectId> = b.get_pages().values().copied().collect();
    // Materialise inheritable attributes before re-parenting.
    for pid in &b_pages {
        let mut add = vec![];
        for key in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] { if b.get_dictionary(*pid).map(|d| d.get(key).is_err()).unwrap_or(false) { if let Some(v) = inherited(&b, *pid, key) { add.push((key.to_vec(), v)); } } }
        if let Ok(d) = b.get_dictionary_mut(*pid) { for (k, v) in add { d.set(k, v); } }
    }
    a.max_id = a.max_id.max(b.max_id);
    let a_pages = a.catalog().map_err(|e| e.to_string())?.get(b"Pages").and_then(|p| p.as_reference()).map_err(|e| e.to_string())?;
    for (id, obj) in b.objects.into_iter() { if b_pages.contains(&id) || !matches!(&obj, Object::Dictionary(d) if d.get(b"Type").map(|t| t.as_name().map(|n| n == b"Catalog" || n == b"Pages").unwrap_or(false)).unwrap_or(false)) { a.objects.insert(id, obj); } }
    for pid in &b_pages { if let Ok(d) = a.get_dictionary_mut(*pid) { d.set("Parent", a_pages); } }
    let root = a.get_dictionary_mut(a_pages).map_err(|e| e.to_string())?;
    let mut kids = root.get(b"Kids").and_then(|k| k.as_array()).cloned().unwrap_or_default();
    kids.extend(b_pages.iter().map(|p| Object::Reference(*p)));
    // /Count is the number of leaf pages under this node, not the number of kids: base PDFs often
    // have nested /Pages nodes, so add the appended pages to the existing total.
    let before = root.get(b"Count").ok().and_then(num).map(|c| c as i64).unwrap_or(0);
    let n = before + b_pages.len() as i64; root.set("Kids", kids); root.set("Count", n);
    let mut out = Vec::new(); a.save_to(&mut out).map_err(|e| e.to_string())?; Ok(out)
}

/// Builds a fixture PDF (used by tests and the accuracy check) with the given (width, height, rotate) pages, each with a marker
/// rectangle at a known displayed position (fractions 0.25,0.40 size 0.30x0.05).
#[cfg(test)]
mod append_tests {
    use super::*;
    #[test]
    fn mask_paints_white_box_even_without_a_value() {
        let src = sample_pdf(&[(612.0, 792.0, 0)]);
        let out = stamp(&src, &[Stamp { page: 1, x: 0.1, y: 0.1, w: 0.3, h: 0.03, kind: "text".into(), value: Value::Text(String::new()), font_size: 11.0, mask: true }]).unwrap();
        let d = load(&out).unwrap(); let pid = *d.get_pages().values().next().unwrap();
        let content = String::from_utf8_lossy(&d.get_page_content(pid)).to_string();
        assert!(content.contains("1 1 1 rg"), "mask fill missing");
        assert!(!content.contains("NaN"));
    }
    #[test]
    fn append_keeps_leaf_count_for_nested_page_trees() {
        // Base: root /Pages -> one intermediate /Pages node holding 3 pages.
        let base = sample_pdf(&[(612.0, 792.0, 0), (612.0, 792.0, 0), (612.0, 792.0, 0)]);
        let mut d = load(&base).unwrap();
        let root_id = d.catalog().unwrap().get(b"Pages").unwrap().as_reference().unwrap();
        let kids = d.get_dictionary(root_id).unwrap().get(b"Kids").unwrap().as_array().unwrap().clone();
        let mid = d.add_object(dictionary! { "Type" => "Pages", "Parent" => root_id, "Kids" => kids.clone(), "Count" => 3 });
        for k in &kids { if let Ok(pd) = d.get_dictionary_mut(k.as_reference().unwrap()) { pd.set("Parent", mid); } }
        if let Ok(r) = d.get_dictionary_mut(root_id) { r.set("Kids", vec![Object::Reference(mid)]); r.set("Count", 3); }
        let mut nested = Vec::new(); d.save_to(&mut nested).unwrap();
        let out = append(&nested, &sample_pdf(&[(612.0, 792.0, 0), (612.0, 792.0, 0)])).unwrap();
        let o = load(&out).unwrap();
        let rid = o.catalog().unwrap().get(b"Pages").unwrap().as_reference().unwrap();
        assert_eq!(o.get_dictionary(rid).unwrap().get(b"Count").unwrap().as_i64().unwrap(), 5);
        assert_eq!(o.get_pages().len(), 5);
    }
}

pub fn sample_pdf(pages: &[(f64, f64, i64)]) -> Vec<u8> { sample_pdf_with_crop(&pages.iter().map(|p| (p.0, p.1, p.2, None)).collect::<Vec<_>>()) }
/// Same, with an optional CropBox per page.
pub fn sample_pdf_with_crop(pages: &[(f64, f64, i64, Option<[f64; 4]>)]) -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id(); let mut kids = vec![];
    for (w, h, rot, crop) in pages {
        // Marker: the displayed rectangle (0.25, 0.40, 0.30 × 0.05) outlined in red, drawn through
        // the same mapping the stamper uses — a visual target for placement tests.
        let b = crop.unwrap_or([0.0, 0.0, *w, *h]);
        let info = PageInfo { llx: b[0], lly: b[1], urx: b[2], ury: b[3], rotate: *rot };
        let (dw, dh) = info.display();
        let pts = [(0.25, 0.40), (0.55, 0.40), (0.55, 0.45), (0.25, 0.45)].map(|(fx, fy)| info.to_user(fx * dw, fy * dh));
        let ops = format!("1 0 0 RG 1 w {:.3} {:.3} m {:.3} {:.3} l {:.3} {:.3} l {:.3} {:.3} l h S\n", pts[0].0, pts[0].1, pts[1].0, pts[1].1, pts[2].0, pts[2].1, pts[3].0, pts[3].1);
        let content = doc.add_object(Stream::new(lopdf::Dictionary::new(), ops.into_bytes()));
        let p = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), Object::Real(*w), Object::Real(*h)], "Rotate" => *rot, "Contents" => content });
        if let Some(c) = crop { if let Ok(d) = doc.get_dictionary_mut(p) { d.set("CropBox", c.iter().map(|v| Object::Real(*v)).collect::<Vec<_>>()); } }
        kids.push(Object::Reference(p));
    }
    let n = kids.len() as i64;
    doc.objects.insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => n }));
    let cat = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat);
    let mut out = Vec::new(); doc.save_to(&mut out).unwrap(); out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    #[test] fn inspect_reads_sizes_and_rotation() {
        let p = inspect(&sample_pdf(&[(595.0, 842.0, 0), (612.0, 792.0, 90), (842.0, 595.0, 270)])).unwrap();
        assert_eq!(p.len(), 3); assert_eq!(p[1].rotate, 90); assert_eq!(p[1].display(), (792.0, 612.0)); assert_eq!(p[2].display(), (595.0, 842.0));
    }
    #[test] fn corners_map_for_every_rotation() {
        for rot in [0, 90, 180, 270] {
            let i = PageInfo { llx: 0.0, lly: 0.0, urx: 600.0, ury: 800.0, rotate: rot };
            let (dw, dh) = i.display();
            // the displayed top-left corner must be the user-space corner the viewer shows top-left
            let expect = match rot { 0 => (0.0, 800.0), 90 => (0.0, 0.0), 180 => (600.0, 0.0), _ => (600.0, 800.0) };
            assert_eq!(i.to_user(0.0, 0.0), expect, "rot {rot}");
            let (ux, uy) = i.to_user(dw, dh); assert!((0.0..=600.0).contains(&ux) && (0.0..=800.0).contains(&uy));
        }
    }
    #[test] fn append_adds_pages() { let a = sample_pdf(&[(595.0, 842.0, 0)]); let b = sample_pdf(&[(612.0, 792.0, 0), (612.0, 792.0, 90)]); let m = append(&a, &b).unwrap(); let p = inspect(&m).unwrap(); assert_eq!(p.len(), 3); assert_eq!(p[2].rotate, 90); }
    #[test] fn winansi_escaping() { assert_eq!(pdf_string("a(b)\\ €"), "(a\\(b\\)\\\\ \\200)"); assert_eq!(pdf_string("日"), "(?)"); }
    #[test] fn stamp_rejects_garbage_and_keeps_pages() {
        assert!(stamp(b"not a pdf", &[]).is_err());
        let src = sample_pdf(&[(595.0, 842.0, 0), (612.0, 792.0, 90)]);
        let out = stamp(&src, &[Stamp { page: 2, x: 0.25, y: 0.4, w: 0.3, h: 0.05, kind: "text".into(), value: Value::Text("Hello (world)".into()), font_size: 11.0, mask: false }]).unwrap();
        assert_eq!(inspect(&out).unwrap().len(), 2);
    }
}
