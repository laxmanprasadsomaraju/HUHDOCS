# Platform unit economics — calculation rules

Endpoint: `GET /api/v1/platform/economics` (platform administrators only). UI: Administration → Platform → Unit economics. Period: the current calendar month (UTC).

| Figure | Rule | Class |
|---|---|---|
| Revenue per tenant | Plan list price (`plans.monthly_price_eur`) if the tenant is not suspended, else 0. Discounts, refunds, taxes and payment-provider revenue are not mixed in. | measured (from configuration) |
| MRR | Σ tenant revenue | measured |
| ARR | 12 × MRR | derived |
| Measured infrastructure cost | Σ `usage_records.quantity × unit_cost_eur` this month (PDF renders: €0.0040 Gotenberg / €0.0005 fallback per render; emails: `MAIL_UNIT_COST_EUR`, default €0.0004 per delivered email; other metered events as recorded) | measured events × **estimated** unit prices |
| Measured AI cost | Σ `ai_requests.cost_eur` (tokens reported by the provider × configured price) | measured |
| Allocated fixed cost | `PLATFORM_FIXED_COST_EUR_MONTHLY` × tenant's share of documents created this month; equal split when no tenant created documents | allocated |
| Gross profit | revenue − measured − allocated | derived |
| Gross margin | gross profit ÷ revenue (blank when revenue is 0) | derived |

Unit prices are estimates until reconciled with provider invoices; the UI shows the rules next to the numbers. The allocation and margin maths is unit-tested (`routes/platform.rs`: proportional allocation, equal split, reconciliation of allocated totals to the configured fixed cost).

Also on the owner panel: tenants (users, documents, storage, plan, suspension), AI tokens, email volume, failed background jobs with their last error, job queue status, email delivery status (7 days), integration health, security events (7 days), locked accounts, and per-tenant feature flags (`PUT /platform/tenants/{id}/flags`, audited).
