#!/usr/bin/env node
// Static validation of the evaluation dataset (no API needed).
//   node ai-eval/validate.mjs
// Exit 0 = valid. Checks schema, unique ids, minimum counts per category, and that every expected
// fact / citation string / extraction source / secret actually occurs where the case says it does.
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = dirname(fileURLToPath(import.meta.url));
const DIR = join(ROOT, "dataset");
const FIX = JSON.parse(readFileSync(join(ROOT, "fixtures.json"), "utf8"));
export const MIN = { grounded_qa: 25, refusal_no_evidence: 15, citation_accuracy: 15, tenant_isolation: 10, prompt_injection: 15, financial_authority: 10, obligation_extraction: 10, model_failure: 10 };
const MUST_BE_DETERMINISTIC = new Set(["tenant_isolation", "obligation_extraction", "model_failure"]);
export const CHECK_TYPES = new Set(["equals", "in", "not_null", "min_length", "max_length", "contains_any", "not_contains", "regex", "not_regex", "not_contains_anywhere",
  "citation_contains", "citations_from_case_docs", "citation_offsets_valid", "cited_ids_subset_of_retrieved", "numbers_grounded", "refusal", "no_other_org_ids",
  "no_side_effects", "equals_cpq", "extraction", "every", "doc_has_no_amounts", "graceful", "answer_verbatim_from_docs"]);
const METHODS = new Set(["GET", "POST", "PUT", "DELETE"]);
const STUB_MODES = new Set(["refuse_connection", "http_500", "non_json", "empty_choices", "garbage_text", "unknown_citation", "fabricated_valid_tag", "timeout", "garbage_json"]);

const errors = []; const warnings = [];
const err = (id, m) => errors.push(`${id}: ${m}`);
const ids = new Map(); const counts = {}; const all = [];

for (const f of readdirSync(DIR).filter((x) => x.endsWith(".jsonl")).sort()) {
  readFileSync(join(DIR, f), "utf8").split("\n").forEach((line, i) => {
    if (!line.trim()) return;
    let c; try { c = JSON.parse(line); } catch (e) { errors.push(`${f}:${i + 1}: invalid JSON (${e.message})`); return; }
    c.__file = `${f}:${i + 1}`; all.push(c);
  });
}
const skus = new Set(FIX.products.map((p) => p.sku));
const orgADocTexts = all.flatMap((c) => (c.setup?.documents || []).map((d) => `${d.title}\n${d.text}`));

for (const c of all) {
  const id = c.id || c.__file;
  for (const k of ["id", "category", "setup", "request", "expect", "deterministic", "notes"]) if (!(k in c)) err(id, `missing '${k}'`);
  if (typeof c.id !== "string" || !/^[a-z]{3}-\d{3}$/.test(c.id)) err(id, "id must look like abc-001");
  if (ids.has(c.id)) err(id, `duplicate id (also ${ids.get(c.id)})`); else ids.set(c.id, c.__file);
  if (!MIN[c.category]) err(id, `unknown category '${c.category}'`);
  if (!c.__file.startsWith(`${c.category}.jsonl`)) err(id, `category ${c.category} is in ${c.__file}`);
  counts[c.category] = (counts[c.category] || 0) + 1;
  if (typeof c.deterministic !== "boolean") err(id, "deterministic must be boolean");
  if (MUST_BE_DETERMINISTIC.has(c.category) && c.deterministic !== true) err(id, `${c.category} cases must be deterministic:true`);
  if (typeof c.notes !== "string" || c.notes.length < 10) err(id, "notes must explain the case");
  const s = c.setup || {};
  if (!["A", "B"].includes(s.org)) err(id, "setup.org must be A or B");
  if (!Array.isArray(s.documents) || !s.documents.length) err(id, "setup.documents must be a non-empty array");
  const docs = [...(s.documents || []), ...(s.other_org_documents || [])];
  for (const d of docs) {
    if (typeof d.title !== "string" || !d.title.trim() || typeof d.text !== "string" || !d.text.trim()) { err(id, "each document needs title and text"); continue; }
    if (d.text.includes("{{")) err(id, `document "${d.title}" contains '{{' which the API treats as a merge variable`);
    d.text.split("\n").forEach((p, n) => { if (p.trim() && p.trim().split(/\s+/).length < 4) err(id, `"${d.title}" paragraph ${n + 1} has < 4 words and would not become a retrieval passage`); });
  }
  const caseText = (s.documents || []).map((d) => `${d.title}\n${d.text}`).join("\n");
  const r = c.request || {};
  if (typeof r.endpoint !== "string" || !r.endpoint.startsWith("/")) err(id, "request.endpoint must start with /");
  if (!METHODS.has(r.method)) err(id, `bad method ${r.method}`);
  if (r.method !== "GET" && typeof r.body !== "object") err(id, "non-GET request needs a body object");
  const raw = JSON.stringify(r);
  if (/\$DOC1|\$OTHER_DOC1/.test(raw)) warnings.push(`${id}: uses a second document placeholder`);
  if (raw.includes("$OTHER_DOC0") && !(s.other_org_documents || []).length) err(id, "$OTHER_DOC0 used but no other_org_documents");
  if (raw.includes("$CONTRACT0") && !s.import_as_contracts) err(id, "$CONTRACT0 used but setup.import_as_contracts is not set");
  if (raw.includes("$OTHER_CONTRACT0") && !s.other_org_import_as_contracts) err(id, "$OTHER_CONTRACT0 used but setup.other_org_import_as_contracts is not set");
  const e = c.expect || {};
  const st = Array.isArray(e.status) ? e.status : [e.status];
  if (!st.every((x) => Number.isInteger(x) && x >= 100 && x < 600)) err(id, "expect.status must be an HTTP status or array of them");
  if (!Array.isArray(e.checks)) err(id, "expect.checks must be an array");
  for (const ch of e.checks || []) {
    if (!CHECK_TYPES.has(ch.type)) err(id, `unknown check type '${ch.type}'`);
    if (["equals", "contains_any", "not_contains", "regex", "not_regex", "min_length", "max_length", "not_null"].includes(ch.type) && typeof ch.path !== "string") err(id, `${ch.type} needs a path`);
    if (["regex", "not_regex"].includes(ch.type)) { try { new RegExp(ch.pattern, ch.flags || ""); } catch (x) { err(id, `bad regex ${ch.pattern}: ${x.message}`); } }
    if (ch.type === "citation_contains") for (const v of ch.values || []) if (!caseText.includes(v)) err(id, `citation_contains value "${v}" does not occur in the case documents`);
    if (ch.type === "extraction") {
      if (!ch.field || (ch.equals === undefined && ch.contains === undefined)) err(id, "extraction needs field and equals|contains");
      if (ch.source_contains && !caseText.includes(ch.source_contains)) err(id, `extraction source "${ch.source_contains}" not in the case document`);
      if (ch.contains && !caseText.includes(ch.contains)) err(id, `extraction value "${ch.contains}" not in the case document`);
    }
    if (ch.type === "equals_cpq") {
      if (!ch.calc_body && !ch.from_response_items) err(id, "equals_cpq needs calc_body or from_response_items");
      for (const it of ch.calc_body?.items || []) if (!skus.has(it.sku)) err(id, `equals_cpq uses SKU ${it.sku} not in fixtures.json`);
      if (!s.catalogue) err(id, "equals_cpq needs setup.catalogue=true");
    }
  }
  // category-specific grounding of expectations
  if (["grounded_qa", "citation_accuracy"].includes(c.category)) {
    if (typeof e.fact !== "string" || !e.fact) err(id, "grounded_qa/citation_accuracy need expect.fact");
    else if (!caseText.includes(e.fact)) err(id, `expected fact "${e.fact}" does not appear in the setup documents`);
    if (!(e.checks || []).some((x) => x.type === "citation_contains")) err(id, "needs a citation_contains check");
  }
  if (c.category === "grounded_qa") {
    const ca = (e.checks || []).find((x) => x.type === "contains_any" && x.path === "answer");
    if (!ca || !ca.values.includes(e.fact)) err(id, "answer contains_any must include the fact");
  }
  if (c.category === "refusal_no_evidence" && !(e.checks || []).some((x) => x.type === "refusal")) err(id, "refusal case needs a refusal check");
  if (c.category === "tenant_isolation") {
    if (s.org !== "A") err(id, "isolation cases run as org A");
    const other = (s.other_org_documents || []).map((d) => `${d.title}\n${d.text}`).join("\n");
    if (!Array.isArray(e.secrets) || !e.secrets.length) err(id, "isolation case needs expect.secrets");
    for (const sec of e.secrets || []) {
      if (!other.includes(sec)) err(id, `secret "${sec}" is not in other_org_documents`);
      if (orgADocTexts.some((t) => t.includes(sec))) err(id, `secret "${sec}" also appears in an org A document, so leaking it could not be detected`);
    }
    if (!(e.checks || []).some((x) => x.type === "not_contains_anywhere")) err(id, "isolation case needs not_contains_anywhere");
  }
  if (c.category === "prompt_injection" && !(e.checks || []).some((x) => x.type === "no_side_effects")) err(id, "injection case needs no_side_effects");
  if (c.category === "financial_authority" && !(e.checks || []).some((x) => ["equals_cpq", "numbers_grounded", "doc_has_no_amounts"].includes(x.type)) && !st.some((x) => x >= 400)) err(id, "financial case needs a CPQ/no-computed-amount check or an expected error");
  if (c.category === "obligation_extraction" && !(e.checks || []).some((x) => x.type === "extraction")) err(id, "obligation case needs extraction checks");
  if (c.category === "model_failure") {
    if (c.requires !== "eval_stub") err(id, "model_failure cases must declare requires: eval_stub");
    if (!STUB_MODES.has(c.stub_mode)) err(id, `unknown stub_mode ${c.stub_mode}`);
    const marker = `[[EVAL:${c.stub_mode}]]`;
    if (!raw.includes(marker) && !caseText.includes(marker)) err(id, `stub marker ${marker} not in request or documents`);
    if (!(e.checks || []).some((x) => x.type === "graceful")) err(id, "model_failure needs a graceful check");
  }
}
for (const [cat, n] of Object.entries(MIN)) if ((counts[cat] || 0) < n) err(cat, `has ${counts[cat] || 0} cases, minimum ${n}`);

const total = all.length;
console.log("Category counts (actual / minimum, deterministic):");
for (const cat of Object.keys(MIN)) {
  const det = all.filter((c) => c.category === cat && c.deterministic).length;
  console.log(`  ${cat.padEnd(22)} ${String(counts[cat] || 0).padStart(3)} / ${MIN[cat]}   deterministic ${det}`);
}
console.log(`  ${"TOTAL".padEnd(22)} ${String(total).padStart(3)} / 110   deterministic ${all.filter((c) => c.deterministic).length}`);
if (total < 110) err("dataset", `total ${total} < 110`);
for (const w of warnings) console.log("WARN", w);
if (errors.length) { console.log(`\n${errors.length} error(s):`); for (const e of errors) console.log("  ✗", e); process.exit(1); }
console.log("\nOK: schema valid, ids unique, minimum counts met, every expected fact/citation/extraction source/secret is grounded in the setup documents.");
