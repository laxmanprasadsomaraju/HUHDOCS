# Phase 2 status — 2026-12-05

The Phase 2 brief (2026-12-03) has 17 sections. This file states exactly which parts are in this zip, which were tested and which are not done. Nothing marked "not done" should be treated as available.

## Important: work lost on 2026-12-03
Part of the Phase 2 work done on 2026-12-03 between about 13:00 and 14:45 GMT was lost when the build environment was reset. It is **not in this zip**, although some of it had passed tests at the time: the Hocuspocus/Yjs collaboration server and its tests, the editor collaboration UI, the axe accessibility fixes, report-builder AND/OR filters, calculated fields and dashboards, interactive quote selection, the migration-centre rewrite, platform unit economics, idempotency middleware, MCP 0.2.0, the Docker Compose rewrite and encrypted backups. Those test results are not claimed here; the work has to be redone.

## In this zip (code present, compiled 2026-12-05)
| Area | Change | Verification |
|---|---|---|
| CPQ | Engine `cpq-1.1.0`: deposits (`deposit_pct`) and payment-schedule reconciliation (Σ schedule = TCV exactly) | 130-scenario golden dataset with expected results computed independently in Python: **130/130 pass** (`tests/cpq_golden.rs`, run 2026-12-05) |
| CPQ | Golden dataset generator `tests/golden/generate_cpq_golden.py` (separate Python `decimal` implementation, no shared code) | Re-runnable; deterministic seed |
| Storage | `storage.rs`: local filesystem or S3-compatible storage (MinIO / R2 / S3) using SigV4 built from the `sha2`/`hmac` crates; path-traversal guard; bucket auto-create | Unit tests incl. the AWS documented signing-key vector (pass). Live MinIO round-trip test exists but runs only when `S3_TEST_ENDPOINT` is set — **not run** |
| Security | ClamAV `clamd` INSTREAM scanner on every upload (`CLAMAV_ADDR`, optional fail-closed `CLAMAV_REQUIRED`), heuristic scanner kept as first pass | Reply-parser and fake-clamd tests pass. Live ClamAV (EICAR) test exists, **not run** (no clamd) |
| Security | Production preflight: with `APP_ENV=production` the API refuses to start with development secrets, insecure cookies, http URLs or the SSRF bypass; `seed` refuses to create demo accounts | Unit test passes |
| Ops | `GET /health/ready` (database, storage, Gotenberg reachability, failed-job count), SIGTERM graceful shutdown | Compiled; covered by manual run only |
| Reports | KPI daily series rewritten from a correlated sub-query per day to grouped range scans; indexes on `documents(org_id, created_at / sent_at / completed_at)` and `activity_events(org_id, kind, occurred_at, document_id)` (migration 0003) | Functional tests pass. **Not re-measured at scale** — the ~1.3 s figure in PERFORMANCE_REPORT.md is pre-fix |
| Research | `docs/research/PANDADOC_FEATURES_2026-12-03.md`: 82 PandaDoc features from official pages, plus what PandaDoc's API can and cannot export | Sources cited per row |

## Test totals
Rust run 2026-12-05 on PostgreSQL 17: **312 passed, 0 failed** (190 unit, 44 core, 28 CLM, 21 commerce, 22 signing, 1 golden with 130 scenarios, 6 end-to-end scenarios A–F). Vitest 42, Playwright 43 and MCP 17 are from 2026-12-03 and were not re-run. Total **414 automated tests**, below the 500 target.

## Not done (Phase 2 sections)
| § | Item | Status |
|---|---|---|
| 1 | Full feature-by-feature parity matrix in the requested 13-column format | Partial: `FEATURE_PARITY_MATRIX.md` (per-module status) + PandaDoc research file; the combined matrix is not written |
| 2 | Docker Compose executed end to end | Not done. The sandbox could run dockerd only without bridge networking and could not unpack the Gotenberg image. Compose file is Phase-1 shape |
| 3 | Editor: DOCX export, PDF field positioning, image resizing, Gotenberg vs preview comparison | Not done |
| 4 | Real-time collaboration (Yjs/Hocuspocus, presence, cursors, track changes) | Not done in this zip (see "work lost") |
| 5 | Full signing matrix incl. mobile signing tests | Existing coverage only (Phase 1) |
| 6 | Interactive optional-item selection by the recipient | Not done in this zip |
| 7 | Live Stripe / HubSpot / SMTP / Drive / OneDrive / Salesforce / PayPal / Slack / Teams | Not done; needs your credentials (OWNER section in HANDOVER) |
| 8 | Migration centre with dry-run, mapping, duplicates, signed-PDF import | Not done in this zip (Phase-1 importer only) |
| 9 | Real LLM provider verified | Not done (adapters exist, no key) |
| 10 | Report builder AND/OR, calculated fields, dashboards | Not done in this zip |
| 11 | Visual node-graph workflow designer | Not done (step-list builder) |
| 12 | UI/UX redesign pass with screenshots | Not done |
| 13 | Platform unit economics (actual vs estimated costs) | Not done in this zip |
| 14 | Full security audit report, dependency scan | Not done (threat model from Phase 1; new controls above) |
| 15 | Release-build load tests at 10–500 users; Firefox/WebKit/axe | Not done |
| 16 | MCP agent end-to-end proposal-to-signature test | Not done in this zip |
| 17 | Evidence folders 01–20 | Not done; evidence remains in `evidence/` (screenshots, artefacts, test-runs) |

## Release readiness
**Not ready for production release.** Blocking: live email, payments and CRM untested; no real-time collaboration; Docker deployment unverified; no release-build performance figures; no independent security review. Suitable for internal demos and continued development.
