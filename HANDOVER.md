# Wigmore Doc — Handover (Phase 3 final, 2026-12-12)

Huhbyte AI's multi-tenant document-automation platform for SMEs: proposals and quotes with a real CPQ engine, collaborative editor with track changes, e-signature, contract lifecycle, deal rooms, forms, workflows, reports, integrations, grounded AI and an MCP server for Claude. This document is the honest status: what was built, how it was tested, what is not done, and what you must do before selling it.

**Start here:** `docs/RELEASE_ASSESSMENT.md` (verdict + blockers) → `docs/OWNER_ACTIONS.md` (your checklist) → `docs/MARKET_READINESS_AND_GTM.md` (competition, pricing, go-to-market).

## 1. What is in the zip
| Path | Contents |
|---|---|
| `backend/` | Rust / Axum modular monolith: auth (argon2id, sessions, TOTP MFA, API keys, OIDC + SAML SSO, tenant security policy), tenants/workspaces/RBAC, documents, versions, track changes, templates (roles + inherited settings), content library, signing (PDF field placement, in-person, delegation, reassignment, OTP, ID check, bulk ZIP, audit CSV), CPQ engine (rust_decimal, golden dataset), quotes, contracts/CLM, deal rooms, forms, workflow engine, reports/dashboards, grounded AI + guided selling, 17 provider connectors, payments, webhooks, admin + unit economics, hash-chained audit. `migrations/` (0001–0009), `tests/`, `openapi.yaml`, `Dockerfile` |
| `frontend/` | Next.js 16.5 + TypeScript, Tiptap (MIT) editor with suggesting mode and anchored comments, PDF field editor (pdf.js), mobile navigation, light/dark themes, command palette. Vitest + Playwright (Chromium, Firefox, WebKit, mobile) |
| `collab-server/` | Hocuspocus/Yjs live collaboration with continuous permission checks |
| `mcp-server/` | MCP 0.3.0 (stdio + HTTP) for Claude; confirm-gated external actions |
| `scripts/` | backup/restore/DR drill, verify-audit, verify-ai, load tests, expensive-operation benchmark, provider contract mock, parity-matrix and licence generators |
| `docker-compose*.yml`, `.env.example`, `deploy/sandbox/` | Compose stack (postgres, valkey, minio, gotenberg, clamav, api, worker, collab, web) and the helper scripts used to build and test this release |
| `docs/` | Engineering, security, performance, setup and business documents (§6) |
| `evidence/` | Screenshots of every module, signed PDFs + certificates, test logs, AI and DR evidence, benchmarks |

## 2. Run it locally
Rust 1.85+, Node 20+ with pnpm, PostgreSQL 15+ (tested on 17). For SSO builds: `libxmlsec1-dev libxml2-dev libclang-dev clang`.
```bash
createuser -P wigmore && createdb -O wigmore wigmore
cd backend && export DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore
cargo run -- migrate && cargo run -- seed && cargo run -- serve          # API :8080
# recommended: Gotenberg 8 on :3001 (GOTENBERG_URL), Mailpit :1025/:8025 (MAIL_TRANSPORT=smtp)
cd ../collab-server && npm install && API_URL=http://localhost:8080 COLLAB_SECRET=… node server.mjs   # :1234
cd ../frontend && pnpm install && API_URL=http://localhost:8080 pnpm build && pnpm start              # web :3000
```
Docker: `cp .env.example .env && docker compose up -d` — **written, not executed** (the build sandbox cannot run Docker images). Validate with `scripts/validate-compose.sh`. Details: `docs/DEPLOYMENT.md`.

Demo logins (password `WigmoreDemo2025!`, change before sharing): `demo@wigmore.dev` (owner), `manager@wigmore.dev`, `rep@wigmore.dev`, `admin@wigmore.dev` (platform admin), `owner@northwind.dev` (second tenant).

## 3. Connect Claude (MCP)
Create an API key in Developer Centre, then:
```json
{ "mcpServers": { "wigmore-doc": { "command": "node", "args": ["/abs/path/mcp-server/index.mjs"],
  "env": { "WIGMORE_API_URL": "http://localhost:8080", "WIGMORE_API_KEY": "wd_live_..." } } } }
```
Tools act with the key's role and tenant; sending, reminding, approving and deleting require explicit `confirm: true`. Full list: `docs/MCP.md`.

## 4. Test results (actual runs, 2026-12-12, final revision)
| Suite | Result |
|---|---|
| Rust `cargo test` | 439 / 439 (run before and after the security dependency upgrades) |
| Vitest | 71 / 71 |
| Playwright — Chromium, Firefox, WebKit, mobile Chrome, mobile Safari | 115 / 115 |
| Collaboration server (incl. 7 live) | 12 / 12 |
| MCP stdio / HTTP / agent end-to-end | 27 / 27 · 6 / 6 · pass |
| PDF pipeline (13-page proposal, Gotenberg) | 15 / 15 checks |
| AI with a real self-hosted model | 3 / 3 answers accepted with citations |
| Disaster-recovery drill (demo DB) | PASS |

**671 automated tests passing.** Failures seen on the way and how each was fixed (cross-browser timing and mobile navigation, a BM25 tokeniser bug, an AI run that accepted 1 of 3 answers, a memory-limit kill, two test-script bugs) are listed in `docs/TEST_EXECUTION_REPORT.md`. The DR drill on the *test* dataset fails **by design**: one audit event was deliberately tampered and the restored chain still detects it (`evidence/27-backup-dr/DR_DRILL_test_dataset.md`).

Performance: `docs/PERFORMANCE_REPORT.md` — per-endpoint 1,000–2,200 req/s (release build, small dataset), expensive operations ~1–2.3/s for PDF render, 5 MB upload and signature completion, and why an earlier report said ~46 req/s (different dataset, client and workload — not a regression).

## 5. Not done / not verified — read before selling or deploying
- **Integrations are contract-tested against mocks only** (`live_verified: false` for all 17 providers, Stripe, PayPal, Twilio, Stripe Identity). Verify each with your sandbox accounts before advertising it (`docs/INTEGRATIONS_SETUP.md`).
- Docker Compose not run on a real host; MinIO/ClamAV not run live in the final run.
- No penetration test, no legal review, no SOC 2 / ISO 27001 / GDPR / eIDAS claims. Signatures are SES; QES is refused without a QTSP; no KBA.
- Editor shows page sheets with page-break guides, not true paginated layout (Tiptap's pagination is a paid extension); no Word add-in; no visual-regression diffing.
- `chrono` is flagged unmaintained (no fix exists).
Full list: `docs/KNOWN_LIMITATIONS.md`. Your step-by-step checklist: `docs/OWNER_ACTIONS.md`.

## 6. Documents
Business: MARKET_READINESS_AND_GTM · research/competitor_pricing_2026-12 · COMPETITOR_FEATURE_MATRIX · FEATURE_PARITY_MATRIX (92 PandaDoc rows) · PLATFORM_ECONOMICS · RELEASE_ASSESSMENT · OWNER_ACTIONS.
Setup: DEPLOYMENT · INTEGRATIONS_SETUP · SSO_SETUP · AI_VERIFICATION · MCP.
Engineering: ARCHITECTURE · PRODUCT_REQUIREMENTS · IMPLEMENTATION_PLAN · CPQ_CALCULATIONS · TIPTAP_* · PROGRESS_LEDGER.
Quality and risk: TEST_EXECUTION_REPORT · PERFORMANCE_REPORT · SECURITY_REPORT · SECURITY_THREAT_MODEL · KNOWN_LIMITATIONS.
Licences: LICENSE_REVIEW · DEPENDENCY_LICENSES (generated by `scripts/gen-licenses.py`: 410 Rust crates, 173 JS packages; no AGPL/SSPL/BUSL; LGPL sharp-libvips is dynamically linked; r-efi and jszip used under their permissive option).

## 7. Licences and provenance
No code was copied from reference repositories (Documenso, DocuSeal, Wraft are AGPL; ERPNext GPL — studied only). Tiptap is used only through its MIT packages; track changes, comment anchoring and collaboration hosting were written for this project, so no Tiptap subscription is needed.

## 8. Suggested next steps
1. Work through `docs/OWNER_ACTIONS.md` items 1–4 and 12 (host, integrations, payments, email, secrets).
2. Book a penetration test and a legal review in parallel.
3. Run a paid pilot with 5–10 SMEs using the founding-customer price in `MARKET_READINESS_AND_GTM.md`.
4. Add visual-regression baselines and a release-build load test on the production dataset.
5. Decide on true pagination (build vs licence) and a QTSP if customers need QES.


## Quick Sign (2026-12-19)
DocuSeal-style e-signature flow at /quick-sign. User guide and design: docs/QUICK_SIGN.md. Comparison: docs/DOCUSEAL_FLOW_COMPARISON.md. Migration 0015. Tests: backend/tests/quick_sign.rs, frontend/e2e/quick-sign.spec.ts. Results: docs/TEST_EXECUTION_REPORT.md (2026-12-19).
