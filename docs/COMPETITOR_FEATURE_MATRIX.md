# Wigmore Doc: Competitor Feature Matrix

**Research date:** 2026-12-03
**Method:** Public, official vendor pages (pricing, product, feature, security/trust and API pages) fetched on 2026-12-03 with an HTTP fetcher (static HTML to text, no JavaScript rendering). No logged-in product trials, no sales calls, no third-party review sites. Every cell and bullet below comes from a page in the Sources list.
**Caveats:**
- Pricing changes often and can differ by region or currency. Some prices were served in EUR because the fetch was geolocated to Ireland (DocuSign, Jotform). Where a page has a monthly/annual toggle, the billing basis is given only when the page text states it.
- "Not verified" means the capability was not stated on any page fetched. It does **not** mean the vendor lacks it. "No" is used only where a fetched page says so (e.g. "does not support", or a stated single hosting region).
- Compliance cells repeat what the vendor claims. Nothing here was independently audited.
- DocuSign eSignature and DocuSign CLM share one column. Conga CPQ covers Conga's CPQ pages plus Conga's company-wide Trust Center. Conga Sign, Composer and CLM product pages were not fetched.

---

## 1. Capability matrix

Legend: **Yes** = stated on a fetched page · **Partial** = limited, add-on, higher tier only, or adjacent capability · **No** = a fetched page states absence or a constraint · **Not verified** = not found on the fetched pages.

| Capability | PandaDoc | DocuSign (eSignature + CLM) | Proposify | Qwilr | Better Proposals | Jotform Sign | DocSend | Conga CPQ | Salesforce Revenue Cloud (CPQ) |
|---|---|---|---|---|---|---|---|---|---|
| Editor / templates | Yes: drag-and-drop rich-media editor; 5 templates on Free/Starter, unlimited on Business+ | Yes: reusable templates (all plans), shared templates (Standard+); CLM dynamic templates | Yes: drag-and-drop editor (text, images, video, tables) | Yes: drag-and-drop page editor, template library | Yes: full editor on all plans, unlimited templates, Word import | Yes: drag-and-drop e-sign builder, 1,000+ templates, PDF to e-sign doc | Partial: upload/share files; signable docs created "directly from DocSend". No authoring editor described | Partial: proposal generation from configured quotes (Composer is a separate product) | Partial: "Advanced Doc Gen" in edition table; CLM contract templates |
| Content library | Yes: Business+ ("custom branding and content library") | Partial: CLM clause library of pre-approved language | Yes: reusable sections, snippets, images | Yes: "saved blocks library" | Yes: unlimited content library on all plans | Not verified | Partial: file "content library with folders & sub-folders" (files, not content blocks) | Not verified | Partial: CLM clause libraries |
| E-signature types (SES / AES / QES) | Partial: e-sign + "Qualified Electronic Signature (QES)" (annual plans only); eIDAS listed; AES not stated | Yes: SES on all plans; AES via sales/Enhanced; QES add-on from €10/recipient | Partial: built-in e-sign, claims UETA/ESIGN/eIDAS; level not stated (SES-type), no AES/QES stated | Partial: claims E-SIGN/UETA/eIDAS "Electronic Signatures"; no AES/QES stated | Partial: "compliant with EU and US e-signature legislation"; level not stated | Partial: legally binding e-sign (UETA/ESIGN) with digital certificate; page explains AdES/QES but does not offer them | Partial: E-Sign/UETA-compliant signing only | Not verified (Conga Sign not fetched) | Partial: "e-signature integration" in contract flow; no native signing stated |
| Sequential / parallel signing | Partial: "Signing order" feature; parallel not stated | Yes: signing workflow (all plans); conditional routing, signing groups, delayed routing (Enhanced) | Not verified | Partial: multiple signers on one page; order not stated | Yes: multiple signers + configurable signing order | Partial: signer roles, delegation, approval flows; explicit order not stated | Partial: up to 10 signers per document; order not stated | Not verified | Not verified |
| Signer authentication / ID verification | Yes: passcode, SMS verification, KBA + ID verification, recipient verification (tier-dependent) | Yes: email access codes (all); SMS/phone and KBA (sales); ID verification from €2.35/attempt | Partial: records IP and timestamp; no signer ID verification stated | Partial: "identity verification" (Growth+) = viewer identifies via email/sign-up; passwords, domain restriction | Partial: password-protected documents, unique links; no IDV stated | Partial: signer email validation; no IDV stated | Partial: email authentication for visitors, allow/block lists (Advanced+) | Not verified | Not verified |
| Audit trail / certificate | Yes: audit trail + signature certificate | Yes: real-time audit trail; certificate of completion (all plans) | Yes: IP, date/time, document locked after signing | Yes: audit trail emailed to all parties (IP, timestamps, backups) | Not verified (unique tamper-proof links stated; audit trail not on fetched pages) | Yes: audit trail + digital certificate per signed doc | Yes: "audit trails for eSignatures" (all plans) | Partial: audit logs referenced for AiMe/admin controls | Not verified |
| CPQ / pricing tables | Yes: pricing tables + product catalog (Business); CPQ on Enterprise (add-on/credits) | Partial: "value calculator", envelope custom fields; no CPQ | Partial: interactive quoting (optional items, quantities), product catalog; approval by discount | Partial: quote block, tiered plans, ROI calculator; "Smart Proposal Engine" rules (Scale) | Partial: interactive pricing tables with auto totals, multi-currency | Not verified | Not verified | Yes: rules-based configuration, bundles, range/cumulative pricing, promotions, rebates, price waterfall transparency | Yes: attribute-based catalog, Constraint Builder configurator, pricing engine |
| Quotes | Yes: "custom quotes and sales agreements" | Not verified | Yes: quotes use case + interactive quoting | Yes: interactive quotes | Yes: quote templates | Not verified | Not verified | Yes | Yes: Agentforce-assisted quoting |
| Payments collection | Yes: collect payments (Stripe, Square, PayPal, etc. integrations) | Yes: payments during signing (Business Pro+; Stripe/PayPal/Braintree) | Partial: payments processed via Stripe (security page); not itemised on pricing | Yes: QwilrPay (partial, full or recurring); 0.09% fee on Starter, 0% on Growth/Scale | Yes: Stripe, GoCardless, PayPal on all plans | Partial: payment submissions via Jotform forms (plan limits) | Not verified | Partial: single billing (Conga Billing is a separate product) | Partial: invoice management/billing (Revenue Cloud Billing); payment collection not stated |
| CLM / repository / renewals | Partial: contract repository, auto-expirations, AI renewal alerts (optional) | Yes: CLM with AI repository, obligations, renewal workflows and alerts | Not verified (contracts use-case page not fetched) | Not verified | Partial: document expiry dates only | Partial: Sign Inbox and storage; no CLM | Partial: storage plus data rooms; no CLM | Partial: subscription renewals/co-termination in CPQ; CLM is a separate product | Yes: CLM on CRM (purchasable on Growth, included in Advanced), clause library, obligations |
| Deal / sales rooms | Yes: "Deal rooms" on Business+ (room limits vary by tier) | Partial: Workspaces API (beta) "collaborative hub" | Not verified | Not verified (digital sales room use case linked, not fetched) | Not verified | Not verified | Yes: data rooms ("Spaces") with permissions, NDAs, audit logs | Not verified | Not verified |
| Forms | Yes: web forms (usage credits) | Yes: Web Forms, PowerForms (Business Pro+) | Yes: client input forms in documents | Not verified | Yes: post-signature onboarding forms (Premium+) | Yes: core Jotform form platform | Partial: file requests, NDA gating | Partial: dynamic questionnaire in configuration | Not verified |
| Workflow automation / approvals | Yes: approval workflows (Business); workflow automation (Enterprise, credits) | Yes: Workflow Builder (IAM); CLM drag-and-drop workflows, 100+ steps | Yes: approvals by price total/discount %; Zapier-style workflow builder | Partial: "Automations" (Growth+); approvals not itemised | Yes: manager approvals, content locking (Enterprise) | Yes: approval flows, reminders, delegation | Not verified | Yes: approval management for pricing, discounts, terms | Yes: Advanced Approvals; Dynamic Revenue Orchestration (purchasable) |
| Analytics / engagement tracking | Yes: real-time tracking, recipient analytics, automated reports | Partial: reporting, team reports (no engagement analytics stated) | Yes: per-section time, account metrics, custom reporting (Scale) | Yes: page analytics, identity analytics; retention 60/120 days/unlimited by tier | Yes: opens, reads, forwards, time per section; company/team/user reports | Partial: Jotform Tables + Report Builder on signer data | Yes: page-level, video, account-level rollups, due-diligence tracking | Partial: analytics/reporting (FAQ) | Partial: pricing, subscription, order and billing analytics (not buyer engagement) |
| AI features | Yes: AI Assistant, AI document digest, AI data extraction, AI renewal alerts; MCP for ChatGPT/Claude (beta) | Yes: Iris AI, AI-assisted review, 100+ pre-trained extraction models, Agents; MCP server (open beta) | Yes: AI writing widget; MCP server for Claude | Yes: AI Prefill (Scale); MCP (draws on automation credits) | Partial: MCP server (Premium+) | Yes: ChatGPT/Claude Sign apps; AI field detection | Not verified | Yes: AiMe (agents, recommendations, data mapping; Azure OpenAI) | Yes: Agentforce quoting, AI clause generation/redlining |
| CRM integrations | Yes: CRM integrations (Business+); Salesforce is a paid add-on | Partial: Salesforce/Dynamics/NetSuite on Enhanced (sales); 1,000+ integrations | Yes: CRMs; Salesforce managed package $9/user/mo add-on (Scale) | Yes: HubSpot, Zoho, Pipedrive (Starter); Dynamics (Growth); Salesforce (Scale) | Yes: CRM search (Premium+); HubSpot/Salesforce Advanced | Partial: "CRMs" via integrations | Partial: Salesforce add-on | Yes: CRM integrations incl. Salesforce | Yes: native Salesforce CRM (requires Sales/Service Cloud licence) |
| API / webhooks | Yes: REST API (usage credits; API pauses when credits run out), webhooks, SDKs, sandbox | Yes: eSignature REST API (400+ endpoints), webhooks, extension apps; Developer account on Standard+ | Yes: API (Grow+); public API docs | Yes: API on all plans (per-doc costs $1.50–$2.50) | Yes: API + Zapier (Premium+) | Partial: "API and Developers" linked; API not described on fetched pages | Not verified | Partial: developer hub linked; customer quote cites "over 500 APIs" | Not verified (platform described as usable "on any surface") |
| SSO / SCIM | Partial: SSO (Enterprise); SCIM not stated | Partial: SSO (Enhanced, sales); SCIM not stated | Partial: SSO (Okta, Azure, Salesforce) on Scale; SCIM not stated | Partial: OAuth SSO all plans; SAML on Scale; **SCIM: No** (stated) | Not verified (2FA stated) | Partial: SSO on Enterprise; SCIM not stated | Partial: SSO (Okta, OneLogin, Azure) add-on on Advanced+; SCIM not stated | Partial: SAML 2.0 / OAuth 2.0 SSO, MFA, RBAC; SCIM not stated | Not verified |
| Data residency / EU hosting | Yes: US or EU, isolated instances (support, analytics and some integrations still go to the US) | Partial: "Data residency" on Enhanced (contact sales) | **No**: all customer data stored in Northern Virginia, USA | **No**: data stored and processed in Sydney, Australia | Partial: AWS London (UK, not EU) | Yes: Enterprise local data residency (19 data centres in 15 countries) | Not verified | Yes: US, EU, APAC regions with residency options | Not verified |
| Compliance claims (as stated by vendor) | SOC 2 Type II, GDPR, eIDAS, ESIGN, HIPAA (optional), PCI DSS L1 cloud | ISO 27001, SOC 2 Type II, WCAG 2.0 AA, eIDAS, GDPR; HIPAA BAA, FedRAMP Moderate, DoD IL4, 21 CFR Part 11 (sales) | SOC 2 Type 2, GDPR (DPA), PCI-DSS via Stripe, UETA/ESIGN/eIDAS | SOC 2 Type 2, PCI-DSS via Stripe, GDPR (DPA), E-SIGN/UETA/eIDAS; no AI training on customer data | GDPR; AWS ISO 27001/SOC 2 (infra); AES-256; CREST pen tests | SOC 2, HIPAA (Gold+), GDPR, CCPA, UETA/ESIGN | SOC, CCPA, GDPR, PCI DSS logos; Trust Center | SOC 2 Type II, ISO 27001, ISO 27701, GDPR, CCPA, PCI DSS, HIPAA Security, EU-US DPF, NIST AI RMF alignment | Not verified on fetched pages |

---

## 2. Vendor notes

### PandaDoc
- Plans (USD, per seat per month): **Free $0** (5 documents/month); **Starter $19 billed annually / $35 monthly**; **Business $49 billed annually / $65 monthly**; **Enterprise** quoted per seat or per document. 14-day trial. Source: https://www.pandadoc.com/pricing/
- Documents created through API, Zapier, Forms or bulk send use **Usage Credits**. On Starter/Business, API document creation **pauses** when credits run out (no pay-as-you-go for API); other automations bill overage of up to $5/document. Source: https://www.pandadoc.com/pricing/
- Business adds quotes, CRM integrations, content library, deal rooms, approval workflows, web forms and bulk send. Enterprise adds CPQ, workflow automation, smart content, SSO and notary. Source: https://www.pandadoc.com/pricing/
- Security tier: QES (annual plans), passcode/SMS verification, KBA + ID verification, HIPAA (optional), "Data residency in US or EU". Source: https://www.pandadoc.com/pricing/
- EU and US are **separate, isolated installations**; data cannot be moved between them. Support communications, product analytics, sales interactions and some 3rd-party integrations are still stored in or transferred to the US. Source: https://www.pandadoc.com/eu-server-information/
- "AI assistants via MCP (ChatGPT, Claude)" on all plans, in beta. Source: https://www.pandadoc.com/pricing/
- API: generation, embedded editing/signing, webhooks, OpenAPI spec, Postman collection, SDKs, free sandbox. Claims SOC 2, E-SIGN, UETA, HIPAA. Source: https://www.pandadoc.com/api/

### DocuSign (eSignature + CLM)
- eSignature (Ireland page, EUR, annual billing): **Personal €9/month (€108/year)**, 5 envelopes/month; **Standard €23/user/month (€276/year)**; **Business Pro €38/user/month (€456/year)**. Standard and Business Pro include 100 envelopes/user/year on annual plans, 10/user/month on monthly. **Enhanced** plans via sales. Source: https://ecom.docusign.com/plans-and-pricing/esignature
- eIDAS by tier: SES on Personal/Standard/Business Pro; AES, SES and QES on Enhanced. **QES add-on from €10/recipient.** ID verification from €2.35/attempt. SMS/WhatsApp delivery from €0.35/delivery. Source: https://ecom.docusign.com/plans-and-pricing/esignature
- Business Pro adds payments, PowerForms, bulk send, web forms, signatory attachments and locked templates. SSO, data residency, HIPAA BAA, FedRAMP Moderate/DoD IL4, 21 CFR Part 11, conditional routing and Salesforce Gen are "contact sales" items. Source: https://ecom.docusign.com/plans-and-pricing/esignature
- CLM: dynamic templates, clause library, AI-assisted review/negotiation, 100+ pre-trained AI extraction models, drag-and-drop workflows (100+ steps), AI repository, renewal alerts with named owners. Connectors for Salesforce, SAP Ariba, Coupa. No CLM price published. Source: https://www.docusign.com/products/clm
- APIs: eSignature REST API (400+ endpoints), Workflow Builder, Agreement Manager, Web Forms, Workspaces (beta) and Connected Fields APIs; webhooks; embedded signing; **MCP server in open beta**. Source: https://www.docusign.com/products/apis

### Proposify
- Plans (USD): **Build $39/user/month billed annually ($49 monthly; $468/user/year)**; **Grow $65/user/month, billed annually ($780/user/year)**; **Scale $107/user/month equivalent: $12,800/year platform fee incl. 10 users, extra users $780/year**. Source: https://www.proposify.com/pricing
- Monthly send limits with overage fees are listed (10/30/75/custom at $0.50/$0.30/$0.75 per send). That table uses older plan names (Basic/Team/Business/Enterprise), so it is **inconsistent with the current Build/Grow/Scale tiers** and the mapping is unclear. Source: https://www.proposify.com/pricing
- Build: unlimited documents and signatures, content library, "AI + MCP server", product catalog, integrations. Grow: roles, approval workflows (by price total, discount %, line-item discount %), custom fields, API. Scale: SSO, Salesforce/Aspire premium integrations ($9/user/month add-on), multiple workspaces. Source: https://www.proposify.com/pricing
- One-off services: custom template design $1,500; Launch kit $2,000. Source: https://www.proposify.com/pricing
- Hosting: **all customer data stored in Northern Virginia, USA**; shared datastore with application-level tenant isolation; SOC 2 Type 2; GDPR with DPA; e-sign meets UETA/ESIGN/eIDAS by recording IP and timestamp and locking signed documents. Source: https://www.proposify.com/platform/security

### Qwilr
- Plans (USD; AUD for AU/NZ): **Starter $35/user/month billed annually ($49 monthly)**; **Growth $55/user/month, annual only, minimum 5 users**; **Scale $75/user/month, annual only, minimum 10 users**. Source: https://qwilr.com/pricing/
- Document-automation credits: 40/200/600 free documents by tier; pay-as-you-go $2.50/document; bundles down to $1.50/document (5,000-doc bundle on Scale). MCP page creation draws on these credits. Source: https://qwilr.com/pricing/
- QwilrPay application fee: 0.09% per transaction on Starter, 0% on Growth/Scale (plus Stripe fees). Source: https://qwilr.com/pricing/
- Scale adds Salesforce integration, conditional content, Smart Proposal Engine and AI Prefill. Growth adds Microsoft Dynamics, automations and identity verification. Source: https://qwilr.com/pricing/
- E-sign: multiple signers per page, sign/initial specific clauses, audit trail emailed to all parties. Qwilr says its e-sign complies with Australian law and aligns with E-SIGN/UETA. Source: https://qwilr.com/product/esign/
- Trust: SOC 2 Type 2; **customer data stored and processed in Sydney, Australia**; OAuth SSO on all plans, SAML on Scale; **"SAML does not support SCIM provisioning at this time"**; customer content not used for AI training. Source: https://qwilr.com/trust-and-security/

### Better Proposals
- Plans (USD per user per month): **Starter $13 annual / $19 monthly** (1 user, 10 sends/month); **Premium $21 annual / $29 monthly** (50 sends/month); **Enterprise $42 annual / $49 monthly** (unlimited sends). No free plan; 14-day trial; no custom plans. Source: https://betterproposals.io/pricing
- All plans: e-signatures, interactive pricing tables, payments (Stripe, GoCardless, PayPal), content library, analytics, signing order, multiple signers, accept-without-signing. Source: https://betterproposals.io/pricing
- Premium adds CRM integrations, custom domain, API, Zapier and MCP server, onboarding flows/forms. Enterprise adds content locking, manager approvals, simultaneous editing and advanced permissions. Source: https://betterproposals.io/pricing
- Add-ons: Nudge follow-ups $10/user/month; custom template design from $1,495. Source: https://betterproposals.io/pricing
- Hosting: **AWS London**, AES-256 at rest and in transit, hourly backups, CREST-approved penetration testing, GDPR. Sources: https://betterproposals.io/pricing, https://betterproposals.io/security

### Jotform Sign
- Plans (EUR, per account; served via Ireland geolocation): **Starter free** (10 signed docs/month); **Bronze €39/month or €34/month billed annually** (100 signed docs); **Silver €49 or €39 annual** (250); **Gold €129 or €99 annual** (1,000; HIPAA features available); **Enterprise custom** (unlimited, SSO, SLA, data residency). All paid tiers are listed as "1 User". Source: https://www.jotform.com/products/sign/pricing/
- Features: drag-and-drop e-sign builder, 1,000+ templates, sharing by link/email/embed, approval flows, reminders, signer delegation. Source: https://www.jotform.com/products/sign/features/
- Advanced e-sign: Sign Inbox, AI-assisted automatic field detection, delegation, multi-document apps, signer email validation. Source: https://www.jotform.com/products/sign/features/advanced-esign-features/
- Security claims: SOC 2, HIPAA, GDPR, CCPA, 256-bit SSL, audit trail, a digital certificate per signed document. Source: https://www.jotform.com/products/sign/features/advanced-security/
- Jotform Sign apps for ChatGPT and Claude: they build the document, place fields, send and track. The product page explains SES/AdES/QES but claims only UETA/ESIGN compliance. Source: https://www.jotform.com/products/sign/
- Enterprise local data residency: "19 data centers (located in 15 different countries)". Source: https://www.jotform.com/enterprise/local-data-residency/

### DocSend (Dropbox)
- Plans (USD; page has a monthly/yearly toggle, "save up to 40%" yearly; the fetched text does not say which basis the figures are): **Personal $10/user/month**; **Standard $45/user/month**; **Advanced $150/month (3 users)**; **Advanced Data Rooms $180/month (3 users)**. 14-day trial. Source: https://www.docsend.com/pricing/
- eSignature: 4 requests/month on Personal, unlimited on Standard+; audit trails on all plans. Source: https://www.docsend.com/pricing/
- Signing: E-Sign/UETA compliant, up to 10 signers per document, one-click signing, audit trail export. Source: https://www.docsend.com/features/esignature/
- Data rooms ("Spaces"): unlimited rooms; group permissions, audit logs, due-diligence tracking, auto-indexing (Advanced Data Rooms). Source: https://www.docsend.com/pricing/
- Security: email authentication, dynamic watermarking, NDA gating, screenshot protection (Advanced+). Salesforce and SSO (Okta/OneLogin/Azure) are paid add-ons. Source: https://www.docsend.com/pricing/
- No CPQ, quoting, payments, API or data-residency information on the fetched pages (Not verified).

### Conga CPQ (Advantage CPQ)
- **No published pricing**; "Request Pricing" only. Source: https://conga.com/products/conga-cpq
- Rules-based configuration for goods, services, subscriptions and usage in one catalog; real-time validation; guided selling; subscription lifecycle (co-terminate, swap, renew). Source: https://conga.com/products/conga-cpq
- Pricing: discrete/range/cumulative pricing, one-time and recurring charges, contracted pricing, promotions, rebates, discount approvals. Source: https://conga.com/products/conga-cpq
- Features page: dynamic questionnaires, product rules, proposal generation, quote collaboration, price transparency, approval management, renewal automation, single billing. Source: https://conga.com/products/conga-cpq/features
- Two products: Advantage CPQ (enterprise) and Smart CPQ (streamlined). Source: https://conga.com/products/conga-cpq
- Trust: SOC 2 Type II, ISO 27001/27701, GDPR, CCPA, PCI DSS, HIPAA Security, EU-US DPF; runs on Salesforce, AWS and Azure across US/EU/APAC with residency options; per-tenant encryption keys; AiMe uses Azure OpenAI and is aligned to NIST AI RMF. Source: https://conga.com/trust-compliance-center

### Salesforce Revenue Cloud (CPQ)
- Editions (per user per month, billed annually, annual contract required): **Revenue Cloud Growth $150 USD / €150 / £120**; **Revenue Cloud Advanced $200 USD / €200 / £160**. Paid add-on; requires a Sales Cloud, Service Cloud or CRM licence; no free trial. Source: https://www.salesforce.com/sales/revenue-lifecycle-management/pricing/
- Growth: product catalog and price management, configurator, price and quote, order management, subscriptions, Advanced Approvals, Advanced Doc Gen, usage selling. CLM is purchasable on Growth and included in Advanced. Source: https://www.salesforce.com/sales/revenue-lifecycle-management/pricing/
- Agentforce quoting; attribute-based catalog integrating with PIM/PLM/ERP; Constraint Builder configurator (point-and-click or code). Source: https://www.salesforce.com/sales/revenue-lifecycle-management/
- CLM on CRM: clause libraries, AI clause generation and redlining, approval workflows, "e-signature integration", obligation management. Source: https://www.salesforce.com/sales/revenue-lifecycle-management/
- Analytics: pricing/margin, MRR/ARR, order and billing analytics. Source: https://www.salesforce.com/sales/revenue-lifecycle-management/

---

## 3. Sources (all accessed 2026-12-03)

Fetched successfully (26):
1. https://www.pandadoc.com/pricing/
2. https://www.pandadoc.com/eu-server-information/
3. https://www.pandadoc.com/api/
4. https://ecom.docusign.com/plans-and-pricing/esignature (served en-IE/EUR content)
5. https://www.docusign.com/products/clm
6. https://www.docusign.com/products/apis
7. https://www.proposify.com/pricing
8. https://www.proposify.com/platform/security
9. https://qwilr.com/pricing/
10. https://qwilr.com/trust-and-security/
11. https://qwilr.com/product/esign/
12. https://betterproposals.io/pricing
13. https://betterproposals.io/security
14. https://www.jotform.com/products/sign/
15. https://www.jotform.com/products/sign/pricing/
16. https://www.jotform.com/products/sign/features/
17. https://www.jotform.com/products/sign/features/advanced-esign-features/
18. https://www.jotform.com/products/sign/features/advanced-security/
19. https://www.jotform.com/enterprise/local-data-residency/
20. https://www.docsend.com/pricing/
21. https://www.docsend.com/features/esignature/
22. https://conga.com/products/conga-cpq
23. https://conga.com/products/conga-cpq/features
24. https://conga.com/trust-compliance-center
25. https://www.salesforce.com/sales/revenue-lifecycle-management/pricing/
26. https://www.salesforce.com/sales/revenue-lifecycle-management/

Failed fetches: none. Gaps are pages that were not fetched (e.g. Conga Sign, DocSend API/trust, Salesforce security, Proposify contracts, Qwilr digital sales rooms). Those cells are marked Not verified.

---

## 4. Implications for Wigmore Doc

1. **Deterministic CPQ is the open middle ground.** The proposal tools (PandaDoc, Proposify, Qwilr, Better Proposals) sell "interactive pricing tables" and catalogs. Rules-based configuration and price waterfalls live only in Conga and Salesforce, which are enterprise, Salesforce-centric, sales-led and from $150/user/month. A CPQ engine with reproducible results (same inputs, same price, explainable line by line, versioned rules) inside a document tool would be a clear differentiator. Price transparency is already a Conga selling point, so it is table stakes upmarket.
2. **Parity floor for the proposal segment:** drag-and-drop editor, content library, interactive pricing tables, payments (Stripe at minimum), engagement analytics, multi-signer with signing order, approval rules on discount %/deal size, HubSpot + Salesforce, and an MCP server. Proposify, Qwilr, Better Proposals, PandaDoc and Jotform all market MCP/AI-assistant access already, so MCP is now parity, not differentiation.
3. **Evidence-bound signing is a real gap below DocuSign.** Proposal tools describe audit trails as IP + timestamp + email (Proposify, Qwilr), with no AES/QES and no ID verification (Qwilr's "identity verification" is viewer sign-in). An evidence package (hash-chained event log, sealed PDF with long-term validation, signer-auth method recorded per signature, exportable verification report) would let Wigmore beat that tier without DocuSign's per-envelope pricing.
4. **AES/QES are the EU enterprise gate, and incumbents charge per use.** DocuSign charges QES from €10/recipient and puts AES behind "contact sales"; PandaDoc limits QES to annual plans. A built-in QTSP integration with clear per-signature pricing (or included quotas) and AES on mid-tier plans could win EU legal/finance buyers.
5. **EU-first data control is a clear differentiator.** Proposify (Virginia) and Qwilr (Sydney) state single non-EU regions. Better Proposals is UK (London). PandaDoc offers EU but sends support, analytics and some integration data to the US. DocuSign residency is Enhanced/sales only. "All customer data, AI processing, support tooling and backups in the EU", with a published sub-processor map, would be hard for the proposal tier to match quickly.
6. **Agent API with guardrails, not just MCP.** Competitors' MCP offerings are beta (PandaDoc, DocuSign) or meter document creation against credits (Qwilr). Wigmore can stand out with an agent-safe API: scoped, idempotent tools; dry-run/preview of price and document diffs; human-approval checkpoints before send/sign; per-agent audit identity; deterministic CPQ calls agents can verify.
7. **Pricing-model attack surface.** Usage credits (PandaDoc API pauses when exhausted), per-doc fees (Qwilr $1.50–$2.50), send caps (Better Proposals, the Proposify table), envelope caps (DocuSign 100/user/year) and seat minimums (Qwilr 5/10, Proposify $12,800 platform fee) all add friction. Predictable pricing with generous API/automation allowances suits programmatic and agent-driven use.
8. **SCIM and SSO tiering.** No fetched page confirms SCIM for any vendor, and Qwilr explicitly says no. SSO is mostly top tier or add-on. Offering SAML + SCIM on a mid tier is a cheap enterprise-readiness win.
9. **CLM-lite as an adjacent wedge.** Proposal tools stop at expiry dates and simple repositories. DocuSign CLM and Salesforce CLM are heavyweight. A repository with extracted key dates, renewal owners and alerts tied to the originating quote (price-to-contract lineage) fills the space between them.
10. **Verify before positioning.** Several matrix cells are Not verified (DocSend API, Conga Sign, Salesforce security/residency, Proposify CLM, Qwilr DSR). Fetch those pages, or check them in trials, before any claim reaches sales collateral.
