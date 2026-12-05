# Licence review — reference repositories

**Review date:** 2026-12-03
**Method:** GitHub REST API (`GET /repos/{owner}/{repo}` and `/license`) fetched on 2026-12-03; for repositories where GitHub reports `NOASSERTION`, the root LICENSE file text was read. This is an engineering review, **not legal advice**; the owner (Huhbyte AI) should have counsel confirm before any reuse decision.

## Policy applied in this codebase

1. **No source code from any reference repository was copied into Wigmore Doc.** All modules (signing, audit chain, CPQ, workflow engine, forms, deal rooms, PDF writer, report engine) were written independently. Reference projects were used only to understand product behaviour and architecture at the level of public documentation and READMEs.
2. AGPL / GPL / commercial-"ee" code is **not used, linked or vendored**. Any future reuse requires (a) per-file licence verification and (b) written owner approval.
3. Permissive libraries (MIT / Apache-2.0 / MPL-2.0 core) may be used as **dependencies** through their package managers.

## Repository licences (as reported 2026-12-03)

| Repository | Licence (GitHub SPDX) | Primary language | Stars | Last push (UTC) | Status in Wigmore Doc |
|---|---|---|---|---|---|
| wraft/wraft | AGPL-3.0 | Elixir | 171 | 2026-10-03 | Reference only. No code used. |
| documenso/documenso | AGPL-3.0 | TypeScript | 15,992 | 2026-12-03 | Reference only. No code used. |
| docusealco/docuseal | AGPL-3.0 | Ruby | 19,214 | 2026-11-30 | Reference only. No code used. |
| papermark/papermark | NOASSERTION → LICENSE file: AGPL-3.0 outside `ee/` and `app/(ee)`; commercial licence inside those directories | TypeScript | 9,503 | 2026-08-28 | Reference only. No code used. |
| ueberdosis/tiptap | MIT | TypeScript | 39,200 | 2026-12-03 | **Used as npm dependency** (`@tiptap/*` ^3.x). Pro extensions (commercial) not used. |
| TypeCellOS/BlockNote | NOASSERTION → LICENSE file: MPL-2.0, except `packages/xl-*` (`@blocknote/xl-*`) which are GPL-3.0 | TypeScript | 10,428 | 2026-12-02 | Not used. If adopted, use MPL-2.0 packages only; `@blocknote/xl-*` prohibited without approval. |
| jaytecch/umo-editor | MIT | — | 0 | 2024-09-22 | Not used (low-activity fork; upstream umodoc/editor should be checked separately). |
| gotenberg/gotenberg | MIT | Go | 13,713 | 2026-12-03 | **Used as an external service** (Docker image, HTTP API) behind the `PdfRenderer` interface. |
| mozilla/pdf.js | Apache-2.0 | JavaScript | 54,233 | 2026-12-02 | Permitted; viewer currently uses browser-native PDF display (see KNOWN_LIMITATIONS). |
| Hopding/pdf-lib | MIT | TypeScript | 8,706 | 2024-07-17 | Permitted; not currently required (server writes PDFs in Rust). Note: repository inactive since 2024-07. |
| yjs/yjs | NOASSERTION → LICENSE file: MIT | JavaScript | 23,137 | 2026-11-23 | Permitted. Real-time CRDT collaboration is **not yet wired** (see KNOWN_LIMITATIONS). |
| ueberdosis/hocuspocus | MIT | TypeScript | 2,680 | 2026-11-30 | Permitted; planned collaboration server. Not yet deployed. |
| formbricks/formbricks | NOASSERTION → LICENSE file: AGPL-3.0 core; `apps/web/modules/ee` commercial; several `packages/*` (js, api, surveys, survey-ui, android, ios) MIT | TypeScript | 13,333 | 2026-12-03 | Reference only. No code used. |
| frappe/erpnext | GPL-3.0 | Python | 41,828 | 2026-12-03 | Reference only (CPQ / pricing-rule concepts). No code used. |
| xyflow/xyflow | MIT | TypeScript | 39,259 | 2026-12-03 | Permitted; the workflow builder currently uses an in-house step list editor, not React Flow. |

## Dependency licences

See `DEPENDENCY_LICENSES.md` (315 Rust crates, 119 top-level JS packages). No GPL/AGPL/SSPL/BUSL dependency is present. Items needing a notice: libvips (LGPL-3.0, dynamically loaded by `sharp`), lightningcss (MPL-2.0, build-time), caniuse-lite (CC-BY-4.0, build-time data).

## Open actions for the owner

- [ ] Counsel review of this document before commercial launch.
- [ ] Add `cargo deny` and `pnpm licenses` gates to CI.
- [ ] Ship a THIRD_PARTY_NOTICES file with the web and API images.
