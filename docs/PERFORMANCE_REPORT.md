# Performance report (measured 2026-12-06)

Real measurements only. They describe one small sandbox machine and are **not** capacity guarantees.

## Environment
* 2 vCPU (aarch64), 8 GB RAM shared by PostgreSQL 17, Gotenberg 8 (Chromium), Mailpit, the collaboration server, the Next.js server, a debug API instance and the load generator itself.
* API: `cargo build --release` of commit after `28eb9eb` (Rust 1.100.1), `RUN_WORKER=false`, `API_RATE_LIMIT_PER_MIN` raised for the run so the limiter does not dominate.
* Data: the demo tenant (91 documents across organisations, demo catalogue). Small dataset — large-tenant query plans are not exercised.
* Load generator: `scripts/loadtest.mjs`, 16 concurrent connections, 15 s per scenario, session-cookie auth. Raw output: `evidence/test-runs/loadtest-*.json`.

## API latency and throughput (release build)
| Scenario | Requests | Errors | Throughput | p50 | p95 | p99 |
|---|---|---|---|---|---|---|
| GET /health/ready (DB + storage + Gotenberg probe) | 23,973 | 0 | 1,598 req/s | 9.3 ms | 16.6 ms | 22.5 ms |
| GET /documents (list, 25 rows) | 15,183 | 0 | 1,012 req/s | 15.5 ms | 25.0 ms | 30.9 ms |
| POST /quotes/calculate (CPQ engine, decimal maths) | 18,339 | 0 | 1,223 req/s | 12.5 ms | 21.2 ms | 26.8 ms |
| POST /reports/run (grouped, whitelisted SQL) | 32,511 | 0 | 2,167 req/s | 6.7 ms | 13.5 ms | 17.2 ms |
| GET /search | 29,950 | 0 | 1,997 req/s | 7.7 ms | 13.6 ms | 17.3 ms |

## Rate limiting (default configuration)
With the default `API_RATE_LIMIT_PER_MIN=1200`, the same load against one credential was answered with HTTP 429 for all but the first ~1,200 requests per minute, at p99 ≤ 12.5 ms — the limiter rejects cheaply and does not degrade the service.

## PDF export
10 sequential `export.pdf` calls on the demo documents: p50 359 ms, max 2,953 ms (the 13-page complex proposal rendered by Gotenberg; completed documents return their stored signed PDF). Gotenberg runs with Chromium pre-started (`--chromium-auto-start`).

## Browser suite timing
Full Playwright suite (69 tests, Chromium, 2 workers): 1.8 min. The 20-step business scenario completes in ~14 s.

## Not measured
* Large tenants (≥100k documents), report queries on large datasets, collaboration with many concurrent editors, sustained soak tests, horizontal scaling. These need a production-like environment.

## Why an earlier report said ~46 RPS and this one says 1,000–2,200 RPS (added 2026-12-12)

Both numbers are real measurements, but they measure different things and must not be compared as "before/after".

| | 2026-12-03 run (~46 RPS) | 2026-12-06 run (1,000–2,200 RPS) |
|---|---|---|
| Raw output | `evidence/test-runs/load-test-2026-12-03.json` | `evidence/test-runs/loadtest-2026-12-06T*.json` |
| Script | `scripts/loadtest.py` (Python stdlib threads + `urllib`, one new TCP connection per request, GIL-bound client on the same 2 vCPUs) | `scripts/loadtest.mjs` (Node `fetch`, HTTP keep-alive, async) |
| Dataset | **scale tenant**: 10k contacts, 100k documents, 1M activity events (`wigmore-api seed-scale`) | **demo tenant**: 91 documents |
| Workload | one *mixed* stream: 50-row list, full-text search, detail, ILIKE contact search, home dashboard, and a group-by over 100k documents | one endpoint per 15 s scenario (health, 25-row list, CPQ calculate, small report, search) |
| Single-request cost | 4–75 ms per call on that dataset (search 75 ms, 50-row list 56 ms) | 7–16 ms p50 under load |
| Concurrency | 1, 10, 25, 50 virtual users; throughput flattened at 43.7 → 46.3 → 46.7 RPS while p50 latency rose 201 → 476 → 970 ms (saturated) | 16 connections, rate limiter raised for the run |
| API build | not recorded in the evidence file | release build (`cargo build --release`) |

What the difference means:
1. **Dataset size dominates.** The mixed stream's average request did roughly 20–40 ms of database work on 100k documents; two vCPUs shared by PostgreSQL, the API and the load generator saturate at a few dozen such requests per second. On the 91-document demo tenant the same endpoints cost a few milliseconds.
2. **Client overhead.** The Python client opened a fresh connection per request and contended for the same CPUs; the Node client reuses connections.
3. **Endpoint mix.** 46 RPS is a blended figure that includes heavy searches and reports; the 1,000–2,200 RPS figures are per-endpoint ceilings for cheap calls.

Neither is a capacity guarantee. For sizing a real deployment, run both scripts against a copy of the production dataset on the production host:

```
# realistic mixed load on a large tenant
wigmore-api seed-scale 10000 100000 1000000
python3 scripts/loadtest.py http://HOST scale@wigmore.dev 'PASSWORD' out-mixed.json
# per-endpoint ceilings
WIGMORE_API_URL=http://HOST WIGMORE_EMAIL=… WIGMORE_PASSWORD=… node scripts/loadtest.mjs 20 16
# heavy operations (PDF, uploads, signing, reports, integration sync)
node scripts/bench-expensive.mjs out-expensive.json
```

## Expensive operations (measured 2026-12-12)

`scripts/bench-expensive.mjs`, raw output `evidence/28-performance/bench-expensive-2026-12-12.json`. Same 2-vCPU sandbox; **debug build of the API** (the release build was not rebuilt after the sandbox reset), so API-side figures are pessimistic. Each scenario is dominated by one dependency.

| Scenario | n | Concurrency | Throughput | p50 | p95 | Bottleneck |
|---|---|---|---|---|---|---|
| PDF render, ~8-page document (Gotenberg/Chromium) | 12 | 2 | 2.23/s | 909 ms | 1,098 ms | Chromium |
| Upload 5 MB PDF (multipart → page parse → storage) | 10 | 2 | 1.77/s | 1,125 ms | 1,161 ms | PDF parsing in a debug build |
| Signature completion, final signer (render + stamp + certificate + audit) | 8 | 2 | 2.29/s | 818 ms | 1,049 ms | PDF render |
| Complex report (2 group-bys, filters, all time) | 40 | 4 | 497.7/s | 7 ms | 15 ms | PostgreSQL |
| Integration sync, HubSpot contract mock, 2 pages | 20 | 2 | 100.8/s | 20 ms | 25 ms | Wigmore side only (mock on localhost) |

A first run of the same script had one 14.9 s PDF outlier while Chromium was warming up (0.63/s); the table shows the warm second run. Concurrent collaboration is covered by the collab-server live tests (7 live WebSocket tests) rather than a throughput figure; background-job throughput was not benchmarked separately.
