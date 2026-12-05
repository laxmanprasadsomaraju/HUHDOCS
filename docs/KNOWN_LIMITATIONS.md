# Known limitations (2026-12-03)

Listed so nobody mistakes this build for more than it is.

## Not built
- **Real-time co-editing** (Yjs/Hocuspocus): no presence, shared cursors or CRDT merge. Concurrent edits are protected by optimistic locking (HTTP 409).
- **Inline track changes**: suggestions exist as comments only.
- **Connectors**: Salesforce, Pipedrive, Zoho, Google Drive, OneDrive, SharePoint, Dropbox, Google Workspace, Microsoft 365, PayPal, Teams are listed as "planned" in the UI and do nothing.
- **S3/R2 object storage adapter**: files are on local disk.
- **Redis queue adapter**: jobs use PostgreSQL.
- **SMTP delivery**: emails are written to an outbox, visible in Settings → Dev mailbox. Nothing is sent.
- **Subscription payment collection**: plans and usage are metered; nobody is charged.
- **Visual workflow canvas**: workflows are edited as an ordered step list with branches.
- **Workspace switcher UI** (organisation switching works).
- **Page-level dwell tracking** in the viewer.

## Built, but not production-verified
- **HubSpot / Stripe**: implemented against their public APIs and tested against a local stub server / built-in sandbox. No live sandbox accounts were available.
- **PandaDoc migration**: parses JSON shaped after PandaDoc's public API docs; never run against a real PandaDoc export.
- **Gotenberg**: client implemented; never run here. The built-in PDF writer (standard fonts only, no custom-font embedding, basic layout) produced every PDF in the evidence folder.
- **AI**: only the local deterministic provider was exercised. External LLM calls (OpenAI/Anthropic) are wired but untested; generation/rewrite/translate need them.
- **Docker Compose / Dockerfiles**: written, not executed (no Docker in the build environment).
- **Anti-virus**: heuristic screen (EICAR, active PDF content), not an AV engine.

## Legal & compliance
- No GDPR, SOC 2, ISO 27001 or eIDAS certification is claimed. Features support GDPR processes (export, erasure, retention, EU region label) but a DPIA, RoPA, DPA templates and legal review are owner actions.
- Signatures are **SES**. The AES-style evidence (OTP, hash binding) is not certified as eIDAS AES. **QES is refused** until a QTSP is contracted and integrated.
- Legal templates are examples and need qualified review.
- Deal-room download restriction and watermarking cannot stop screenshots, photographs or copying from the screen.

## Engineering
- Frontend money formatting uses JS numbers **for display only**; all authoritative amounts are decimal strings from the CPQ engine.
- Editor view and PDF share a block model but are not pixel-identical.
- Automated tests total below the 500-scenario target (see TEST_EXECUTION_REPORT.md).
- Build environment constraints: ~600 MB free disk and ~1.2 GB free RAM; the Rust linker was OOM-killed once and builds were run with `-j1`.
- Turbopack cannot build when `node_modules` is a symlink outside the project; the webpack build was used.


## Phase 2 additions (2026-12-05)
- S3/MinIO storage and ClamAV scanning are implemented but were not run against live MinIO or clamd.
- KPI query optimisation not re-measured at 100k-document scale.
- Phase 2 items listed as "not done" in `PHASE2_STATUS.md` remain open, including real-time collaboration, live integrations, Docker verification and release-build performance tests.
