# Feature parity matrix — Wigmore Doc vs the brief

Status as of 2026-12-03. Definitions:
**Verified E2E** = exercised in a real browser (Playwright) or a full multi-step scenario test against a live database · **Tested** = automated Rust/Vitest test · **Implemented** = code exists and was used manually, no dedicated automated test · **Partial** = some of the requirement · **Not started** · **Blocked** (needs an external account/service).

## 3. Navigation & shell
| Item | Status | Notes |
|---|---|---|
| All 17 navigation sections | Verified E2E | Every page renders without runtime errors (Playwright) |
| Command palette (Ctrl/⌘+K), keyboard navigation | Verified E2E | |
| Global search | Implemented | |
| Notifications drawer | Implemented | |
| Light/dark theme | Verified E2E | |
| Breadcrumbs | Partial | Detail pages only |
| Organisation switching | Tested (API) | Users in several organisations switch via `/auth/switch`; workspaces inside an org exist in the data model without a UI switcher |

## 4. Document management
| Item | Status | Notes |
|---|---|---|
| Create, duplicate, folders, tags, search, filters, sort | Tested | |
| Bulk actions, archive, recycle bin, recovery | Tested | |
| PDF upload | Tested | Magic-byte sniffing, 20 MB limit |
| DOCX import | Tested | Paragraphs, headings, lists, bold/italic, simple tables. Images, styles, headers/footers, tracked changes are dropped |
| Ownership, permissions, version history, activity timeline | Tested | |
| Scheduled expiry | Tested | |
| Export (PDF, JSON) | Tested | |
| Lifecycle: 10 states, 27 transitions enforced server-side | Tested | |

## 5. Editor
| Item | Status | Notes |
|---|---|---|
| Tiptap editor: rich text, headings, lists, tables, images, alignment, undo/redo, copy/paste | Implemented | |
| Drag-and-drop blocks palette | Implemented | |
| Columns, page breaks, cover page, video embed | Implemented | |
| Variables/merge fields, conditional sections | Tested | Resolved at render and in the signer view (Verified E2E) |
| Signature, initials, date, checkbox, dropdown, attachment fields | Tested | |
| Pricing table (from CPQ), payment block | Tested | |
| A4 / Letter / custom page size, margins | Tested | |
| Headers/footers, page numbers in PDF | Tested | "Page n of N" footer |
| Custom fonts embedded in PDF | Partial | Built-in renderer uses standard PDF fonts; font embedding requires Gotenberg (not exercised) |
| Editor ↔ PDF layout consistency | Partial | Same block model; pixel parity not guaranteed |
| Autosave + crash recovery | Implemented | Optimistic revisions, 409 on stale write, local draft restore |
| Read-only lock after send/sign | Verified E2E | |

## 6. Templates & content library
| Item | Status | Notes |
|---|---|---|
| 30 original templates, gallery with category filters | Verified E2E | Legal templates labelled "Legal example — requires qualified review" |
| Reusable content blocks, approved clause library | Tested | |
| Locked sections, approval requirements, template versions | Tested | |
| Branding profiles | Partial | One brand per organisation (colour, logo) |

## 7. E-signatures
| Item | Status | Notes |
|---|---|---|
| Typed / drawn / uploaded signatures, initials | Verified E2E (typed, drawn) · Implemented (uploaded, no dedicated test) | |
| Multiple recipients, sequential & parallel | Verified E2E | |
| Required/optional & recipient-specific fields | Tested | |
| Email OTP / access-code recipient auth | Tested | |
| Consent, decline reasons, deadlines, reminders | Verified E2E (consent, decline) · Tested | Reminder link-rotation defect found by Playwright and fixed 2026-12-03 |
| Frozen revision + hash binding, immutable versions, hash-chained audit | Verified E2E | `/verify` returns valid |
| Signed PDF, completion certificate | Verified E2E | |
| SES / AES / QES distinction | Partial | SES implemented; AES-style evidence not certified; QES refused (no QTSP) |
| QTSP integration | Blocked | Needs a contracted QTSP |

## 8. CPQ
| Item | Status |
|---|---|
| Products, SKUs, categories, price books, customer-specific price books | Tested |
| One-time, recurring, usage, tiered, volume pricing | Tested |
| Fixed & % discounts with defined precedence | Tested |
| Bundles, optional, required, dependencies, min/max qty | Tested |
| Term, proration, multi-year, annual uplift | Tested |
| Multi-currency (FX table), multiple tax rates, inclusive/exclusive | Tested |
| Approval thresholds, min margin | Tested |
| Quote versioning, payment schedules | Tested |
| Subtotal, discount, tax, TCV, MRR, ARR, ACV, one-time, margin | Tested |
| Fixed-point arithmetic, documented rounding | Tested (see CPQ_CALCULATIONS.md) |

## 9. CLM
| Item | Status | Notes |
|---|---|---|
| Repository, owners, categories, counterparties, dates, auto-renewal, notice periods | Tested | |
| Import + extraction with source references and confirmation | Tested | Deterministic pattern extractor, not an LLM |
| Obligations, milestones, amendments, attachments, negotiation history | Tested | |
| Clause library, version comparison, risk review | Tested | Risk review is rule-based |
| Renewal reminders and renewal reports | Tested | |
| Approval workflows | Tested | |

## 10. Collaboration
| Item | Status | Notes |
|---|---|---|
| Comments, threads, mentions, resolve | Tested | |
| Suggestions / track changes | Partial | Suggestion comments only; no inline tracked-change marks |
| Version comparison | Tested | |
| Real-time co-editing (Yjs), presence, shared cursors, reconnection | **Not started** | Conflict handling is optimistic locking (409) |
| Locked after signing | Verified E2E | |

## 11. Forms & workflows
| Item | Status | Notes |
|---|---|---|
| Form designer, validation, conditional fields, public link, embed snippet, submissions | Verified E2E | Honeypot discard verified |
| Workflow triggers (10) and actions (11) | Tested | `ai_action` uses the local deterministic provider |
| Branching, delays, retries, history, idempotency, versions, test mode, failure logs | Tested | |
| Visual canvas | Partial | Step-list builder, not a node graph |

## 12. Deal rooms
| Item | Status | Notes |
|---|---|---|
| Documents, video, mutual action plan, stakeholders, comments | Verified E2E | |
| Invite links, password, expiry | Verified E2E | |
| Download restriction, watermark, branding, viewer analytics | Implemented | Screenshots/copying cannot be prevented — stated in the UI |
| Review → sign → pay in one portal | Tested | Pay uses the sandbox provider |

## 13. Reporting
| Item | Status | Notes |
|---|---|---|
| Report engine: datasets, metrics, grouping, filters, date ranges, relative dates | Verified E2E | |
| KPI catalogue with definitions, denominators, scope | Tested | |
| Charts, pivot, drilldown, CSV/XLSX, scheduled reports | Tested | |
| Totals validated against base tables | Tested | |
| Page-level engagement | Partial | Schema and reports exist; viewer page-dwell capture not instrumented |

## 14. AI
| Item | Status | Notes |
|---|---|---|
| Gateway, usage limits, cost metering, approval gating, external-provider block | Tested | |
| 13 capabilities | Partial | Local provider covers summarise, extract, risk, compare, variables, search, report-from-text deterministically; generation/rewrite/translate need an external LLM key (not configured, so not tested live) |

## 15. Integrations
| Connector | Status |
|---|---|
| Framework: encrypted credentials, field mapping, sync logs, retries, rate limiting | Tested |
| HubSpot | Implemented; live sandbox **Blocked** (no account) |
| Stripe | Implemented (signed webhooks, idempotency); live sandbox **Blocked**; built-in sandbox provider tested |
| Zapier / Make (signed outgoing webhooks + incoming hook) | Tested |
| Slack | Partial (incoming webhook post) |
| Salesforce, Pipedrive, Zoho, Google Drive, OneDrive, SharePoint, Dropbox, Google Workspace, M365, PayPal, Teams | Not started (shown as "planned" in the UI) |
| PandaDoc migration (documents, templates, contacts, products from exported JSON) | Tested with fixtures shaped from public API docs; not verified against a live PandaDoc account |

## 16. Administration & SaaS
| Item | Status |
|---|---|
| Multi-tenant orgs, invitations, RBAC (5 roles), MFA, sessions | Verified E2E (login, roles, tenant isolation) |
| Custom permissions | Tested (per-member capability grants on top of roles) |
| Plans, usage metering, document/storage/AI limits | Tested |
| Billing management | Partial (plan & usage views; no payment collection for subscriptions) |
| Feature flags, branding, custom domain field, audit log, retention, export & deletion | Tested |
| Platform admin: tenants, revenue, infra/AI/processing cost, suspend | Verified E2E |

## 17. Security — see SECURITY_THREAT_MODEL.md

## 19–20. Testing & scenarios — see TEST_EXECUTION_REPORT.md
