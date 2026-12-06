# Integration setup guide and owner credentials checklist

**No provider below has been verified against a real account** — none were available in the build environment. Everything that runs without credentials (local email capture via Mailpit, sandbox payments, webhooks, the migration centre with fixtures) was verified.

`https://APP` = your `PUBLIC_APP_URL`; `https://API` = the API origin (`https://APP/api/v1` behind the default Next.js proxy).

## Owner credentials checklist

| # | Provider | What to create | Values (`.env` or Integrations page) | Scopes / permissions | Callback / webhook URL | Sandbox | Adapter status |
|---|---|---|---|---|---|---|---|
| 1 | SMTP relay | Mailbox or relay credentials | `MAIL_TRANSPORT=smtp`, `SMTP_HOST`, `SMTP_PORT` (587), `SMTP_TLS=starttls`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `MAIL_FROM`, `MAIL_MESSAGE_ID_DOMAIN` | send | — | Mailpit | Tested with Mailpit |
| 2 | Postmark | Server + API token | `MAIL_TRANSPORT=postmark`, `MAIL_API_KEY`, `MAIL_FROM` (verified sender) | Server token | — | Postmark test token | Implemented, unverified |
| 3 | SendGrid | API key with Mail Send | `MAIL_TRANSPORT=sendgrid`, `MAIL_API_KEY`, `MAIL_FROM` | `mail.send` | — | SendGrid sandbox mode | Implemented, unverified |
| 4 | Stripe | Restricted key + webhook endpoint | `STRIPE_SECRET_KEY` (`sk_test_…`), `STRIPE_WEBHOOK_SECRET` (`whsec_…`) | Checkout Sessions write, Payment Intents read | `https://API/webhooks/payments/stripe` (`checkout.session.completed`, `payment_intent.payment_failed`) | Stripe **test mode** only until authorised | Implemented, unverified |
| 5 | HubSpot | Private app | token in Integrations → HubSpot | `crm.objects.contacts.read/write`, `crm.objects.companies.read/write`, `crm.objects.deals.read/write` | (public app OAuth: `https://APP/integrations/hubspot/callback`) | HubSpot developer test account | Implemented, unverified |
| 6 | Salesforce | Connected App (OAuth 2.0 + PKCE) | client id/secret | `api`, `refresh_token` | `https://APP/integrations/salesforce/callback` | Developer Edition | Missing |
| 7 | Pipedrive | OAuth app | client id/secret | `deals:full`, `contacts:full` | `https://APP/integrations/pipedrive/callback` | developer sandbox | Missing |
| 8 | Zoho CRM | Server-based app | client id/secret, data centre | `ZohoCRM.modules.ALL` | `https://APP/integrations/zoho/callback` | developer edition | Missing |
| 9 | Google Drive | OAuth client (Web) | client id/secret | `drive.file` | `https://APP/integrations/google_drive/callback` | test Workspace | Missing |
| 10 | OneDrive / SharePoint | Entra ID app registration | tenant id, client id/secret | `Files.ReadWrite`, `Sites.ReadWrite.All`, `offline_access` | `https://APP/integrations/onedrive/callback` | M365 developer tenant | Missing |
| 11 | Dropbox | Scoped app | app key/secret | `files.content.write/read` | `https://APP/integrations/dropbox/callback` | dev app | Missing |
| 12 | PayPal | REST app | client id/secret, webhook id | Checkout | `https://API/webhooks/payments/paypal` | PayPal sandbox | Missing |
| 13 | Slack | Incoming webhook | webhook URL | `incoming-webhook` | — | test workspace | Partial (notifications) |
| 14 | Microsoft Teams | Workflows webhook | webhook URL | — | — | test team | Missing |
| 15 | PandaDoc (migration) | API key | used once in the migration centre; not stored | read | — | PandaDoc sandbox | Migration centre tested with fixtures; live fetch unverified |
| 16 | AI provider (OpenAI-compatible, Anthropic, local) | API key or endpoint | `AI_PROVIDER`, `AI_API_KEY`, `AI_MODEL`, `AI_BASE_URL` | — | — | — | Gateway implemented; real model unverified |
| 17 | SMS (SMS OTP) | e.g. Twilio Verify | SID/token | Verify | — | test credentials | Missing |
| 18 | QES/AES (optional) | Contract with a QTSP | provider-specific | — | — | provider sandbox | Blocked (no provider chosen) |

## Adapter behaviour
* Connection test calls a read-only provider endpoint and logs the result; nothing is written to the customer's system.
* Credentials are stored AES-256-GCM encrypted (`CREDENTIALS_KEY`) and never returned by the API; disconnect deletes them.
* Synchronisation runs as `connector_sync` jobs with retries/backoff; HTTP 429 honours `Retry-After`.

## Safety rules
No paid resources are created, no customer system is modified and no real payment is processed without the owner's explicit authorisation. Sandbox behaviour is always labelled (`provider: "sandbox"`).
