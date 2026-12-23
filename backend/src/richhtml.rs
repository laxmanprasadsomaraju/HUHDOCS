//! Rich HTML renderer: Tiptap/ProseMirror JSON → print-ready HTML for Gotenberg (Chromium),
//! previews, deal rooms and the recipient signing view.
//!
//! Unlike `render::to_blocks` (used by the dependency-free fallback PDF writer) this keeps
//! marks, fonts, colours, alignment, images, columns, merged table cells, fields, headers,
//! footers, page numbers, watermarks, cover pages and landscape sections.
//!
//! Security: every text value is HTML-escaped; CSS values coming from the document are
//! accepted only if they match a strict allow-list pattern; links are limited to
//! http(s)/mailto/tel; images to http(s), data:image/* and our own `/api/v1/files/{uuid}`
//! (which callers resolve to data URIs through `assets`, so the renderer never fetches).
use crate::render::{esc, substitute};
use serde_json::{Map, Value};
use std::collections::HashMap;

pub struct Ctx<'a> {
    pub vars: &'a Map<String, Value>,
    pub assets: &'a HashMap<String, String>,
}

fn s<'a>(n: &'a Value, p: &str) -> Option<&'a str> { n.pointer(p).and_then(|v| v.as_str()) }

/// CSS value allow-list (colours, lengths, font stacks, line heights). Anything else is dropped.
pub fn css_ok(v: &str) -> bool {
    v.len() <= 80 && regex::Regex::new(r#"^[#a-zA-Z0-9 .,%()'"\-]+$"#).unwrap().is_match(v)
        && !v.to_ascii_lowercase().contains("url(") && !v.to_ascii_lowercase().contains("expression")
}
fn safe_href(h: &str) -> Option<String> {
    let l = h.trim().to_ascii_lowercase();
    if l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:") || l.starts_with("tel:") { Some(esc(h.trim())) } else { None }
}
/// Extract our own file id from `/api/v1/files/{uuid}` (absolute or relative).
pub fn file_id(src: &str) -> Option<String> {
    let re = regex::Regex::new(r"/api/v1/files/([0-9a-fA-F-]{36})(?:$|[?#])").unwrap();
    re.captures(src).map(|c| c[1].to_lowercase())
}
fn safe_img(src: &str, ctx: &Ctx) -> Option<String> {
    if let Some(id) = file_id(src) { return ctx.assets.get(&id).cloned(); }
    let l = src.trim().to_ascii_lowercase();
    if l.starts_with("https://") || l.starts_with("http://") { return Some(esc(src.trim())); }
    if l.starts_with("data:image/png;") || l.starts_with("data:image/jpeg;") || l.starts_with("data:image/gif;") || l.starts_with("data:image/webp;") { return Some(src.trim().replace('"', "")); }
    None
}

/// Collect image file ids referenced by the document so callers can load them as data URIs.
pub fn referenced_files(doc: &Value) -> Vec<String> {
    let mut out = vec![];
    fn walk(n: &Value, out: &mut Vec<String>) {
        if n.get("type").and_then(|t| t.as_str()) == Some("image") { if let Some(id) = n.pointer("/attrs/src").and_then(|v| v.as_str()).and_then(file_id) { out.push(id); } }
        if let Some(a) = n.get("content").and_then(|c| c.as_array()) { for c in a { walk(c, out); } }
    }
    walk(doc, &mut out); out.sort(); out.dedup(); out
}

fn text_with_marks(n: &Value, ctx: &Ctx) -> String {
    let mut t = esc(&substitute(n.get("text").and_then(|t| t.as_str()).unwrap_or(""), ctx.vars));
    if let Some(marks) = n.get("marks").and_then(|m| m.as_array()) {
        for m in marks {
            let a = m.get("attrs").cloned().unwrap_or(Value::Null);
            t = match m.get("type").and_then(|x| x.as_str()).unwrap_or("") {
                "bold" => format!("<strong>{t}</strong>"),
                "italic" => format!("<em>{t}</em>"),
                "underline" => format!("<u>{t}</u>"),
                "strike" => format!("<s>{t}</s>"),
                // tracked changes / redline: author is escaped; the colours come from print CSS
                "insertion" => format!("<ins class=\"tc-ins\" title=\"Inserted by {}\">{t}</ins>", esc(a.get("author").and_then(|x| x.as_str()).unwrap_or(""))),
                "deletion" => format!("<del class=\"tc-del\" title=\"Deleted by {}\">{t}</del>", esc(a.get("author").and_then(|x| x.as_str()).unwrap_or(""))),
                "commentAnchor" => t,
                "code" => format!("<code>{t}</code>"),
                "subscript" => format!("<sub>{t}</sub>"),
                "rubyText" => match a.get("rt").and_then(|r| r.as_str()) { Some(rt) => format!("<ruby>{t}<rt>{}</rt></ruby>", esc(rt)), None => t },
                "superscript" => format!("<sup>{t}</sup>"),
                "link" => match a.get("href").and_then(|h| h.as_str()).and_then(safe_href) { Some(h) => format!("<a href=\"{h}\">{t}</a>"), None => t },
                "highlight" => { let c = a.get("color").and_then(|c| c.as_str()).filter(|c| css_ok(c)).unwrap_or("#fff3a3"); format!("<mark style=\"background:{c}\">{t}</mark>") }
                "textStyle" => {
                    let mut st = String::new();
                    for (k, css) in [("color", "color"), ("fontFamily", "font-family"), ("fontSize", "font-size"), ("lineHeight", "line-height"), ("backgroundColor", "background-color")] {
                        if let Some(v) = a.get(k).and_then(|v| v.as_str()).filter(|v| css_ok(v)) { st.push_str(&format!("{css}:{v};")); }
                    }
                    if st.is_empty() { t } else { format!("<span style=\"{}\">{t}</span>", esc(&st)) }
                }
                _ => t,
            };
        }
    }
    t
}

fn inline(n: &Value, ctx: &Ctx) -> String {
    let mut out = String::new();
    if let Some(arr) = n.get("content").and_then(|c| c.as_array()) {
        for c in arr {
            match c.get("type").and_then(|t| t.as_str()).unwrap_or("") {
                "text" => out.push_str(&text_with_marks(c, ctx)),
                "hardBreak" => out.push_str("<br>"),
                "variable" => { let name = s(c, "/attrs/name").unwrap_or(""); out.push_str(&format!("<span class=\"var\">{}</span>", esc(&substitute(&format!("{{{{{name}}}}}"), ctx.vars)))); }
                "inlineMath" => out.push_str(&format!("<code class=\"math\">{}</code>", esc(s(c, "/attrs/latex").unwrap_or("")))),
                "mention" => out.push_str(&format!("<span class=\"mention\">@{}</span>", esc(s(c, "/attrs/label").or(s(c, "/attrs/id")).unwrap_or("")))),
                "image" => out.push_str(&image(c, ctx)),
                _ => out.push_str(&inline(c, ctx)),
            }
        }
    }
    out
}

fn block_style(n: &Value) -> String {
    let mut st = String::new();
    if let Some(a) = s(n, "/attrs/textAlign").filter(|a| ["left", "right", "center", "justify"].contains(a)) { st.push_str(&format!("text-align:{a};")); }
    if let Some(lh) = s(n, "/attrs/lineHeight").filter(|v| css_ok(v)) { st.push_str(&format!("line-height:{lh};")); }
    if st.is_empty() { String::new() } else { format!(" style=\"{st}\"") }
}

fn image(n: &Value, ctx: &Ctx) -> String {
    let Some(src) = s(n, "/attrs/src").and_then(|x| safe_img(x, ctx)) else { return "<div class=\"img-missing\">[Image unavailable]</div>".into() };
    let alt = esc(s(n, "/attrs/alt").unwrap_or(""));
    let width = n.pointer("/attrs/width").and_then(|w| w.as_f64().or_else(|| w.as_str().and_then(|x| x.trim_end_matches("px").parse().ok()))).map(|w| format!("width:{}px;max-width:100%;", w.clamp(16.0, 2000.0) as u32)).unwrap_or_else(|| "max-width:100%;".into());
    let align = match s(n, "/attrs/align").unwrap_or("center") { "left" => "margin:6pt auto 6pt 0;", "right" => "margin:6pt 0 6pt auto;", _ => "margin:6pt auto;" };
    let cap = s(n, "/attrs/caption").filter(|c| !c.is_empty()).map(|c| format!("<figcaption>{}</figcaption>", esc(&substitute(c, ctx.vars)))).unwrap_or_default();
    format!("<figure style=\"{align}{width}\"><img src=\"{src}\" alt=\"{alt}\" style=\"width:100%\">{cap}</figure>")
}

fn field_box(label: &str, value: Option<&str>, kind: &str, required: bool, role: &str) -> String {
    let req = if required { "<span class=\"req\">*</span>" } else { "" };
    let who = if role.is_empty() { String::new() } else { format!("<span class=\"who\">{}</span>", esc(role)) };
    let body = match (kind, value) {
        ("checkbox", v) => format!("<span class=\"cb\">{}</span>", if matches!(v, Some("true") | Some("yes") | Some("on")) { "&#10003;" } else { "&nbsp;" }),
        (_, Some(v)) if !v.is_empty() => format!("<span class=\"val\">{}</span>", esc(v)),
        _ => "<span class=\"blank\"></span>".into(),
    };
    format!("<div class=\"field\"><span class=\"lbl\">{}{req}</span>{body}{who}</div>", esc(label))
}

fn node(n: &Value, ctx: &Ctx, out: &mut String) {
    let ty = n.get("type").and_then(|t| t.as_str()).unwrap_or("");
    match ty {
        "doc" | "column" | "section" => children(n, ctx, out),
        "paragraph" => { let i = inline(n, ctx); out.push_str(&format!("<p{}>{}</p>", block_style(n), if i.is_empty() { "&nbsp;".into() } else { i })); }
        "heading" => { let l = n.pointer("/attrs/level").and_then(|l| l.as_u64()).unwrap_or(2).clamp(1, 6); out.push_str(&format!("<h{l}{}>{}</h{l}>", block_style(n), inline(n, ctx))); }
        "blockquote" => { out.push_str("<blockquote>"); children(n, ctx, out); out.push_str("</blockquote>"); }
        "codeBlock" => out.push_str(&format!("<pre><code>{}</code></pre>", inline(n, ctx))),
        "horizontalRule" => out.push_str("<hr>"),
        "bulletList" => { out.push_str("<ul>"); children(n, ctx, out); out.push_str("</ul>"); }
        "orderedList" => { let start = n.pointer("/attrs/start").and_then(|v| v.as_u64()).unwrap_or(1); out.push_str(&format!("<ol start=\"{start}\">")); children(n, ctx, out); out.push_str("</ol>"); }
        "listItem" => { out.push_str("<li>"); children(n, ctx, out); out.push_str("</li>"); }
        "taskList" => { out.push_str("<ul class=\"tasks\">"); children(n, ctx, out); out.push_str("</ul>"); }
        "taskItem" => { let c = n.pointer("/attrs/checked").and_then(|v| v.as_bool()).unwrap_or(false); out.push_str(&format!("<li><span class=\"cb\">{}</span><div>", if c { "&#10003;" } else { "&nbsp;" })); children(n, ctx, out); out.push_str("</div></li>"); }
        "image" => out.push_str(&image(n, ctx)),
        "table" => table(n, ctx, out),
        "columns" => {
            let cols = n.get("content").and_then(|c| c.as_array()).map(|c| c.len()).unwrap_or(2).clamp(1, 4);
            let tmpl = s(n, "/attrs/widths").filter(|w| regex::Regex::new(r"^(\d{1,3}(fr|%) ?){1,4}$").unwrap().is_match(w)).map(String::from).unwrap_or_else(|| vec!["1fr"; cols].join(" "));
            out.push_str(&format!("<div class=\"cols\" style=\"grid-template-columns:{tmpl}\">"));
            if let Some(a) = n.get("content").and_then(|c| c.as_array()) { for c in a { out.push_str("<div class=\"col\">"); node(c, ctx, out); out.push_str("</div>"); } }
            out.push_str("</div>");
        }
        "conditional" => { if crate::render::cond_holds_pub(n.get("attrs").unwrap_or(&Value::Null), ctx.vars) { children(n, ctx, out) } }
        "coverPage" => {
            let bg = s(n, "/attrs/background").filter(|c| css_ok(c)).unwrap_or("transparent");
            out.push_str(&format!("<section class=\"cover\" style=\"background:{bg}\">"));
            if let Some(img) = s(n, "/attrs/image").and_then(|x| safe_img(x, ctx)) { out.push_str(&format!("<img class=\"cover-img\" src=\"{img}\" alt=\"\">")); }
            children(n, ctx, out); out.push_str("</section>");
        }
        "sectionBreak" => {
            // Closes the current named-page section and opens one with the requested orientation.
            let o = if s(n, "/attrs/orientation") == Some("landscape") { "landscape" } else { "portrait" };
            out.push_str(&format!("</div><div class=\"sec sec-{o}\">"));
        }
        "pageBreak" => out.push_str("<div class=\"pb\"></div>"),
        "pricingTable" => {
            out.push_str("<table class=\"pricing\"><thead><tr><th>Item</th><th class=\"num\">Qty</th><th class=\"num\">Unit price</th><th class=\"num\">Amount</th></tr></thead><tbody>");
            if let Some(rows) = n.pointer("/attrs/rows").and_then(|r| r.as_array()) {
                for r in rows {
                    let c: Vec<String> = r.as_array().map(|c| c.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect()).unwrap_or_default();
                    out.push_str("<tr>"); for (j, v) in c.iter().enumerate() { out.push_str(&format!("<td{}>{}</td>", if j > 0 { " class=\"num\"" } else { "" }, esc(v))); } out.push_str("</tr>");
                }
            }
            out.push_str("</tbody>");
            if let Some(t) = s(n, "/attrs/total") { out.push_str(&format!("<tfoot><tr><td colspan=\"3\">Total</td><td class=\"num\">{}</td></tr></tfoot>", esc(t))); }
            out.push_str("</table>");
            if let Some(note) = s(n, "/attrs/note") { out.push_str(&format!("<p class=\"small\">{}</p>", esc(note))); }
        }
        "signatureField" | "initialsField" => {
            let role = substitute(s(n, "/attrs/role").unwrap_or("Signer"), ctx.vars);
            let cls = if ty == "initialsField" { "sig initials" } else { "sig" };
            match (s(n, "/attrs/signedBy"), s(n, "/attrs/signedDetail")) {
                (Some(by), Some(det)) => {
                    let mark = s(n, "/attrs/image").filter(|i| i.starts_with("data:image/png;")).map(|i| format!("<img class=\"sig-img\" src=\"{}\" alt=\"signature\">", i.replace('"', ""))).unwrap_or_else(|| format!("<div class=\"sig-name\">{}</div>", esc(by)));
                    out.push_str(&format!("<div class=\"{cls}\">{mark}<span>{} — {}</span></div>", esc(&role), esc(det)));
                }
                _ => out.push_str(&format!("<div class=\"{cls} pending\"><span>{}{}</span></div>", esc(&role), if ty == "initialsField" { " (initials)" } else { "" })),
            }
        }
        "formField" => {
            let label = substitute(s(n, "/attrs/label").unwrap_or("Field"), ctx.vars);
            out.push_str(&field_box(&label, s(n, "/attrs/value"), s(n, "/attrs/kind").unwrap_or("text"), n.pointer("/attrs/required").and_then(|v| v.as_bool()).unwrap_or(false), s(n, "/attrs/role").unwrap_or("")));
        }
        "approvalBlock" => {
            let who = esc(s(n, "/attrs/approver").unwrap_or("Approver"));
            match s(n, "/attrs/decision") {
                Some(d) => out.push_str(&format!("<div class=\"approval\"><strong>{}</strong> by {who} {}</div>", esc(d), esc(s(n, "/attrs/decidedAt").unwrap_or("")))),
                None => out.push_str(&format!("<div class=\"approval pending\">Internal approval required: {who}</div>")),
            }
        }
        "paymentBlock" => out.push_str("<div class=\"payment\">Payment is collected online after signing, according to the quote's payment schedule.</div>"),
        "audio" | "twitch" => { let src = s(n, "/attrs/src").unwrap_or(""); let what = if n["type"] == "audio" { "Audio" } else { "Twitch video" }; out.push_str(&match safe_href(src) { Some(h) => format!("<p class=\"embed\">{what}: <a href=\"{h}\">{h}</a></p>"), None => format!("<p class=\"embed\">[{what}]</p>") }); }
        "video" | "youtube" => { let src = s(n, "/attrs/src").unwrap_or(""); out.push_str(&match safe_href(src) { Some(h) => format!("<p class=\"embed\">Video: <a href=\"{h}\">{h}</a></p>"), None => "<p class=\"embed\">[Video]</p>".into() }); }
        "details" => { out.push_str("<div class=\"details\">"); children(n, ctx, out); out.push_str("</div>"); }
        "detailsSummary" => out.push_str(&format!("<p class=\"details-summary\"><strong>{}</strong></p>", inline(n, ctx))),
        "detailsContent" => { out.push_str("<div class=\"details-content\">"); children(n, ctx, out); out.push_str("</div>"); }
        // KaTeX is rendered in the browser; the PDF shows the formula source (documented limitation)
        "blockMath" => out.push_str(&format!("<p class=\"math\"><code>{}</code></p>", esc(s(n, "/attrs/latex").unwrap_or("")))),
        "tableOfContentsBlock" => {
            out.push_str("<nav class=\"toc\"><p><strong>Contents</strong></p>");
            let hs = HEADINGS.with(|h| h.borrow().clone());
            for (level, text) in hs { out.push_str(&format!("<p class=\"toc-l{level}\" style=\"margin-left:{}pt\">{}</p>", (level.saturating_sub(1)) * 12, esc(&substitute(&text, ctx.vars)))); }
            out.push_str("</nav>");
        }
        _ => { if n.get("content").is_some() { children(n, ctx, out) } else if n.get("text").is_some() { out.push_str(&text_with_marks(n, ctx)) } }
    }
}

fn table(n: &Value, ctx: &Ctx, out: &mut String) {
    let rows = n.get("content").and_then(|c| c.as_array()).cloned().unwrap_or_default();
    // colgroup from the first row's colwidth attributes (Tiptap column resizing)
    let mut widths = vec![];
    if let Some(first) = rows.first().and_then(|r| r.get("content")).and_then(|c| c.as_array()) {
        for c in first {
            let span = c.pointer("/attrs/colspan").and_then(|v| v.as_u64()).unwrap_or(1);
            let cw = c.pointer("/attrs/colwidth").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            for i in 0..span { widths.push(cw.get(i as usize).and_then(|w| w.as_u64())); }
        }
    }
    out.push_str("<table class=\"doc-table\">");
    if widths.iter().any(|w| w.is_some()) {
        out.push_str("<colgroup>"); for w in &widths { match w { Some(px) => out.push_str(&format!("<col style=\"width:{}px\">", (*px).min(2000))), None => out.push_str("<col>") } } out.push_str("</colgroup>");
    }
    let is_header_row = |r: &Value| r.get("content").and_then(|c| c.as_array()).map(|c| !c.is_empty() && c.iter().all(|x| x.get("type").and_then(|t| t.as_str()) == Some("tableHeader"))).unwrap_or(false);
    let mut i = 0;
    if rows.first().map(is_header_row).unwrap_or(false) {
        // <thead> is repeated by Chromium on every page the table spans.
        out.push_str("<thead>"); while i < rows.len() && is_header_row(&rows[i]) { row(&rows[i], ctx, out); i += 1; } out.push_str("</thead>");
    }
    out.push_str("<tbody>"); for r in &rows[i..] { row(r, ctx, out); } out.push_str("</tbody></table>");
}
fn row(r: &Value, ctx: &Ctx, out: &mut String) {
    out.push_str("<tr>");
    if let Some(cells) = r.get("content").and_then(|c| c.as_array()) {
        for c in cells {
            let tag = if c.get("type").and_then(|t| t.as_str()) == Some("tableHeader") { "th" } else { "td" };
            let mut attrs = String::new();
            if let Some(cs) = c.pointer("/attrs/colspan").and_then(|v| v.as_u64()).filter(|v| *v > 1) { attrs.push_str(&format!(" colspan=\"{}\"", cs.min(50))); }
            if let Some(rs) = c.pointer("/attrs/rowspan").and_then(|v| v.as_u64()).filter(|v| *v > 1) { attrs.push_str(&format!(" rowspan=\"{}\"", rs.min(500))); }
            if let Some(bg) = s(c, "/attrs/backgroundColor").filter(|v| css_ok(v)) { attrs.push_str(&format!(" style=\"background:{bg}\"")); }
            out.push_str(&format!("<{tag}{attrs}>")); children(c, ctx, out); out.push_str(&format!("</{tag}>"));
        }
    }
    out.push_str("</tr>");
}
fn children(n: &Value, ctx: &Ctx, out: &mut String) { if let Some(a) = n.get("content").and_then(|c| c.as_array()) { for c in a { node(c, ctx, out); } } }

thread_local! { static HEADINGS: std::cell::RefCell<Vec<(usize, String)>> = const { std::cell::RefCell::new(Vec::new()) }; }

pub fn body_html(doc: &Value, ctx: &Ctx) -> String {
    // headings of the whole document, for table-of-contents blocks anywhere in it
    let mut hs = vec![]; collect_headings(doc, &mut hs); HEADINGS.with(|h| *h.borrow_mut() = hs);
    let mut out = String::new(); node(doc, ctx, &mut out); out
}

fn text_of(n: &Value, out: &mut String) {
    if let Some(t) = n.get("text").and_then(|t| t.as_str()) { out.push_str(t); }
    if n.get("type").and_then(|t| t.as_str()) == Some("variable") { if let Some(v) = n.pointer("/attrs/name").and_then(|v| v.as_str()) { out.push_str(&format!("{{{{{v}}}}}")); } }
    if let Some(a) = n.get("content").and_then(|c| c.as_array()) { for c in a { text_of(c, out); } }
}

fn collect_headings(n: &Value, out: &mut Vec<(usize, String)>) {
    if n.get("type").and_then(|t| t.as_str()) == Some("heading") {
        let lvl = n.pointer("/attrs/level").and_then(|l| l.as_u64()).unwrap_or(1) as usize;
        let mut t = String::new(); text_of(n, &mut t); out.push((lvl, t));
        return;
    }
    if let Some(a) = n.get("content").and_then(|c| c.as_array()) { for c in a { collect_headings(c, out); } }
}

fn page_box(page: &Value, key: &str, vars: &Map<String, Value>) -> String {
    // "{page}" / "{pages}" tokens become CSS counters in @page margin boxes (Chromium ≥ 131).
    let raw = page.get(key).and_then(|v| v.as_str()).unwrap_or("");
    if raw.is_empty() { return String::new(); }
    let txt = substitute(raw, vars);
    let mut parts = vec![]; let mut rest = txt.as_str();
    while let Some(i) = rest.find('{') {
        let (pre, post) = rest.split_at(i);
        if !pre.is_empty() { parts.push(format!("\"{}\"", css_str(pre))); }
        if post.starts_with("{pages}") { parts.push("counter(pages)".into()); rest = &post[7..]; }
        else if post.starts_with("{page}") { parts.push("counter(page)".into()); rest = &post[6..]; }
        else { parts.push("\"{\"".into()); rest = &post[1..]; }
    }
    if !rest.is_empty() { parts.push(format!("\"{}\"", css_str(rest))); }
    parts.join(" ")
}
fn css_str(s: &str) -> String { s.chars().filter(|c| !c.is_control()).collect::<String>().replace('\\', "\\\\").replace('"', "\\\"").replace('<', "\\3C ") }

pub fn document_html(title: &str, doc: &Value, ctx: &Ctx, page: &Value, brand: &str, watermark: Option<&str>) -> String {
    let (w, h) = match page.get("size").and_then(|s| s.as_str()).unwrap_or("A4") { "Letter" => ("8.5in".to_string(), "11in".to_string()), "Legal" => ("8.5in".into(), "14in".into()), "A4" => ("210mm".into(), "297mm".into()),
        _ => (format!("{}mm", page.get("width_mm").and_then(|w| w.as_u64()).unwrap_or(210).clamp(50, 1000)), format!("{}mm", page.get("height_mm").and_then(|w| w.as_u64()).unwrap_or(297).clamp(50, 1000))) };
    let landscape = page.get("orientation").and_then(|o| o.as_str()) == Some("landscape");
    let (pw, ph) = if landscape { (h.clone(), w.clone()) } else { (w.clone(), h.clone()) };
    let margin = page.get("margin_mm").and_then(|m| m.as_u64()).unwrap_or(20).min(80);
    let font = page.get("font_family").and_then(|f| f.as_str()).filter(|f| css_ok(f)).unwrap_or("'Inter', 'Helvetica Neue', Arial, sans-serif");
    let font_size = page.get("font_size").and_then(|f| f.as_str()).filter(|f| css_ok(f)).unwrap_or("10.5pt");
    let brand = if css_ok(brand) { brand } else { "#1b1d1c" };
    let header = page_box(page, "header_text", ctx.vars);
    let mut footer = page_box(page, "footer_text", ctx.vars);
    let numbers = page.get("page_numbers").and_then(|v| v.as_bool()).unwrap_or(true);
    if footer.is_empty() && numbers { footer = "\"Page \" counter(page) \" of \" counter(pages)".into(); }
    let first_plain = page.get("cover").and_then(|v| v.as_bool()).unwrap_or(false) || doc.pointer("/content/0/type").and_then(|t| t.as_str()) == Some("coverPage");
    let wm_text = watermark.map(String::from).or_else(|| page.get("watermark_text").and_then(|v| v.as_str()).filter(|v| !v.is_empty()).map(String::from));
    let wm = wm_text.map(|w| format!("<div class=\"wm\">{}</div>", esc(&substitute(&w, ctx.vars)))).unwrap_or_default();
    let body = body_html(doc, ctx);
    let hdr_css = if header.is_empty() { String::new() } else { format!("@top-left {{ content: {header}; font-size:8pt; color:#6b6f70; }}") };
    let ftr_css = if footer.is_empty() { String::new() } else { format!("@bottom-right {{ content: {footer}; font-size:8pt; color:#6b6f70; }}") };
    let first_css = if first_plain { "@page :first { @top-left { content: none } @bottom-right { content: none } }" } else { "" };
    format!(r#"<!doctype html><html><head><meta charset="utf-8"><title>{t}</title><style>
@page {{ size: {pw} {ph}; margin: {margin}mm; {hdr_css} {ftr_css} }}
@page landscape {{ size: {h} {w}; }}
@page portrait {{ size: {w} {h}; }}
ins.tc-ins {{ color: #116a3c; background: #e7f6ec; text-decoration: underline; }}
del.tc-del {{ color: #a1271d; background: #fdecea; text-decoration: line-through; }}
{first_css}
html {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; }}
body {{ font-family: {font}; color:#1b1d1c; font-size:{font_size}; line-height:1.55; margin:0 }}
h1 {{ font-size:22pt; letter-spacing:-.01em; color:{brand}; margin:0 0 10pt }} h2 {{ font-size:15pt; margin:18pt 0 6pt }} h3 {{ font-size:12pt; margin:14pt 0 4pt }} h4,h5,h6 {{ font-size:10.5pt }}
h1,h2,h3,h4 {{ break-after: avoid; page-break-after: avoid }} p {{ margin:0 0 6pt; orphans:3; widows:3 }}
a {{ color:{brand} }} blockquote {{ border-left:3px solid {brand}; margin:8pt 0; padding:2pt 0 2pt 10pt; color:#444 }}
pre {{ background:#f5f5f2; padding:8pt; font-size:9pt; white-space:pre-wrap }}
table {{ width:100%; border-collapse:collapse; margin:8pt 0; page-break-inside:auto }} thead {{ display: table-header-group }} tfoot {{ display: table-footer-group }} tr {{ break-inside:avoid; page-break-inside:avoid }}
th {{ text-align:left; font-weight:600; border-bottom:1.5px solid #1b1d1c; padding:5pt 6pt; vertical-align:top }} td {{ border-bottom:1px solid #e3e3df; padding:5pt 6pt; vertical-align:top }}
td p, th p {{ margin:0 }} .num {{ text-align:right; font-variant-numeric: tabular-nums }}
table.pricing tfoot td {{ font-weight:700; border-top:1.5px solid #1b1d1c; border-bottom:0 }}
figure {{ display:block; break-inside:avoid }} figcaption {{ font-size:8.5pt; color:#6b6f70; text-align:center; margin-top:3pt }}
.cols {{ display:grid; gap:18pt; margin:6pt 0 }} .col > :first-child {{ margin-top:0 }}
ul.tasks {{ list-style:none; padding-left:0 }} ul.tasks li {{ display:flex; gap:6pt; align-items:flex-start }}
.cb {{ display:inline-block; width:10pt; height:10pt; border:1px solid #1b1d1c; font-size:8pt; line-height:10pt; text-align:center; flex:none; margin-top:2pt }}
.field {{ display:flex; align-items:baseline; gap:8pt; margin:6pt 0; break-inside:avoid }} .field .lbl {{ font-size:9pt; color:#55595a; min-width:90pt }}
.field .blank {{ flex:1; border-bottom:1px solid #1b1d1c; height:12pt; min-width:120pt }} .field .val {{ border-bottom:1px solid #1b1d1c; padding:0 4pt }} .field .who {{ font-size:7.5pt; color:#8a8e8f }} .req {{ color:#b42318 }}
.sig {{ margin-top:30pt; border-top:1px solid #1b1d1c; width:60%; padding-top:4pt; font-size:9pt; color:#55595a; break-inside:avoid }}
.sig.initials {{ width:25% }} .sig .sig-name {{ font-family: "Brush Script MT","Segoe Script",cursive; font-size:18pt; color:#111; margin:-36pt 0 14pt }}
.sig .sig-img {{ height:40pt; margin:-46pt 0 6pt; display:block }}
.approval, .payment {{ border:1px solid #d9d9d4; border-radius:4pt; padding:6pt 8pt; font-size:9pt; margin:8pt 0; break-inside:avoid }}
.var {{ }} .mention {{ color:{brand} }} .small {{ font-size:8.5pt; color:#55595a }} .img-missing, .embed {{ color:#6b6f70; font-size:9pt }}
.pb {{ break-after: page; page-break-after: always; height:0 }}
.sec-landscape {{ page: landscape; }} .sec-portrait {{ page: portrait; }}
section.cover {{ break-after: page; min-height: calc({ph} - {m2}mm - 2pt); display:flex; flex-direction:column; justify-content:center; padding:0 }}
section.cover .cover-img {{ max-width:100%; max-height:120mm; object-fit:cover; margin-bottom:18pt }}
.wm {{ position:fixed; top:42%; left:0; right:0; text-align:center; font-size:54pt; color:rgba(0,0,0,.07); transform:rotate(-30deg); z-index:0; pointer-events:none }}
</style></head><body>{wm}<div class="sec sec-{o}">{body}</div></body></html>"#, t = esc(title), m2 = margin * 2, o = if landscape { "default" } else { "default" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn html(doc: Value) -> String { let v = Map::new(); let a = HashMap::new(); document_html("T", &doc, &Ctx { vars: &v, assets: &a }, &json!({}), "#123456", None) }
    #[test] fn media_and_ruby_render() {
        let h = body(json!({"type":"doc","content":[{"type":"audio","attrs":{"src":"https://cdn.example/a.mp3"}},{"type":"twitch","attrs":{"src":"javascript:alert(1)"}},
            {"type":"paragraph","content":[{"type":"text","text":"漢字","marks":[{"type":"rubyText","attrs":{"rt":"かん<じ>"}}]}]}]}));
        assert!(h.contains("Audio: <a href=\"https://cdn.example/a.mp3\"") && h.contains("[Twitch video]") && !h.contains("javascript:"), "{h}");
        assert!(h.contains("<ruby>漢字<rt>かん&lt;じ&gt;</rt></ruby>"), "{h}");
    }
    #[test] fn new_tiptap_nodes_render() {
        let h = body(json!({"type":"doc","content":[{"type":"tableOfContentsBlock"},{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"Scope"}]},{"type":"heading","attrs":{"level":2},"content":[{"type":"text","text":"Pricing <b>"}]},
            {"type":"details","content":[{"type":"detailsSummary","content":[{"type":"text","text":"FAQ"}]},{"type":"detailsContent","content":[{"type":"paragraph","content":[{"type":"text","text":"Answer"}]}]}]},
            {"type":"blockMath","attrs":{"latex":"a<b"}},{"type":"paragraph","content":[{"type":"inlineMath","attrs":{"latex":"x^2"}},{"type":"mention","attrs":{"id":"u1","label":"Aoife"}}]}]}));
        assert!(h.contains("<nav class=\"toc\">") && h.contains(">Scope</p>") && h.contains("Pricing &lt;b&gt;"), "{h}");
        assert!(h.contains("<strong>FAQ</strong>") && h.contains("Answer") && h.contains("a&lt;b") && h.contains("x^2") && h.contains("@Aoife"), "{h}");
    }
    fn body(doc: Value) -> String { let v = Map::new(); let a = HashMap::new(); body_html(&doc, &Ctx { vars: &v, assets: &a }) }
    #[test] fn tracked_changes_render_as_ins_del() {
        let b = body(json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"new","marks":[{"type":"insertion","attrs":{"author":"<b>x</b>"}}]},{"type":"text","text":"old","marks":[{"type":"deletion","attrs":{"author":"y"}}]}]}]}));
        assert!(b.contains("<ins class=\"tc-ins\" title=\"Inserted by &lt;b&gt;x&lt;/b&gt;\">new</ins>")); assert!(b.contains("<del class=\"tc-del\""));
    }
    #[test] fn marks_render() {
        let b = body(json!({"type":"doc","content":[{"type":"paragraph","attrs":{"textAlign":"center"},"content":[{"type":"text","text":"Hi","marks":[{"type":"bold"},{"type":"textStyle","attrs":{"color":"#ff0000","fontFamily":"Georgia, serif","fontSize":"14pt"}}]}]}]}));
        assert!(b.contains("text-align:center")); assert!(b.contains("<strong>Hi</strong>")); assert!(b.contains("color:#ff0000;font-family:Georgia, serif;font-size:14pt;"));
    }
    #[test] fn css_injection_dropped() {
        let b = body(json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"x","marks":[{"type":"textStyle","attrs":{"color":"red;background:url(http://evil)"}}]}]}]}));
        assert!(!b.contains("evil")); assert!(!css_ok("x</style><script>")); assert!(!css_ok("url(x)"));
    }
    #[test] fn link_scheme_whitelist() {
        let b = body(json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"a","marks":[{"type":"link","attrs":{"href":"javascript:alert(1)"}}]},{"type":"text","text":"b","marks":[{"type":"link","attrs":{"href":"https://x.test/?a=1&b=2"}}]}]}]}));
        assert!(!b.contains("javascript")); assert!(b.contains("href=\"https://x.test/?a=1&amp;b=2\""));
    }
    #[test] fn text_escaped() { assert!(body(json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"<script>"}]}]})).contains("&lt;script&gt;")); }
    #[test] fn table_merges_widths_and_thead() {
        let d = json!({"type":"doc","content":[{"type":"table","content":[
            {"type":"tableRow","content":[{"type":"tableHeader","attrs":{"colwidth":[120]},"content":[{"type":"paragraph","content":[{"type":"text","text":"A"}]}]},{"type":"tableHeader","attrs":{"colspan":2,"colwidth":[80,90]},"content":[{"type":"paragraph"}]}]},
            {"type":"tableRow","content":[{"type":"tableCell","attrs":{"rowspan":2,"backgroundColor":"#eeeeee"},"content":[{"type":"paragraph"}]},{"type":"tableCell","content":[]},{"type":"tableCell","content":[]}]}]}]});
        let b = body(d);
        assert!(b.contains("<thead><tr><th>A") || b.contains("<thead><tr><th><p>A")); assert!(b.contains("colspan=\"2\"")); assert!(b.contains("rowspan=\"2\""));
        assert!(b.contains("<col style=\"width:120px\"><col style=\"width:80px\"><col style=\"width:90px\">")); assert!(b.contains("background:#eeeeee"));
    }
    #[test] fn images_resolved_and_untrusted_dropped() {
        let v = Map::new(); let mut a = HashMap::new(); a.insert("0b5c0f5e-0000-4000-8000-000000000001".to_string(), "data:image/png;base64,AAAA".to_string());
        let ctx = Ctx { vars: &v, assets: &a };
        let b = body_html(&json!({"type":"doc","content":[{"type":"image","attrs":{"src":"/api/v1/files/0b5c0f5e-0000-4000-8000-000000000001","width":300,"align":"left","caption":"Fig 1"}},{"type":"image","attrs":{"src":"javascript:alert(1)"}},{"type":"image","attrs":{"src":"/api/v1/files/0b5c0f5e-0000-4000-8000-000000000002"}}]}), &ctx);
        assert!(b.contains("src=\"data:image/png;base64,AAAA\"")); assert!(b.contains("width:300px")); assert!(b.contains("margin:6pt auto 6pt 0")); assert!(b.contains("<figcaption>Fig 1</figcaption>"));
        assert!(!b.contains("javascript")); assert_eq!(b.matches("Image unavailable").count(), 2);
        assert_eq!(referenced_files(&json!({"type":"doc","content":[{"type":"image","attrs":{"src":"http://h/api/v1/files/0B5C0F5E-0000-4000-8000-000000000001"}}]})), vec!["0b5c0f5e-0000-4000-8000-000000000001"]);
    }
    #[test] fn header_footer_page_numbers() {
        let v = Map::new(); let a = HashMap::new();
        let h = document_html("T", &json!({"type":"doc"}), &Ctx { vars: &v, assets: &a }, &json!({"header_text":"Acme \"Ltd\" — confidential","footer_text":"Page {page} / {pages}"}), "#000", None);
        assert!(h.contains("@top-left { content: \"Acme \\\"Ltd\\\" — confidential\"")); assert!(h.contains("\"Page \" counter(page) \" / \" counter(pages)"));
        let d = html(json!({"type":"doc"})); assert!(d.contains("counter(pages)"));
        let off = document_html("T", &json!({"type":"doc"}), &Ctx { vars: &v, assets: &a }, &json!({"page_numbers":false}), "#000", None); assert!(!off.contains("counter(page)"));
    }
    #[test] fn header_cannot_break_out_of_css() {
        let v = Map::new(); let a = HashMap::new();
        let h = document_html("T", &json!({"type":"doc"}), &Ctx { vars: &v, assets: &a }, &json!({"header_text":"x</style><script>alert(1)</script>"}), "#000", None);
        assert!(!h.contains("<script>"));
    }
    #[test] fn landscape_and_sections() {
        let v = Map::new(); let a = HashMap::new();
        let h = document_html("T", &json!({"type":"doc","content":[{"type":"paragraph"},{"type":"sectionBreak","attrs":{"orientation":"landscape"}},{"type":"paragraph"}]}), &Ctx { vars: &v, assets: &a }, &json!({"size":"A4","orientation":"landscape"}), "#000", None);
        assert!(h.contains("size: 297mm 210mm")); assert!(h.contains("<div class=\"sec sec-landscape\">"));
    }
    #[test] fn fields_and_signatures() {
        let b = body(json!({"type":"doc","content":[
            {"type":"formField","attrs":{"label":"PO","kind":"text","required":true,"role":"Client"}},
            {"type":"formField","attrs":{"label":"Agree","kind":"checkbox","value":"true"}},
            {"type":"initialsField","attrs":{"role":"Client"}},
            {"type":"signatureField","attrs":{"role":"Client","signedBy":"Ana","signedDetail":"typed"}},
            {"type":"approvalBlock","attrs":{"approver":"Finance"}}]}));
        assert!(b.contains("PO<span class=\"req\">*</span>")); assert!(b.contains("&#10003;")); assert!(b.contains("(initials)")); assert!(b.contains("sig-name\">Ana")); assert!(b.contains("Internal approval required: Finance"));
    }
    #[test] fn cover_page_suppresses_first_header() { assert!(html(json!({"type":"doc","content":[{"type":"coverPage","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"Proposal"}]}]}]})).contains("@page :first")); }
    #[test] fn columns_grid() { let b = body(json!({"type":"doc","content":[{"type":"columns","attrs":{"widths":"2fr 1fr"},"content":[{"type":"column","content":[{"type":"paragraph"}]},{"type":"column","content":[{"type":"paragraph"}]}]}]})); assert!(b.contains("grid-template-columns:2fr 1fr")); assert_eq!(b.matches("class=\"col\"").count(), 2); }
    #[test] fn tasks_and_variables() {
        let mut v = Map::new(); v.insert("client.company".into(), json!("Acme & Co")); let a = HashMap::new();
        let b = body_html(&json!({"type":"doc","content":[{"type":"taskList","content":[{"type":"taskItem","attrs":{"checked":true},"content":[{"type":"paragraph","content":[{"type":"variable","attrs":{"name":"client.company"}}]}]}]}]}), &Ctx { vars: &v, assets: &a });
        assert!(b.contains("&#10003;")); assert!(b.contains("Acme &amp; Co"));
    }
}
