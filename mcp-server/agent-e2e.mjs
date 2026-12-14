// Authorised-agent end-to-end demonstration over MCP (stdio).
// An AI agent (driven here by a deterministic script standing in for the model's tool calls)
// turns business requirements into a signed proposal using only MCP tools:
//   requirements → company + contact → products → quote priced by the Rust CPQ engine →
//   approval by a DIFFERENT principal (manager key, segregation of duties) → proposal document →
//   recipients → internal document approval → send (explicit confirm) → recipient signs
//   (SIMULATED recipient via the public signing API — the agent never signs for a customer) →
//   integrity verification + certificate.
// Env: WIGMORE_API_URL, AGENT_KEY (rep/owner key), APPROVER_KEY (manager key). Writes a JSON report.
import { spawn } from "node:child_process";
import fs from "node:fs";
import assert from "node:assert/strict";

const API = process.env.WIGMORE_API_URL || "http://localhost:8080";
function server(key) {
  const p = spawn(process.execPath, [new URL("./index.mjs", import.meta.url).pathname], { env: { ...process.env, WIGMORE_API_KEY: key }, stdio: ["pipe", "pipe", "inherit"] });
  let buf = ""; const waiters = new Map(); let n = 0;
  p.stdout.on("data", d => { buf += d; let i; while ((i = buf.indexOf("\n")) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); const m = JSON.parse(l); waiters.get(m.id)?.(m); } });
  const rpc = (method, params) => new Promise(r => { const id = ++n; waiters.set(id, r); p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n"); });
  const tool = async (name, args = {}) => { const r = (await rpc("tools/call", { name, arguments: args })).result; if (r.isError) throw new Error(`${name}: ${r.content[0].text}`); return JSON.parse(r.content[0].text); };
  // two-step confirmation (MCP 0.4): preview → token bound to the same arguments → execute
  const confirm = async (name, args = {}) => { const r1 = (await rpc("tools/call", { name, arguments: args })).result; if (r1.isError) throw new Error(`${name}: ${r1.content[0].text}`);
    const token = r1.structuredContent?.confirmation_token; if (!token) throw new Error(`${name}: no confirmation token in preview`);
    const r2 = (await rpc("tools/call", { name, arguments: { ...args, confirmation_token: token } })).result; if (r2.isError) throw new Error(`${name}: ${r2.content[0].text}`); return JSON.parse(r2.content[0].text); };
  const preview = async (name, args = {}) => (await rpc("tools/call", { name, arguments: args })).result;
  return { rpc, tool, confirm, preview, kill: () => p.kill() };
}
const list = x => Array.isArray(x) ? x : x.items;
const log = []; const step = (s, d) => { log.push({ step: s, ...d }); console.log(`✓ ${s}`, JSON.stringify(d).slice(0, 160)); };

const agent = server(process.env.AGENT_KEY); const approver = server(process.env.APPROVER_KEY);
try {
  await agent.rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "agent-e2e", version: "1" } });
  const requirements = { customer: `Harbourline Freight ${Date.now()}`, contact: { first_name: "Ciara", last_name: "Walsh", email: `ciara.${Date.now()}@harbourline.example` }, seats: 25, term_months: 24, wants_training: true };
  step("requirements", requirements);
  const company = await agent.tool("create_company", { name: requirements.customer, industry: "Logistics" });
  const contact = await agent.tool("create_contact", { ...requirements.contact, company_id: company.id });
  step("CRM records", { company: company.id, contact: contact.id });
  const products = list(await agent.tool("list_products"));
  const sku = s => products.find(p => p.sku === s)?.sku; assert.ok(sku("WD-PLAT") && sku("WD-SEAT"), "catalogue has the platform and seat products");
  const quote = await agent.tool("create_quote", { company_id: company.id, contact_id: contact.id, term_months: requirements.term_months, items: [{ sku: "WD-PLAT", quantity: "1" }, { sku: "WD-SEAT", quantity: String(requirements.seats) }, ...(requirements.wants_training ? [{ sku: "WD-TRN", quantity: "1" }] : [])] });
  assert.equal(quote.totals.engine_version, "cpq-1.1.0"); // prices come from the engine, never from the agent
  step("quote priced by backend", { number: quote.number, total: quote.totals.total, tcv: quote.totals.tcv, engine: quote.totals.engine_version });
  let sub = await agent.tool("submit_quote", { id: quote.id });
  if (sub.status === "pending_approval") {
    let refused = false; try { await agent.confirm("decide_quote", { id: quote.id, decision: "approved" }); } catch { refused = true; }
    step("agent cannot approve its own quote", { refused });
    sub = await approver.confirm("decide_quote", { id: quote.id, decision: "approved", comment: "approved by manager via MCP" });
  }
  step("quote approved", { status: sub.status || "approved" });
  const doc = await agent.tool("quote_to_document", { id: quote.id });
  const docId = doc.document_id || doc.id;
  await agent.tool("set_recipients", { id: docId, recipients: [{ name: `${requirements.contact.first_name} ${requirements.contact.last_name}`, email: requirements.contact.email, role: "signer" }] });
  step("proposal document", { document: docId });
  await agent.tool("request_approval", { id: docId });
  await approver.confirm("decide_document_approval", { id: docId, decision: "approved" });
  step("document approved by manager", {});
  const pv = await agent.preview("send_document", { id: docId, message: "Proposal as discussed." });
  assert.equal(pv.structuredContent?.status, "confirmation_required"); assert.match(pv.content[0].text, /nothing has been done/);
  const stillDraft = await agent.tool("get_document", { id: docId }); assert.notEqual(stillDraft.status, "sent", "preview must not send");
  // a token for different arguments is refused
  const wrong = (await agent.rpc("tools/call", { name: "send_document", arguments: { id: docId, message: "DIFFERENT", confirmation_token: pv.structuredContent.confirmation_token } })).result;
  assert.ok(wrong.isError && /does not match/.test(wrong.content[0].text), "token bound to arguments"); const sent = await agent.confirm("send_document", { id: docId, message: "Proposal as discussed." });
  step("sent (explicit confirm required)", { hash: sent.document_hash });
  // SIMULATED recipient: completes the public signing flow (the agent cannot sign for the customer).
  const url = new URL(sent.links[0].url); const token = url.pathname.split("/").pop();
  const pub = (m, p, b) => fetch(`${API}/api/v1/public/sign/${token}${p}`, { method: m, headers: { "content-type": "application/json" }, body: b ? JSON.stringify(b) : undefined });
  assert.equal((await pub("GET", "")).status, 200);
  const signed = await pub("POST", "/complete", { consent: true, signature: { method: "typed", value: `${requirements.contact.first_name} ${requirements.contact.last_name}` } });
  assert.ok(signed.status < 300, `sign ${signed.status} ${await signed.text()}`);
  step("recipient signed (SIMULATED recipient)", {});
  for (let i = 0; i < 60; i++) { if ((await agent.tool("get_document", { id: docId })).status === "completed") break; await new Promise(r => setTimeout(r, 1000)); }
  const verify = await agent.tool("verify_document", { id: docId }); assert.equal(verify.valid, true);
  const cert = await agent.tool("document_certificate", { id: docId });
  step("verified + certificate", { valid: verify.valid, signers: cert.recipients.length, hash: cert.document.document_hash });
  fs.mkdirSync(new URL("../evidence/14-mcp/", import.meta.url), { recursive: true });
  fs.writeFileSync(new URL("../evidence/14-mcp/agent-e2e-report.json", import.meta.url), JSON.stringify({ at: new Date().toISOString(), passed: true, steps: log }, null, 2));
  console.log("\nAGENT E2E PASSED");
} catch (e) { console.error("AGENT E2E FAILED:", e.message); process.exitCode = 1; }
finally { agent.kill(); approver.kill(); }
