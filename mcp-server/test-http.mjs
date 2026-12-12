// HTTP transport test: starts the server with MCP_HTTP_PORT and checks auth, origin, protocol and a real tool call.
import fs from "node:fs";
import { spawn } from "node:child_process";
import assert from "node:assert/strict";
const port = 18790; const key = process.env.WIGMORE_API_KEY;
const p = spawn(process.execPath, [new URL("./index.mjs", import.meta.url).pathname], { env: { ...process.env, MCP_HTTP_PORT: String(port), WIGMORE_API_KEY: "" }, stdio: ["ignore", "ignore", "pipe"] });
await new Promise(r => p.stderr.on("data", d => String(d).includes("HTTP on") && r()));
const post = (body, h = {}) => fetch(`http://127.0.0.1:${port}/mcp`, { method: "POST", headers: { "content-type": "application/json", ...h }, body: JSON.stringify(body) });
const res = []; const t = async (n, f) => { try { await f(); res.push(["PASS", n]); } catch (e) { res.push(["FAIL", n, e.message]); } };
await t("health", async () => assert.equal((await (await fetch(`http://127.0.0.1:${port}/health`)).json()).version, JSON.parse(fs.readFileSync(new URL("./package.json", import.meta.url))).version));
await t("no key → 401", async () => assert.equal((await post({ jsonrpc: "2.0", id: 1, method: "tools/list" })).status, 401));
await t("foreign origin → 403", async () => assert.equal((await post({ jsonrpc: "2.0", id: 1, method: "tools/list" }, { authorization: `Bearer ${key}`, origin: "https://evil.example" })).status, 403));
await t("initialize + tools/list", async () => { const r = await (await post([{ jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "t", version: "1" } } }, { jsonrpc: "2.0", id: 2, method: "tools/list" }], { authorization: `Bearer ${key}` })).json(); assert.equal(r[0].result.serverInfo.name, "wigmore-doc"); assert.ok(r[1].result.tools.length >= 60); });
await t("tool call uses the caller's key", async () => { const r = await (await post({ jsonrpc: "2.0", id: 3, method: "tools/call", params: { name: "list_products", arguments: {} } }, { authorization: `Bearer ${key}` })).json(); assert.ok(!r.result.isError, JSON.stringify(r).slice(0, 200)); });
await t("bad key rejected by the API", async () => { const r = await (await post({ jsonrpc: "2.0", id: 4, method: "tools/call", params: { name: "list_products", arguments: {} } }, { authorization: "Bearer wd_live_aaaaaaaaaaaaaaaaaaaaaaaa" })).json(); assert.ok(r.result.isError); });
p.kill(); for (const r of res) console.log(r.join(" | ")); const f = res.filter(r => r[0] === "FAIL").length; console.log(`\n${res.length - f}/${res.length} passed`); process.exitCode = f ? 1 : 0;
