# Open-source research

**Date:** 2026-12-03. Repository metadata (licence, language, activity) was fetched from the GitHub API on that date — see `LICENSE_REVIEW.md` for the figures.

**Scope and honesty note.** The notes below describe each project's publicly documented architecture and the product patterns we took as *ideas*. In this build session the repositories were **not cloned or code-audited line by line**; observations are at README/documentation level. No code was copied (see licence policy).

| Project | What it is | Patterns studied | What Wigmore Doc does instead |
|---|---|---|---|
| **Documenso** (AGPL-3.0) | Open e-signature platform (Next.js, Prisma, PostgreSQL) | Recipient roles, sequential signing order, signing certificate page, audit log per document, sealing the final PDF | Own Rust signing module: frozen revision hash (SHA-256) captured at send, per-signer evidence (IP, UA, consent, auth method, timestamp) bound to that hash, hash-chained audit events, completion certificate JSON + PDF page, `/verify` endpoint |
| **DocuSeal** (AGPL-3.0) | Form-field-on-PDF signing (Rails) | Field placement per submitter, typed/drawn/uploaded signatures, initials, embedded signing | Signature/initials/date/checkbox/dropdown/attachment fields as editor nodes with recipient assignment; typed, drawn and uploaded signatures |
| **Papermark** (AGPL + commercial ee) | DocSend alternative: secure links, viewer analytics | Link-level password/expiry/email gate, page-level view time, watermarking | Deal rooms with password (Argon2id), expiry, invite-key or email gate, download restriction flag, watermark overlay, viewer open events (page-level dwell is modelled in the event schema but is only populated by synthetic data so far); explicit note that screenshots cannot be prevented |
| **Wraft** (AGPL) | Document automation with templates, variables, approval pipelines (Elixir) | Content types + variables, approval states, layouts | Template variables `{{client.company}}`, conditional sections, approval rules (discount/value thresholds) enforced by backend lifecycle |
| **Tiptap** (MIT) | Headless ProseMirror editor | Extension model, node views | **Used directly**: custom nodes for signature, pricing table, variable, conditional, page break, columns, payment block, form fields |
| **BlockNote** (MPL-2.0 / GPL xl) | Notion-style block editor on Tiptap | Slash menu, drag handles | Own slash/blocks palette with drag-and-drop on Tiptap |
| **umo-editor** (MIT) | Vue document editor with pagination | Page-size / margin model | A4 / Letter / custom page settings stored per document and used by the PDF renderer |
| **Gotenberg** (MIT) | Dockerised Chromium/LibreOffice → PDF API | Isolated rendering service | `PdfRenderer` trait: Gotenberg client (configurable) + built-in Rust PDF writer used when Gotenberg is absent |
| **PDF.js** (Apache-2.0) | Browser PDF renderer | Viewer | Currently browser-native PDF viewing; PDF.js integration planned |
| **pdf-lib** (MIT) | JS PDF creation/modification | Client-side stamping | Server-side stamping in Rust instead (keeps evidence authoritative on the server) |
| **Yjs** (MIT) / **Hocuspocus** (MIT) | CRDT + collaboration server | Awareness/presence, persistence hooks, auth hook | Not yet integrated. Current editing uses optimistic revision numbers with HTTP 409 on stale writes (tested). See KNOWN_LIMITATIONS. |
| **Formbricks** (AGPL core) | Surveys/forms | Conditional logic, hidden fields, response storage | Own form designer: field types, required/validation, conditional visibility, honeypot, public slug, submissions → workflow trigger |
| **ERPNext** (GPL-3.0) | ERP incl. pricing rules, quotations | Price lists, pricing-rule precedence, tax templates | Own CPQ engine (`cpq-1.0.0`): price books, tiers, volume, bundles, dependencies, discount precedence, tax-inclusive/exclusive, proration, annual uplift — fixed-point `rust_decimal` |
| **xyflow** (MIT) | Node-graph UI | Visual workflow canvas | Current builder: ordered step list with branches; React Flow canvas is a planned enhancement |
