# Owner actions before commercial launch

Things only the owner (Huhbyte AI) can do, because they need accounts, money, contracts or a real host. Each line says where the detailed steps are.

| # | Action | Why | Steps |
|---|---|---|---|
| 1 | Run the Docker Compose stack on the production host and pass `scripts/validate-compose.sh` | Compose has not run outside the build sandbox | `docs/DEPLOYMENT.md` |
| 2 | Create sandbox apps and verify each integration you will advertise (HubSpot, Salesforce, Pipedrive, Zoho, Xero, QuickBooks, Google Drive, OneDrive/SharePoint, Dropbox, Slack, Teams, BambooHR) | All are contract-tested against mocks only (`live_verified: false`) | `docs/INTEGRATIONS_SETUP.md` |
| 3 | Add live Stripe keys and run a test payment; add Twilio for SMS OTP; Stripe Identity for ID checks | Adapters tested with capture transports only | `docs/INTEGRATIONS_SETUP.md` |
| 4 | Choose an email provider (SMTP, Postmark or SendGrid), set SPF/DKIM/DMARC, send test mail | Only SMTP via Mailpit verified | `docs/DEPLOYMENT.md` |
| 5 | Configure your identity provider for SSO (Entra ID, Okta or Google) and test one login | SSO tested against a local IdP fixture | `docs/SSO_SETUP.md` |
| 6 | Pick and deploy the production AI model; run `scripts/verify-ai.sh` against it | Tested only with a 0.5B model that rejects many answers | `docs/AI_VERIFICATION.md` |
| 7 | Commission an independent penetration test | None done | `docs/SECURITY_REPORT.md` |
| 8 | Legal review of terms, privacy policy, DPA, e-signature consent text and sample templates for Ireland/UK/EU | None done | — |
| 9 | Sign a QTSP partner if you want AES/QES | QES is refused without one | `docs/KNOWN_LIMITATIONS.md` |
| 10 | Schedule encrypted backups and re-run `scripts/dr-drill.sh` on the production host | DR verified in the sandbox only | `evidence/27-backup-dr/DR_DRILL.md` |
| 11 | Set real cost inputs in the owner panel and confirm gross margin at the chosen prices | Unit economics use estimates | `docs/PLATFORM_ECONOMICS.md`, `docs/MARKET_READINESS_AND_GTM.md` |
| 12 | Rotate every secret in `.env` (JWT, COLLAB_SECRET, backup passphrase, provider keys) | Sandbox values are for development | `docs/DEPLOYMENT.md` |
