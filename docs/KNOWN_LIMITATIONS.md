# Known limitations (updated 2026-12-06)

Listed so nobody mistakes this build for more than it is. Each item says what is missing and what would close it.

## Not built
| Area | Gap |
|---|---|
| Editor | Suggest edits / track changes (not available in MIT Tiptap; needs a custom extension). Inline comments are not anchored to live text ranges. |
| Signing | Drag-and-drop field placement on **uploaded PDFs** (fields are placed in the block editor). In-person signing. SMS OTP, KBA and ID verification (need providers). |
| Connectors | Salesforce, Pipedrive, Zoho, Google Drive, OneDrive/SharePoint, Dropbox, PayPal, Microsoft Teams, accounting and HR systems. |
| Auth | SSO / SAML. Workspace switcher UI. |
| Payments | Subscription billing collection (plans/usage are metered, nobody is charged). |
| Ops | Encrypted backup/restore job was lost in the 2026-12-03 environment reset and not rebuilt. KMS/secret-manager integration. |
| Other | Remote online notarisation, bulk PDF download, AI search. |

## Built, not verified against the real service
| Item | Why | What verifies it |
|---|---|---|
| HubSpot, Stripe, Postmark, SendGrid, Slack | no provider accounts were available | owner credentials, see INTEGRATIONS_SETUP.md |
| Hosted AI models (OpenAI-compatible / Anthropic) | no API key | an AI key; the deterministic local provider is tested |
| Docker Compose stack | Docker layers cannot be unpacked in the build sandbox | `docker compose up` + `scripts/validate-compose.sh` on a real host |
| S3/MinIO storage, ClamAV | not run live here (S3 signing verified against AWS's published vector; ClamAV protocol against a fake clamd) | `scripts/validate-compose.sh` |
| PandaDoc live API import | migration centre tested only with fixture exports shaped after PandaDoc's public API | a PandaDoc sandbox key |

The same services were run **natively** and verified: PostgreSQL 17, the official Gotenberg 8 image filesystem (real PDF rendering), Mailpit (real SMTP), the collaboration server, the API and the web app.

## Security and dependencies
- **Next.js 16.0.7 has published advisories (54 reported by `pnpm audit --prod`, 4 critical).** Upgrading failed in the build environment (registry download timeout). This is a **release blocker**.
- `cargo audit` not run (tool unavailable offline); run it in CI.
- No independent penetration test.

## Legal and compliance
- No GDPR, SOC 2, ISO 27001 or eIDAS certification is claimed. Features support GDPR processes (export, erasure, retention, region attribute); a DPIA, RoPA, DPA and legal review are owner actions.
- Signatures are standard electronic signatures (SES). QES is refused until a QTSP is contracted and integrated.
- Legal templates are examples and need qualified review.
- Deal-room download restrictions and watermarks cannot stop screenshots, photographs or copying from the screen.

## Engineering
- The editor view and the PDF share one HTML renderer and print CSS but are not pixel-identical; no automated visual-regression comparison exists.
- Performance figures in PERFORMANCE_REPORT.md come from one small sandbox machine (8 GB RAM, shared CPU); they are not capacity guarantees.
- Firefox and WebKit were not run in this environment (only Chromium is installed).
- Frontend money formatting uses JS numbers for display only; authoritative amounts are decimal strings from the CPQ engine.
