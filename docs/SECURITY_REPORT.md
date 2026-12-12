# Security review — Wigmore Doc (Phase 2 recovery branch)

Date: 2026-12-06. Scope: backend (Rust/axum), collaboration server (Node/Hocuspocus), MCP server, Next.js frontend.
This is an internal engineering review, **not** an independent penetration test or audit. Wigmore Doc holds **no** compliance certification (SOC 2, ISO 27001, eIDAS AES/QES, GDPR certification).

Labels: **Verified** (an automated test exercising the control passes on this branch — see TEST_EXECUTION_REPORT.md), **Implemented** (code reviewed, no dedicated test), **Weakness** (known gap), **External** (needs an independent assessor or a third-party service).

## 1. Tenant isolation and object-level authorisation
| Control | Status | Evidence |
|---|---|---|
| Every tenant query scoped by `org_id` from the authenticated principal | Verified | api_core tenant tests; Playwright tenant test; cross-tenant asset → 404 (api_phase2) |
| Storage keys prefixed by org; ownership checked before read | Verified | api_phase2 asset test |
| Collaboration tickets: one document + org + user, HMAC-SHA256, 120 s TTL | Verified | collab.rs unit tests; collab-server integration tests |
| Collaboration rights re-evaluated every 5 s per WebSocket (role downgrade → read-only; removal/suspension → disconnect; non-draft → read-only) | Verified | collab-server integration tests; Playwright collab lock test |
| Report builder: whitelisted fields/operators, bound values, formula AST | Verified | reportexpr unit tests; api_phase2 report test |
| Dashboards/saved reports: private / org / role-shared visibility in SQL | Verified | api_phase2 dashboards test |

## 2. Authentication, sessions, API keys, MCP
| Control | Status | Evidence |
|---|---|---|
| Argon2id hashing, lockout, TOTP MFA | Verified | api_core |
| HttpOnly session cookie + double-submit CSRF | Verified | Playwright CSRF test |
| Logout / session revocation | Verified | api_core `logout_revokes` |
| API keys hashed, scoped; cannot obtain collaboration tickets | Verified / Implemented | scope test; `via_api_key` refusal |
| MCP acts only through a Wigmore API key; destructive tools need `confirm: true`; ids validated as UUIDs; Idempotency-Key on every mutating call | Verified (stdio) | mcp-server/test.mjs |
| MCP HTTP transport: per-request Bearer key, Origin allow-list, 1 MB cap, binds 127.0.0.1 | Verified | mcp-server/test-http.mjs (6/6) |
| SSO / SAML | Weakness | not implemented |

## 3. Signing integrity
| Control | Status | Evidence |
|---|---|---|
| Signing tokens random, stored hashed, single use, expiring | Verified | Playwright reuse test |
| Frozen revision hash at send; signed PDF hash; verify endpoint | Verified | api_signing; business scenario |
| Hash-chained append-only audit log; tamper detection | Verified | api_signing `audit_chain_detects_tampering` |
| Recipient quote changes recalculated server-side; policy breach blocks `/complete` (409) until approved; accepted terms frozen + hashed into the certificate | Verified | quote_selection unit tests; quote-selection.spec.ts |
| Signature level | Implemented | standard electronic signature only; QES refused without a QTSP |

## 4. Input handling, XSS, SSRF, uploads
| Control | Status | Evidence |
|---|---|---|
| Print HTML: text escaped, CSS allow-list, link schemes limited, images limited to own files (data URIs) / http(s) | Verified | richhtml unit tests |
| Export HTML served with restrictive CSP; signing view in sandboxed iframe | Implemented | |
| Email header-injection guard; escaped HTML | Verified | mailer tests; api_phase2 |
| Uploads: magic bytes, size limits, scan before store | Verified | api_phase2 asset tests |
| ClamAV INSTREAM, `CLAMAV_REQUIRED=true` fails closed | Implemented (unit + fake clamd) | live clamd — **External**: `scripts/validate-compose.sh` |
| SSRF: private-network targets blocked for webhooks/integrations | Verified | api_clm `ssrf_blocked_for_webhooks`; security.rs tests |

## 5. Idempotency and duplicate prevention
| Control | Status | Evidence |
|---|---|---|
| Idempotency-Key middleware (replay, 422 on reuse, 409 in flight, credential-scoped) | Verified | api_phase2 |
| Payment checkout idempotent | Verified | business scenario step 16 |
| Email exactly-once per outbox row (row lock, `sent` never resent, deterministic Message-ID) | Verified | mail_delivery.rs (live Mailpit) |
| Workflow runs unique per key; cancellation checked before each step | Verified | api_phase2 |
| Signed-PDF finalisation idempotent job | Implemented | |

## 6. Secrets and configuration
| Control | Status | Evidence |
|---|---|---|
| Production preflight refuses default secrets, insecure cookies, capture-only email | Verified (unit) | `production_preflight` test |
| Demo seed refused in production | Implemented | main.rs |
| Integration credentials AES-256-GCM | Verified | api_clm |
| `.env`, storage excluded from Git and zip | Verified | .gitignore, zip listing |
| KMS / secret manager | Weakness | environment variables only |

## 7. Dependencies
* Rust: `cargo audit` not run in this environment (tool not installed) — run in CI.
* Frontend: `pnpm audit --prod` on Next.js 16.0.7 reported 54 advisories (4 critical, 21 high). The upgrade to a patched Next.js could not be downloaded in this environment (registry timeout); **upgrading Next.js is a release blocker**.
* Collaboration server: `npm audit --omit=dev` 0 vulnerabilities.
* Licences: MIT/BSD only for added packages (TIPTAP_LICENSE_MATRIX.md).

## 8. Storage and backups
| Control | Status | Evidence |
|---|---|---|
| S3 SigV4 with audited `sha2`/`hmac`, verified against AWS's published vector | Verified (unit) | storage.rs. **Weakness**: a maintained SDK (`aws-sdk-s3`) would lower maintenance risk; not adopted because it adds ~150 crates to a RAM-limited build. |
| Private bucket | Implemented | compose `minio-init` |
| Encrypted backups / restore | Weakness | not rebuilt after the 2026-12-03 reset |

## 9. External assessments required
1. Independent penetration test (web, API, WebSocket, MCP HTTP).
2. Live ClamAV/MinIO/compose validation in the hosting environment.
3. Legal review of consent text and templates per jurisdiction.
4. QTSP contract and conformity assessment if AES/QES is needed.

## 10. Phase 3 review (2026-12-12)

Internal code review plus automated dependency scanning. **This is not a penetration test**; an independent test remains a release requirement.

### Dependency scan
`osv-scanner 2.7.1` over `backend/Cargo.lock`, `frontend/pnpm-lock.yaml`, `collab-server/package-lock.json`, `mcp-server/package-lock.json`, plus `pnpm audit --prod` / `npm audit --omit=dev`.

| Finding | Action |
|---|---|
| `pdfjs-dist` 5.7 — arbitrary JS on opening a malicious PDF (GHSA-hq66-cqwq-w95j, high) | **Fixed**: upgraded to 6.5.438; PDF field editor and signing e2e re-run (21/21 on Chromium, Firefox, WebKit) |
| `zip` 2.6 — several advisories incl. critical (used to read uploaded .docx files) | **Fixed**: upgraded to 9.9 (and `rust_xlsxwriter` 0.105) |
| `lettre` 0.11.25, `serde_json` 1.0.154 | **Fixed**: 0.11.26, 1.0.157 |
| `happy-dom` 20 (test-only dependency of Vitest) | **Fixed**: 21.x |
| `chrono` unmaintained (RUSTSEC-2026-0543, no fixed version) | Accepted for now; pulled in by `sqlx` and `samael`. Track migration to `jiff`/`time` |
| `rsa` 0.9 (Marvin timing, RUSTSEC-2023-0071), `libsqlite3-sys` 0.30 | Present in `Cargo.lock` only through optional `sqlx` drivers that are not enabled; not compiled into the binary (`cargo tree -i` prints nothing) |

### Code review checklist
| Area | Result |
|---|---|
| Tenant isolation | Every new Phase 3 route (integrations, SSO, signing extras, AI grounded, workspaces) filters by the caller's `org_id`; cross-tenant access tests in `tests/integrations.rs`, `tests/sso.rs`, `tests/signing_ext.rs`, `tests/phase3_misc.rs` |
| SSRF | Outbound webhooks, integration endpoints and notification URLs go through `security::check_outbound_url` (blocks private, loopback, link-local, credentials in URL, non-HTTP schemes). Residual risk: DNS rebinding between the check and the request — pin resolved IPs in production or egress-filter at the network |
| Inbound webhook replay | Slack and HubSpot signatures verified with a 5-minute timestamp window; Dropbox HMAC; each event id (or body hash) is processed once (`integration_events` unique key) |
| OAuth | PKCE + state bound to organisation and user; tokens encrypted at rest; disconnect revokes at the provider where supported |
| SSO | OIDC nonce + JWKS signature check; SAML assertions verified with xmlsec (signature, audience, time conditions); `InResponseTo` must match a single-use request Wigmore issued, so a captured response cannot be replayed |
| MCP | Calls run with the API key's scopes and role; tools with external or irreversible effects (send, remind, approve, delete) require `confirm: true` after the user agrees |
| AI | Grounded answers must cite passages from documents the caller can read; uncited or non-overlapping answers are rejected; prices are never set by AI |
| CSV exports | Formula injection neutralised (`=`, `+`, `-`, `@`, tab, CR prefixes) in audit and catalogue CSVs |
| Uploads | Size limit 25 MB, type checks, PDF parsed before storage, ClamAV when configured |
