//! Version comparison and redlining: builds a ProseMirror document showing the changes between two
//! revisions with `insertion` / `deletion` marks (rendered as <ins>/<del> in HTML and PDF).
//! Blocks are aligned with an LCS on their plain text; changed blocks paired in order are diffed
//! word by word (LCS on tokens) so a one-word edit shows as one word, not a whole paragraph.
use serde_json::{json, Value};

fn block_text(n: &Value) -> String {
    let mut s = String::new();
    fn walk(n: &Value, s: &mut String) { if let Some(t) = n.get("text").and_then(|t| t.as_str()) { s.push_str(t); } if let Some(c) = n.get("content").and_then(|c| c.as_array()) { for (i, x) in c.iter().enumerate() { if i > 0 && x.get("type").and_then(|t| t.as_str()).map(|t| t != "text").unwrap_or(false) && !s.ends_with(' ') { s.push(' '); } walk(x, s); } } }
    walk(n, &mut s); s
}

fn lcs<T: PartialEq>(a: &[T], b: &[T]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len()); if n * m > 4_000_000 { return vec![]; }
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() { for j in (0..m).rev() { dp[i][j] = if a[i] == b[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) }; } }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < n && j < m { if a[i] == b[j] { out.push((i, j)); i += 1; j += 1; } else if dp[i + 1][j] >= dp[i][j + 1] { i += 1; } else { j += 1; } }
    out
}

fn tokens(s: &str) -> Vec<String> { let mut v = vec![]; let mut cur = String::new(); for c in s.chars() { let ws = c.is_whitespace(); if !cur.is_empty() && cur.chars().last().map(|l| l.is_whitespace()) != Some(ws) { v.push(std::mem::take(&mut cur)); } cur.push(c); } if !cur.is_empty() { v.push(cur); } v }

fn mark(kind: &str, author: &str) -> Value { json!([{"type": kind, "attrs": {"id": format!("rl-{kind}"), "author": author, "authorId": "", "at": ""}}]) }
fn text(t: &str, m: Option<&str>) -> Value { match m { Some(k) => json!({"type":"text","text": t, "marks": mark(k, "comparison")}), None => json!({"type":"text","text": t}) } }
fn para(content: Vec<Value>) -> Value { json!({"type":"paragraph","content": content}) }

/// Word-level diff of two strings as text nodes.
pub fn diff_words(a: &str, b: &str) -> Vec<Value> {
    let (ta, tb) = (tokens(a), tokens(b)); let pairs = lcs(&ta, &tb);
    let (mut i, mut j, mut out) = (0, 0, Vec::<(Option<&str>, String)>::new());
    let push = |k: Option<&'static str>, s: &str, out: &mut Vec<(Option<&str>, String)>| { if let Some(last) = out.last_mut() { if last.0 == k { last.1.push_str(s); return; } } out.push((k, s.to_string())); };
    for (pi, pj) in pairs.iter().copied().chain(std::iter::once((ta.len(), tb.len()))) {
        while i < pi { push(Some("deletion"), &ta[i], &mut out); i += 1; }
        while j < pj { push(Some("insertion"), &tb[j], &mut out); j += 1; }
        if pi < ta.len() { push(None, &ta[pi], &mut out); i += 1; j += 1; }
    }
    out.into_iter().filter(|(_, s)| !s.is_empty()).map(|(k, s)| text(&s, k)).collect()
}

/// Returns (redline document, stats).
pub fn compare(old: &Value, new: &Value) -> (Value, Value) {
    let empty = vec![]; let a = old.get("content").and_then(|c| c.as_array()).unwrap_or(&empty); let b = new.get("content").and_then(|c| c.as_array()).unwrap_or(&empty);
    let at: Vec<String> = a.iter().map(block_text).collect(); let bt: Vec<String> = b.iter().map(block_text).collect();
    let pairs = lcs(&at, &bt);
    let (mut i, mut j, mut out, mut ins, mut del, mut chg) = (0, 0, vec![], 0, 0, 0);
    for (pi, pj) in pairs.iter().copied().chain(std::iter::once((a.len(), b.len()))) {
        // pair removed/added blocks in order: modified; extras are pure deletions/insertions
        while i < pi && j < pj {
            if at[i].trim().is_empty() && bt[j].trim().is_empty() { out.push(b[j].clone()); } else { out.push(para(diff_words(&at[i], &bt[j]))); chg += 1; }
            i += 1; j += 1;
        }
        while i < pi { if !at[i].trim().is_empty() { out.push(para(vec![text(&at[i], Some("deletion"))])); del += 1; } i += 1; }
        while j < pj { if !bt[j].trim().is_empty() { out.push(para(vec![text(&bt[j], Some("insertion"))])); ins += 1; } j += 1; }
        if pi < a.len() && pj < b.len() { out.push(b[pj].clone()); i += 1; j += 1; }
    }
    (json!({"type":"doc","content": out}), json!({"blocks_added": ins, "blocks_removed": del, "blocks_changed": chg}))
}

/// Counts pending tracked changes (suggestions) in a document.
pub fn pending_suggestions(doc: &Value) -> usize {
    let mut ids = std::collections::HashSet::new();
    fn walk(n: &Value, ids: &mut std::collections::HashSet<String>) {
        if let Some(ms) = n.get("marks").and_then(|m| m.as_array()) { for m in ms { let t = m.get("type").and_then(|t| t.as_str()).unwrap_or(""); if t == "insertion" || t == "deletion" { ids.insert(m.pointer("/attrs/id").and_then(|i| i.as_str()).unwrap_or("?").to_string()); } } }
        if let Some(c) = n.get("content").and_then(|c| c.as_array()) { for x in c { walk(x, ids); } }
    }
    walk(doc, &mut ids); ids.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(ps: &[&str]) -> Value { json!({"type":"doc","content": ps.iter().map(|p| json!({"type":"paragraph","content":[{"type":"text","text": p}]})).collect::<Vec<_>>()}) }
    fn flat(d: &Value) -> Vec<(String, String)> { let mut v = vec![]; for p in d["content"].as_array().unwrap() { for t in p["content"].as_array().unwrap_or(&vec![]) { v.push((t["marks"][0]["type"].as_str().unwrap_or("").to_string(), t["text"].as_str().unwrap_or("").to_string())); } } v }
    #[test] fn one_word_change_is_one_word() {
        let (d, s) = compare(&doc(&["Intro", "The fee is 100 EUR per month.", "End"]), &doc(&["Intro", "The fee is 120 EUR per month.", "End"]));
        assert_eq!(s["blocks_changed"], 1);
        let f = flat(&d); assert!(f.contains(&("deletion".into(), "100".into())) && f.contains(&("insertion".into(), "120".into())));
        assert!(f.contains(&("".into(), "The fee is ".into())));
    }
    #[test] fn added_and_removed_blocks() {
        let (_, s) = compare(&doc(&["A", "B", "C"]), &doc(&["A", "C", "D"]));
        assert_eq!(s["blocks_removed"], 1); assert_eq!(s["blocks_added"], 1);
    }
    #[test] fn identical_has_no_changes() { let (_, s) = compare(&doc(&["A", "B"]), &doc(&["A", "B"])); assert_eq!(s, json!({"blocks_added":0,"blocks_removed":0,"blocks_changed":0})); }
    #[test] fn counts_pending_suggestions() {
        let d = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"x","marks":[{"type":"insertion","attrs":{"id":"a"}}]},{"type":"text","text":"y","marks":[{"type":"insertion","attrs":{"id":"a"}}]},{"type":"text","text":"z","marks":[{"type":"deletion","attrs":{"id":"b"}}]}]}]});
        assert_eq!(pending_suggestions(&d), 2); assert_eq!(pending_suggestions(&doc(&["plain"])), 0);
    }
    #[test] fn word_diff_reconstructs_both_sides() {
        let (a, b) = ("alpha beta gamma delta", "alpha BETA gamma epsilon zeta");
        let nodes = diff_words(a, b);
        let old: String = nodes.iter().filter(|n| n["marks"][0]["type"] != "insertion").map(|n| n["text"].as_str().unwrap()).collect();
        let new: String = nodes.iter().filter(|n| n["marks"][0]["type"] != "deletion").map(|n| n["text"].as_str().unwrap()).collect();
        assert_eq!(old, a); assert_eq!(new, b);
    }
}
