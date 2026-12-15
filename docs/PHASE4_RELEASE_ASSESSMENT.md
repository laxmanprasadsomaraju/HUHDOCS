# Phase 4 — release assessment (interim, 2026-12-15 22:20 GMT)

Branch `phase4` (from `d46a591`). Every figure below comes from a run on 2026-12-15 in the sandbox unless marked otherwise; logs are under `evidence/phase4/`.

## Decision

**READY FOR INTERNAL TESTING.** Not ready for a controlled pilot yet: Gate B (production verified) cannot start without a production host, real secrets, Stripe test keys and provider sandboxes, and several Phase 4 workstreams are not started (listed below).

| Gate | Meaning | Status |
|---|---|---|
| A — engineering complete | code + automated tests for the authorised scope | **Partially met.** Priority-zero items implemented and tested; editor fidelity verification, Word add-in, visual regression, journeys A–F, resilience, migration timing and independent review not done |
| B — production verified | deployed on real infrastructure with real secrets | **Not started — BLOCKED_EXTERNAL** (no host, DNS, secrets, S3/SMTP, Stripe keys) |
| C — pilot approved | real customers, legal review, pilot guide signed off | **Not started** (no pilot customers, legal review pending) |
| D — public launch | everything above + pen test + final legal | **Not started** |

## Test results (2026-12-15)

| Suite | Result | Evidence |
|---|---|---|
| Rust (lib + 22 integration targets) | 476 passed, 2 failed in the full run; both failures fixed (PDF page counter broke on Chromium 156 output) and re-run green; new tests since then (sample data, Tiptap node rendering, extractor regressions, claim checks, redaction, invoice idempotency) pass | `evidence/phase4/rust-full-2026-12-15.log`, re-runs in session |
| Playwright — chromium (all specs) | **82/82** | `evidence/phase4/playwright-chromium-2026-12-15.log` |
| Playwright — firefox, webkit (@xb), mobile-chrome, mobile-safari (@mobile) | **38/38** | `evidence/phase4/playwright-xb-mobile-2026-12-15.log` |
| Phase 4 editor e2e (drag-and-drop, Tiptap extras, sample proposal) | 5/5 (included above) | `evidence/phase4/editor/` |
| MCP 0.4 | stdio 31/31, HTTP 6/6, agent e2e pass (2026-12-14) | `evidence/phase4/mcp/` |
| AI evaluation (112 cases) | **97/112**; isolation, financial authority, model failure 30/30 | `docs/PHASE4_AI_EVALUATION_REPORT.md` |
| Integrations (contract mock) | 12 MOCK_PASS, 1 config FAIL, 6 BLOCKED_EXTERNAL, 0 LIVE | `docs/PHASE4_INTEGRATION_VERIFICATION.md` |
| Public contact + status endpoints | contact 201 with reference, invalid input 400; status reports real component health | session check |
| Website | Playwright 91 pass / 1 skip, axe 0 violations (2026-12-14) | `website/VERIFICATION.md` |

## Delivered in this session (2026-12-15)

- **Drag-and-drop everywhere a user places something**: Blocks rail (existing), content library (existing), merge-field chips, per-signer Signature/Initials/Date/Text chips (assigned to that signer's role), outline headings (moves the whole section), recipients (signing order), quote builder (product chips onto the quote, reorder lines), form builder (field-type palette, drop between fields). Click still works everywhere for keyboard users.
- **Tiptap**: added the remaining MIT extensions — @mentions, :emoji: shortcodes, KaTeX maths (inline/block), collapsible sections, live table of contents, syntax-highlighted code blocks, YouTube embeds, unique block ids, invisible characters — with toolbar buttons and slash/rail entries; server-side PDF/HTML rendering for the new nodes. No Tiptap Pro or commercial packages.
- **Sample data**: new workspaces start with a clearly labelled sample set (showcase proposal using every block with engine-priced lines, NDA, quote, contract with obligations, content blocks, form, workflow). Onboarding progress ignores it; one-click removal; the demo workspace includes it.
- **AI fixes from the evaluation** (refusals 4/15 → 11/15), **invoice idempotency fix** from integration verification, **PDF page-count fix**.

## Known defects / limits (open)

1. AI answers with the sandbox 0.5B model: 15 eval failures (wrong or over-eager answers; none presented an unsupported number or name as verified). Re-evaluate with the production model before any pilot uses AI answers.
2. Maths in PDFs prints the LaTeX source (KaTeX runs in the browser only).
3. Editor pagination is a flagged spike (decoration-based); real-browser fidelity verification against golden documents not done.
4. SharePoint export needs `site_id` configured; not surfaced in the connect UI yet.
5. Sample data uses fixed sample names; removing it soft-deletes sample documents (recoverable) and deletes other sample rows only when nothing real references them.

## Not started (Phase 4 scope)

Word add-in (E-3), golden-document fidelity comparison (E-2), visual regression baselines (Q-1), journeys A–F (Q-2), release-build performance (Q-3), resilience tests (Q-4), independent review (Q-5), PandaDoc migration timing on a large dataset (M-1), workflow engine upgrades (F-1), CPQ property tests (F-2), secret scanning in CI (S-6), chrono assessment (S-7), DR re-run.

## Owner actions that unblock Gates B–D

Production host + DNS; production secrets, S3 and SMTP credentials; Stripe test-mode keys (then live keys + `LIVE_PAYMENTS_AUTHORISED`); provider sandbox apps (17); hosted AI key + spend cap or a production self-hosted model; Microsoft 365 developer tenant (Word add-in); real contact/security email addresses; legal review of terms, privacy and pricing; pen test; QTSP for qualified signatures; pilot customers.
