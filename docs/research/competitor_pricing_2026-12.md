# Wigmore Doc — Competitor Pricing & Positioning Research (December 2026)

Prepared for: Huhbyte AI / Wigmore Doc (SME document automation: proposals/quotes + CPQ, SES e-signature, CLM, templates, forms, deal rooms, workflows, CRM/storage/accounting integrations, grounded AI, Tiptap-based collaborative editor with track changes, MCP server).
Target: 1–50 employee companies, Ireland/UK/EU first.

**Retrieval date for all vendor pages: 2026-12-12** (fetched via web_fetch; the fetch layer may serve an indexed copy up to 7 days old, so treat "as of" as 5–12 Dec 2026).
Conventions: prices are list prices excl. VAT/tax, in the currency the page showed. "Annual" = per seat per month when billed annually. **[V]** = read on the vendor's own page. **[S]** = secondary source only (third-party page or review site) — not verified on vendor page. **[U]** = unverified / not published.

---

## 1. Price & packaging table

### 1a. Proposal / quote / CPQ-led tools (closest competitors)

| Vendor | Plan | Annual (per seat/mo) | Monthly (per seat/mo) | Key limits | Quotes / CPQ | CRM integrations | API | SSO | Bulk send | Source |
|---|---|---|---|---|---|---|---|---|---|---|
| **PandaDoc** | Free | $0 | $0 | 5 docs/month (shared), templates ≤5 | No | No | "Limited API access" | No | No | [V] pandadoc.com/pricing |
| | Starter | $19 | $35 | Unlimited uploads & e-signatures; templates ≤5; API docs need Usage Credits | No (pricing tables/catalog shown as Business+) | No | Credits required | No | No | [V] |
| | Business | $49 | $65 | Unlimited docs via UI; API/bulk/forms/Zapier/Make consume Usage Credits (overage up to **$5/doc** if no rate on order form) | **Custom quotes**, pricing tables, product catalog, deal rooms, approvals | Yes (CRM integrations; **Salesforce = paid add-on**) | Credits required | No | Yes, credits | [V] |
| | Enterprise | Quote (per-seat or per-document) | — | Custom | **CPQ** (add-on), workflow automation, smart content | Yes | Yes | **Yes** | Yes | [V] |
| | Notes | Annual saves "up to 46%"; MCP (Claude/ChatGPT) in beta on all plans; 14-day trial; QES & ID verification annual-only | | | | | | | | [V] |
| **Proposify** | Build | $39 (annual, "3 months free" = $468/user/yr) | $49 | Unlimited documents + signatures; 1 collaborator | Product catalog, interactive quoting | Yes ("Integrations and automations"); Salesforce/Aspire = premium add-on | **No** (Grow+) | No | [U] | [V] proposify.com/pricing |
| | Grow | $65 (annual only shown; $780/user/yr) | [U] | 3 collaborators | + approval workflows (price/discount conditions), custom fields | Yes | **Yes** | No | [U] | [V] |
| | Scale | $107 effective; **platform fee $12,800/yr incl. 10 users**, extra users $780/yr | — | 5 collaborators | + multi-workspace | + premium integrations (Salesforce) | Yes | **Yes** | [U] | [V] |
| | Notes | Page also shows a legacy send-limit table (Basic 10 / Team 30 / Business 75 sends/mo; overage $0.30–$0.75) that conflicts with "unlimited documents" on Build — **unclear which applies**. MCP server on Build. Custom template design $1,500; launch kit $2,000. 14-day trial, no card. No refunds. | | | | | | | | [V] |
| **Qwilr** | Starter | $35 | $49 | 1 user; 40 free automated docs/yr on annual (none on monthly); PAYG **$2.50/doc** | Quote block, ROI calculator, payments (0.09% fee) | **HubSpot, Zoho, Pipedrive** | Yes, usage-based | [U] | [U] | [V] qwilr.com/pricing |
| | Growth | $55, **min 5 users**, annual only | — | 200 free docs | + automations, custom branding, ID verification | + MS Dynamics | Yes, usage | [U] | [U] | [V] |
| | Scale | $75, **min 10 users**, annual only | — | 600 free docs | + conditional content, Smart Proposal Engine, AI prefill | + **Salesforce** | Yes | [U] | [U] | [V] |
| | Notes | MCP on all plans (template creation via MCP consumes doc credits). 14-day Starter trial, no card. USD (AUD for ANZ) — no EUR/GBP. | | | | | | | | [V] |
| **Better Proposals** | Starter | $13 | $19 | **1 user only**; 10 sends/month | Interactive pricing tables, payments (Stripe, GoCardless, PayPal) | No | No | [U] | [U] | [V] betterproposals.io/pricing |
| | Premium | $21 | $29 | 50 sends/month | Same | **Yes** (HubSpot/Salesforce advanced) | **API, Zapier, MCP** | [U] | [U] | [V] |
| | Enterprise | $42 | $49 | Unlimited sends | + manager approvals, content locking, simultaneous editing | Yes | Yes | [U] | [U] | [V] |
| | Notes | Annual saves "up to 35%". 14-day trial on Premium, no card, **no free plan**, no custom plans. Data in AWS London. Nudge add-on $10/user/mo; template design from $1,495. | | | | | | | | [V] |

### 1b. CLM / contract-led tools

| Vendor | Plan | Price | Key limits | Quotes/CPQ | CRM | API | SSO | Bulk send | Source |
|---|---|---|---|---|---|---|---|---|---|
| **Oneflow** | Business | **€250/month, billed annually only, 5 users included** (≈€50/user/mo) | Annual-only; extra-user price [U] | Product tables in digital contracts (no CPQ named) | Standard integrations; **Salesforce/Dynamics = paid add-on** | **Yes + webhooks** | Add-on ($) | Batch send = add-on ($) | [V] oneflow.com/pricing |
| | Enterprise | Quote, 10 users included | | | | Yes, SCIM | **Yes** | Add-on | [V] |
| | Notes | Prices shown in EUR/GBP/NOK/SEK/USD toggle (EUR read). 14-day trial; FAQ says a **freemium plan exists**. eID/SMS signatures, AI Review, suggestions (track-changes-like) are add-ons. | | | | | | | [V] |
| **Juro** | All plans | **No public price** — quote via volume form (contracts/month bands <20 … 1,000+), "unlimited users". | | — | Salesforce, HubSpot, etc. | REST API/webhooks | Yes (configurable) | [U] | [V] juro.com/pricing (no prices) |
| | Buyer-reported | **Median ≈ $31,164/yr; observed $11,976–$132,339**; small teams commonly $18k–$35k + $5k–$20k implementation | | | | | | | [S] vendr.com/marketplace/juro; legalsoul.com/juro-pricing |
| **Concord (concord.app)** | Essentials / Business / Enterprise | **Price on request**; unlimited users; priced by documents stored (steps: ≤100, ≤250, ≤500 …); Essentials ≤10k docs, Business ≤100k | | Live editor w/ **tracked changes**, redlining, AI drafting | CRM (Salesforce/HubSpot/Dynamics) **Business+** | API/webhooks **Business+** | **SSO on every plan** | Business+ | [V] concord.app/pricing |
| | Third-party | "Starts at $499/month" | | | | | | | [S] capterra.com/p/144154/Concord/pricing (unverified) |
| **DocuSign IAM** (CLM-lite + unlimited web envelopes) | IAM Starter | $40 upfront / $45 annual-billed-monthly / $65 monthly (USD) | 100 envelopes/user/yr, 1 workflow, 1–50 users | — | — | — | Contact sales | — | [V] docusign.com/blog/docusign-plans-and-pricing (vendor blog, updated Oct 2026) |
| | IAM Standard | $45 / $50 / $75, **3-user min** | Unlimited **web-app** envelopes; 100 automation sends/user/yr | | | | | | [V] same |
| | IAM Professional | $75 / $80 / $95, 3-user min | Business Pro features, 10 workflows | | | | | Yes (counts as automation send) | [V] same |
| | Notes | IE IAM page (ecom.docusign.com/en-IE/plans-and-pricing/iam) shows **no EUR prices** — "Contact Sales". Standalone DocuSign CLM: no public price [U]. | | | | | | | [V] |

### 1c. E-signature-led tools

| Vendor | Plan | Annual (per seat/mo) | Monthly | Envelope / send limit | CRM | API | SSO | Bulk send | Source |
|---|---|---|---|---|---|---|---|---|---|
| **DocuSign eSignature (Ireland, EUR)** | Personal | €9 (€108/yr) | [U] (page: annual "saves up to 44%") | 5/month, 1 user | — | No | No | No | [V] ecom.docusign.com/plans-and-pricing/esignature (served en-IE) |
| | Standard | €23 (€276/yr) | [U] | **100/user/yr** (monthly plans 10/user/mo) | No (Salesforce/Dynamics/NetSuite = contact sales) | Developer account/API — column attribution unclear on page [U] | No | No | [V] |
| | Business Pro | €38 (€456/yr) | [U] | 100/user/yr | Same | [U] | No | **Yes** (+web forms, payments) | [V] |
| | Enhanced | Quote | | Custom | Salesforce | Yes | **Yes** | Yes | [V] |
| | Add-ons | QES **€10/recipient**; SMS/WhatsApp from €0.35/delivery; ID verification from €2.35/attempt | | | | | | | [V] |
| **DocuSign eSignature (US, USD)** | Personal / Standard / Business Pro | $10 / $25 / $40 (upfront); $11 / $30 / $45 (annual billed monthly) | $15 / $45 / $65 | As above; overage **$3.00–$6.50 pre-bought, $3.60–$7.80 PAYG per envelope** | | | | | [V] docusign.com/blog/docusign-plans-and-pricing |
| **Dropbox Sign** | Free | $0 | $0 | 3 signature requests/month | — | — | — | — | [S] capterra.com/p/144797/HelloSign; g2.com pricing |
| | Essentials (1 user) | $15 ($180/yr); first-year coupon $10.05 | $20 [S] | **Unlimited** requests; 5 templates | Google Drive, Word, HubSpot | Separate API pricing | No | No | [V] sign.dropbox.com/products/dropbox-sign/pricing |
| | Standard (2–5 users) | $25 (min $600/yr); coupon $17.50 | $30 [S] | Unlimited; 15 templates | + Salesforce (paid add-on) | Separate | No | **Yes** | [V] |
| | Premium (5+) | Quote | | Unlimited | Salesforce | Separate | **Yes** | Yes | [V] |
| | Notes | 30-day free trial. | | | | | | | [V] |
| **Zoho Sign** | Free | $0 | $0 | 1 user, 5 envelopes/mo | Basic Zoho apps | No | — | No | Vendor page fetched but **prices JS-rendered and not readable** → prices [S] |
| | Standard | $10 [S] (EUR €10 [S]) | $12 [S] | 25 envelopes/user/mo | Zoho apps (CRM, Books…) | No | [U] | No | [S] signwith.co/blog/zoho-sign-review; formify.eu (EUR) |
| | Professional | $16 [S] (€16 [S]) | $20 [S] | Unlimited (manual) envelopes | + HubSpot, Pipedrive (advanced 3rd-party) | No | [U] | No | [S] |
| | Enterprise | $22 [S] (€22 [S]) | $28 [S] | Unlimited; 50 complimentary credits/user/mo (cap 2,500/org) | Same | **Yes, consumes credits** | [U] | **Yes, credits** | [V] features / [S] price |
| | Credits | Sold in packs of 500; API envelope = 5 credits; secondary sources: **$0.10/credit (≈$0.50/API envelope)** | | | | | | | [V] zoho.com/sign/pricing-api.html (mechanics) / [S] price |
| **signNow (airSlate)** | Business | $8 | $20 | **100 invites/yr per plan**, "unlimited users" | — | No | No | No | [V] signnow.com/pricing |
| | Business Premium | $15 | $30 | 100 invites/yr | — | No | No | **Yes** | [V] |
| | Enterprise | $30 | $50 | 100 invites/yr | — | No | No | Yes | [V] |
| | Site License | **$1.50/invite**, volume discounts | — | Usage | Premium (Salesforce, Dynamics, NetSuite) | **Full API** | **Yes** | Yes | [V] |
| | Notes | Prices appear per account (unlimited users). 7-day trial. Overage $0.96–$3.60/invite [S] signwith.co/blog/signnow-review. | | | | | | | |
| **Youtrust (formerly Yousign; rebranded mid-2026)** | Free | €0 | €0 | 2 signature requests/mo, 1 user | — | — | — | — | [V] yousign.com/pricing (redirects to Youtrust) |
| | One | €9 (€108/yr) | €11 (€132/yr) | 10 requests/mo, 1 user, 1 template | — | — | — | — | [V] |
| | Plus | €23 (€276/yr) | €30 (€360/yr) | **Unlimited SES** | **HubSpot**, Zapier, contact sync | Separate API pricing | No | 1 bulk send/mo | [V] |
| | Pro | €38 (€456/yr) | €48 (€576/yr) | Unlimited SES | Same | Separate | **Add-on, yearly only** | 10 bulk sends/mo | [V] |
| | Add-ons | AES (yearly only), **QES €10 (bundles of 10+, annual) / €15 (1–9, monthly)**; >5 users → contact sales; EU hosting; 14-day trial | | | | | | | [V] |

### 1d. Editor framework (supplier, not an end-user competitor)

| Vendor | Plan | Price | What you get | Source |
|---|---|---|---|---|
| **Tiptap** (developer toolkit; core editor is open source) | Start | $49/month (monthly) | 500–50,000 cloud docs (selectable), 2 environments, 2 dev licences, inline AI extension, simple DOCX import/export | [V] tiptap.dev/pricing |
| | Team | $149/month | 5,000–200,000 cloud docs, 3 envs, 5 devs, Pages (page layouts), webhooks + API, email support | [V] |
| | Business | $999/month | 50,000–500,000 cloud docs, 5 envs, 10 devs, Slack channel | [V] |
| | Enterprise | Custom | On-prem, HIPAA, bring your own auth/storage/AI, SLA | [V] |
| | **Track Changes add-on** | **$249/month ($2,988/yr)** | Suggestion mode, accept/reject, per-user attribution, AI rewrites as suggestions | [V] |
| | Compare (diff) add-on | From **$3,299/month** ($35,628/yr) | Structure-aware document diff | [V] |
| | AI Toolkit | Talk to sales | Agent editing tools | [V] |
| | Notes | Annual prices not rendered on page ("Billed annually at $Value") [U]. 30-day trial, no card. Only docs stored in Tiptap Cloud count; collaboration/comments/history need Cloud docs (or Enterprise on-prem). No refunds. **Implication:** Wigmore's track-changes + real-time collab on Tiptap Cloud costs ≥ $149 + $249 ≈ **$398/month (~$4.8k/yr)** before scale — budget this into COGS or confirm a self-hosted path (the open-source collaboration backend option was not verified in this research). | [V] |

---

## 2. SME pain points by competitor (with sources)

**PandaDoc**
- Feature gating: CRM integrations, pricing tables, bulk send require Business ($49); CPQ and SSO require Enterprise. "Starter plan is confusing… pricing tables and CRM integrations are Business-only." — https://www.contractorsoftwarehub.com/pandadoc-review/ ; G2 review: "key features are gated behind higher tiers… CRM integrations, custom workflow builder, bulk sending" — https://www.g2.com/products/pandadoc/reviews?page=1
- Second meter: API, Zapier/Make, forms, bulk send now consume Usage Credits; reviewer reports a $780/yr credit pack for a previously included Zapier flow — https://nusii.com/blog/best-pandadoc-alternatives/ (vendor-competitor blog; 15 of 20 leavers cite price/billing). Vendor page confirms credits + up to $5/doc overage — https://www.pandadoc.com/pricing/
- Price increases / features moved up-tier ("3x the cost") — https://www.g2.com/products/pandadoc/reviews?filters%5Bnps_score%5D%5B%5D=1 ; repeated 20%+ increases — https://www.capterra.com/p/131735/PandaDoc/reviews/?page=12
- Annual auto-renew, no refunds/proration — https://www.g2.com/discussions/pandadoc-annual-contracts-how-do-you-handle-pricing-and-getting-out-if-it-s-not-working
- G2 cons tags: Expensive (99), Difficult editing (91), Missing features (105) — https://www.g2.com/products/pandadoc/reviews
- Xero/QuickBooks non-US only via Zapier (competitor claim, unverified) — https://zigaflow.com/compare/zigaflow-vs-pandadoc ; https://quotecrest.com/compare/pandadoc

**DocuSign**
- Envelope caps (100/user/yr), envelope counts when sent even if unsigned; overage $3–$7.80 — vendor: https://www.docusign.com/blog/docusign-plans-and-pricing ; complaints: https://www.capterra.com/p/121506/Docusign/reviews ; https://www.reddit.com/r/docusign/comments/1k6kodz/
- Renewal price shocks (e.g., "$300 → $2,500"; Business Pro doubled) — https://www.reddit.com/r/taxpros/comments/1ezfsq3/extortion_from_docusign ; https://www.reddit.com/r/docusign/comments/16vkis2/
- "High and complex pricing": 54% negative of 1,062 Capterra mentions — http://www.capterra.com/p/121506/Docusign
- Billing traps (PowerForms clicks creating billable envelopes) — https://www.bbb.org/us/ca/san-francisco/profile/document-scanning-service/docusign-inc-1116-447881/complaints
- SSO, CRM (Salesforce), AES/QES only via Enhanced/contact sales — https://ecom.docusign.com/plans-and-pricing/esignature

**Proposify**
- Editor clunky / 3.0 migration pain, lost features, no migration path — https://www.g2.com/products/proposify/reviews ; Capterra editor complaints — https://www.capterra.com/p/133332/Proposify/reviews/
- Pricing high for small teams; API only on Grow; Salesforce paid add-on; seats billed after cancelling, no phone support — https://signwith.co/blog/proposify-review ; vendor page — https://www.proposify.com/pricing
- Confusing send limits (legacy send caps still on pricing page) — https://www.proposify.com/pricing

**Qwilr**
- Seat minimums (Growth 5, Scale 10) and Salesforce only on Scale (≥$9k/yr floor) — vendor page https://qwilr.com/pricing/ ; https://checkthat.ai/answers/what-is-the-best-proposal-software
- Expensive for very small teams; USD-only billing; limited design customization / inflexible block layout; unpredictable PDF output — https://www.g2.com/products/qwilr/reviews?qs=pros-and-cons ; https://www.capterra.com/p/143254/Qwilr/reviews/
- Light CPQ: no config rules/approval routing — https://cpq-integrations.com/cpq/qwilr
- Emails landing in spam; payment integration pain — https://www.reddit.com/r/smallbusiness/comments/1iu089j/

**Better Proposals**
- Editor feels outdated; PDF export misformats; only one pricing table per proposal — https://www.capterra.com/p/153794/Better-Proposals/reviews ; https://www.g2.com/products/better-proposals/reviews
- Send caps (10/50) on lower tiers; Starter single-user — https://betterproposals.io/pricing

**Oneflow**
- Annual-only, features as paid add-ons after purchase ("Bought it and now more money needed") — https://www.g2.com/products/oneflow/reviews?qs=pros-and-cons
- Editor gaps: no spell check, poor formatting, manual saving — same G2 page; https://www.capterra.com/p/148241/Oneflow/reviews/
- Salesforce/Dynamics, SSO, batch send = add-ons — https://oneflow.com/pricing/

**Juro**
- Opaque, quote-only pricing; steep for small orgs (median ~$31k/yr) + implementation — https://www.vendr.com/marketplace/juro ; https://signeasy.com/blog/business/juro-reviews
- Formatting breaks on Word import/templates; integrations need configuration; learning curve — https://www.g2.com/products/juro/reviews?qs=pros-and-cons ; https://www.capterra.com/p/167130/Juro/reviews/

**Concord**
- Glitches/bugs, formatting issues on import, slow support; no public price — https://www.g2.com/products/concord-app/reviews?qs=pros-and-cons ; http://www.capterra.com/p/144154/Concord ; https://www.concord.app/pricing

**Dropbox Sign**
- Anti-spam throttling blocked bulk-ish sending (10–14 contracts) and missed deadlines; slow support — https://www.capterra.com/p/144797/HelloSign/reviews/
- Coupon-led headline price vs renewal; auto-renew/cancellation complaints — https://signwith.co/blog/dropbox-sign-review ; https://papersign.com/e-signature-software/e-signature-complaints-index/
- Standard capped at 5 users before sales — https://sign.dropbox.com/products/dropbox-sign/pricing

**Zoho Sign**
- "Plan plus credits": SMS, ID checks, bulk send, API and 3rd-party automations consume credits; 25-envelope cap on Standard; dated UI; weaker non-Zoho integrations — https://signwith.co/blog/zoho-sign-review ; credit mechanics https://www.zoho.com/sign/pricing-api.html

**signNow**
- 100 invites/yr cap despite subscription; surprise overage bills; AI-first/hard-to-reach support — https://www.g2.com/products/signnow/reviews?qs=pros-and-cons ; https://www.trustpilot.com/review/signnow.com ; https://signwith.co/blog/signnow-review

**Youtrust (Yousign)**
- Cancellation notice (15 days) and billing disputes; QES charged per use; misleading price communication; Capterra value-for-money 3.2/5 — https://www.capterra.com/p/182052/Yousign-On-Demand/reviews/ ; https://www.trustpilot.com/review/youtrust.com ; https://www.g2.com/products/youtrust/reviews
- Rebrand context — https://youtrust.com/yousign-becomes-youtrust

**Cross-market SME voice (UK/US)**
- UK SMEs pair proposal tools with Xero/Zoho Books quotes; priority is "quote → signed → invoice" not looks — https://www.reddit.com/r/smallbusinessuk/comments/1xmodv9/what_are_we_using_for_quotationproposal_software/
- 5-person team, 20–30 contracts/mo: wants audit trail, no signer account, **no per-envelope pricing** — https://www.reddit.com/r/smallbusiness/comments/1rl91vk/
- Want one source of truth with QuickBooks to avoid double entry — https://www.reddit.com/r/smallbusinessowner/comments/1phtbl2/

**Tiptap (supplier risk, not competitor)**
- Commercial features (track changes, collaboration, comments, history, DOCX) sit behind paid plans/add-ons; no refunds; auto-upgrade when doc limits exceeded — https://tiptap.dev/pricing

---

## 3. Analysis

### 3.1 Illustrative annual cost for an SME (list price, annual billing, before credits/add-ons)

| Scenario | 5 seats | 20 seats | Notes |
|---|---|---|---|
| PandaDoc Business (quotes + CRM + e-sign) | $2,940 | $11,760 | + usage credits for API/bulk/forms/Zapier; CPQ/SSO need Enterprise quote |
| Proposify Grow (approvals + API) | $3,900 | $15,600 | Build (no API/approvals): $2,340 / $9,360 |
| Qwilr Growth (min 5) | $3,300 | $13,200 | Salesforce needs Scale: min $9,000 (10 seats) |
| Better Proposals Premium / Enterprise | $1,260 / $2,520 | $5,040 / $10,080 | Premium capped at 50 sends/mo |
| Oneflow Business | €3,000 (5 incl.) | [U] (extra-user price not published) | Annual only; CRM premium add-ons |
| Juro | — | — | Buyer median ~$31k/yr [S] |
| DocuSign Business Pro (IE) | €2,280 | €9,120 | e-sign only, 100 env/user/yr |
| Youtrust Plus | €1,380 | contact sales (>5 users) | SES only; HubSpot |
| Zoho Sign Professional | ~$960 [S] | ~$3,840 [S] | Credits extra for API/bulk |
| signNow Business Premium | $180 total | $180 total | 100 invites/yr per account |

### 3.2 Where the price gaps are (1–50 employees)

1. **The "proposal + contract lifecycle" gap.** Proposal tools ($13–$65/seat) do quotes and SES but stop at signature (light repository, no renewals/obligations); CLM tools that do negotiation/redlining/obligations are either quote-only and $12k+/yr (Juro, Concord likely, DocuSign CLM) or annual-only bundles (Oneflow €3k/yr for 5). **No published SME plan combines CPQ-grade quoting, redlining/track changes and post-signature CLM under ~€50/seat.** This is Wigmore's clearest wedge.
2. **Real CPQ is enterprise-gated.** PandaDoc CPQ = Enterprise add-on; Qwilr conditional content = Scale (10-seat min); Proposify approvals = Grow ($65). Price/discount approval rules and product catalogs at an SME tier are an open slot.
3. **The usage meter is the most-hated part of pricing.** DocuSign (100 env/user/yr + $3–$7.80 overage), signNow (100 invites/yr), PandaDoc credits (API/bulk/forms/Zapier, up to $5/doc), Qwilr ($2.50/automated doc), Zoho credits, Better Proposals/Proposify send caps. Flat "unlimited SES sends incl. bulk + API at fair use" is a credible differentiator and an easy message.
4. **CRM integration as an upsell lever.** HubSpot/Pipedrive appear at entry on Qwilr/Better Proposals/Youtrust, but PandaDoc gates all CRM at Business and Salesforce is a premium add-on almost everywhere (PandaDoc, Proposify, Oneflow, Dropbox Sign, DocuSign). Accounting integration (Xero, QuickBooks, Sage — key in IE/UK) is weak or Zapier-based among proposal tools — native quote→invoice sync is under-served.
5. **Local currency & EU trust.** Qwilr bills USD only (a cited complaint); PandaDoc/Proposify/Better Proposals list USD. EUR/GBP pricing, EU hosting and included AES/QES pass-through at cost is a regional edge (DocuSign charges €10/QES; Youtrust €10–15).

### 3.3 Table stakes vs differentiators (as buyers treat them in Dec 2026)

**Table stakes:** legally binding SES with audit trail and no signer account; templates + content library; pricing tables; open/view tracking & notifications; Stripe-style payments; HubSpot/Pipedrive + Google Drive/OneDrive; mobile signing; GDPR + SOC 2; **MCP/AI-assistant connectors** (now on PandaDoc, Proposify, Qwilr, Better Proposals, Concord, Juro, signNow) and an AI writing assistant.

**Differentiators that still move SMEs:** no envelope/send caps or credits; CPQ rules + approvals at SME price; quality editor (every proposal/CLM tool is criticised for its editor — Proposify, Better Proposals, Oneflow, Juro, Concord, Qwilr); true track changes/redlining with counterparties; native Xero/QuickBooks/Sage; post-signature renewals/obligations; EUR/GBP + EU data residency + AES/QES; month-to-month option and fair cancellation (billing-trust complaints hit PandaDoc, DocuSign, Dropbox Sign, Youtrust, Proposify); grounded AI that cites the contract/clause (Concord markets this; most proposal tools don't).

### 3.4 Trial / freemium patterns

- **14-day, no card** is the norm: PandaDoc, Proposify, Qwilr, Better Proposals, Oneflow, Zoho Sign (Enterprise trial → drops to Free), Youtrust. Dropbox Sign and Tiptap: 30 days. signNow: 7 days.
- **Freemium with hard caps:** PandaDoc 5 docs/mo; Zoho Sign 5 envelopes/mo; Dropbox Sign 3 requests/mo; Youtrust 2 requests/mo; Oneflow says a freemium exists. Better Proposals explicitly has no free plan.
- **Demo-only / no price:** Juro, Concord, Enterprise tiers everywhere. Seat minimums (Qwilr 5/10, DocuSign IAM 3, Proposify Scale 10) push 1–5 person firms down-tier.
- **Annual discounts** range ~20% (Zoho) to "up to 44–46%" (DocuSign, PandaDoc); Oneflow and Qwilr upper tiers are annual-only.

### 3.5 Positioning hypothesis (judgment, not data)
A two-tier SME offer in EUR/GBP — e.g. an entry seat around €15–20 (proposals/quotes + unlimited SES) and a core seat around €35–45 (CPQ rules/approvals, CRM + Xero/QuickBooks, track changes, CLM renewals, deal rooms, MCP) — would undercut PandaDoc Business ($49) and Proposify Grow ($65) while delivering features they reserve for Enterprise. Gross-margin check needed against Tiptap Team + Track Changes (~$398/mo baseline) and any per-signature QES/ID pass-through.

---

## 4. Unverified / gaps
- Zoho Sign prices: vendor page did not render numbers; all Zoho prices are secondary-sourced (multiple consistent Oct–Dec 2026 sources).
- DocuSign IE monthly prices and API inclusion per plan; DocuSign CLM pricing; IAM EUR pricing (not shown).
- Dropbox Sign monthly prices ($20/$30) and free-plan limit (3/mo) from G2/Capterra only.
- Proposify: Grow monthly price; which send limits apply to current Build/Grow/Scale plans.
- Qwilr, Better Proposals: SSO availability not stated on pricing pages.
- Oneflow: per-extra-user price on Business; freemium limits.
- Concord "$499/month" is Capterra-only.
- Tiptap annual prices; whether Wigmore can self-host collaboration on the open-source stack to avoid Cloud doc fees (not researched here).
- Review-theme sources include competitor-authored blogs (Nusii, Zigaflow, QuoteCrest, signwith.co, Oneflow on Juro); treat their framing as biased, quotes as indicative.
