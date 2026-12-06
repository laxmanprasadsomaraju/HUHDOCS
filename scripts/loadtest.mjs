// Minimal HTTP load generator (no dependencies). Measures latency percentiles and throughput for
// representative API calls at a fixed concurrency. Usage:
//   WIGMORE_API_URL=http://localhost:8080 WIGMORE_EMAIL=… WIGMORE_PASSWORD=… node scripts/loadtest.mjs [seconds=20] [concurrency=16]
// Results are written to evidence/test-runs/loadtest-<timestamp>.json. Numbers depend on the machine; record them with its specs.
import fs from "node:fs";
const API = process.env.WIGMORE_API_URL || "http://localhost:8080"; const KEY = process.env.WIGMORE_API_KEY;
const secs = +(process.argv[2] || 20), conc = +(process.argv[3] || 16);
// API keys are rate-limited per key (HTTP 429 by design), so the default mode signs in with a browser-style session.
let H = { authorization: `Bearer ${KEY}`, "content-type": "application/json" };
if (process.env.WIGMORE_EMAIL) {
  const r = await fetch(`${API}/api/v1/auth/login`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ email: process.env.WIGMORE_EMAIL, password: process.env.WIGMORE_PASSWORD }) });
  const cookies = r.headers.getSetCookie().map(c => c.split(";")[0]); const csrf = cookies.find(c => c.startsWith("wd_csrf="))?.split("=")[1];
  H = { cookie: cookies.join("; "), "x-csrf-token": csrf, "content-type": "application/json" };
}
const products = (await (await fetch(`${API}/api/v1/products`, { headers: H })).json()); const sku = (products.items || products)[0].sku;
const scenarios = {
  "GET /health/ready": () => fetch(`${API}/health/ready`),
  "GET /documents (list)": () => fetch(`${API}/api/v1/documents?limit=25`, { headers: H }),
  "POST /quotes/calculate (CPQ engine)": () => fetch(`${API}/api/v1/quotes/calculate`, { method: "POST", headers: H, body: JSON.stringify({ items: [{ sku, quantity: "12" }], term_months: 24 }) }),
  "POST /reports/run (grouped)": () => fetch(`${API}/api/v1/reports/run`, { method: "POST", headers: H, body: JSON.stringify({ dataset: "documents", metrics: ["count"], group_by: ["status"], relative: "all_time" }) }),
  "GET /search": () => fetch(`${API}/api/v1/search?q=proposal`, { headers: H }),
};
const pct = (a, p) => a[Math.min(a.length - 1, Math.floor(a.length * p))];
const out = { at: new Date().toISOString(), api: API, seconds: secs, concurrency: conc, results: [] };
for (const [name, fn] of Object.entries(scenarios)) {
  const lat = []; let errors = 0; const end = Date.now() + secs * 1000;
  await Promise.all(Array.from({ length: conc }, async () => { while (Date.now() < end) { const t = performance.now(); try { const r = await fn(); await r.arrayBuffer(); if (!r.ok) errors++; } catch { errors++; } lat.push(performance.now() - t); } }));
  lat.sort((a, b) => a - b);
  const r = { scenario: name, requests: lat.length, errors, rps: +(lat.length / secs).toFixed(1), p50_ms: +pct(lat, 0.5).toFixed(1), p95_ms: +pct(lat, 0.95).toFixed(1), p99_ms: +pct(lat, 0.99).toFixed(1) };
  out.results.push(r); console.log(JSON.stringify(r));
}
fs.mkdirSync(new URL("../evidence/test-runs/", import.meta.url), { recursive: true });
fs.writeFileSync(new URL(`../evidence/test-runs/loadtest-${out.at.replace(/[:.]/g, "")}.json`, import.meta.url), JSON.stringify(out, null, 2));
