# Wigmore Doc MCP server (v0.3.0)

`mcp-server/index.mjs` exposes Wigmore Doc to AI agents (Claude Desktop, Claude Code, any MCP client) through **74 tools**. It never touches the database: every tool calls the public REST API with a Wigmore API key, so the key's organisation, role and scopes bound everything an agent can do.

## New in 0.3.0 (2026-12-09)
| Tool | What it does |
|---|---|
| `ask_documents` | Grounded Q&A over the organisation's documents; every sentence cites a source passage, uncited answers are rejected |
| `guided_selling_questions` / `guided_quote` | Guided-selling questionnaire and validated mapping of answers or free text to catalogue products (prices still from the CPQ engine) |
| `sync_integration` / `integration_logs` | Pull contacts/employees from a connected CRM or HR system; inspect provider call logs |
| `export_signed_to_storage` | Upload a signed PDF to Google Drive, OneDrive, SharePoint or Dropbox |
| `reassign_signer` | Replace a signer who has not signed yet (requires `confirm: true`) |
| `document_audit_trail` | Tamper-evident audit trail of a document |
| `signing_capabilities` | Which signer authentication methods and signature levels this server supports |

Tested 2026-12-12: stdio 27/27, HTTP 6/6, agent end-to-end pass (`evidence/test-runs/mcp-*-2026-12-12.log`).

## Run it
**Local (stdio)**
```json
{ "mcpServers": { "wigmore": { "command": "node", "args": ["/path/to/mcp-server/index.mjs"],
  "env": { "WIGMORE_API_URL": "https://your-api", "WIGMORE_API_KEY": "wd_live_…" } } } }
```
**Remote (Streamable HTTP, JSON responses)**
```
MCP_HTTP_PORT=8790 MCP_HTTP_HOST=0.0.0.0 MCP_ALLOWED_ORIGINS=https://app.example.com WIGMORE_API_URL=https://your-api node index.mjs
POST https://mcp.example.com/mcp   Authorization: Bearer wd_live_…
```
Each HTTP request uses the caller's own API key (no shared server credential). Requests with a browser `Origin` not in `MCP_ALLOWED_ORIGINS` are refused; bodies are capped at 1 MB; `GET /health` reports the version. Put it behind TLS.

## Safety model
| Control | How |
|---|---|
| Tenant isolation & permissions | Enforced by the API for the key's user/role/scopes; MCP adds nothing it could bypass |
| Approval boundaries | Destructive or external-effect tools (`send_document`, `decide_quote`, `decide_document_approval`, `decide_quote_selection`, `cancel_workflow_run`, `invite_stakeholder`, deletes) require `confirm: true`; segregation of duties means an agent cannot approve its own quote |
| Input validation | JSON schemas per tool; every `id`/`*_id` must be a UUID before it is placed in a URL path |
| Idempotency | every mutating call sends an `Idempotency-Key` (caller-supplied over HTTP, otherwise generated), so retries never duplicate documents, quotes, payments or emails |
| Prices | only the Rust CPQ engine computes prices and totals; the agent passes SKUs and quantities |
| Audit | every API call is attributed to the key (`actor: api_key:…`) in the hash-chained audit log |
| Pagination | list tools accept `limit`/`offset` |
| No raw DB | there is no SQL or database tool; `api_request` is limited to `/api/v1` paths with the same key |

## Tool groups
Documents & templates (create, get, update, list, search, versions, comments, export) · content library · products & catalogue · CPQ & quotes (create, version, submit, decide, pricing table) · recipients & signing (set recipients, send, reminders, certificate, verify) · approvals (documents, quotes, recipient term changes) · contracts & renewals · deal rooms & stakeholders · forms · reports & dashboards · workflows (create, test, versions, runs, cancel) · integrations (status) · migration preview · AI gateway.

## Verified (2026-12-06, against the live API)
* `mcp-server/test.mjs`: **22/22 passed** (protocol, schemas, UUID validation, confirm gates, dashboards validated server-side, migration preview is a dry run, CRUD round trips).
* `mcp-server/agent-e2e.mjs`: **passed** — an agent session built a proposal from business requirements: company + contact → quote priced by `cpq-1.1.0` → approval by a separate manager key → proposal document → internal approval → send with explicit confirm → recipient signature (**simulated recipient** via the public signing API; the agent never signs for a customer) → integrity verification + certificate. Report: `evidence/14-mcp/agent-e2e-report.json`.
* `mcp-server/test-http.mjs`: **6/6 passed** — health, missing key → 401, foreign Origin → 403, batched initialize + tools/list, a tool call executed with the caller's own key, an invalid key rejected by the API.

## PDF signing flow tools (0.4.0)

An agent can run the whole uploaded-PDF signing flow:

| Tool | What it does |
|---|---|
| `upload_pdf` | Create a document from a PDF/DOCX. `path` (stdio only) or `base64` + `filename`; optional `title`. |
| `add_party` | Add a signer (or approver/viewer/cc) without touching existing parties; returns recipients with ids. |
| `list_pdf_fields` | Fields plus page sizes in points. Coordinates are fractions of the displayed page, origin top-left. |
| `set_pdf_fields` | Replace all fields (kinds: signature, initials, date, name, email, text, number, phone, checkbox, radio, dropdown, image; optional `mask`). |
| `auto_place_signature_fields` | Adds signature + full name + date blocks for every signer at the bottom of a page (default last page), keeping existing fields. |
| `send_document` | Sends for signature — requires `confirm: true` after the user agrees. |
| `get_signing_status` | Per-recipient status (pending / viewed / signed / declined). |
| `download_signed_pdf` | Signed PDF with certificate (`save_to` over stdio, base64 otherwise). |

Typical agent run: `upload_pdf` → `add_party` ×N → `auto_place_signature_fields` (or `set_pdf_fields`) → ask the user → `send_document {confirm:true}` → `get_signing_status` → `download_signed_pdf`.

## Text tags in PDFs

Put tags in the source document (Word, Google Docs, a generator) and press **Auto-detect** in the field editor:

```
{{Signature;role=Client}}   {{Start date;type=date}}   {{Plan;type=select;options=Basic|Pro}}
{{Budget;type=number}}      {{Accept terms;type=checkbox;required=false}}   {{Initials}}
```

`type` is inferred from the name when omitted (Signature, Initials, Date, Name, Email, Phone…). `role` matches a party by name or email; otherwise the selected party is used. Tag fields have **Cover what's underneath** on, so the tag text is painted white in the signed PDF and hidden in the signer's view. Auto-detect also finds labels such as `Signature:`, `Date: ______`, `Phone:` and bare underscore lines.
