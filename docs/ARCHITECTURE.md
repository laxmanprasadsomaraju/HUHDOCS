# Architecture — Wigmore Doc

Last updated 2026-12-03. Describes the code as built, with deviations from the target stack called out.

## 1. Shape: modular monolith

```
 Browser ── Next.js 16 (React 19, TS) ──/api/v1/* rewrite──► Rust/Axum API (wigmore-api)
                                                            │   ├─ domain modules (routes/*)
 Claude / MCP client ── stdio ── mcp-server (Node) ── HTTPS ─┤   ├─ cpq · lifecycle · audit · render · pdf
 External systems ── signed webhooks ──────────────────────►│   └─ worker (same binary, `worker` subcommand)
                                                            ▼
                                     PostgreSQL 17  ·  local file storage  ·  Gotenberg (optional)
```

One Rust binary (`wigmore-api`) with subcommands `serve`, `worker`, `migrate`, `seed`, `seed-scale`. Domain boundaries are Rust modules; each owns its tables and exposes only HTTP routes and a few internal functions (e.g. `lifecycle::transition`, `audit::record`, `cpq::calculate`).

| Module | Responsibility | Key tables |
|---|---|---|
| `routes/identity` | register, login, MFA (TOTP), sessions, invitations, roles, API keys | users, organizations, workspaces, memberships, invitations, sessions, api_keys |
| `routes/crm` | companies, contacts, GDPR export/erase per contact | companies, contacts |
| `routes/catalogue` + `cpq` | products, price books, deterministic quote engine, quote versions, approvals | products, price_books, price_book_entries, quotes, approvals |
| `routes/documents` + `lifecycle` + `render` | documents, folders, tags, versions, comments, templates, content blocks, recycle bin, export | documents, document_versions, document_comments, folders, templates, content_blocks |
| `routes/signing` + `pdf` | recipients, frozen revisions, signing links, evidence, signed PDF, certificate, verify | recipients, signature_fields, audit_events |
| `routes/contracts` | repository, extraction (with source references + confirmation), obligations, amendments, renewals, reminders | contracts, contract_extractions, obligations, contract_amendments, reminders |
| `routes/automation` + `worker` | forms, workflows (versions, branching, delays, retries, idempotency, test mode), tasks, job queue | forms, form_submissions, workflows, workflow_runs, tasks, jobs |
| `routes/dealrooms` | rooms, stakeholders, milestones (mutual action plan), comments, views | deal_room_* |
| `routes/reports` | dataset/metric/grouping report engine, KPI catalogue, saved & scheduled reports, CSV/XLSX | saved_reports, activity_events |
| `routes/payments` | payment requests, sandbox provider, signed webhooks, idempotent receipts | payments, webhook_receipts |
| `routes/ai` | provider-independent gateway, local deterministic provider, usage/cost metering, approval gating | ai_requests, usage_records |
| `routes/integrations` | connector framework, encrypted credentials, sync logs, PandaDoc migration import | connectors, connector_sync_logs |
| `routes/admin` | org settings, retention, GDPR org export/delete, audit verify, platform admin (tenants, usage, costs) | plans, usage_records, notifications, outbox_emails |

## 2. Tenancy and authorisation
- Every tenant-owned row carries `org_id`; every query filters `WHERE … AND org_id = $auth.org_id`. Object lookups for another tenant return **404**, not 403, to avoid existence leaks. Cross-tenant tests: `tests/api_core.rs` (scenario E) and Playwright `a second tenant sees only its own organisation`.
- Roles (owner, admin, manager, member, viewer) map to capability strings (`read`, `write`, `send`, `approve`, `settings`, …); handlers call `auth.require("…")`. API keys carry `read`/`write` scopes and can never mint keys.
- Sessions: opaque `wds_` token in an HttpOnly, SameSite=Lax cookie (Secure when `COOKIE_SECURE=true`); only its SHA-256 is stored. CSRF: double-submit `wd_csrf` cookie + `x-csrf-token` header on every cookie-authenticated mutation. Login, registration and MFA are rate-limited (10/min per IP+identity).

## 3. Documents, lifecycle, signing
- Content is ProseMirror JSON (Tiptap 3 on the client). Saves are optimistic-concurrency (`revision`); stale writes get **409**.
- Lifecycle: 10 states, 27 allowed transitions in `lifecycle.rs`; every transition is checked server-side and audited.
- On send, the current content is frozen into `document_versions` and its SHA-256 recorded. Signers sign *that* revision. Completion stamps evidence into the frozen content, renders the signed PDF, stores its SHA-256, and issues a completion certificate. `GET /documents/{id}/verify` recomputes all hashes and the audit chain.
- Audit events are hash-chained per organisation (`prev_hash` → `hash = SHA-256(prev || canonical event)`), and database triggers reject UPDATE/DELETE on `audit_events`.
- Signature levels: **SES** implemented; **AES-style** evidence (email OTP / access code, bound hash) implemented but *not* certified as eIDAS AES; **QES** refused unless a QTSP provider is configured (none is).

## 4. CPQ
`cpq.rs` (`cpq-1.0.0`) — pure function `calculate(input) → breakdown`, `rust_decimal` throughout, rounding policy and discount precedence documented in the module header and `docs/CPQ_CALCULATIONS.md`. The API stores the engine version with each quote. AI endpoints cannot write prices.

## 5. Background work
Postgres-backed queue (`jobs`, `FOR UPDATE SKIP LOCKED`), exponential backoff, `dedupe_key`, per-workflow idempotency keys. Runs inside `serve` (default) or as the separate `worker` process.
**Deviation:** the brief asked for a Redis-compatible queue. Redis is not used; `enqueue` is the seam for a Redis adapter.

## 6. Files and PDF
- Uploads: 20 MB limit, magic-byte MIME sniffing (PDF/DOCX only), a basic content screen (EICAR signature; PDFs with `/JavaScript` or `/Launch` rejected), stored under `STORAGE_DIR/{org_id}/…` with random names; downloads go through authorised handlers only.
- PDF: `PdfRenderer` → Gotenberg (`GOTENBERG_URL`) when configured, otherwise the built-in Rust PDF writer (core fonts, wrapping, pagination, tables, signature blocks).
**Deviations:** S3/R2 storage adapter not implemented (local disk only); real anti-virus scanning is not connected — `security::basic_scan` is a heuristic screen, not an AV engine (ClamAV planned); Gotenberg was not exercised in this environment.

## 7. Frontend
Next.js App Router; `(app)` route group behind session; public routes `/sign/[token]`, `/room/[slug]`, `/f/[slug]`, `/pay/[ref]`. Internal design system in `app/globals.css` + `components/ui.tsx` (tables, panels, badges, modals, forms, toasts, empty/loading/error states), light/dark themes, command palette (⌘K / Ctrl+K), global search, notifications drawer.
**Deviation:** Yjs/Hocuspocus real-time collaboration not yet wired; comments, mentions and version compare are implemented over HTTP.

## 8. Agent access (MCP)
`mcp-server/index.mjs`: zero-dependency stdio MCP server (protocol 2025-06-18) exposing ~45 tools over the public API with an API key. Destructive tools require `confirm: true`. Test: `mcp-server/test.mjs` (17/17 on 2026-12-03).

## 9. Configuration
All via environment variables — see `.env.example` and `docs/DEPLOYMENT.md`.
