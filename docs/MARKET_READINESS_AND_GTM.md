# Wigmore Doc — market readiness, pricing and go-to-market (SME focus)

Prepared 2026-12-12. Competitor prices come from `docs/research/competitor_pricing_2026-12.md` (vendor pricing pages read 2026-12-12, each cited there). Feature status comes from `docs/FEATURE_PARITY_MATRIX.md`. Anything marked *judgment* is a recommendation, not a measured fact.

## 1. Where we stand today (honest scorecard)

| Area | Status | What it means for launch |
|---|---|---|
| PandaDoc feature parity (92 official feature rows) | 73 Tested or Verified end to end, 8 Mock-only, 5 Partial, 3 Blocked by an external dependency, 1 Implemented, 2 Missing (notarisation, certification claims) | Feature-complete enough to sell to SMEs; the gaps are integrations not yet proven live and trust signals |
| Editor | Open-source Tiptap (MIT) + our own track changes, anchored comments, redline PDF, live co-editing on self-hosted Hocuspocus | Matches what SME buyers expect; page *view* is sheets, not true paginated layout (Tiptap's pagination is a paid Pro extension) |
| CPQ | Deterministic engine, 130-scenario golden dataset, approvals, bundles, guided selling | Stronger than any SME-tier competitor (PandaDoc keeps CPQ for Enterprise) |
| E-signature | Simple electronic signature with hash-chained audit trail, in-person signing, delegation, OTP | Fine for most SME contracts; no AES/QES until a QTSP partner is signed |
| Integrations (17 providers) | OAuth/PKCE, webhooks and data mapping built; **contract-tested against mocks only** | Must be verified live with real sandbox accounts before advertising each logo |
| AI | Grounded answers with enforced citations, extractive fallback; tested with a small self-hosted model | Works; answer quality depends on the model you deploy (see `docs/AI_VERIFICATION.md`) |
| Security and trust | SSO (OIDC + SAML), MFA, IP allow-list, tenant isolation tests, encrypted backups + DR drill | No pen test, no SOC 2/ISO 27001, no legal review yet |
| Operations | Docker Compose written; not run on a real host | Must be run once on the production host before customers |

**Verdict: ready for a paid pilot with 5–10 friendly SME customers, not yet for open self-serve launch.** The product is ahead of the SME tiers of PandaDoc, Proposify and Qwilr on quoting and redlining. What holds back a public launch is proof, not features: live-verified integrations, a pen test, legal templates, and the first customer reviews.

## 2. How we compare

### Versus PandaDoc (the main competitor)
| | PandaDoc Business ($49/seat/mo yearly, $65 monthly) | Wigmore Doc |
|---|---|---|
| Quotes / CPQ | Quotes on Business; full CPQ Enterprise-only | CPQ rules, bundles, approvals and guided selling on the core plan |
| Track changes / redlining | Suggest edits | Suggesting mode, accept/reject, redline PDF, send blocked while changes are pending |
| Usage limits | API, bulk send, forms and Zapier use paid credits (up to $5/doc overage) | Proposed: unlimited sends at fair use |
| SSO | Enterprise only | Proposed: on the Business plan |
| Accounting | Via add-ons / Zapier | Native Xero and QuickBooks draft invoices (pending live verification) |
| Migration | — | Built-in PandaDoc migration centre (preview, mapping, dedupe, signed-PDF archive) |
| Trust | SOC 2, large customer base, reviews | None yet — the biggest gap |

### Versus Tiptap
Tiptap is not a competitor; it is the editor toolkit we build on. We use only its MIT-licensed open-source packages and wrote track changes, comments anchoring and collaboration hosting ourselves. Buying Tiptap's own Team plan ($149/mo) plus its Track Changes add-on ($249/mo) would cost about **$398/mo (~$4.8k/yr) before a single customer**; our cost for the same capability is $0 in licences. The one thing Tiptap sells that we lack is true paginated layout (Pages/Pro); we show page sheets and produce exact pages in the PDF.

### Versus the rest (5 seats, list price, yearly billing)
PandaDoc Business $2,940 · Proposify Grow $3,900 · Qwilr Growth $3,300 · Better Proposals Premium $1,260 (50 sends/mo cap) · Oneflow €3,000 · DocuSign Business Pro (IE) €2,280 (e-sign only, 100 envelopes/user/yr) · Juro median ~$31k/yr.
**Gap we fill:** no published SME plan combines CPQ-grade quoting, redlining and post-signature contract management under about €50 per seat.

## 3. Recommended pricing (judgment, EUR ex VAT; GBP at parity rounding)

| Plan | Yearly | Monthly | For | Includes |
|---|---|---|---|---|
| **Free trial** | 14 days, no card | | Everyone | Full Growth features |
| **Starter** | €15 /user/mo | €19 | Freelancers, 1–3 person firms | Proposals and quotes, templates, pricing tables, unlimited e-signatures (fair use), payments, Drive/OneDrive export |
| **Growth** (lead plan) | €39 /user/mo | €49 | SMEs 5–50 staff | Everything in Starter + CPQ rules and approvals, track changes and redlining, deal rooms, forms, workflows, CRM (HubSpot, Pipedrive, Salesforce, Zoho), Xero/QuickBooks, renewals, grounded AI assistant (fair use), MCP for Claude |
| **Business** | €69 /user/mo | €85 | Regulated or larger SMEs | Everything in Growth + SSO (OIDC/SAML), IP allow-list and MFA enforcement, audit CSV, higher API limits, priority support, DPA |
| **Pass-through** | at cost + 20% | | | SMS OTP, ID verification (Stripe Identity), QES once a QTSP partner is live |

Rules that make the pricing a selling point:
- **No seat minimums, no envelope caps, no credits.** Usage meters are the most-complained-about part of competitor pricing.
- **Month-to-month available, cancel in-app, pro-rata refunds on yearly plans.** Billing-trust complaints hit PandaDoc, DocuSign, Dropbox Sign and Proposify.
- **Founding-customer offer:** 30% off the first year for the first 50 paying companies, in return for a review and a case study.
- **Check margins first:** run `docs/PLATFORM_ECONOMICS.md` with your real hosting, email, AI-model and storage costs; at €39/seat the target is >80% gross margin.

## 4. Ideal customer (SME)
Irish and UK companies with 5–50 staff that send priced proposals or quotes and then need a signature and an invoice:
1. Agencies (marketing, web, design) — high proposal volume, care about look and tracking.
2. IT managed-service providers and SaaS resellers — recurring line items, bundles, renewals: our CPQ and renewal alerts fit exactly.
3. Construction subcontractors, fit-out and trades — quotes with options and deposits, payment schedules.
4. Consultancies, recruitment and professional services — contracts with redlining.

## 5. Go-to-market plan

**Positioning line:** "Quote, negotiate, sign and invoice — one flat price, no envelope limits. Built in Ireland for SMEs."

**Wedges**
1. *Switch from PandaDoc in 10 minutes* — the migration centre is already built; pair it with "we'll match your remaining contract term free".
2. *Quote-to-invoice with Xero/QuickBooks* — under-served by proposal tools in IE/UK.
3. *Real redlining at SME price* — Juro/Oneflow-class negotiation without a €12k contract.

**Channels (in order of cost-effectiveness)**
1. Founder-led sales to 30 target accounts from your network → 5–10 pilots.
2. Marketplace listings: Xero App Store, QuickBooks App Store, HubSpot App Marketplace, Pipedrive Marketplace (each needs the live integration verified first).
3. Accountant and bookkeeper partners (they recommend tools to SMEs): 20% recurring referral commission.
4. Comparison pages and SEO: "PandaDoc alternative Ireland", "Proposify vs …", pricing calculator vs competitors.
5. Review sites: G2 and Capterra listings seeded by pilot customers.
6. Local support: Local Enterprise Office and Enterprise Ireland programmes; LinkedIn content showing real quote-to-cash demos.

**90-day launch plan**
| Weeks | Goal | Exit criterion |
|---|---|---|
| 1–3 | Close release blockers: run Compose on the production host, verify Stripe, email, HubSpot and Xero live, legal review of terms/DPA/templates | All four verified; terms published |
| 2–6 | Pen test (web, API, WebSocket, MCP HTTP); fix findings | No open high/critical issues |
| 4–8 | Paid pilot with 5–10 SMEs at the founding price | Weekly usage by ≥70% of pilot seats; 3 case studies |
| 8–12 | Public launch: website with pricing, trial, marketplace listings, G2/Capterra | 25 paying companies; trial→paid ≥15% |

**Metrics to watch:** trial→paid conversion, time to first sent document (<15 min), documents sent per seat per month, net revenue retention, support tickets per account.

## 6. What to fix before charging strangers
1. Live-verify every integration you advertise (`docs/INTEGRATIONS_SETUP.md` lists the owner steps).
2. Independent pen test and fixes.
3. Legal review of signing consent text, terms, privacy policy, DPA and sample templates.
4. Production deployment on a real host with backups scheduled and the DR drill re-run there.
5. A public marketing site with pricing and a trial signup (not yet built).
6. A support channel and status page.
