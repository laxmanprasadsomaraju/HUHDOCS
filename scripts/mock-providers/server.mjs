#!/usr/bin/env node
// Provider contract mock for Wigmore Doc integration tests and local demos.
//
// The API rewrites every provider URL to  {MOCK}/{original-host}{path}  when
// INTEGRATIONS_MOCK_BASE is set, so this one server impersonates HubSpot, Salesforce,
// Pipedrive, Zoho, Google Drive, Microsoft Graph, Dropbox, Slack, Teams, PayPal, QuickBooks,
// Xero and BambooHR. Response bodies follow the shapes in each provider's public API reference
// (see fixtures.mjs). This is a CONTRACT mock: it proves Wigmore sends the right requests and
// handles the documented responses. It does not prove a live account works; the owner's
// sandbox run (scripts/verify-integrations.sh) does that.
//
// Control endpoints:  GET /__requests  (recorded requests)   POST /__reset
//                     POST /__fail {host, path, status, times, retry_after}  (inject failures)
import http from "node:http";
import { routes } from "./fixtures.mjs";

const port = Number(process.env.PORT || process.argv[2] || 0);
let log = [];
let failures = [];

function readBody(req) {
  return new Promise((resolve) => { const chunks = []; req.on("data", (c) => chunks.push(c)); req.on("end", () => resolve(Buffer.concat(chunks))); });
}

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url, "http://mock");
  const body = await readBody(req);
  const send = (status, obj, headers = {}) => { res.writeHead(status, { "content-type": "application/json", ...headers }); res.end(typeof obj === "string" ? obj : JSON.stringify(obj)); };
  if (url.pathname === "/__requests") return send(200, log);
  if (url.pathname === "/__reset") { log = []; failures = []; return send(200, { ok: true }); }
  if (url.pathname === "/__fail") { failures.push(JSON.parse(body.toString() || "{}")); return send(200, { ok: true }); }

  const [, host, ...rest] = url.pathname.split("/");
  const path = "/" + rest.join("/");
  const text = body.toString("utf8");
  let json = null; try { json = JSON.parse(text); } catch {}
  const entry = { method: req.method, host, path, query: Object.fromEntries(url.searchParams), headers: req.headers, body_json: json, body_text: json ? undefined : text.slice(0, 4000), body_bytes: body.length };
  log.push(entry);

  const f = failures.find((x) => x.host === host && path.startsWith(x.path) && x.times > 0);
  if (f) { f.times -= 1; return send(f.status, { error: "injected", status: f.status }, f.retry_after ? { "retry-after": String(f.retry_after) } : {}); }

  for (const r of routes) {
    if (r.host !== host) continue;
    if (r.method && r.method !== req.method) continue;
    const m = typeof r.path === "string" ? (path === r.path ? [] : null) : path.match(r.path);
    if (!m) continue;
    if (r.auth && !r.auth(req.headers)) return send(401, { error: "invalid_token" });
    const out = r.respond({ req, url, path, match: m, json, text, headers: req.headers });
    if (out && out.redirect) { res.writeHead(302, { location: out.redirect }); return res.end(); }
    const env = out && typeof out.status === "number" && "body" in out;
    return env ? send(out.status, out.body, out.headers || {}) : send(200, out ?? {});
  }
  send(404, { error: "no mock route", host, path, method: req.method });
});

server.listen(port, "127.0.0.1", () => { console.log(`MOCK_LISTENING ${server.address().port}`); });
