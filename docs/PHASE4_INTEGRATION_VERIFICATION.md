# Phase 4 — integration verification

Run: 2026-12-15 22:15 GMT · `scripts/verify-integrations.mjs --write` against the sandbox API, which points at the provider **contract mock** (`scripts/mock-providers/`, `INTEGRATIONS_MOCK_BASE`). Evidence: `evidence/phase4/integrations/*.json|md`.

**MOCK_PASS is not live verification.** No provider sandbox account or OAuth app credentials have been supplied, so no integration is LIVE_PASS. Each provider's catalogue entry now carries `provider_mode` (`mock` | `live`) so the app and this script can never present a mock result as live.

| Provider | Status | Checks | Notes |
|---|---|---|---|
| HubSpot, Salesforce, Pipedrive, Zoho CRM | MOCK_PASS | 4/4 each | connection, pull, repeat pull idempotent, push contact |
| Google Drive, OneDrive, Dropbox | MOCK_PASS | 2/2 each | connection, export signed PDF |
| SharePoint | FAIL (configuration) | 1/2 | export refused with "SharePoint needs config.site_id" — correct behaviour; the check needs a site id set on the connection |
| Slack | MOCK_PASS | 2/2 | needs a channel mapping (set in the run) |
| QuickBooks Online, Xero | MOCK_PASS | 3/3 each | connection, draft invoice from engine totals, **repeat push returns the existing invoice** |
| Teams, Stripe (Connect), PayPal, BambooHR, Zapier, Make | BLOCKED_EXTERNAL | — | not connected: need webhook URLs / API keys / client credentials from the owner |

## Defect found and fixed
The first run showed that pushing the same quote to Xero or QuickBooks twice created **two** draft invoices. Fixed with migration `0014_integration_pushes.sql` (one remote record per org, provider, kind and local record; reservation before the provider call, released on failure, stale reservations taken over after 10 minutes). Regression test: `backend/tests/integrations.rs` asserts the second push returns `duplicate:true`, the same remote id, and makes no second provider call. Re-run: both 3/3.

## To reach LIVE_PASS (owner actions)
Create developer/sandbox apps for each provider, put client ids/secrets in the production secret store, connect each in Settings → Integrations against a sandbox account, then run the script with `--write` against that environment. Pipedrive, HubSpot, Xero, QuickBooks, Stripe, Google Drive and email are the priority set.
