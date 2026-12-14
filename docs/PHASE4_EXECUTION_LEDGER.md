# Phase 4 execution ledger

Branch `phase4` from `phase2-recovery@d46a591` (2026-12-14). Owner briefs: Phase 4 prompt (48 sections) + execution authorisation (2026-12-14). Status values: TODO · IN_PROGRESS · DONE (tested) · BLOCKED_EXTERNAL · DEFERRED. Every DONE row names its evidence.

Execution model: one engineer agent (this session) runs the workstreams sequentially in priority order, with helper subagents only for isolated, non-overlapping work (e.g. research, marketing pages, evaluation datasets). Parallel agents are not claimed where they were not used.

## Baseline (§3)
| ID | Item | Acceptance | Status | Evidence |
|---|---|---|---|---|
| B-1 | Record commit/branch/env | recorded here | DONE | `phase2-recovery@d46a591`, clean tree; sandbox reset 2026-12-14 → bootstrap |
| B-2 | Reproduce Phase 3 baseline | Rust 439, Vitest 71, Playwright 115, collab 12, MCP 27/6/agent, PDF 15 | TODO | `evidence/phase4/baseline/` |

## Inconsistencies found in inspection (§2)
| ID | Finding | Action |
|---|---|---|
| I-1 | `valkey` is in docker-compose.yml but no code uses Redis/Valkey (no client crate, no REDIS_URL) | remove from compose (§9: no infrastructure for appearance) |
| I-2 | ClamAV: adapter exists (`security.rs`, clamd INSTREAM), tested only against a fake clamd | live EICAR test when clamd can run; fail-closed check |
| I-3 | MinIO/S3: own SigV4 implementation (`storage.rs`), verified against AWS test vector only | live MinIO test when available; SDK evaluation |
| I-4 | SMTP: verified with Mailpit; Postmark/SendGrid adapters unverified | white-label email tests; provider stubs |
| I-5 | compose uses `:latest` tags (minio, mc, mailpit) | pin versions |
| I-6 | checkpoint script wrote a bundle dir inside the repo (`p3-final/`) | moved out; fix script path |

## Priority zero (authorisation §3)
| ID | Workstream | Item | Acceptance | Status |
|---|---|---|---|---|
| S-1 | Security | Outbound HTTP policy with connection-level IP pinning (DNS rebinding), redirect re-validation, IPv4/6 private/metadata blocks, size/time limits, admin allow-list for self-hosted endpoints | tests through the real reqwest path incl. a rebinding resolver | TODO |
| S-2 | Security | DOCX zip-bomb / decompression limits; PDF resource limits | tests with crafted archives | TODO |
| S-3 | Security | Production startup validation: reject default secrets, demo seed, capture mail, missing keys | preflight tests | TODO |
| S-4 | Security | Secret provider abstraction (env + file/`*_FILE` mounts, KMS path documented), key versioning for credential encryption, redacted logging | tests | TODO |
| S-5 | Security | Signing links: entropy, expiry, revocation; signed-doc immutability; evidence ↔ final PDF hash | tests | TODO |
| S-6 | Security | Secret scanning in CI script; dependency + licence audit | report | TODO |
| S-7 | Security | chrono migration assessment | decision record | TODO |
| P-1 | Infra | Compose: remove valkey, pin images, healthchecks, non-root, limits, networks, dev/staging/prod overrides, reverse proxy (Caddy) | `docker compose config` validates all profiles | TODO |
| P-2 | Infra | Storage: quarantine until scan, fail-closed, expiring signed links, tenant prefixes, retention/deletion | tests | TODO |
| P-3 | Infra | Observability: request IDs, JSON logs, Prometheus `/metrics` (HTTP, DB pool, jobs, PDF, AI), worker heartbeat, failed-job retry, alert rules, runbooks | tests + scrape | TODO |
| P-4 | Infra | DR: coordinated backup incl. storage + collab, retention, RPO/RTO measured, tamper test repeated | drill evidence | TODO |
| C-1 | Billing | Subscription billing (Stripe Billing API): configurable plans/prices, 14-day Growth trial no card, seats, monthly/annual, proration, portal, invoices, coupons/founding offer, tax config, cancellation/reactivation, grace period | lifecycle tests against stripe-mock (MIT) + verified webhook handler | TODO |
| C-2 | Billing | Server-side entitlements + fair-use limits; webhook idempotency, out-of-order handling, reconciliation | tests | TODO |
| C-3 | Billing | Owner dashboard SaaS metrics (MRR, ARR, churn, seats, failed payments, costs, margin) | tests | TODO |
| C-4 | Onboarding | Self-serve registration → org → branding → invite → import → first proposal → send; time-to-first-send measured | e2e + timing | TODO |
| C-5 | Support | Support requests, help articles, admin issue tracker, live status page from real health | e2e | TODO |
| W-1 | Website | Marketing site: home, demo, features, editor, e-sign, CPQ, CLM, redlining, AI/MCP, integrations, pricing toggle, migration, comparisons, trust centre, help, contact/demo, trial signup, sign-in, privacy/terms (draft), status | Lighthouse/axe, e2e trial signup into the app | TODO |
| M-1 | Migration | Strengthen PandaDoc migration + generic CSV; large dataset timing | tests + measured time | TODO |

## Further workstreams
| ID | Item | Status |
|---|---|---|
| E-1 | Pagination spike → content-flow pagination behind a feature flag | TODO |
| E-2 | Golden document collection + editor/PDF fidelity comparison | TODO |
| E-3 | Word add-in (Office.js) module, locally testable parts | TODO |
| I-7 | Integrations: per-provider failure-mode contract tests (expired/rotated token, revoked, 403, 429, 5xx, duplicates); HubSpot/Xero/QuickBooks/Stripe/Drive workflows; verification scripts; BLOCKED_EXTERNAL for live | TODO |
| I-8 | Integration centre UX + downloadable verification report | TODO |
| I-9 | Email: white-label tests, SPF/DKIM/DMARC doc, bounce handling | TODO |
| F-1 | Workflows: scheduled/event triggers, parallel, timeouts, loop guard, durable resume, idempotent external actions | TODO |
| F-2 | CPQ property-based tests + cross-surface consistency | TODO |
| A-1 | AI evaluation dataset ≥100 cases + runner (deterministic vs real-model) | TODO |
| A-2 | AI infra: tenant settings, usage/cost tracking, timeouts, retries, prompt-injection tests | TODO |
| A-3 | MCP: expiring, payload-bound confirmation tokens; dry-run; agent audit; new tools | TODO |
| Q-1 | Visual regression baselines (desktop/tablet/mobile, light/dark) | TODO |
| Q-2 | Journeys A–F with evidence | TODO |
| Q-3 | Release-build performance on comparable datasets | TODO |
| Q-4 | Resilience tests | TODO |
| Q-5 | Independent review subagent; fix blockers/critical/major | TODO |
| D-1 | PHASE4_* documents, matrix update, owner checklist, release assessment | TODO |

## Owner-blocked (recorded, not waited on)
Stripe test-mode keys (live Stripe Billing verification), provider sandbox accounts (all 17), production host + DNS + Docker, real IdP, hosted AI keys + spend cap, Microsoft 365 developer tenant for Word add-in sideloading, pen test, legal review, QTSP.
