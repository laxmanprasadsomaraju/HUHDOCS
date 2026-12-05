# Wigmore Doc — Test Execution Report

All runs on 2026-12-03 in the build sandbox (2 vCPU, PostgreSQL 16 local). Only results actually observed are recorded. Raw logs are in `evidence/test-runs/`.

## Summary
| Suite | Runner | Passed | Failed | Log |
|---|---|---|---|---|
| Rust unit tests (`src/lib.rs`: CPQ engine, state machine, crypto wrappers, AV heuristics, report maths, etc.) | `cargo test` | 180 | 0 | cargo-test-2026-12-03.log |
| Rust integration: core API, auth, RBAC, tenancy | `tests/api_core.rs` | 44 | 0 | same |
| Rust integration: CLM (contracts, obligations, renewals, amendments) | `tests/api_clm.rs` | 28 | 0 | same |
| Rust integration: commerce (quotes, approvals, payments, webhooks, idempotency) | `tests/api_commerce.rs` | 21 | 0 | same |
| Rust integration: signing (sequential/parallel, reminders, decline, integrity) | `tests/api_signing.rs` | 22 | 0 | same |
| Rust scenarios A–F (multi-step, live DB) | `tests/scenarios.rs` | 6 | 0 | same |
| Frontend unit (Vitest) | `frontend/tests/lib.test.ts` | 42 | 0 | (console run, 42/42) |
| Browser E2E (Playwright, Chromium) | `frontend/e2e/app.spec.ts` | 43 | 0 | playwright-e2e-2026-12-03.{log,json} — 51.2 s |
| MCP server (stdio, against live API) | `mcp-server/test.mjs` | 17 | 0 | mcp-server-test-2026-12-03.log |
| **Total** | | **403** | **0** | |

The brief targets ≥500 scenarios. **403 is below that target.** Test count is not proof of completeness; see FEATURE_PARITY_MATRIX.md for per-feature status.

## Other executed checks
- **Backup/restore drill** (`scripts/backup.sh` → `restore.sh`): restored DB identical; audit-chain md5 `224f68f5b3b0539aa290b64698a73718` matched before/after; storage identical. Small dataset (16 docs, 101 audit events). No PITR.
- **Scale seed**: 10,006 contacts, 100,008 documents, 1,000,024 activity events generated in 7.2 s.
- **Load/concurrency**: see PERFORMANCE_REPORT.md (0 errors up to 50 concurrent users; 500 concurrent writes, 0 duplicates).

## Scenario coverage (A–F)
| Scenario | Where | Note |
|---|---|---|
| A quote → approval → multi-sign → payment → reports | scenarios.rs + Playwright | Payment uses the built-in **sandbox** provider, not live Stripe |
| B contract import → renewal terms → obligations → amendment → renewal report | scenarios.rs | Extraction is rule-based with source references; confirmation required |
| C public form → auto document → signatures → CRM update | scenarios.rs | CRM update hits the internal CRM sandbox connector, not live HubSpot |
| D deal room → stakeholders → comments → sign → complete | scenarios.rs + Playwright | |
| E cross-tenant attempts (API, URLs, storage, search, export) | scenarios.rs + api_core.rs | Collaboration channel not tested: Yjs co-editing not built |
| F worker failure, duplicate webhooks, payment retry, interrupted signing, expired tokens, failing integrations | scenarios.rs | No duplicate commercial transactions observed |

## Not executed
- Docker Compose stack and the Dockerfiles (no Docker daemon in sandbox).
- Gotenberg PDF rendering (signed PDFs produced by the built-in renderer path; Gotenberg path untested).
- Firefox/WebKit browser matrix (Chromium only). Automated accessibility audit (axe) not run.
- Live third-party sandboxes (Stripe, HubSpot, SMTP, QTSP): no credentials available.


## Run 2026-12-05 (Phase 2 code)
`cargo test` on PostgreSQL 17: **312 passed, 0 failed** — unit 190, api_core 44, api_clm 28, api_commerce 21, api_signing 22, cpq_golden 1 (130 scenarios, all matching), scenarios 6. Log: `evidence/test-runs/cargo-test-full-2026-12-05.log`. Vitest, Playwright and MCP suites were not re-run.

## Baseline 2026-12-05 (single revision, branch phase2-recovery)
All four suites run against the same source on 2026-12-05 between 20:31 and 20:45 GMT:
- Rust `cargo test`: 312 passed, 0 failed (`evidence/test-runs/cargo-test-full-2026-12-05.log`)
- Vitest: 42 passed (`vitest-baseline-2026-12-05.log`). Fix: added `vitest.config.mts` so Vitest no longer tries to load Playwright specs.
- Playwright (Chromium): 43 passed (`playwright-baseline-2026-12-05.log`). Fix: the public-form test typed before React hydration and was flaky (failed 1 of 2 full runs); it now waits for network idle.
- MCP stdio: 17/17 (`mcp-baseline-2026-12-05.log`).
Total 414 tests on one revision.
