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
