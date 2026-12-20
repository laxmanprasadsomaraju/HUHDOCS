# Test execution report — Phase 3 final (2026-12-12)

Only results actually observed are recorded. Logs: `evidence/test-runs/*2026-12-12*`.

## Environment
Same sandbox after a reset and full rebuild: PostgreSQL 17, Gotenberg 8 (official image filesystem via chroot), Mailpit, Hocuspocus collaboration server, provider contract mock (:4545), llama.cpp + Qwen2.5-0.5B-Instruct (:8090), Next.js 16.5.0 production build, Rust 1.100.1 (debug profile for the test run), Node 22, Playwright Chromium, Firefox, WebKit and mobile emulation. Docker could not run in the sandbox.

## Summary — final revision (branch `phase2-recovery`)
| Suite | Result | Notes |
|---|---|---|
| Rust (`cargo test`) | **439 / 439** | lib 285, api_core 44, api_clm 28, api_signing 22, api_commerce 21, api_phase2 8, scenarios 6, signing_ext 5, integrations 4, sso 4, pdf_fields 4, api_phase3 3, ai_grounded 2, cpq_golden 1 (130 scenarios), mail_delivery 1 (live Mailpit), phase3_misc 1 (workspaces + catalogue CSV). Run twice: before and after the dependency security upgrades (zip 9.9, lettre, serde_json, rust_xlsxwriter) — both 439/439 |
| Vitest | **71 / 71** | incl. DOCX import of Word tracked changes/comments/header-footer; re-run after happy-dom 21 |
| Playwright, all projects | **115 / 115** in 6.0 min | Chromium 77 + Firefox/WebKit/mobile Chrome/mobile Safari 38; run after the pdfjs-dist 6.5 upgrade and the editor fit-to-width change |
| Collaboration server | **12 / 12** | 5 unit + 7 live (`RUN_COLLAB_IT=1`) |
| MCP stdio | **27 / 27** | MCP 0.3.0 |
| MCP HTTP transport | **6 / 6** | |
| MCP agent E2E | **pass** | requirements → quote → approval by a different principal → send → signed + verified |
| PDF pipeline | **15 / 15 checks** | 13-page proposal via Gotenberg |
| AI live verification | **3 / 3 answers accepted**, summary pass | real self-hosted 0.5B model, `evidence/26-ai` |
| DR drill (demo DB) | **PASS** | `evidence/27-backup-dr/DR_DRILL.md` |
| Dependency scan | 0 open high/critical in shipped code | see `SECURITY_REPORT.md` §10 |

Total automated tests passing on the final revision: 439 + 71 + 115 + 12 + 27 + 6 + 1 = **671**.

## Failures seen during Phase 3 and how they were resolved
* Cross-browser run 1: 27 passed, 11 failed (mobile sidebar hidden → mobile navigation drawer added; Firefox/WebKit signing timing; WebKit template-settings toast). Run 2: 37/38 (Firefox signing still `partially_signed` at 60 s → completion now polled for up to 120 s, test timeout 180 s). Final run: 38/38 and 115/115 overall.
* `bm25_finds_right_passage` failed once (tokeniser), fixed, now passing.
* AI live run on 2026-12-09 accepted 1 of 3 model answers (the liability answer was rejected by the citation verifier and replaced by the extractive fallback); the 2026-12-12 run accepted 3 of 3. Small models are non-deterministic; the verifier, not the model, guarantees grounding.
* First Playwright attempt after the reset was killed by the sandbox's memory limit (exit 137); re-run with one worker after freeing memory.
* `bench-expensive.mjs` upload scenario called a non-existent route; fixed to `/documents/upload` with a real 5 MB PDF.
* MCP HTTP test checked a stale version string (0.2.0); now reads `package.json`.
* Test-dataset DR drill FAILS by design: audit event #544 was deliberately tampered and the restored chain still reports `first_bad=544` (`DR_DRILL_test_dataset.md`).

## Not run / not verified
Docker Compose stack and `validate-compose.sh`; live MinIO/ClamAV in this run; every third-party provider against a real account (all integrations `live_verified: false`); hosted AI models; visual-regression baselines (screenshots are captured as evidence, not diffed); release-build load test after the reset (the 2026-12-06 release-build figures stand).

---

# Earlier run (2026-12-06, Phase 2)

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

## 2026-12-19 — Quick Sign (commit 957d3b5 + follow-ups)

Real runs on the sandbox:

| Suite | Result |
|---|---|
| Rust (full, `cargo test`) | 491 passed, 0 failed (incl. new `tests/quick_sign.rs` 4/4 and 4 new unit tests) |
| Vitest | 81 passed (incl. `tests/quicksign.test.ts` 5) |
| Playwright chromium (all specs) | 85/85 |
| Playwright firefox + webkit + mobile-chrome + mobile-safari (@xb/@mobile) | 38/38 |
| Playwright Quick Sign + PDF fields, `--repeat-each=3` | 15/15 |

Logs: `evidence/test-runs/2026-12-19-*`. Screenshots and signed PDFs: `evidence/28-quick-sign/`.

Defect found and fixed during the run: on phones, the signing page could grow wider than the screen, because the sign grid's single column was sized to its content (`.sign-grid` now `minmax(0,1fr)`). SMS delivery was exercised only against the Twilio contract mock.

## 2026-12-20: full end-to-end re-run after a sandbox reset

The app was rebuilt from scratch: Postgres, API, web, Gotenberg, Mailpit, collab and the Stripe and provider mocks.

| Suite | Result |
|---|---|
| Rust full (`cargo test`) | 491 passed, 0 failed; after adding the help-link test, lib re-run 321/321 |
| Vitest | 83 passed (adds CSV parser and help-centre tests) |
| Playwright chromium (all specs, including the new link-and-preview sweep) | 86 passed, 1 failed. The failure was a timing race in a test, fixed and then passed 10/10 |
| Playwright firefox, webkit, mobile-chrome and mobile-safari | 38/38 |
| Quick Sign, `--repeat-each=3` | 9/9 |
| Link sweep (`e2e/linkcheck.spec.ts`) | 53 in-app pages crawled, 0 problems: no 404s, no error screens, no runtime errors, no API 5xx. Previews checked: document PDF export per kind and status, template gallery, Quick Sign source PDF, signer PDF preview, public form |
| Marketing website | Static build OK; 2,216 internal links checked, 0 broken |

Broken links found and fixed:

- The setup checklist's "How?" links pointed to help articles that did not exist (`/help/branding`, `/help/plans-and-billing` and five others).
- Fix: added 6 articles, created an in-app Help centre at `/help` (shared source: `website/content/help`, bundled by `scripts/sync-help.mjs`) and repointed 2 slugs.
- A Rust unit test now fails if any checklist link has no article.

Also added: **Contacts → Import CSV**. The checklist step said "Import or add contacts", but there was no import. Its e2e test passed 1/1: 2 rows added, 1 bad row reported.
