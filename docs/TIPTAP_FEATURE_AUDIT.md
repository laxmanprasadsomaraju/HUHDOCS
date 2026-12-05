# Editor feature audit (2026-12-05)

Statuses: Missing · Partial · Implemented · Tested (automated test exists and passes) · Verified end to end (UI → API → stored JSON → rendered output checked).

| Capability | Status | Evidence / notes |
|---|---|---|
| Formatting toolbar (styles, font, size, B/I/U/S, sub/sup, code, colour, highlight, clear) | Tested | e2e/editor.spec.ts "toolbar…" checks stored marks after autosave |
| Floating selection menu | Implemented | BubbleMenu: bold, italic, underline, highlight, link, comment |
| Contextual table menu | Tested | add/remove rows & columns, merge, split, header row, shading, delete |
| Slash commands | Tested | "/tab" → table |
| Drag handles / drag-and-drop blocks | Implemented | DragHandle on every block; rail tiles and library blocks are draggable into the page |
| Headings, paragraphs, lists, task lists, quotes | Implemented | |
| Fonts, sizes, line spacing, alignment | Tested | stored as textStyle/paragraph attrs; rendered by richhtml.rs (unit tests) |
| Search & replace | Tested | count, case-insensitive replace all |
| Keyboard shortcuts | Tested (undo/redo); Implemented (others) | Ctrl+B/I/U, Ctrl+Z / Shift+Z, Ctrl+F, Ctrl+S checkpoint |
| Image upload, resize, alignment, caption | Verified end to end | upload → /api/v1/assets (magic-byte + scan) → node attrs → print HTML inlines as data URI → Gotenberg PDF (scripts/pdf_pipeline_check.py) |
| Media embeds | Implemented | YouTube/Vimeo preview iframe (sandboxed); link in PDF |
| Links | Implemented | http(s)/mailto/tel only (renderer whitelist, unit test) |
| Attachments | Partial | `attachment` field kind exists for recipients; inline file attachments in the body are not implemented |
| Advanced tables: merge/split, column resize, header rows, shading | Verified end to end | merged cells and colwidths render with colspan/rowspan/colgroup; thead repeats on every PDF page (pipeline check) |
| Multiple columns (2–4, custom widths) | Implemented | CSS grid in editor and PDF |
| Outline | Tested | |
| Word / character count | Tested | |
| Undo / redo | Tested | Yjs undo manager replaces history when collaboration is active |
| Autosave & crash recovery | Tested (Phase 1) | debounced PUT with optimistic revision; localStorage recovery banner |
| A4 / Letter / Legal / custom, portrait/landscape, margins | Verified end to end | landscape section pages measured in the PDF |
| Headers, footers, page numbers | Verified end to end | CSS @page margin boxes; "Page N of M" checked on every page |
| Page breaks, section breaks (orientation change) | Verified end to end | named CSS pages |
| Cover page | Verified end to end | first page without header/footer |
| Branding (brand colour, body font) | Implemented | org brand colour for headings/links; per-document body font |
| Watermark | Verified end to end | on every PDF page |
| Zoom | Tested | 50–200 % |
| Paginated editing | **Partial** | The editor shows page-size sheets with page-boundary guides; content does not reflow into separate page boxes while typing. True pagination is a paid Tiptap Pro extension (Pages); an own implementation is future work |
| Print preview | Implemented | opens the exact HTML sent to Gotenberg |
| Signature, initials, text/date/checkbox/dropdown fields, recipient assignment, required flag | Tested | field validation and persistence; render unit tests |
| Variables / CRM merge fields | Implemented | picker of 16 standard fields; substitution in preview/PDF/DOCX |
| Conditional sections | Tested (renderer) | |
| Reusable content / legal clauses | Implemented | content library blocks (approval state shown) insert or drag into the document |
| Pricing table | Implemented | rows only from a linked quote (CPQ engine); never editable by hand |
| Optional products | Partial | badges for optional quote lines; interactive recipient selection is M4 |
| Payment block, approval block | Implemented | |
| DOCX export | Tested | real .docx (headings, runs with fonts/colours, lists, tables with merges and shading, images, page size/orientation/margins, header, page-number footer) |
| DOCX import | Implemented | mammoth: headings, paragraphs, lists, tables, bold/italic, images (uploaded). Not imported: tracked changes, comments, headers/footers, complex layout |
| PDF field positioning on uploaded PDFs | Missing | planned in M4 (signing) |
