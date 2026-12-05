# Wigmore Doc — Handover (updated 2026-12-05)

> **Phase 2 update:** read `docs/PHASE2_STATUS.md` first. It lists what Phase 2 added (CPQ deposits + 130-scenario golden dataset, S3/MinIO storage, ClamAV scanning, production preflight, readiness endpoint, KPI query fix), what was tested, and the large set of Phase 2 items that are **not done**, including work lost in an environment reset. Current totals: Rust 312 passed (2026-12-05) + Vitest 42 + Playwright 43 + MCP 17 (2026-12-03) = **414 automated tests**. Not production-ready.


Working name for Huhbyte AI's document-automation platform (brief title: HuhDocs). This is an honest status of what was built, what was tested, and what is not done.

## 1. What is in the zip
| Path | Contents |
|---|---|
| `backend/` | Rust 2021 / Axum modular monolith: auth (argon2id, sessions, TOTP MFA, API keys), tenants/workspaces/RBAC, documents & versions, templates (30 starters), content library, signing, CPQ engine (rust_decimal), quotes, contracts/CLM, deal rooms, forms, workflow engine, reports/KPIs, AI gateway, connectors, payments, webhooks, admin, audit hash-chain. `migrations/`, `tests/`, `openapi.yaml`, `Dockerfile`. |
| `frontend/` | Next.js + TypeScript app, Tiptap editor, design system, light/dark themes, command palette, 17 navigation sections. Vitest + Playwright suites in `tests/` and `e2e/`. |
| `mcp-server/` | MCP stdio server (`index.mjs`) exposing **38 tools** so Claude can list/create/edit documents, manage recipients, send/remind, quotes (priced only by the backend CPQ engine), contracts, reports, deal rooms, workflows. `test.mjs` = 17 checks. |
| `scripts/` | `backup.sh`, `restore.sh`, `loadtest.py` |
| `docker-compose.yml`, `.env.example` | postgres, valkey (profile `redis`), minio (profile `s3`), gotenberg, api, worker, web |
| `docs/` | Research + engineering docs (list in §6) |
| `evidence/` | 30 real browser screenshots, signed PDF + completion certificate + integrity verification, test-run logs, load-test JSON |

## 2. Run it locally
Native (verified on 2026-12-03): Rust 1.85+, Node 20+ with pnpm 10, PostgreSQL 15+ (tested on 17).
```bash
createuser -P wigmore && createdb -O wigmore wigmore
cd backend && export DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore
cargo run -- migrate && cargo run -- seed && cargo run -- serve      # API :8080
cd ../frontend && pnpm install && API_URL=http://localhost:8080 pnpm build && pnpm start   # web :3000
```
Docker: `cp .env.example .env && docker compose up -d` (**written, not executed** — no Docker daemon in the build sandbox; validate first). Full details: `docs/DEPLOYMENT.md`.

Demo logins (seeded; change before any shared deployment), password `WigmoreDemo2025!`:
`demo@wigmore.dev` (owner), `manager@wigmore.dev`, `rep@wigmore.dev`, `admin@wigmore.dev` (platform admin), `owner@northwind.dev` (second tenant, for isolation testing).

API docs: `GET http://localhost:8080/openapi.yaml` (OpenAPI 3.1).

## 3. Connect Claude (MCP)
Create an API key in Developer Centre, then in Claude Desktop config:
```json
{ "mcpServers": { "wigmore-doc": { "command": "node", "args": ["/abs/path/mcp-server/index.mjs"],
  "env": { "WIGMORE_API_URL": "http://localhost:8080", "WIGMORE_API_KEY": "wd_live_..." } } } }
```
Tools act with the key's role and tenant; sending and pricing changes still go through the platform's approval rules.

## 4. Test results (actual runs, 2026-12-03)
Rust 301 (180 unit + 44 core + 28 CLM + 21 commerce + 22 signing + 6 scenarios A–F) · Vitest 42 · Playwright 43 · MCP 17 = **403 passed, 0 failed**. Below the 500 target. Details: `docs/TEST_EXECUTION_REPORT.md`.

Scale: 10,006 contacts / 100,008 documents / 1,000,024 events seeded. Load on a 2-vCPU sandbox with a debug build: ~46 RPS ceiling, 0 errors at 50 concurrent users, 500 concurrent writes with 0 duplicates; KPI catalogue slow (~1.3 s p50). Details: `docs/PERFORMANCE_REPORT.md`.

Backup/restore drill passed with matching audit-chain hash (small dataset).

## 5. Not done / blocked — read before selling or deploying
- **Real-time co-editing (Yjs/Hocuspocus, presence, cursors): not built.** Concurrent edits use optimistic locking (409 on conflict). Comments exist; suggestions are comment-only, with no inline tracked-change marks.
- **Live integrations:** Stripe and HubSpot connectors exist with signed webhooks/idempotency but were tested only against built-in sandbox providers (no live keys). Salesforce, Pipedrive, Zoho, Drive, OneDrive, SharePoint, Dropbox, Google Workspace, M365, PayPal, Teams: not started (shown as unavailable in UI). No live SMTP — emails go to the outbox/log.
- **PandaDoc migration:** importer written against PandaDoc's documented API/export shapes; not run against a live PandaDoc account.
- **AI gateway:** provider-independent with a local deterministic provider; no external LLM configured. AI never sets authoritative prices.
- **Signatures:** simple electronic signatures with hash binding, frozen revisions and tamper-evident audit chain. **No AES or QES claim.** QES is refused unless a QTSP is configured; none is integrated.
- **Compliance:** GDPR tooling exists (export, deletion, retention). No GDPR/SOC 2/ISO 27001/eIDAS compliance is claimed.
- **Malware scanning:** ClamAV adapter added (set `CLAMAV_ADDR`); not exercised against a live clamd yet.
- **PDF:** Gotenberg path is configured but was not executed in the sandbox.
- **Download restrictions** in deal rooms cannot stop screenshots or copying; watermarking deters, it does not prevent.
- Docker Compose and Dockerfiles unexecuted; Firefox/WebKit and axe accessibility audits not run; possible React hydration warning (#418) on `/documents/[id]` not re-verified after the last rebuild.
- Legal templates are **examples requiring qualified legal review**.
- Load numbers come from a debug build on shared hardware — re-run on release build before capacity planning.

Full list: `docs/KNOWN_LIMITATIONS.md`. Per-feature status: `docs/FEATURE_PARITY_MATRIX.md`.

## 6. Documents
COMPETITOR_FEATURE_MATRIX · OPEN_SOURCE_RESEARCH · LICENSE_REVIEW · DEPENDENCY_LICENSES · PRODUCT_REQUIREMENTS · ARCHITECTURE · IMPLEMENTATION_PLAN · SECURITY_THREAT_MODEL · CPQ_CALCULATIONS · FEATURE_PARITY_MATRIX · DEPLOYMENT · TEST_EXECUTION_REPORT · PERFORMANCE_REPORT · KNOWN_LIMITATIONS.

## 7. Licences
No code was copied from the reference repos. Documenso, DocuSeal and Wraft are AGPL; ERPNext GPL-3.0; Papermark and Formbricks mixed AGPL/commercial — studied only. Dependencies flagged for owner review: `@img/sharp-libvips` (LGPL-3.0-or-later, dynamically linked via Next image optimisation), lightningcss (MPL-2.0), caniuse-lite (CC-BY-4.0). See LICENSE_REVIEW.md.

## 8. Suggested next steps
1. Run Docker Compose end-to-end and fix anything it surfaces.
2. Build Yjs/Hocuspocus collaboration with server-side permission checks.
3. Connect Stripe test mode, HubSpot developer sandbox and an SMTP provider; re-run scenarios A and C live.
4. Add KPI rollups; re-run load test on a release build.
5. Extend tests to 500+ (collab, Firefox/WebKit, axe accessibility, Gotenberg layout snapshots).
6. Choose a QTSP if QES is needed; get legal review of templates.
