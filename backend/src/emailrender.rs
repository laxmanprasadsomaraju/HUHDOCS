//! Branded email renderer for campaigns, templates and previews.
//!
//! Input: a brand kit, a theme id and a block design (`{"blocks":[{"id","type","props"}]}`).
//! Output: client-safe HTML plus a plain-text alternative.
//!
//! The HTML uses tables, inline styles, a hidden preheader and fluid-hybrid columns. These are
//! the patterns of the open-source Cerberus email templates (MIT, Ted Goas), so the output
//! holds up in Outlook, Gmail and Apple Mail without a CSS inliner.
//!
//! Security works like `richhtml`:
//! - Every text value is escaped.
//! - Rich text arrives as Tiptap JSON, never as raw HTML.
//! - CSS values go through the `richhtml::css_ok` allow-list.
//! - Links are limited to http(s) and mailto.
//! - Images must be https.
//!
//! Merge tags look like `{{first_name}}`, or `{{first_name|there}}` with a fallback.
use crate::render::esc;
use crate::richhtml::css_ok;
use serde_json::{json, Map, Value};

pub const THEMES: [(&str, &str, &str); 6] = [
    ("classic", "Classic", "White card on your background colour, brand bar on top, logo left."),
    ("modern", "Modern", "Full-width header band in your primary colour with a centred logo."),
    ("minimal", "Minimal", "Plain and personal: no card, small logo, reads like a letter."),
    ("bold", "Bold", "Big hero heading on a colour band, accent-coloured buttons."),
    ("newsletter", "Newsletter", "Centred logo, grey canvas, sections separated by rules, social footer."),
    ("elegant", "Elegant", "Serif headings, thin accent rules, centred layout on a warm background."),
];
pub fn theme_ok(t: &str) -> bool { THEMES.iter().any(|(id, _, _)| *id == t) }

pub const MERGE_TAGS: [(&str, &str); 8] = [
    ("first_name", "First name"), ("last_name", "Last name"), ("full_name", "Full name"), ("email", "Email"),
    ("company", "Company"), ("title", "Job title"), ("org_name", "Your organisation"), ("sender_name", "Sender name"),
];

#[derive(Clone, Debug)]
pub struct Brand {
    pub name: String,
    pub logo_url: Option<String>,
    pub logo_width: i64,
    pub primary: String,
    pub accent: String,
    pub text: String,
    pub background: String,
    pub font: String,
    pub heading_font: String,
    pub radius: i64,
    pub address: String,
    pub footer_text: String,
    pub social: Map<String, Value>,
}

impl Brand {
    /// From a `brand_kits` row (as JSON) with safe fallbacks for every value.
    pub fn from_row(org_name: &str, k: &Value) -> Brand {
        let col = |key: &str, d: &str| k[key].as_str().filter(|v| css_ok(v) && v.starts_with('#') && v.len() <= 9).unwrap_or(d).to_string();
        let font = |key: &str| k[key].as_str().filter(|v| css_ok(v)).unwrap_or("Helvetica, Arial, sans-serif").to_string();
        Brand {
            name: k["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(org_name).to_string(),
            logo_url: k["logo_url"].as_str().filter(|u| u.starts_with("https://") || u.starts_with("http://localhost") || u.starts_with("http://127.0.0.1")).map(String::from),
            logo_width: k["logo_width"].as_i64().unwrap_or(140).clamp(40, 400),
            primary: col("primary_color", "#1f3a2e"), accent: col("accent_color", "#c8a24a"), text: col("text_color", "#1b1d1c"),
            background: col("background_color", "#f4f2ee"), font: font("font_family"), heading_font: font("heading_font"),
            radius: k["button_radius"].as_i64().unwrap_or(6).clamp(0, 40),
            address: k["company_address"].as_str().unwrap_or("").to_string(), footer_text: k["footer_text"].as_str().unwrap_or("").to_string(),
            social: k["social"].as_object().cloned().unwrap_or_default(),
        }
    }
}

/// Everything that differs per send: merge values and the link hooks.
pub struct Ctx<'a> {
    pub vars: &'a Map<String, Value>,
    /// Rewrites an outbound http(s) link (click tracking); identity in previews.
    pub link: &'a dyn Fn(&str) -> String,
    /// Recipient-specific URL and title for a document block, by document id.
    pub document: &'a dyn Fn(&str) -> Option<(String, String)>,
    pub unsubscribe_url: Option<String>,
    pub open_pixel: Option<String>,
}

/// `{{tag}}` / `{{tag|fallback}}` → value. Unknown tags with no fallback become empty.
pub fn merge(text: &str, vars: &Map<String, Value>) -> String {
    let re = regex::Regex::new(r"\{\{\s*([a-zA-Z0-9_.]+)\s*(?:\|([^}]*))?\}\}").unwrap();
    re.replace_all(text, |c: &regex::Captures| {
        let v = vars.get(&c[1]).and_then(|v| match v { Value::String(s) => Some(s.clone()), Value::Null => None, o => Some(o.to_string()) }).filter(|s| !s.trim().is_empty());
        v.unwrap_or_else(|| c.get(2).map(|f| f.as_str().trim().to_string()).unwrap_or_default())
    }).to_string()
}

fn safe_link(h: &str) -> Option<String> {
    let l = h.trim().to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://") || l.starts_with("mailto:")).then(|| h.trim().to_string())
}
fn safe_img(src: &str) -> Option<String> {
    let l = src.trim().to_ascii_lowercase();
    (l.starts_with("https://") || l.starts_with("http://localhost") || l.starts_with("http://127.0.0.1")).then(|| src.trim().to_string())
}
fn href(ctx: &Ctx, raw: &str) -> Option<String> {
    let merged = merge(raw, ctx.vars);
    safe_link(&merged).map(|u| if u.to_ascii_lowercase().starts_with("mailto:") { u } else { (ctx.link)(&u) })
}

/// Black or white text, whichever reads better on `bg` (WCAG relative luminance).
pub fn on_color(bg: &str) -> &'static str {
    let h = bg.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64 / 255.0;
    if h.len() < 6 { return "#ffffff"; }
    let lin = |c: f64| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let l = 0.2126 * lin(p(0)) + 0.7152 * lin(p(2)) + 0.0722 * lin(p(4));
    if l > 0.45 { "#111111" } else { "#ffffff" }
}

struct Theme { page_bg: String, card_bg: &'static str, radius: u8, header: &'static str, heading_font: String, button_bg: String, rule: String, width: u16 }
fn theme(id: &str, b: &Brand) -> Theme {
    let base = Theme { page_bg: b.background.clone(), card_bg: "#ffffff", radius: 8, header: "bar", heading_font: b.heading_font.clone(), button_bg: b.primary.clone(), rule: "#e7e4de".into(), width: 600 };
    match id {
        "modern" => Theme { radius: 0, header: "band", ..base },
        "minimal" => Theme { page_bg: "#ffffff".into(), radius: 0, header: "plain", width: 560, ..base },
        "bold" => Theme { header: "hero", button_bg: b.accent.clone(), radius: 4, ..base },
        "newsletter" => Theme { page_bg: "#eef0f2".into(), header: "center", radius: 4, ..base },
        "elegant" => Theme { page_bg: "#f7f3ec".into(), header: "rules", heading_font: "Georgia, 'Times New Roman', serif".into(), rule: b.accent.clone(), radius: 2, ..base },
        _ => base,
    }
}

/// Tiptap JSON (paragraphs, headings, lists, marks, links) → inline-styled email HTML.
pub fn rich(n: &Value, ctx: &Ctx, b: &Brand) -> String {
    let kids = |n: &Value| n["content"].as_array().map(|a| a.iter().map(|c| rich(c, ctx, b)).collect::<String>()).unwrap_or_default();
    let align = |n: &Value| n["attrs"]["textAlign"].as_str().filter(|a| ["left", "center", "right", "justify"].contains(a)).map(|a| format!("text-align:{a};")).unwrap_or_default();
    match n["type"].as_str().unwrap_or("") {
        "doc" => kids(n),
        "paragraph" => { let k = kids(n); format!("<p style=\"margin:0 0 14px;{}\">{}</p>", align(n), if k.is_empty() { "&nbsp;".into() } else { k }) }
        "heading" => { let lv = n["attrs"]["level"].as_u64().unwrap_or(3).clamp(2, 4); let size = [0, 0, 20, 17, 15][lv as usize];
            format!("<h{lv} style=\"margin:18px 0 10px;font-size:{size}px;line-height:1.3;font-family:{};{}\">{}</h{lv}>", b.heading_font, align(n), kids(n)) }
        "bulletList" => format!("<ul style=\"margin:0 0 14px;padding-left:22px\">{}</ul>", kids(n)),
        "orderedList" => format!("<ol style=\"margin:0 0 14px;padding-left:22px\">{}</ol>", kids(n)),
        "listItem" => format!("<li style=\"margin:0 0 6px\">{}</li>", kids(n).replace("<p style=\"margin:0 0 14px;", "<p style=\"margin:0;")),
        "blockquote" => format!("<blockquote style=\"margin:0 0 14px;padding:4px 0 4px 14px;border-left:3px solid {};color:#555\">{}</blockquote>", b.accent, kids(n)),
        "hardBreak" => "<br>".into(),
        "horizontalRule" => "<hr style=\"border:0;border-top:1px solid #e7e4de;margin:18px 0\">".into(),
        "text" => {
            let mut t = esc(&merge(n["text"].as_str().unwrap_or(""), ctx.vars));
            for m in n["marks"].as_array().cloned().unwrap_or_default() {
                t = match m["type"].as_str().unwrap_or("") {
                    "bold" => format!("<strong>{t}</strong>"), "italic" => format!("<em>{t}</em>"), "underline" => format!("<u>{t}</u>"), "strike" => format!("<s>{t}</s>"),
                    "code" => format!("<code style=\"font-family:Menlo,Consolas,monospace;font-size:90%\">{t}</code>"),
                    "link" => match m["attrs"]["href"].as_str().and_then(|h| href(ctx, h)) { Some(u) => format!("<a href=\"{}\" style=\"color:{};text-decoration:underline\">{t}</a>", esc(&u), b.primary), None => t },
                    "textStyle" => match m["attrs"]["color"].as_str().filter(|c| css_ok(c)) { Some(c) => format!("<span style=\"color:{c}\">{t}</span>"), None => t },
                    "highlight" => format!("<span style=\"background:{}\">{t}</span>", m["attrs"]["color"].as_str().filter(|c| css_ok(c)).unwrap_or("#fff3a3")),
                    _ => t,
                };
            }
            t
        }
        _ => kids(n),
    }
}
fn rich_text(n: &Value, vars: &Map<String, Value>) -> String {
    match n["type"].as_str().unwrap_or("") {
        "text" => merge(n["text"].as_str().unwrap_or(""), vars),
        "hardBreak" => "\n".into(),
        t => {
            let inner: String = n["content"].as_array().map(|a| a.iter().map(|c| rich_text(c, vars)).collect()).unwrap_or_default();
            match t { "paragraph" | "heading" | "blockquote" => format!("{inner}\n\n"), "listItem" => format!("• {}\n", inner.trim()), _ => inner }
        }
    }
}

fn button(label: &str, url: &str, bg: &str, radius: i64, align: &str) -> String {
    let fg = on_color(bg);
    format!(r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" align="{align}" style="margin:6px {m} 16px"><tr><td style="border-radius:{radius}px;background:{bg}"><a href="{url}" style="background:{bg};border:1px solid {bg};font-size:15px;line-height:15px;text-decoration:none;padding:13px 22px;color:{fg};display:block;border-radius:{radius}px;font-weight:600">{label}</a></td></tr></table>"#,
        m = if align == "center" { "auto" } else { "0" }, url = esc(url), label = esc(label))
}

fn al(p: &Value) -> &str { p["align"].as_str().filter(|a| ["left", "center", "right"].contains(a)).unwrap_or("left") }

fn block_html(blk: &Value, ctx: &Ctx, b: &Brand, th: &Theme, first_heading: &mut bool) -> String {
    let p = &blk["props"]; let id = blk["id"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect::<String>();
    let pad = |inner: String| format!("<tr><td data-block=\"{id}\" style=\"padding:0 32px\">{inner}</td></tr>");
    match blk["type"].as_str().unwrap_or("") {
        "heading" => {
            let text = esc(&merge(p["text"].as_str().unwrap_or(""), ctx.vars)); let lv = if p["level"].as_u64() == Some(2) { 2 } else { 1 };
            if th.header == "hero" && *first_heading && lv == 1 { *first_heading = false;
                return format!("<tr><td data-block=\"{id}\" style=\"padding:34px 32px;background:{};color:{};text-align:{}\"><h1 style=\"margin:0;font-size:32px;line-height:1.2;font-family:{}\">{text}</h1></td></tr><tr><td style=\"height:22px\"></td></tr>", b.primary, on_color(&b.primary), al(p), th.heading_font); }
            *first_heading = false;
            pad(format!("<h{lv} style=\"margin:8px 0 12px;font-size:{}px;line-height:1.25;color:{};font-family:{};text-align:{}\">{text}</h{lv}>", if lv == 1 { 26 } else { 20 }, b.text, th.heading_font, al(p)))
        }
        "text" => pad(format!("<div style=\"font-size:15px;line-height:1.6;color:{}\">{}</div>", b.text, rich(&p["content"], ctx, b))),
        "button" => match href(ctx, p["url"].as_str().unwrap_or("")) {
            Some(u) => pad(button(&merge(p["label"].as_str().unwrap_or("Learn more"), ctx.vars), &u, if p["style"] == "accent" { &b.accent } else { &th.button_bg }, b.radius, al(p))),
            None => String::new(),
        },
        "image" => match p["src"].as_str().and_then(safe_img) {
            Some(src) => {
                let w = p["width"].as_u64().unwrap_or(100).clamp(10, 100);
                let img = format!("<img src=\"{}\" alt=\"{}\" width=\"{}\" style=\"width:{w}%;max-width:{}px;height:auto;display:block;border:0;border-radius:{}px;margin:0 {}\">", esc(&src), esc(p["alt"].as_str().unwrap_or("")), (th.width as u64 - 64) * w / 100, (th.width as u64 - 64) * w / 100, th.radius, if al(p) == "center" { "auto" } else { "0" });
                let inner = match p["url"].as_str().and_then(|u| href(ctx, u)) { Some(u) => format!("<a href=\"{}\">{img}</a>", esc(&u)), None => img };
                pad(format!("<div style=\"margin:4px 0 16px\">{inner}</div>"))
            }
            None => String::new(),
        },
        "divider" => pad(format!("<div style=\"border-top:1px solid {};margin:10px 0 18px;font-size:0;line-height:0\">&nbsp;</div>", th.rule)),
        "spacer" => { let h = p["height"].as_u64().unwrap_or(24).clamp(4, 120); format!("<tr><td data-block=\"{id}\" style=\"height:{h}px;font-size:0;line-height:0\">&nbsp;</td></tr>") }
        "columns" => {
            let col = |c: &Value| format!("<div style=\"display:inline-block;width:100%;max-width:{}px;vertical-align:top\"><div style=\"padding:0 8px;font-size:15px;line-height:1.6;color:{}\">{}</div></div>", (th.width - 64) / 2 - 1, b.text, rich(c, ctx, b));
            pad(format!("<div style=\"font-size:0;margin:0 -8px 8px\">{}{}</div>", col(&p["left"]), col(&p["right"])))
        }
        "document" => {
            let did = p["document_id"].as_str().unwrap_or("");
            match (ctx.document)(did) {
                Some((url, title)) => {
                    let label = p["label"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("View document");
                    let note = p["note"].as_str().map(|n| format!("<div style=\"font-size:13.5px;color:#5d6163;margin:4px 0 12px\">{}</div>", esc(&merge(n, ctx.vars)))).unwrap_or_else(|| "<div style=\"height:10px\"></div>".into());
                    pad(format!("<table role=\"presentation\" width=\"100%\" cellspacing=\"0\" cellpadding=\"0\" style=\"border:1px solid {};border-radius:{}px;margin:4px 0 18px\"><tr><td style=\"padding:16px 18px\"><div style=\"font-size:11px;letter-spacing:.06em;text-transform:uppercase;color:#7a7e80\">Document</div><div style=\"font-size:16px;font-weight:600;color:{};margin-top:3px\">{}</div>{note}{}</td></tr></table>",
                        th.rule, th.radius.max(4), b.text, esc(&title), button(label, &url, &b.primary, b.radius, "left")))
                }
                None => String::new(),
            }
        }
        "social" => { let s = social_links(b, ctx); if s.is_empty() { String::new() } else { pad(format!("<div style=\"text-align:{};font-size:14px;margin:6px 0 16px\">{s}</div>", al(p))) } }
        _ => String::new(),
    }
}

fn social_links(b: &Brand, ctx: &Ctx) -> String {
    [("website", "Website"), ("linkedin", "LinkedIn"), ("x", "X"), ("facebook", "Facebook"), ("instagram", "Instagram"), ("youtube", "YouTube")].iter()
        .filter_map(|(k, label)| b.social.get(*k).and_then(|v| v.as_str()).filter(|u| u.starts_with("https://")).map(|u| format!("<a href=\"{}\" style=\"color:{};text-decoration:none;font-weight:600\">{label}</a>", esc(&(ctx.link)(u)), b.primary)))
        .collect::<Vec<_>>().join(" &nbsp;·&nbsp; ")
}

/// Full email: (html, text). `subject` and `preheader` are merged and escaped here.
pub fn render(theme_id: &str, b: &Brand, design: &Value, subject: &str, preheader: &str, ctx: &Ctx) -> (String, String) {
    let th = theme(if theme_ok(theme_id) { theme_id } else { "classic" }, b);
    let blocks = design["blocks"].as_array().cloned().unwrap_or_default();
    let mut first = true;
    let body: String = blocks.iter().take(80).map(|blk| block_html(blk, ctx, b, &th, &mut first)).collect();
    let logo = |align: &str| match &b.logo_url {
        Some(u) => format!("<img src=\"{}\" alt=\"{}\" width=\"{}\" style=\"width:{}px;max-width:100%;height:auto;border:0;display:inline-block\">", esc(u), esc(&b.name), b.logo_width, b.logo_width),
        None => format!("<span style=\"font-family:{};font-size:20px;font-weight:700;color:{}\">{}</span>", th.heading_font, if align == "band" { on_color(&b.primary) } else { &b.primary }, esc(&b.name)),
    };
    let header = match th.header {
        "band" | "hero" => format!("<tr><td style=\"background:{};padding:22px 32px;text-align:center\">{}</td></tr><tr><td style=\"height:{}px\"></td></tr>", b.primary, logo("band"), if th.header == "hero" { 0 } else { 26 }),
        "plain" => format!("<tr><td style=\"padding:8px 32px 22px\">{}</td></tr>", logo("")),
        "center" => format!("<tr><td style=\"padding:26px 32px 18px;text-align:center;border-bottom:1px solid {}\">{}</td></tr><tr><td style=\"height:22px\"></td></tr>", th.rule, logo("")),
        "rules" => format!("<tr><td style=\"padding:28px 32px 0;text-align:center\">{}<div style=\"border-top:1px solid {};margin:20px auto 24px;width:64px\"></div></td></tr>", logo(""), th.rule),
        _ => format!("<tr><td style=\"border-top:4px solid {};padding:26px 32px 18px\">{}</td></tr>", b.primary, logo("")),
    };
    let unsub = ctx.unsubscribe_url.as_ref().map(|u| format!("<a href=\"{}\" style=\"color:#6b6f70;text-decoration:underline\">Unsubscribe</a>", esc(u))).unwrap_or_default();
    let social = if th.header == "center" { let s = social_links(b, ctx); if s.is_empty() { s } else { format!("<div style=\"margin-bottom:10px\">{s}</div>") } } else { String::new() };
    let footer = format!("<div style=\"font-size:12px;line-height:1.6;color:#6b6f70;text-align:center;padding:18px 24px 8px\">{social}{}{}<div>{}</div><div style=\"margin-top:6px\">{unsub}</div></div>",
        if b.footer_text.trim().is_empty() { String::new() } else { format!("<div>{}</div>", esc(&merge(&b.footer_text, ctx.vars))) },
        format!("<div><strong>{}</strong></div>", esc(&b.name)), esc(&b.address).replace('\n', "<br>"));
    let pixel = ctx.open_pixel.as_ref().map(|u| format!("<img src=\"{}\" width=\"1\" height=\"1\" alt=\"\" style=\"display:block;width:1px;height:1px;border:0\">", esc(u))).unwrap_or_default();
    let subj = merge(subject, ctx.vars); let pre = merge(preheader, ctx.vars);
    let card_border = if th.header == "plain" { "" } else { "box-shadow:0 1px 3px rgba(0,0,0,.06);" };
    let html = format!(r#"<!doctype html><html lang="en" xmlns="http://www.w3.org/1999/xhtml"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="x-apple-disable-message-reformatting"><meta name="color-scheme" content="light"><title>{title}</title></head>
<body style="margin:0;padding:0;width:100%;background:{page};font-family:{font};color:{text}">
<div style="display:none;font-size:1px;line-height:1px;max-height:0;max-width:0;opacity:0;overflow:hidden">{pre}&#847;&zwnj;&nbsp;&#847;&zwnj;&nbsp;&#847;&zwnj;&nbsp;</div>
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="background:{page}"><tr><td align="center" style="padding:24px 10px">
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="max-width:{w}px;background:{card};border-radius:{r}px;overflow:hidden;{card_border}">
{header}{body}<tr><td style="height:18px"></td></tr></table>
<table role="presentation" width="100%" cellspacing="0" cellpadding="0" border="0" style="max-width:{w}px"><tr><td>{footer}</td></tr></table>{pixel}
</td></tr></table></body></html>"#,
        title = esc(&subj), page = th.page_bg, font = b.font, text = b.text, pre = esc(&pre), w = th.width, card = th.card_bg, r = th.radius);
    // plain-text alternative
    let mut text = String::new();
    for blk in &blocks {
        let p = &blk["props"];
        match blk["type"].as_str().unwrap_or("") {
            "heading" => text.push_str(&format!("{}\n\n", merge(p["text"].as_str().unwrap_or(""), ctx.vars).to_uppercase())),
            "text" => text.push_str(&rich_text(&p["content"], ctx.vars)),
            "columns" => { text.push_str(&rich_text(&p["left"], ctx.vars)); text.push_str(&rich_text(&p["right"], ctx.vars)); }
            "button" => if let Some(u) = href(ctx, p["url"].as_str().unwrap_or("")) { text.push_str(&format!("{}: {u}\n\n", merge(p["label"].as_str().unwrap_or("Link"), ctx.vars))); },
            "document" => if let Some((u, t)) = (ctx.document)(p["document_id"].as_str().unwrap_or("")) { text.push_str(&format!("{t}: {u}\n\n")); },
            "divider" => text.push_str("---\n\n"),
            _ => {}
        }
    }
    text.push_str(&format!("--\n{}\n{}\n", b.name, b.address));
    if let Some(u) = &ctx.unsubscribe_url { text.push_str(&format!("Unsubscribe: {u}\n")); }
    (html, text.replace("\n\n\n", "\n\n"))
}

/// Document ids referenced by document blocks.
pub fn document_ids(design: &Value) -> Vec<String> {
    let mut v: Vec<String> = design["blocks"].as_array().map(|a| a.iter().filter(|b| b["type"] == "document").filter_map(|b| b["props"]["document_id"].as_str().map(String::from)).collect()).unwrap_or_default();
    v.sort(); v.dedup(); v
}

/// Ready-made designs (original copy). Each returns (slug, name, subject, preheader, theme, design).
pub fn library() -> Vec<(&'static str, &'static str, &'static str, &'static str, &'static str, Value)> {
    let t = |s: &str| json!({"type": "doc", "content": s.split("\n\n").map(|p| json!({"type": "paragraph", "content": [{"type": "text", "text": p}]})).collect::<Vec<_>>()});
    vec![
        ("newsletter", "Monthly newsletter", "What's new at {{org_name}} this month", "Product news, a customer story and what's coming next.", "newsletter", json!({"blocks": [
            {"id": "h1", "type": "heading", "props": {"text": "This month at {{org_name}}", "level": 1, "align": "left"}},
            {"id": "t1", "type": "text", "props": {"content": t("Hi {{first_name|there}},\n\nHere's a short round-up of what we shipped, what we learned from customers, and what's next.")}},
            {"id": "d1", "type": "divider", "props": {}},
            {"id": "h2", "type": "heading", "props": {"text": "What we shipped", "level": 2}},
            {"id": "c1", "type": "columns", "props": {"left": t("Faster proposals: build a branded proposal from a template in minutes."), "right": t("Quick Sign: upload any PDF, place fields and send for signature.")}},
            {"id": "b1", "type": "button", "props": {"label": "See everything new", "url": "https://example.com/changelog", "align": "left"}},
            {"id": "s1", "type": "social", "props": {"align": "center"}}]})),
        ("announcement", "Product announcement", "Introducing something new from {{org_name}}", "A quick look at what it does and how to try it.", "bold", json!({"blocks": [
            {"id": "h1", "type": "heading", "props": {"text": "Meet our newest release", "level": 1, "align": "center"}},
            {"id": "t1", "type": "text", "props": {"content": t("Hi {{first_name|there}},\n\nWe built this for teams like {{company|yours}}: less admin, faster answers for your customers.")}},
            {"id": "b1", "type": "button", "props": {"label": "Take a look", "url": "https://example.com", "align": "center", "style": "accent"}},
            {"id": "t2", "type": "text", "props": {"content": t("Reply to this email if you'd like a walkthrough. A real person reads every reply.")}}]})),
        ("proposal-follow-up", "Proposal follow-up", "Your proposal from {{org_name}}", "Everything you need to review and sign, in one place.", "classic", json!({"blocks": [
            {"id": "h1", "type": "heading", "props": {"text": "Your proposal is ready", "level": 1}},
            {"id": "t1", "type": "text", "props": {"content": t("Hi {{first_name|there}},\n\nThanks for your time this week. Here's the proposal we discussed. It covers scope, timeline and pricing.")}},
            {"id": "d1", "type": "document", "props": {"document_id": "", "label": "Review the proposal", "note": "Prepared for {{company|you}}"}},
            {"id": "t2", "type": "text", "props": {"content": t("Happy to walk you through it. Just reply with a time that suits.\n\n{{sender_name}}")}}]})),
        ("renewal-reminder", "Renewal reminder", "Your agreement with {{org_name}} renews soon", "Review the details and let us know about any changes.", "modern", json!({"blocks": [
            {"id": "h1", "type": "heading", "props": {"text": "Your renewal is coming up", "level": 1}},
            {"id": "t1", "type": "text", "props": {"content": t("Hi {{first_name|there}},\n\nYour agreement renews soon. If anything has changed (team size, scope, billing contact), reply and we'll update it before the renewal date.")}},
            {"id": "b1", "type": "button", "props": {"label": "Talk to us", "url": "mailto:hello@example.com", "align": "left"}}]})),
        ("event-invite", "Event invitation", "You're invited: {{org_name}} customer evening", "Join us for talks, demos and dinner.", "elegant", json!({"blocks": [
            {"id": "h1", "type": "heading", "props": {"text": "You're invited", "level": 1, "align": "center"}},
            {"id": "t1", "type": "text", "props": {"content": {"type": "doc", "content": [{"type": "paragraph", "attrs": {"textAlign": "center"}, "content": [{"type": "text", "text": "Dear {{first_name|guest}}, join us for an evening of short talks, live demos and dinner with other customers."}]}]}}},
            {"id": "b1", "type": "button", "props": {"label": "Reserve your place", "url": "https://example.com/rsvp", "align": "center"}}]})),
        ("welcome", "Welcome / onboarding", "Welcome to {{org_name}}, {{first_name|there}}", "Three things to do first.", "minimal", json!({"blocks": [
            {"id": "h1", "type": "heading", "props": {"text": "Welcome aboard", "level": 1}},
            {"id": "t1", "type": "text", "props": {"content": {"type": "doc", "content": [
                {"type": "paragraph", "content": [{"type": "text", "text": "Hi {{first_name|there}}, here are three things to do first:"}]},
                {"type": "orderedList", "content": [
                    {"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Add your logo and brand colours"}]}]},
                    {"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Invite your team"}]}]},
                    {"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Send your first document"}]}]}]}]}}},
            {"id": "t2", "type": "text", "props": {"content": t("Any questions? Just reply.\n\n{{sender_name}}")}}]})),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn brand() -> Brand { Brand::from_row("Acme", &json!({"name": "Acme <Ltd>", "primary_color": "#123456", "accent_color": "#ffcc00", "company_address": "1 Main St\nDublin", "logo_url": "javascript:alert(1)", "social": {"linkedin": "https://linkedin.com/acme", "x": "javascript:x"}})) }
    fn ctx<'a>(vars: &'a Map<String, Value>, link: &'a dyn Fn(&str) -> String, doc: &'a dyn Fn(&str) -> Option<(String, String)>) -> Ctx<'a> { Ctx { vars, link, document: doc, unsubscribe_url: Some("https://app/u/T".into()), open_pixel: Some("https://app/o/T.gif".into()) } }

    #[test] fn merge_tags_with_fallbacks() {
        let v = json!({"first_name": "Ana", "company": ""}).as_object().unwrap().clone();
        assert_eq!(merge("Hi {{first_name}} at {{company|your team}}, {{unknown}}!", &v), "Hi Ana at your team, !");
    }
    #[test] fn escapes_and_blocks_unsafe_values() {
        let v = json!({"first_name": "<script>x</script>"}).as_object().unwrap().clone();
        let link = |u: &str| format!("https://t/c?u={}", urlencoding::encode(u)); let doc = |_: &str| None;
        let d = json!({"blocks": [{"id": "a", "type": "heading", "props": {"text": "Hi {{first_name}}"}}, {"id": "b", "type": "button", "props": {"label": "Go", "url": "javascript:alert(1)"}},
            {"id": "c", "type": "text", "props": {"content": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "see", "marks": [{"type": "link", "attrs": {"href": "https://ok.example/p"}}]}]}]}}},
            {"id": "d", "type": "image", "props": {"src": "data:image/svg+xml;x"}}]});
        let (h, t) = render("classic", &brand(), &d, "S", "P", &ctx(&v, &link, &doc));
        assert!(!h.contains("<script>x")); assert!(h.contains("&lt;script&gt;")); assert!(!h.contains("javascript:"));
        assert!(h.contains("https://t/c?u=https%3A%2F%2Fok.example%2Fp")); assert!(!h.contains("data:image/svg"));
        assert!(h.contains("Acme &lt;Ltd&gt;")); assert!(h.contains("1 Main St<br>Dublin")); assert!(h.contains("https://app/u/T")); assert!(h.contains("https://app/o/T.gif"));
        assert!(t.contains("Unsubscribe: https://app/u/T")); assert!(t.contains("HI <SCRIPT>X</SCRIPT>"));
    }
    #[test] fn every_theme_and_library_design_renders() {
        let v = Map::new(); let link = |u: &str| u.to_string(); let doc = |id: &str| (!id.is_empty()).then(|| ("https://app/d".to_string(), "Proposal".to_string()));
        for (id, _, _) in THEMES { for (_, _, s, p, _, d) in library() {
            let (h, t) = render(id, &brand(), &d, s, p, &ctx(&v, &link, &doc));
            assert!(h.starts_with("<!doctype html>") && h.contains("#123456"), "{id}"); assert!(t.len() > 20);
        } }
        assert_eq!(on_color("#ffcc00"), "#111111"); assert_eq!(on_color("#123456"), "#ffffff");
        assert_eq!(document_ids(&json!({"blocks": [{"type": "document", "props": {"document_id": "x"}}, {"type": "document", "props": {"document_id": "x"}}]})), vec!["x"]);
    }
}
