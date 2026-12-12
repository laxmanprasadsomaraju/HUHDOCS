# Known limitations (updated 2026-12-12, Phase 3 final)

Listed so nobody mistakes this build for more than it is. Each item says what is missing and what would close it.

## Not built / partial
| Area | Gap | What would close it |
|---|---|---|
| Editor | True paginated layout (content flowing onto separate page boxes while editing). The editor shows page sheets with page-break guides; the PDF has exact pages. Tiptap's own pagination is a paid Pro extension. | Build a pagination extension or licence Tiptap Pages |
| Editor | Microsoft Word add-in (DOCX import/export works, incl. tracked changes and comments) | Office add-in project |
| Signing | KBA identity questions; QES/AES | KBA provider; a QTSP contract |
| Payments | Subscription billing collection for your own customers (plans/usage are metered, nobody is charged) | Stripe Billing integration |
| Ops | KMS/secret-manager integration; multi-region data residency (region attribute, single region) | Cloud KMS; second region |
| Other | Remote online notarisation | out of scope |
| QA | Automated visual-regression diffing (screenshots are captured as evidence only) | Playwright `toHaveScreenshot` baselines on a fixed dataset |

## Built, not verified against the real service (`live_verified: false`)
| Item | Why | What verifies it |
|---|---|---|
| HubSpot, Salesforce, Pipedrive, Zoho CRM, Google Drive, OneDrive, SharePoint, Dropbox, Slack, Teams, QuickBooks, Xero, BambooHR, Stripe, PayPal, Twilio SMS, Stripe Identity | no provider accounts; each adapter is contract-tested against a mock built from the provider's public API reference | owner sandbox accounts — `docs/INTEGRATIONS_SETUP.md` |
| Postmark, SendGrid | no accounts (SMTP verified with Mailpit) | owner accounts |
| Hosted AI models (OpenAI-compatible / Anthropic) | no API key (a real self-hosted 0.5B model was verified) | an AI key + `scripts/verify-ai.sh` |
| SSO with a real IdP | tested against local OIDC/SAML fixtures | `docs/SSO_SETUP.md` with Entra ID / Okta / Google |
| Docker Compose stack | Docker layers cannot be unpacked in the build sandbox | `docker compose up` + `scripts/validate-compose.sh` on a real host |
| S3/MinIO storage, ClamAV | not run live in the final run | `scripts/validate-compose.sh` |
| PandaDoc live API import | tested with fixture exports | a PandaDoc sandbox key |

The same services were run **natively** and verified: PostgreSQL 17, the official Gotenberg 8 image filesystem (real PDF rendering), Mailpit (real SMTP), the collaboration server, the API, the web app and a self-hosted LLM.

## Security and dependencies
- Dependency scan (osv-scanner, pnpm/npm audit) clean for shipped high/critical issues after upgrades on 2026-12-12; `chrono` is flagged unmaintained (no fix available). Details: `SECURITY_REPORT.md` §10.
- No independent penetration test.

## Legal and compliance
- No GDPR, SOC 2, ISO 27001 or eIDAS certification is claimed. Features support GDPR processes (export, erasure, retention, region attribute); a DPIA, RoPA, DPA and legal review are owner actions.
- Signatures are standard electronic signatures (SES). QES is refused until a QTSP is contracted and integrated.
- Legal templates are examples and need qualified review.
- Deal-room download restrictions and watermarks cannot stop screenshots, photographs or copying from the screen.

## Engineering
- The editor view and the PDF share one HTML renderer and print CSS but are not pixel-identical.
- Performance figures come from one small sandbox machine (2 vCPU, 8 GB RAM shared by every service); they are not capacity guarantees. The expensive-operation benchmark ran on a debug build.
- Frontend money formatting uses JS numbers for display only; authoritative amounts are decimal strings from the CPQ engine.
- AI answer quality depends on the deployed model; the citation verifier rejects ungrounded answers rather than improving them.
