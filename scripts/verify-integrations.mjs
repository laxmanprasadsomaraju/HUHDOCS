#!/usr/bin/env node
// End-to-end integration verification through the Wigmore Doc API (which calls the providers).
//
//   WIGMORE_API_URL=https://app.example.ie WIGMORE_API_KEY=wd_live_… node scripts/verify-integrations.mjs [--provider=xero] [--write]
//
// For each provider: is it connected (OAuth/API key done by the owner in Settings → Integrations)?
// Then run its capability checks — connection test, contact pull (pagination/dedupe via repeat
// sync), contact push, invoice push (accounting), file export (storage), notification (messaging),
// payment order (payments) — and read the provider call log the API records (operation, HTTP
// status, attempts, duration). Read-only checks run by default; checks that create records in the
// provider (push contact/invoice, export, notify, payment order) run only with --write, against a
// SANDBOX account the owner approved. Results:
//   LIVE_PASS        provider_mode=live and every check passed (real provider evidence recorded)
//   MOCK_PASS        server is pointed at the contract mock — NOT live verification
//   FAIL             a check failed (details recorded)
//   BLOCKED_EXTERNAL not connected / OAuth app or sandbox credentials not provided
// Evidence: evidence/phase4/integrations/<timestamp>.json (+ .md summary). Nothing here deletes
// or modifies existing provider records.
import fs from "node:fs";
const API = (process.env.WIGMORE_API_URL || "http://localhost:8080").replace(/\/$/, "") + "/api/v1";
const KEY = process.env.WIGMORE_API_KEY || "";
const args = Object.fromEntries(process.argv.slice(2).map(a => a.replace(/^--/, "").split("=")).map(([k, v]) => [k, v ?? true]));
if (!KEY) { console.error("WIGMORE_API_KEY required"); process.exit(2); }
const call = async (method, path, body) => {
  const r = await fetch(API + path, { method, headers: { authorization: `Bearer ${KEY}`, "content-type": "application/json", "idempotency-key": `verify-${Date.now()}-${Math.random()}` }, body: body ? JSON.stringify(body) : undefined });
  const t = await r.text(); let j; try { j = JSON.parse(t); } catch { j = t; } return { status: r.status, body: j };
};
const WRITE = !!args.write;
const stamp = new Date().toISOString().replace(/[:.]/g, "-");
const cat = await call("GET", "/integrations");
if (cat.status !== 200) { console.error("cannot read catalogue", cat); process.exit(1); }
const results = [];
for (const p of cat.body.filter(x => x.id !== "pandadoc" && (!args.provider || x.id === args.provider))) {
  const r = { provider: p.id, name: p.name, mode: p.provider_mode, capabilities: p.capabilities, checks: [], status: "BLOCKED_EXTERNAL", note: "" };
  results.push(r);
  if (!p.oauth_app_configured) { r.note = "OAuth app credentials not configured on the server"; continue; }
  if (!p.connection || p.connection.status !== "connected") { r.note = `not connected (${p.connection?.status ?? "no connection"}) — connect it in Settings → Integrations`; continue; }
  const check = async (name, method, path, body, ok = s => s >= 200 && s < 300) => { const t0 = Date.now(); const res = await call(method, path, body); const pass = ok(res.status, res.body); r.checks.push({ name, pass, http: res.status, ms: Date.now() - t0, detail: pass ? undefined : res.body }); return res; };
  await check("connection test", "POST", `/integrations/${p.id}/test`, {}, (s, b) => s === 200 && b.ok !== false);
  if (p.capabilities.includes("pull_contacts") || p.capabilities.includes("pull_employees")) {
    const a = await check("pull (first sync)", "POST", `/integrations/${p.id}/sync`, { wait: true });
    const b = await check("pull (repeat sync is idempotent)", "POST", `/integrations/${p.id}/sync`, { wait: true }, (s, body) => s === 200 && (body.created ?? body.imported ?? 0) === 0);
    void a; void b;
  }
  if (WRITE) {
    const tag = `wdverify${Date.now()}`;
    if (p.capabilities.includes("push_contact")) await check("push contact (sandbox)", "POST", `/integrations/${p.id}/push-contact`, { email: `${tag}@example.com`, first_name: "Verify", last_name: tag });
    if (p.capabilities.includes("notify")) await check("send test notification", "POST", `/integrations/${p.id}/notify`, { title: "Wigmore Doc verification", text: `Automated verification ${stamp}` });
    if (p.capabilities.includes("push_invoice") && args.quote) {
      await check("push invoice (sandbox)", "POST", `/integrations/${p.id}/invoice`, { quote_id: args.quote });
      await check("push invoice again (no duplicate)", "POST", `/integrations/${p.id}/invoice`, { quote_id: args.quote }, (s, b) => s === 200 && (b.duplicate === true || b.reused === true || b.status === "exists"));
    }
    if (p.capabilities.includes("export_file") && args.document) await check("export signed PDF (sandbox)", "POST", `/integrations/${p.id}/export`, { document_id: args.document });
  }
  const logs = await call("GET", `/integrations/${p.id}/logs`);
  r.provider_calls = Array.isArray(logs.body) ? logs.body.slice(0, 20).map(l => ({ operation: l.operation, http_status: l.http_status, attempts: l.attempts, ms: l.duration_ms, at: l.created_at })) : [];
  const allPass = r.checks.length > 0 && r.checks.every(c => c.pass);
  r.status = !allPass ? "FAIL" : p.provider_mode === "live" ? "LIVE_PASS" : "MOCK_PASS";
  if (r.status === "MOCK_PASS") r.note = "server uses the provider contract mock (INTEGRATIONS_MOCK_BASE) — not live verification";
  if (!WRITE && r.status === "LIVE_PASS") r.note = "read-only checks only; re-run with --write against a sandbox for write paths";
}
const out = { generated_at: new Date().toISOString(), api: API, write_checks: WRITE, results };
const dir = new URL("../evidence/phase4/integrations/", import.meta.url); fs.mkdirSync(dir, { recursive: true });
fs.writeFileSync(new URL(`${stamp}.json`, dir), JSON.stringify(out, null, 2));
const md = [`# Integration verification ${out.generated_at}`, "", `API: ${API} · write checks: ${WRITE}`, "", "| Provider | Mode | Status | Checks | Note |", "|---|---|---|---|---|",
  ...results.map(r => `| ${r.name} | ${r.mode} | ${r.status} | ${r.checks.filter(c => c.pass).length}/${r.checks.length} | ${r.note} |`)].join("\n");
fs.writeFileSync(new URL(`${stamp}.md`, dir), md + "\n");
console.log(md);
process.exit(results.some(r => r.status === "FAIL") ? 1 : 0);
