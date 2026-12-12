// Expensive-operation benchmarks (run separately from the read-path load test, because each of
// these is dominated by one heavy dependency). No dependencies. Usage:
//   WIGMORE_API_URL=http://localhost:8080 WIGMORE_EMAIL=demo@wigmore.dev WIGMORE_PASSWORD=… \
//   MOCK_URL=http://127.0.0.1:4545 node scripts/bench-expensive.mjs [out.json]
// Each scenario reports n, p50/p95/max latency and throughput at the stated concurrency.
import fs from "node:fs";
const API = (process.env.WIGMORE_API_URL || "http://localhost:8080") + "/api/v1";
const out = { at: new Date().toISOString(), api: API, host: { cpus: (await import("node:os")).cpus().length, mem_gb: +((await import("node:os")).totalmem() / 2 ** 30).toFixed(1) }, results: [] };
const r = await fetch(`${API}/auth/login`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ email: process.env.WIGMORE_EMAIL || "demo@wigmore.dev", password: process.env.WIGMORE_PASSWORD || "WigmoreDemo2025!" }) });
const tok = (await r.json()).token; const H = { authorization: `Bearer ${tok}`, "content-type": "application/json" };
const call = async (m, p, b, extra = {}) => { const res = await fetch(`${API}${p}`, { method: m, headers: { ...H, ...extra.headers }, body: b === undefined ? undefined : (b instanceof Uint8Array || b instanceof FormData ? b : JSON.stringify(b)) }); const t = res.headers.get("content-type") || ""; const body = t.includes("json") ? await res.json() : await res.arrayBuffer(); if (!res.ok) throw new Error(`${m} ${p} → ${res.status} ${JSON.stringify(body).slice(0, 200)}`); return body; };
const pct = (a, p) => a[Math.min(a.length - 1, Math.floor(a.length * p))];
async function bench(name, n, conc, fn, note) {
  const lat = []; let errors = 0, i = 0; const t0 = performance.now();
  await Promise.all(Array.from({ length: conc }, async () => { while (i < n) { const k = i++; const t = performance.now(); try { await fn(k); } catch (e) { errors++; if (errors < 3) console.error(name, e.message); } lat.push(performance.now() - t); } }));
  const wall = (performance.now() - t0) / 1000; lat.sort((a, b) => a - b);
  const res = { scenario: name, n, concurrency: conc, errors, per_sec: +(n / wall).toFixed(2), p50_ms: Math.round(pct(lat, 0.5)), p95_ms: Math.round(pct(lat, 0.95)), max_ms: Math.round(lat[lat.length - 1]), note };
  out.results.push(res); console.log(JSON.stringify(res)); return res;
}
const para = (t) => ({ type: "paragraph", content: [{ type: "text", text: t }] });
const bigDoc = { type: "doc", content: Array.from({ length: 120 }, (_, i) => i % 15 === 0 ? { type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: `Section ${i / 15 + 1}` }] } : para(`Clause ${i}. The supplier shall provide the services described in Schedule ${i % 7} with reasonable skill and care, and the customer shall pay the fees within thirty days of a valid invoice.`)) };

// 1. PDF rendering (Gotenberg/Chromium): ~8-page document, fresh render each time
const docs = []; for (let k = 0; k < 4; k++) docs.push((await call("POST", "/documents", { title: `Bench PDF ${k}`, content: bigDoc })).id);
await bench("PDF render (8-page document, Gotenberg)", 12, 2, async (k) => { await call("GET", `/documents/${docs[k % docs.length]}/export.pdf`); }, "fresh render per request; Chromium in Gotenberg is the bottleneck");

// 2. Large upload: a real PDF padded to 5 MB (whitespace after %%EOF) → PDF parse → storage (+ ClamAV when configured)
const src = fs.readFileSync(new URL("../evidence/03-pdf/complex-proposal.pdf", import.meta.url));
const big = new Uint8Array(5 * 1024 * 1024); big.fill(32); big.set(src); big[src.length] = 10; big[src.length + 1] = 37;
await bench("Upload 5 MB PDF (parse + store)", 10, 2, async (k) => { const fd = new FormData(); fd.append("file", new Blob([big], { type: "application/pdf" }), `bench-${k}.pdf`); const res = await fetch(`${API}/documents/upload`, { method: "POST", headers: { authorization: H.authorization }, body: fd }); if (!res.ok) throw new Error(`upload ${res.status}`); await res.arrayBuffer(); }, "multipart → PDF page parse → storage");

// 3. Signature completion (send → sign → seal final PDF with certificate)
const signDocs = [];
for (let k = 0; k < 8; k++) {
  const d = await call("POST", "/documents", { title: `Bench sign ${k}`, content: { type: "doc", content: [para("Agreement for signature benchmark.")] } });
  await call("POST", `/documents/${d.id}/recipients`, { recipients: [{ name: "Bench Signer", email: `bench-${Date.now()}-${k}@example.test` }] });
  const s = await call("POST", `/documents/${d.id}/send`, {}); signDocs.push(new URL(s.links[0].url).pathname.split("/").pop());
}
await bench("Signature completion (final signer, seals PDF)", 8, 2, async (k) => { const res = await fetch(`${API}/public/sign/${signDocs[k]}/complete`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ consent: true, signature: { method: "typed", value: "Bench Signer" } }) }); if (!res.ok) throw new Error(`complete ${res.status}`); await res.arrayBuffer(); }, "includes PDF render + stamping + certificate + audit");

// 4. Complex report: grouped by two dimensions with calculated metric over all documents
await bench("Complex report (2 group-bys, filters, all time)", 40, 4, async () => { await call("POST", "/reports/run", { dataset: "documents", metrics: ["count"], group_by: ["status", "kind"], relative: "all_time" }); }, "whitelisted SQL with grouping");

// 5. Background jobs: enqueue N webhook/email jobs and time until the worker drained them
const before = await call("GET", "/admin/jobs/stats").catch(() => null);
const tJobs = performance.now(); let drained = null;
for (let k = 0; k < 50; k++) await call("POST", "/workflows/test-email", { to: `jobs-${k}@example.test` }).catch(() => {});
for (let w = 0; w < 60; w++) { const s = await call("GET", "/admin/jobs/stats").catch(() => null); if (s && (s.queued ?? 0) === 0) { drained = (performance.now() - tJobs) / 1000; break; } await new Promise(r => setTimeout(r, 500)); }
out.results.push({ scenario: "Background job drain", n: 50, note: before ? `worker drained the queue in ${drained ?? ">30"} s` : "job stats endpoint unavailable in this build; see worker logs", drained_s: drained });

// 6. Integration synchronisation (HubSpot contract mock, 3 contacts over 2 pages)
if (process.env.MOCK_URL) {
  await call("DELETE", "/integrations/hubspot").catch(() => {});
  const st = await call("POST", "/integrations/hubspot/oauth/start", {});
  const cons = await fetch(st.authorize_url, { redirect: "manual" }); const cb = new URL(cons.headers.get("location"));
  await fetch(`${API.replace("/api/v1", "")}${cb.pathname}${cb.search}`, { redirect: "manual" });
  await bench("Integration sync (HubSpot mock, 2 pages)", 20, 2, async () => { await call("POST", "/integrations/hubspot/sync", { wait: true }); }, "contract mock on localhost: measures Wigmore's side (paging, mapping, upserts, logs), not provider latency");
}

const file = process.argv[2] || `evidence/test-runs/bench-expensive-${Date.now()}.json`; fs.writeFileSync(file, JSON.stringify(out, null, 2)); console.log("wrote", file);
