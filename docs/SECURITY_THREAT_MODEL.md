# Security threat model — Wigmore Doc

Version 1 · 2026-12-03 · Method: STRIDE per trust boundary. Status column reflects **this build**; "Tested" means an automated test exercises the control (see TEST_EXECUTION_REPORT.md).

This document does **not** assert GDPR, SOC 2, ISO 27001 or eIDAS compliance. Those require independent assessment.

## Assets
Tenant documents and signed PDFs; signer evidence and audit chain; contact personal data (GDPR); pricing and margin data; session tokens, API keys, connector credentials, webhook secrets; platform revenue/cost data.

## Trust boundaries
1. Internet → Next.js web (authenticated users)  2. Internet → public routes (`/sign`, `/room`, `/f`, `/pay`, webhooks)  3. Web → API  4. API → PostgreSQL / storage  5. API → outbound (webhooks, AI provider, Gotenberg, connectors)  6. MCP client → API (API key)  7. Platform admin → all tenants.

## Threats and controls

| # | Threat (STRIDE) | Control in this build | Status |
|---|---|---|---|
| T1 | Cross-tenant data access via guessed IDs (I, E) | `org_id` predicate on every query; UUIDv4 IDs; 404 on foreign objects | Tested (Rust scenario E, Playwright) |
| T2 | Privilege escalation within a tenant (E) | Role → capability map in `auth.rs`; `require()` in each handler; a member cannot grant a role above their own | Tested |
| T3 | Session theft / fixation (S) | Random opaque token, SHA-256 at rest, HttpOnly + SameSite=Lax, Secure flag via `COOKIE_SECURE`, 12 h max age, session list + revoke in Settings | Tested |
| T4 | CSRF on cookie-authenticated mutations (T) | Double-submit token (`wd_csrf` cookie + `x-csrf-token` header) | Tested |
| T5 | Credential stuffing / brute force (S) | Argon2id password hashing; login/MFA/register rate limit 10/min per IP+identity; TOTP MFA | Tested |
| T6 | API key leakage (S, I) | `wd_live_` keys shown once, SHA-256 stored, read/write scopes, revocable, cannot mint keys | Tested |
| T7 | Signing link forwarding / replay (S) | 256-bit random token, hashed, expiry, single-use after completion; optional email OTP / access code per recipient | Tested |
| T8 | Document altered after signing (T) | Frozen revision + SHA-256 at send; signed PDF hash; immutable `document_versions` and `audit_events` (DB triggers); per-org hash chain; `/verify` endpoint | Tested + verified end to end in browser |
| T9 | Repudiation of signing or admin actions (R) | Audit events with actor, IP, user agent; completion certificate | Tested |
| T10 | Stored XSS through document content (T, E) | ProseMirror JSON schema (no raw HTML stored); React escaping; server HTML renderer escapes text; CSP `default-src 'none'` on API responses | Partially tested (renderer escaping unit tests). No CSP on the Next.js app yet. |
| T11 | SQL injection (T) | sqlx bound parameters only; report engine maps dataset/metric/group names through allow-lists | Tested (report allow-list) |
| T12 | SSRF via outbound webhooks/connectors (I) | URL scheme check, DNS resolution, private/loopback/link-local ranges blocked unless `ALLOW_PRIVATE_WEBHOOKS=true` | Tested (unit) |
| T13 | Malicious uploads (T, E) | 20 MB limit; magic-byte MIME sniffing (PDF/DOCX); EICAR and PDF `/JavaScript` / `/Launch` rejection | Implemented heuristic only — **no AV engine** |
| T14 | PDF renderer compromise (E) | Built-in renderer writes PDF text objects (no HTML/JS engine); Gotenberg intended as a separate container with JavaScript disabled | Gotenberg isolation not exercised |
| T15 | Webhook spoofing / replay (S, T) | HMAC-SHA256 `t=…,v1=…`, timestamp tolerance, event-ID de-duplication; outgoing webhooks signed the same way | Tested (duplicate webhook, bad signature) |
| T16 | Duplicate commercial transactions (T) | Idempotent checkout and payment receipt; job `dedupe_key`; workflow idempotency keys | Tested (scenario F) |
| T17 | Prompt injection through document text into AI actions (T, E) | Content fenced and labelled as data; AI cannot write prices, send externally or change records without human approval; external provider blocked unless both env and org setting allow it | Tested (approval gating, external blocked) |
| T18 | CSV/XLSX formula injection in exports (T) | Cells starting with `= + - @ \t \r` are prefixed with `'` | Tested |
| T19 | Connector credential theft from DB (I) | AES-256-GCM encryption with key from `CREDENTIALS_KEY` (SHA-256-derived); never returned by API | Implemented. **Key management is env-var based; no KMS/HSM.** |
| T20 | Deal-room content exfiltration (I) | Password (Argon2id), expiry, invite keys, download-disable flag, watermark | Implemented. Screenshots and copy cannot be prevented by any browser control. |
| T21 | Platform admin abuse (E, I) | Separate `is_platform_admin` flag; admin views aggregate usage/cost; suspend/reactivate audited | Implemented; no 4-eyes approval |
| T22 | Data retention / erasure failures (I) | Per-org retention setting, contact export & erase, org export & delete (owner only, confirmation phrase) | Tested (export/erase); retention purge is a manual owner action (`POST /settings/gdpr/retention/run`), not yet scheduled |
| T23 | Denial of service (D) | Per-key/session API rate limit 1200/min; pagination caps (≤200); 25 MB request body limit | Partially tested |
| T24 | Backup loss / ransomware (D) | `scripts/backup.sh` + `restore.sh` with SHA-256 manifest; restore drill passed 2026-12-03 | Drill on small dataset only; no off-site copy or PITR configured |

## Residual risks requiring owner action before production
1. TLS termination, HSTS and a CSP for the web app (reverse proxy).
2. KMS-managed keys for `CREDENTIALS_KEY` and webhook secrets; key rotation.
3. Real anti-virus scanning (e.g. ClamAV sidecar) and Gotenberg in an isolated network.
4. Encryption at rest is delegated to the database/disk layer (not configured here).
5. Independent penetration test; DPIA and records of processing for GDPR; legal review of e-signature evidence for target jurisdictions; QTSP contract if QES is needed.
