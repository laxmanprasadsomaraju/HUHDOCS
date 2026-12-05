// Integration test: drives the MCP server over stdio against a running Wigmore Doc API.
// Requires WIGMORE_API_URL and WIGMORE_API_KEY (an org API key with default scopes).
import { spawn } from "node:child_process";
import assert from "node:assert/strict";
const p = spawn(process.execPath, [new URL("./index.mjs", import.meta.url).pathname], { env: process.env, stdio: ["pipe", "pipe", "inherit"] });
let buf = ""; const waiters = new Map(); let n = 0;
p.stdout.on("data", d => { buf += d; let i; while ((i = buf.indexOf("\n")) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); const m = JSON.parse(l); waiters.get(m.id)?.(m); } });
const rpc = (method, params) => new Promise(r => { const id = ++n; waiters.set(id, r); p.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n"); });
const tool = async (name, args) => { const r = await rpc("tools/call", { name, arguments: args }); return r.result; };
const results = []; const t = async (name, fn) => { try { await fn(); results.push(["PASS", name]); } catch (e) { results.push(["FAIL", name, e.message]); } };

await t("initialize", async () => { const r = await rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "test", version: "1" } }); assert.equal(r.result.serverInfo.name, "wigmore-doc"); });
await t("tools/list has >= 35 tools with schemas", async () => { const r = await rpc("tools/list", {}); assert.ok(r.result.tools.length >= 35); for (const x of r.result.tools) assert.equal(x.inputSchema.type, "object"); });
await t("unknown method -> -32601", async () => { const r = await rpc("nope/nope", {}); assert.equal(r.error.code, -32601); });
await t("whoami", async () => { const r = await tool("whoami", {}); assert.ok(!r.isError, r.content[0].text); });
await t("list_templates returns >= 30", async () => { const r = await tool("list_templates", {}); const d = JSON.parse(r.content[0].text); assert.ok((d.items || d).length >= 30); });
let docId;
await t("create_document from template", async () => { const tp = JSON.parse((await tool("list_templates", {})).content[0].text); const tpl = (tp.items || tp)[0]; const r = await tool("create_document", { title: "MCP-created doc", template_id: tpl.id, variables: { "client.company": "MCP Test GmbH" } }); assert.ok(!r.isError, r.content[0].text); docId = JSON.parse(r.content[0].text).id; assert.ok(docId); });
await t("append_paragraphs edits draft and bumps revision", async () => { const before = JSON.parse((await tool("get_document", { id: docId })).content[0].text).revision; const r = await tool("append_paragraphs", { id: docId, heading: "Added by Claude", paragraphs: ["First agent paragraph.", "Second."] }); assert.ok(!r.isError, r.content[0].text); const after = JSON.parse((await tool("get_document", { id: docId })).content[0].text); assert.ok(after.revision > before); assert.ok(JSON.stringify(after.content).includes("Added by Claude")); });
await t("stale base_revision rejected (optimistic lock)", async () => { const r = await tool("update_document", { id: docId, base_revision: 1, content: { type: "doc", content: [] } }); assert.ok(r.isError); assert.match(r.content[0].text, /409/); });
await t("send_document without confirm is refused", async () => { const r = await tool("send_document", { id: docId, confirm: false }); assert.ok(r.isError); assert.match(r.content[0].text, /confirm/); });
await t("api_request POST without confirm refused", async () => { const r = await tool("api_request", { method: "POST", path: "/companies", body: { name: "x" } }); assert.ok(r.isError); });
await t("api_request blocks platform paths", async () => { const r = await tool("api_request", { method: "GET", path: "/platform/tenants" }); assert.ok(r.isError); });
await t("calculate_quote uses CPQ engine", async () => { const prods = JSON.parse((await tool("list_products", {})).content[0].text); const p0 = (prods.items || prods)[0]; const r = await tool("calculate_quote", { items: [{ sku: p0.sku, quantity: "3" }], term_months: 12 }); assert.ok(!r.isError, r.content[0].text); const d = JSON.parse(r.content[0].text); assert.ok(d.totals || d.total || d.grand_total, "has totals"); });
await t("search", async () => { const r = await tool("search", { q: "MCP" }); assert.ok(!r.isError, r.content[0].text); });
await t("list_kpis", async () => { const r = await tool("list_kpis", {}); assert.ok(!r.isError); });
await t("verify_document", async () => { const r = await tool("verify_document", { id: docId }); assert.ok(!r.isError, r.content[0].text); });
await t("resources/read openapi", async () => { const r = await rpc("resources/read", { uri: "wigmore://openapi" }); assert.match(r.result.contents[0].text, /openapi: 3/); });
await t("unknown tool -> error", async () => { const r = await rpc("tools/call", { name: "drop_db", arguments: {} }); assert.equal(r.error.code, -32602); });
p.kill();
for (const r of results) console.log(r.join(" | "));
const failed = results.filter(r => r[0] === "FAIL").length; console.log(`\n${results.length - failed}/${results.length} passed`); process.exit(failed ? 1 : 0);
