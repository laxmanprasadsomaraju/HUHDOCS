#!/usr/bin/env python3
"""Generates docs/FEATURE_PARITY_MATRIX.md from the PandaDoc research table (official sources,
fetched 2026-12-03) plus Wigmore-only features. Statuses: Missing · Partial · Implemented · Mock-only ·
Tested · Verified end to end · Blocked by external dependency. Never set a status without its evidence."""
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent
rows = [l for l in (ROOT / "docs/research/PANDADOC_FEATURES_2026-12-03.md").read_text().splitlines() if l.startswith("| ") and not l.startswith("| Area") and not l.startswith("|---")]
features = [[c.strip() for c in r.split("|")[1:-1]] for r in rows if len(r.split("|")) - 2 == 6]
E2E = "e2e/business-scenario.spec.ts"
STATUS = {
 "Block-based drag-and-drop editor": ("Tested", "Tiptap 3 editor, drag handles, block rail, slash menu; e2e/editor.spec.ts"),
 "Pricing tables": ("Verified end to end", f"engine-calculated rows only; quote-selection.spec.ts, {E2E}"),
 "Variables (merge fields)": ("Tested", "merge-field picker; substitution in preview/PDF/DOCX"),
 "Conditional content / Smart content": ("Tested", "conditional node; renderer unit tests"),
 "Content library": ("Verified end to end", f"approved library clause inserted in {E2E}"),
 "Headers and footers": ("Verified end to end", "Gotenberg PDF: header on later pages, 'Page N of M' (scripts/pdf_pipeline_check.py)"),
 "Page settings and themes": ("Partial", "size/orientation/margins/background/font/watermark verified in PDF; no theme gallery"),
 "DOCX / PDF import": ("Partial", "PDF upload tested; DOCX import via mammoth implemented (no tracked changes/comments/headers)"),
 "AI-generated content in editor": ("Implemented", "AI gateway; NOT verified with a real hosted model (no credentials)"),
 "Content locking": ("Verified end to end", "non-draft documents read-only in REST and live collaboration (collab.spec.ts)"),
 "Templates": ("Tested", "api tests"), "Template roles": ("Partial", "recipient roles on fields; no template role mapping UI"),
 "Template-level settings inheritance": ("Missing", ""), "Folders and tags": ("Tested", "api_core"),
 "Signing order": ("Verified end to end", "sequential two-signer Playwright test"), "Roles / recipients": ("Tested", "api_signing"),
 "In-person signing": ("Missing", ""), "Identity verification: passcode": ("Tested", "access code (api_signing)"),
 "Identity verification: SMS and email OTP": ("Partial", "email OTP tested; SMS needs a provider account"),
 "Identity verification: KBA": ("Blocked by external dependency", "KBA provider required"),
 "Identity verification: ID check": ("Blocked by external dependency", "ID-verification provider required"),
 "Auto reminders": ("Tested", "api_signing"), "Auto expiration": ("Tested", "expires_at enforced"),
 "Signature certificate": ("Verified end to end", f"certificate page + API ({E2E})"),
 "Signature levels": ("Partial", "standard e-signature only; QES refused without QTSP; no AES/QES claim"),
 "QES / eIDAS via partners": ("Blocked by external dependency", "needs a QTSP contract"),
 "Bulk send": ("Implemented", "/documents/bulk"), "Email white-labelling": ("Implemented", "organisation branding in every email; sender via MAIL_FROM"),
 "Product catalogue": ("Tested", "api_commerce"), "Quote builder": ("Tested", "CPQ engine cpq-1.1.0, 130 golden scenarios"),
 "Optional items": ("Verified end to end", "recipient toggles optional lines; backend recalculation (quote-selection.spec.ts)"),
 "Discounts and taxes": ("Tested", "golden dataset with independent Python decimal oracle"), "Currencies": ("Tested", "golden"),
 "CPQ (rules, bundles, guided selling)": ("Partial", "bundles, dependencies, min/max, thresholds, margin policy tested; no guided-selling wizard"),
 "Payment gateways": ("Blocked by external dependency", "Stripe adapter needs owner keys; sandbox provider verified (explicitly simulated)"),
 "Payment options": ("Partial", "deposit / instalments from CPQ; card capture only via Stripe"),
 "Payment tracking and reminders": ("Partial", "payments list + reports; no payment reminder emails"),
 "Accounting integrations": ("Missing", ""),
 "PandaDoc Forms (web forms)": ("Verified end to end", "public form Playwright test"), "Form responses CSV": ("Implemented", "report export"),
 "Approval workflows": ("Verified end to end", f"document, quote and changed-terms approvals ({E2E})"),
 "PandaDoc Automations": ("Tested", "React Flow designer; executor branches/delays/retries/cancel (api_phase2)"),
 "External (CRM/HR) automations": ("Partial", "webhooks tested; CRM actions blocked without credentials"),
 "Workflow automation (Enterprise)": ("Partial", "versioning, test mode, cancellation, per-step logs"),
 "Inline comments and @mentions": ("Partial", "comments with @mentions tested; not anchored to live ranges"),
 "Suggest edits (track changes)": ("Missing", "not implemented"),
 "Version history": ("Tested", "versions, diff, restore; restore re-seeds live collaboration"),
 "Real-time co-editing": ("Verified end to end", "Hocuspocus/Yjs; two browser sessions + live server tests"),
 "Edit in Microsoft Word": ("Partial", "DOCX export/import round trip; no Word add-in"),
 "PandaDoc Rooms (deal rooms)": ("Verified end to end", "deal room Playwright test"),
 "Remote online notarization (RON)": ("Missing", "out of scope"),
 "Recipient document analytics": ("Tested", "activity dataset"), "Reporting dashboards": ("Tested", "dashboards + role sharing (api_phase2)"),
 "Data analytics CSV export": ("Tested", "CSV + XLSX export"),
 "Document data reports": ("Tested", "nested AND/OR filters + calculated fields vs independent SQL (api_phase2)"),
 "Audit trail (UI)": ("Verified end to end", "hash-chained audit log; chain verified in the business scenario"),
 "CRMs": ("Partial", "HubSpot adapter implemented, unverified; Salesforce/Pipedrive/Zoho missing"),
 "Storage": ("Missing", "Drive/OneDrive/SharePoint/Dropbox adapters not built"),
 "Communication and productivity": ("Partial", "Slack webhook notifications only (unverified); Teams missing"),
 "Integration platforms": ("Tested", "signed outbound + incoming webhooks"), "HR systems": ("Missing", ""),
 "AI assistants (MCP)": ("Tested", "MCP 0.2.0 stdio + HTTP transport, 65 tools"),
 "Documents": ("Tested", "REST + OpenAPI"), "Document components": ("Tested", ""), "Quotes": ("Tested", "api_commerce"), "Contacts": ("Tested", "api_core"), "Forms": ("Tested", "api_clm"),
 "Members, users, workspaces": ("Tested", ""), "Sessions / document links": ("Tested", ""), "Webhooks": ("Tested", "HMAC-signed, retries"), "Other": ("Partial", ""), "Rate limits": ("Tested", ""),
 "SSO (SAML 2.0)": ("Missing", ""), "Team workspaces": ("Partial", "data model; no switcher UI"), "Roles and permissions": ("Tested", "5 roles + grants + API key scopes"),
 "Two-factor authentication": ("Tested", "TOTP"), "Data residency (US or EU)": ("Partial", "region attribute; single region"),
 "Compliance claims (as stated by PandaDoc)": ("Missing", "Wigmore makes no certification claims"),
 "Archive and restore": ("Tested", ""), "AI Assistant": ("Implemented", "unverified with a real model"),
 "AI data extraction": ("Tested", "extraction with source excerpts + human confirmation"), "AI renewal alerts / expiration alerts": ("Tested", ""),
 "AI Search with CSV export": ("Partial", "full-text search + CSV; no AI search"), "MCP connectors (Claude/ChatGPT)": ("Tested", "MCP 0.2.0"),
 "Bulk PDF download (UI)": ("Missing", ""), "Single PDF / DOCX download (UI)": ("Tested", "editor e2e"),
 "Audit trail CSV (UI)": ("Partial", "via GDPR export"), "Catalogue CSV export": ("Partial", "report export"), "Document analytics CSV": ("Tested", ""),
}

# Phase 3 (2026-12-06 … 2026-12-12) — each entry names the test or evidence folder that backs it.
STATUS.update({
 "Page settings and themes": ("Tested", "size/orientation/margins/background/font/watermark verified in PDF; 6-theme gallery in the page panel"),
 "DOCX / PDF import": ("Tested", "PDF upload + field editor (evidence/21-pdf-fields); DOCX import keeps Word tracked changes, comments, header/footer incl. PAGE/NUMPAGES (tests/docx-import.test.ts)"),
 "AI-generated content in editor": ("Tested", "self-hosted model gateway; grounded/citation guardrails (tests/ai_grounded.rs); live 0.5B model run in evidence/26-ai"),
 "Template roles": ("Tested", "template roles → recipients on create (tests/signing_ext.rs, e2e template roles)"),
 "Template-level settings inheritance": ("Tested", "reminders/expiry/signing order/auth inherited (tests/signing_ext.rs)"),
 "In-person signing": ("Tested", "host-initiated 30-min session (tests/signing_ext.rs, e2e phase3-integrations-signing)"),
 "Identity verification: SMS and email OTP": ("Mock-only", "email OTP tested; SMS OTP via Twilio adapter tested against capture transport; live Twilio unverified"),
 "Identity verification: ID check": ("Mock-only", "Stripe Identity adapter contract-tested; needs owner Stripe account"),
 "Bulk send": ("Tested", "/documents/bulk + bulk send (api_core)"),
 "CPQ (rules, bundles, guided selling)": ("Tested", "bundles/dependencies/thresholds + guided selling rules and validated AI mapping (tests/ai_grounded.rs, GuidedSelling UI)"),
 "Payment tracking and reminders": ("Tested", "payment reminder emails (tests/signing_ext.rs)"),
 "Accounting integrations": ("Mock-only", "QuickBooks + Xero draft invoices, contract-tested (tests/integrations.rs); live unverified"),
 "External (CRM/HR) automations": ("Mock-only", "workflow actions call CRM/HR adapters; contract-tested only"),
 "Inline comments and @mentions": ("Verified end to end", "range-anchored comments + @mentions (e2e track-changes)"),
 "Suggest edits (track changes)": ("Verified end to end", "suggesting mode, accept/reject, redline PDF, send blocked while pending (vitest track.test.ts, tests/api_phase3.rs, e2e track-changes)"),
 "Edit in Microsoft Word": ("Partial", "DOCX round trip incl. tracked changes/comments import; no Word add-in"),
 "CRMs": ("Mock-only", "HubSpot, Salesforce, Pipedrive, Zoho: OAuth+PKCE, paged pull, push — contract-tested; live unverified"),
 "Storage": ("Mock-only", "Google Drive, OneDrive, SharePoint, Dropbox signed-PDF export — contract-tested; live unverified"),
 "Communication and productivity": ("Mock-only", "Slack (signed events), Teams webhooks — contract-tested; live unverified"),
 "HR systems": ("Mock-only", "BambooHR employee import — contract-tested; live unverified"),
 "AI assistants (MCP)": ("Tested", "MCP 0.3.0 (grounded ask, guided quote, integrations, reassignment, audit trail tools)"),
 "Other": ("Tested", "integrations, SSO, signing-extras and AI endpoints in OpenAPI + integration tests"),
 "SSO (SAML 2.0)": ("Tested", "OIDC (PKCE, nonce, JWKS) + SAML 2.0 signed assertions via xmlsec, JIT, enforcement (tests/sso.rs, e2e sso)"),
 "Team workspaces": ("Tested", "workspace filter, create-in-workspace, bulk move, cross-tenant refusal (tests/phase3_misc.rs)"),
 "AI Assistant": ("Tested", "grounded Q&A with enforced citations + extractive fallback (tests/ai_grounded.rs); live small-model evidence/26-ai"),
 "AI Search with CSV export": ("Tested", "BM25 passage search + CSV export (tests/ai_grounded.rs)"),
 "MCP connectors (Claude/ChatGPT)": ("Tested", "MCP 0.3.0 stdio + HTTP"),
 "Bulk PDF download (UI)": ("Tested", "signed ZIP with manifest (tests/signing_ext.rs)"),
 "Audit trail CSV (UI)": ("Tested", "per-document audit CSV, formula-injection safe (tests/signing_ext.rs)"),
 "Catalogue CSV export": ("Tested", "/products/export.csv, formula-injection safe (tests/phase3_misc.rs)"),
 "Form responses CSV": ("Tested", "report CSV export (api_phase2)"),
})
OURS_P3 = [
 ("PDF", "Field placement on uploaded PDFs (CropBox/rotation aware, flattening)", "Verified end to end", "evidence/21-pdf-fields"),
 ("Signing", "Delegation and sender reassignment with audit", "Tested", "tests/signing_ext.rs"),
 ("Operations", "Encrypted backups (GPG AES-256) + restore + DR drill with audit-chain and signed-PDF hash checks", "Verified end to end", "evidence/27-backup-dr"),
 ("Security", "Tenant security policy: IP allow-list, require MFA, session length", "Tested", "tests/sso.rs"),
 ("UX", "Mobile navigation drawer; Firefox/WebKit/mobile Playwright projects", "Tested", "evidence/test-runs/playwright-xb-*"),
]

OURS = [
 ("Editor", "Find & replace, outline, word count, zoom", "Tested", "editor.spec.ts"),
 ("Editor", "Cover pages, section breaks with landscape pages", "Verified end to end", "Gotenberg pipeline check"),
 ("PDF", "Real Gotenberg 8 rendering, strict mode (no silent fallback)", "Verified end to end", "x-wigmore-renderer header; pipeline checks"),
 ("CPQ", "Server-side re-approval gate + frozen accepted terms bound to certificate", "Verified end to end", "quote-selection.spec.ts"),
 ("Email", "Provider-independent delivery, exactly-once per message", "Tested", "mail_delivery.rs (live Mailpit); Postmark/SendGrid unverified"),
 ("Platform", "Idempotency-Key middleware", "Tested", "api_phase2"),
 ("Platform", "Owner unit economics (measured/allocated/estimated)", "Tested", "platform.rs unit tests"),
 ("Migration", "PandaDoc migration centre (preview, mapping, dedupe, resume, history, signed-PDF archive)", "Tested", "api_phase2 with fixtures"),
 ("Collaboration", "Permission re-check on open WebSockets", "Verified end to end", "collab-server integration tests"),
]
out = ["# Feature parity matrix", "", "Generated by `scripts/gen_parity_matrix.py`. Rows are every feature row of `docs/research/PANDADOC_FEATURES_2026-12-03.md` (official PandaDoc sources, fetched 2026-12-03); Wigmore-only capabilities follow.", "",
       "Statuses: **Missing** · **Partial** · **Implemented** (no dedicated automated test) · **Mock-only** · **Tested** · **Verified end to end** · **Blocked by external dependency**.", "",
       "| # | Area | PandaDoc feature | Wigmore status | Evidence / gap |", "|---|---|---|---|---|"]
counts = {}
for i, f in enumerate(features, 1):
    st, ev = STATUS.get(f[1], ("Missing", "not assessed"))
    counts[st] = counts.get(st, 0) + 1
    out.append(f"| {i} | {f[0]} | {f[1]} | {st} | {ev} |")
out += ["", "## Wigmore additions", "", "| Area | Capability | Status | Evidence |", "|---|---|---|---|"] + [f"| {a} | {b} | {c} | {d} |" for a, b, c, d in OURS + OURS_P3]
out += ["", "## Summary", "", "| Status | PandaDoc rows |", "|---|---|"] + [f"| {k} | {v} |" for k, v in sorted(counts.items(), key=lambda x: -x[1])] + [f"| **Total** | {sum(counts.values())} |"]
(ROOT / "docs/FEATURE_PARITY_MATRIX.md").write_text("\n".join(out) + "\n")
print(counts, sum(counts.values()))
