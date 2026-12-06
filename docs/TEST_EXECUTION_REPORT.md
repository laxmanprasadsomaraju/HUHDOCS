# Test execution report (2026-12-06)

Only results actually observed are recorded. Logs: `evidence/test-runs/`.

## Environment
PostgreSQL 17 (native), Gotenberg 8 (official image filesystem, chroot), Mailpit 1.34.1 (real SMTP capture), Hocuspocus collaboration server, Next.js 16.5.0 production build, Rust 1.100.1, Node 22, Chromium (Playwright). Docker could not run in the sandbox.

## Summary — final revision (branch `phase2-recovery`)
| Suite | Result | Notes |
|---|---|---|
| Rust (`cargo test`) | **373 / 373** | lib 242 (incl. CPQ, render/XSS, reportexpr, idempotency, platform allocation, preflight), api_core 44, api_clm 28, api_commerce 21, api_signing 22, api_phase2 8, scenarios 6, cpq_golden 1 (130 scenarios), mail_delivery 1 (live Mailpit). The full run showed 372/373: `expired_token_and_document` failed once because it assumed link order; fixed (expires the recipient by token hash) and re-run: api_signing 22/22, the test 3/3 repeated. |
| Vitest (frontend units) | **57 / 57** | |
| Playwright (Chromium) | **69 / 69** in 1.8 min | editor 9, collaboration 2, quote selection 1, 20-step business scenario 1, phase-2 UI 5 (workflow designer ×2, reports + dashboards, migration wizard, owner economics), axe WCAG 2 A/AA on 8 screens (no serious/critical violations), app suite. Run after the Next.js 16.5.0 upgrade. |
| Collaboration server | **12 / 12** | 5 unit + 7 live integration (`RUN_COLLAB_IT=1`) |
| MCP stdio | **22 / 22** | |
| MCP HTTP transport | **6 / 6** | |
| MCP agent E2E | **pass** | requirements → signed, verified proposal (`evidence/14-mcp/agent-e2e-report.json`) |
| PDF pipeline | **15 / 15 checks** | 13-page proposal rendered by Gotenberg (`evidence/03-pdf`) |
| `pnpm audit --prod` | **no known vulnerabilities** | after upgrading Next.js 16.0.7 → 16.5.0 |

Total automated tests passing on the final revision: 373 + 57 + 69 + 12 + 22 + 6 + 1 = **540**.

## Defects found and fixed during this run
* Production preflight test did not set `MAIL_TRANSPORT` (test fix; the preflight correctly refuses capture-only mail).
* Migration centre inserted product prices into a non-existent column → now writes the default price-book entry in one transaction.
* Dashboards visibility test used a role without report permission (test fix).
* Workflow designer: palette clicks could add a node twice under concurrent rendering → updater is now idempotent.
* Accessibility: muted/faint text and the brass status badge failed WCAG contrast; KPI period select and colour inputs lacked labels → fixed; axe now clean on 8 screens.
* Editor in live-collaboration mode said "All changes saved" before the server had persisted → the collaboration server now broadcasts `stored` after each durable save and the editor shows "Saving…" until then.
* Business scenario: a locator without timeout could hang; Playwright `actionTimeout` set to 20 s.
* Logout redirect test raced the navigation (test fix).

## Not run / not verified
Firefox and WebKit (not installed); Docker Compose stack and `validate-compose.sh`; live MinIO/ClamAV; Postmark, SendGrid, Stripe, HubSpot, hosted AI models with real accounts; visual-regression comparison of editor vs PDF; `cargo audit`.
