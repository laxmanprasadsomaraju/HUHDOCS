# Wigmore Doc — Handover (updated 2026-12-06)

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
Native (verified on 2026-12-06): Rust 1.85+, Node 20+ with pnpm 10, PostgreSQL 15+ (tested on 17).
```bash
createuser -P wigmore && createdb -O wigmore wigmore
cd backend && export DATABASE_URL=postgres://wigmore:wigmore@localhost:5432/wigmore
cargo run -- migrate && cargo run -- seed && cargo run -- serve      # API :8080
# optional but recommended: Gotenberg 8 on :3001 (GOTENBERG_URL), Mailpit on :1025/:8025 (MAIL_TRANSPORT=smtp),
# collaboration server: cd collab-server && npm install && API_URL=http://localhost:8080 COLLAB_SECRET=… node server.mjs   # :1234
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
Tools act with the key's role and tenant; sending and pricing changes still go through the platform's approval rules. Remote HTTP transport and the full tool list: `docs/MCP.md`.

## 4. Test results (actual runs, 2026-12-06, final revision)
Rust 373/373 · Vitest 57/57 · Playwright (Chromium) 69/69 incl. the 20-step business scenario and axe on 8 screens · collaboration server 12/12 · MCP stdio 22/22 + HTTP 6/6 + agent E2E pass · PDF pipeline 15/15 · `pnpm audit --prod` clean (Next.js 16.5.0). Total 540 automated tests. Details: `docs/TEST_EXECUTION_REPORT.md`; performance: `docs/PERFORMANCE_REPORT.md`.

## 5. Not done / blocked — read before selling or deploying
See `docs/RELEASE_ASSESSMENT.md` (verdict and release blockers) and `docs/KNOWN_LIMITATIONS.md`. In short: Docker Compose not executed here; live providers (email APIs, Stripe, HubSpot, AI) unverified without owner accounts; most CRM/storage connectors, SSO, track changes and PDF field placement are missing; backups need rebuilding; no certifications are claimed. Owner credentials checklist: `docs/INTEGRATIONS_SETUP.md`.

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
