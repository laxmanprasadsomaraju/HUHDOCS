# Integrations — owner setup and verification

Wigmore Doc ships adapters for 17 providers (`backend/src/connectors.rs`, `backend/src/routes/integrations.rs`).
Every adapter is **contract-tested** against a mock that returns the response shapes from each
provider's public API reference (`scripts/mock-providers/fixtures.mjs`, `backend/tests/integrations.rs`).
That proves Wigmore sends the right requests (host, path, auth header, body, pagination, PKCE) and
handles the documented responses, retries and errors. **It does not prove your account works.**
Each provider shows `live_verified: false` in `GET /api/v1/integrations` until you complete the
owner verification below with your own sandbox/developer account.

## What the framework does (all providers)

| Concern | Implementation |
|---|---|
| OAuth 2.0 | Authorization code + PKCE (S256); single-use `state` (15 min) bound to the organisation and user; verifier encrypted server-side |
| Token storage | AES-256-GCM (key from `CREDENTIALS_KEY`), never returned by the API |
| Refresh | Automatic 60 s before expiry; failed refresh → status `reauth_required` + log entry |
| Revocation | `DELETE /integrations/{p}` calls the provider's revoke endpoint where one exists, then deletes credentials; outcome is audited |
| Scopes | Minimal per provider (table below); granted scopes stored and shown |
| Retries / rate limits | 429/5xx retried up to 3× honouring `Retry-After` (≤ 30 s); per-organisation limiter (`CONNECTOR_RATE_PER_MIN`, default 120) |
| Logs | Every call: operation, HTTP status, attempts, duration, records → `GET /integrations/{p}/logs` and the UI "Logs" modal |
| Field mapping | `POST /integrations/{p}/mapping` (email, first_name, last_name, phone, title, folder, channel, account_code, item_ref) |
| Inbound webhooks | `POST /api/v1/integration-hooks/{provider}/{connection_id}` — Slack v0 signatures, HubSpot v3 signatures, Dropbox HMAC; 5-minute replay window and event-id de-duplication |
| Tenant isolation | Connections, logs and events are per organisation (tested) |

## Provider table

| Provider | Auth | Scopes requested | Capabilities | Env for your OAuth app |
|---|---|---|---|---|
| HubSpot | OAuth2 | crm.objects.contacts.read/write, oauth | pull contacts (paged), update contact by email, webhooks | `HUBSPOT_CLIENT_ID/SECRET` |
| Salesforce | OAuth2 | api, refresh_token | pull contacts (SOQL + nextRecordsUrl), update contact | `SALESFORCE_CLIENT_ID/SECRET` |
| Pipedrive | OAuth2 | contacts:full | pull persons, update person | `PIPEDRIVE_CLIENT_ID/SECRET` |
| Zoho CRM | OAuth2 | ZohoCRM.modules.contacts.ALL | pull contacts, update contact | `ZOHO_CLIENT_ID/SECRET` |
| Google Drive | OAuth2 | drive.file | upload signed PDF (multipart) | `GOOGLE_CLIENT_ID/SECRET` |
| OneDrive / SharePoint | OAuth2 | Files.ReadWrite / Sites.ReadWrite.All, offline_access | upload signed PDF (Graph) | `MICROSOFT_CLIENT_ID/SECRET` |
| Dropbox | OAuth2 | files.content.write | upload signed PDF, webhooks | `DROPBOX_CLIENT_ID/SECRET` |
| Slack | OAuth2 or incoming webhook | chat:write, channels:read | post messages, events (signed) | `SLACK_CLIENT_ID/SECRET`, `SLACK_SIGNING_SECRET` |
| Microsoft Teams | Workflows/incoming webhook URL | — | adaptive-card notifications | — |
| Zapier / Make | Webhook URL | — | event notifications | — |
| Stripe | Secret key | — | checkout + signed webhooks (Phase 2) | `STRIPE_SECRET_KEY`, `STRIPE_WEBHOOK_SECRET` |
| PayPal | Client credentials | — | orders v2 (idempotent `PayPal-Request-Id`) | entered per organisation |
| QuickBooks Online | OAuth2 | com.intuit.quickbooks.accounting | draft invoice from approved quote | `QUICKBOOKS_CLIENT_ID/SECRET` |
| Xero | OAuth2 | accounting.transactions, accounting.contacts, offline_access | draft invoice (tenant discovered via /connections) | `XERO_CLIENT_ID/SECRET` |
| BambooHR | API key | — | import employees as contacts | entered per organisation (+ subdomain) |
| PandaDoc | API key | — | migration import | entered per organisation |

Redirect URI to register in every OAuth app: `https://<your-domain>/api/v1/integrations/oauth/callback`
(override with `OAUTH_REDIRECT_URI`).

## Owner verification (per provider, ~10 minutes each)

1. Create a developer/sandbox app at the provider (links in the catalogue `setup_docs`), register the redirect URI, request exactly the scopes above.
2. Put the client id/secret in the API environment, restart, and confirm the card no longer says "OAuth app not configured".
3. **Integrations → Connect**, approve the consent screen with a sandbox account.
4. Run the capability: *Import contacts now* (CRMs/HR), *Upload signed PDF* (storage), *Send* (messaging), *Create draft invoice* (accounting).
5. Check the provider shows the record/file/message, and Wigmore's *Logs* show HTTP 2xx.
6. *Disconnect & revoke*; confirm the grant disappears from the provider's "connected apps" page.
7. Record the result in `docs/FEATURE_PARITY_MATRIX.md` (change the provider's note to "live verified on <date>").

`INTEGRATIONS_MOCK_BASE` must never be set in production — the production preflight refuses to start if it is.

## Known limits

* CRM sync imports contacts (≤ 20 pages per run) and pushes contact field updates; deals/opportunities are not synchronised.
* Storage export uploads signed PDFs; it does not watch folders or import files.
* Teams uses incoming webhooks/Workflows (no Graph bot).
