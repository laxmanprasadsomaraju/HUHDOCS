# Release assessment — Phase 2 (2026-12-06)

**Verdict: ready for a controlled pilot on a self-hosted stack after the owner completes the setup checklist; not ready for general commercial launch.**

## Milestones
| # | Milestone | Status | Evidence |
|---|---|---|---|
| M0 | Baseline, Git, checkpoints | Done | `PROGRESS_LEDGER.md`, Git history, bundles |
| M1 | Tiptap editor (MIT only) | Done; track changes Missing | editor E2E (9), Vitest 57, `TIPTAP_*` docs |
| M2 | Real PDF pipeline (Gotenberg 8) | Done; no visual-regression diffing | `pdf_pipeline_check.py` 15/15 on a 13-page proposal, `evidence/03-pdf` |
| M3 | Live collaboration + versions | Done; comments not range-anchored, no suggestions | collab server 12/12 (7 live), collab E2E 2/2 |
| M4 | Interactive CPQ + signing | Done; PDF field placement on uploaded PDFs Missing | 130 golden CPQ scenarios, quote-selection E2E, business scenario |
| M5 | Email + lifecycle | Done (SMTP verified with Mailpit); Postmark/SendGrid unverified | `mail_delivery.rs`, business scenario steps 8–9 |
| M6 | Reports, workflow designer, migration centre | Done | `api_phase2.rs`, phase2-ui E2E (designer, reports/dashboards, migration wizard) |
| M7 | AI, MCP, integrations | MCP done (stdio + HTTP + agent E2E); integrations largely Missing/unverified | MCP 22/22, HTTP 6/6, agent E2E pass |
| M8 | Admin + unit economics | Done | platform unit tests, owner-panel E2E |
| M9 | Infra / security / a11y / performance | Partial: compose written not run; axe clean on 8 screens; release-build load test done | `SECURITY_REPORT.md`, `PERFORMANCE_REPORT.md`, axe E2E |
| M10 | Verification + release assessment | Done (this document) | `TEST_EXECUTION_REPORT.md` |

## Release blockers (must fix before paying customers)
1. **Run the Docker Compose stack on a real host** and pass `scripts/validate-compose.sh` (MinIO, ClamAV, restart persistence). Not possible in the build sandbox.
2. **Live provider verification** for whichever of email (SMTP/Postmark/SendGrid), Stripe and HubSpot will be used at launch, with the owner's sandbox accounts.
3. **Backups**: rebuild and test encrypted backup/restore of PostgreSQL + object storage.
4. **Independent security review** (penetration test of web, API, WebSocket and MCP HTTP).
5. **Legal review** of consent text, terms and example templates for the launch jurisdictions.

Resolved during this session: the Next.js advisories (upgraded 16.0.7 → 16.5.0; `pnpm audit --prod` reports no known vulnerabilities).

## Competitive gaps vs PandaDoc (from `FEATURE_PARITY_MATRIX.md`)
SSO/SAML, CRM connectors beyond HubSpot, cloud-storage connectors, track changes, in-person signing, SMS/ID verification, notarisation, accounting/HR integrations, bulk PDF download.

## Strengths
Deterministic CPQ engine with a 130-scenario golden dataset and server-side re-approval of recipient changes; hash-chained audit log and integrity verification; real Gotenberg PDFs; live collaboration with continuous permission checks; idempotent APIs; MCP server with confirm gates and segregation of duties; transparent unit economics.

## What is explicitly not claimed
No SOC 2 / ISO 27001 / GDPR certification, no eIDAS AES/QES (QES refused without a QTSP), no screenshot-proof document protection, no AI-set prices.
