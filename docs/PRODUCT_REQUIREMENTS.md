# Product requirements — Wigmore Doc (working name, Huhbyte AI)

Version 1.0 · 2026-12-03

## Vision
One workspace where a European B2B sales or legal team drafts, prices, negotiates, signs, collects payment for and renews commercial documents — with numbers that are always deterministic, evidence that holds up, and data controls that suit EU customers. Agent-ready from day one (REST + MCP).

## Personas
| Persona | Needs |
|---|---|
| Sales rep | Fast proposals from templates, accurate quotes, know when the buyer opens and signs |
| Sales manager | Approve discounts within policy, pipeline and win-rate reports |
| Legal / contracts | Clause control, locked sections, repository with renewals and obligations |
| Ops / RevOps | Workflows, CRM sync, report exports |
| Buyer / signer | Clear, mobile-friendly review, sign and pay with no account |
| Org admin | Users, roles, MFA, branding, retention, GDPR requests |
| Platform owner (Huhbyte) | Tenants, revenue, AI and processing cost per tenant |
| AI agent (Claude via MCP) | Safe tool access with the same permissions as an API key; destructive actions need confirmation |

## Differentiators (vs. findings in COMPETITOR_FEATURE_MATRIX.md)
1. **Deterministic CPQ** with published rounding/precedence rules and an engine version stamped on every quote.
2. **Evidence-bound signing**: frozen revision hash, signed-PDF hash, tamper-evident audit chain and a public verification endpoint.
3. **EU-first controls**: data-region label, retention policy, per-contact export/erasure, external-AI off by default.
4. **Agent-native**: complete OpenAPI + an MCP server so Claude can draft, price and route documents under human approval gates.
5. **AI never sets prices** and never sends externally without a human.

## Functional requirements
Sections 3–16 of the original brief are the requirement list. Each item's delivery state is tracked in `FEATURE_PARITY_MATRIX.md`; acceptance for each is "an automated test or a browser E2E run demonstrates it".

## Non-functional requirements
| Area | Requirement | Measured |
|---|---|---|
| Tenancy | No cross-tenant read/write through any path | Scenario E tests |
| Integrity | Signed documents immutable; tampering detectable | `/verify`, DB triggers, tests |
| Money | No floating point in authoritative calculations | `rust_decimal`; `no_float_drift` test |
| Performance | Document list p95 < 300 ms at 100k documents/org on a single node | PERFORMANCE_REPORT.md |
| Availability | Stateless API; horizontal scale behind a load balancer; worker separable | Architecture |
| Accessibility | WCAG 2.2 AA target: keyboard nav, focus states, contrast | Partially reviewed (no automated axe audit yet) |
| Privacy | External AI disabled unless env + org opt-in | Tests |

## Out of scope for v1
Native mobile apps, on-prem installer, QES without a QTSP, full Yjs co-editing (scheduled v1.1).
