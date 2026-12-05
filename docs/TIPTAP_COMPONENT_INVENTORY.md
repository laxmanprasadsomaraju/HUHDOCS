# Tiptap component inventory (2026-12-05)

Status: **Used** (installed and wired), **Own** (Wigmore implementation because the official item is paid or missing), **Evaluated** (not needed yet), **Excluded** (licence or framework).

## Official open-source extensions
| Component | Status | Where |
|---|---|---|
| StarterKit (paragraph, headings, bold, italic, underline, strike, code, code block, blockquote, lists, hard break, horizontal rule, link, undo/redo, gapcursor) | Used | components/Editor.tsx |
| TableKit (resizable columns, merge/split, header row/column, cell attributes) | Used | Editor.tsx + table bubble menu |
| TextStyleKit (font family, font size, line height, colour, background colour) | Used | toolbar |
| TextAlign, Highlight (multicolour), Subscript, Superscript, Typography | Used | toolbar |
| TaskList / TaskItem (nested) | Used | toolbar, slash menu |
| CharacterCount | Used | status bar word/character count |
| Placeholder, Focus, Dropcursor | Used | |
| DragHandle (React) | Used | block drag handle |
| FileHandler | Used | paste/drop images → /api/v1/assets |
| BubbleMenu | Used | selection menu and table menu |
| Suggestion | Used | slash commands (components/editor/slash.tsx) |
| Collaboration, CollaborationCaret | Used (M3) | Yjs + Hocuspocus |
| Image (official) | Replaced | Own `Figure` node keeps the `image` name/attrs but adds align, caption and drag-resize |
| TableOfContents | Evaluated | Outline computed from heading nodes instead |
| Mention, UniqueID | Evaluated | for inline comment anchors (M3) |
| Details, Mathematics, Emoji, InvisibleCharacters, YouTube | Evaluated | YouTube/Vimeo handled by own `video` node with sandboxed iframe preview |

## Tiptap UI Components
| Component | Status |
|---|---|
| Simple Editor template (MIT) | Evaluated; equivalent controls implemented in the Wigmore toolbar |
| Mark, heading, list, align, undo/redo buttons; link popover; colour highlight popover; image upload button/node (MIT) | Equivalent implemented |
| Notion-like Editor, DOCX Editor templates (paid) | Excluded |

## Wigmore-specific nodes (components/editor/nodes.tsx)
signatureField, initialsField, formField (text/date/number/email/checkbox/dropdown/attachment; label, options, required, recipient role; validation), pricingTable (linked quote, CPQ-calculated rows, optional item badges), paymentBlock, approvalBlock, video, columns/column (2–4, widths), conditional, variable (CRM merge-field picker), pageBreak, sectionBreak (orientation), coverPage (background, image), image/Figure.

## Own utilities
| Utility | File |
|---|---|
| Search & replace (decorations, case sensitivity, next/prev, replace, replace all in one undo step, Ctrl+F) | components/editor/search.ts |
| Slash command menu | components/editor/slash.tsx |
| DOCX export (docx) and import (mammoth, images uploaded to storage) | lib/docx.ts |
| Page view: A4/Letter/Legal, portrait/landscape, margins, header/footer, page numbers, watermark, page-boundary guides, zoom | components/Editor.tsx |
| Print renderer for Gotenberg | backend/src/richhtml.rs |
