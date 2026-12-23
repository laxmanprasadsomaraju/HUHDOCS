# Branded email campaigns and brand kits

## What it does

- **Brand kits** (`/brand`) hold the following:
  - logo (uploaded PNG/JPEG/GIF up to 1 MB and served from a public route, or an https URL) and logo width
  - primary, accent, text and background colours, with six starting palettes
  - body and heading fonts from an email-safe list
  - button corners and the default email theme
  - postal address, footer text and social links
- The **default kit** also brands the organisation everywhere else: `organizations.brand_color` and logo are kept in sync, so signing pages and PDFs match. All transactional emails (signing requests, reminders, invitations…) show the logo and the address. Extra kits suit sub-brands.
- **Campaigns** (`/campaigns`):
  1. Start blank, from a saved template, or from one of six ready designs: newsletter, product announcement, proposal follow-up, renewal reminder, event invitation and welcome.
  2. Design in a drag-and-drop block builder with nine block types: heading, rich text (Tiptap), button, image, document, two columns, divider, spacer and social links. Edit in a live preview, at desktop or phone width, that uses the real sending renderer.
  3. Personalise with merge tags and fallbacks.
  4. Choose the audience by contact tags (any or all), companies, picked contacts or everyone, with consent rules.
  5. Share documents as personal PDF links and optionally as attachments.
  6. Send tests, then send now or schedule in any time zone, and cancel or stop.
  7. Report on deliveries, opens, clicks, top links, unsubscribes and skipped people, per recipient, with CSV export.
- **Six themes**: Classic, Modern, Minimal, Bold, Newsletter, Elegant. The HTML uses table layout, inline CSS, a hidden preheader and fluid-hybrid columns. These are the patterns of the open-source **Cerberus** email templates (MIT, © Ted Goas), adapted rather than copied, so no inliner is needed and Outlook, Gmail and Apple Mail behave. See `backend/src/emailrender.rs`.

## Compliance and safety

- Marketing consent is required by default. "Everyone matched" needs an explicit lawful-basis confirmation, which is stored on the campaign.
- Unsubscribed, suppressed and erased contacts are always excluded. An unsubscribe can never be lifted by the sender, only by the person opting in again.
- Every campaign email carries:
  - a footer with the postal address (sending is refused without one)
  - an unsubscribe link
  - `List-Unsubscribe` and `List-Unsubscribe-Post: List-Unsubscribe=One-Click` headers (RFC 8058)
- The GET unsubscribe page never unsubscribes, because mail scanners follow links. POST does.
- Click redirects are HMAC-signed per recipient and URL, so they cannot be used as an open redirect. Open and click tracking can each be switched off per campaign.
- Only documents placed in the campaign can be opened through its links.
- Rich text is stored as Tiptap JSON and rendered with an allow-list. Links are limited to http(s)/mailto, images to https, and CSS values are validated. Every text value is escaped.
- Limits:
  - 10,000 recipients per campaign
  - 80 blocks
  - 15 MB of attachments
  - test sends: 5 addresses each, 50 per hour
  - 20 brand kits

## Delivery

Campaign emails go through the same durable outbox and job queue as every other email (SMTP, Postmark or SendGrid). Postmark campaign mail uses its `broadcast` stream. Sending runs as a resumable `campaign_send` job:

1. Snapshot the audience once.
2. Queue up to 100 recipients per batch, then re-enqueue.

The scheduler starts due campaigns every ~30 s.

## Tested

- `backend/tests/email_campaigns.rs`: brand kits, every design × theme, audience/consent/suppression, send, tracking, unsubscribe, report, schedule/cancel, tenant isolation, permissions, transactional branding.
- `backend/src/emailrender.rs` unit tests: escaping, unsafe values, merge tags, contrast.
- `frontend/tests/campaigns.test.ts`: builder model, lint, time zones.
- `frontend/e2e/campaigns.spec.ts`: the full browser flow with real SMTP delivery to Mailpit, checking headers, attachment, tracking, unsubscribe and report.

## Not done / limits

- No live email provider was used. SMTP was tested against Mailpit only. Postmark and SendGrid payloads were written to their documented APIs but not exercised with real accounts.
- Bounces and complaints are not ingested yet (no provider webhook). Add addresses manually to suppressions.
- Opens are estimates: Apple Mail Privacy Protection pre-loads images, and others block them.
- A/B tests, send-time optimisation and automated drip sequences are not built. Campaigns can be scheduled one by one, and workflows can send single emails.
