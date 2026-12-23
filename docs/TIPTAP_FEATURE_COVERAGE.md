# Tiptap feature coverage (2026-12-21)

Tiptap ships three kinds of features:

1. Open-source (MIT) extensions on npm.
2. Paid Pro and Platform features from Tiptap's private registry.
3. Hosted services (Tiptap Cloud collaboration, Content AI and Conversion).

Wigmore Doc uses every MIT extension that is useful for documents and builds its own version of each paid feature. No paid Tiptap code or private-registry package is used. Versions are pinned at `^3.35.2`.

Status meanings:

- **Used**: in the editor today.
- **Own build**: our implementation of a paid Tiptap feature.
- **Not used**: with the reason.

## Open-source extensions (all 67 public `@tiptap/*` packages were checked on 2026-12-21)

| Extension | Status | Where |
|---|---|---|
| StarterKit: Document, Paragraph, Text, Heading, Bold, Italic, Underline, Strike, Code, CodeBlock, Blockquote, HardBreak, HorizontalRule, BulletList, OrderedList, ListItem, ListKeymap, Link, Dropcursor, Gapcursor, UndoRedo, TrailingNode | Used | `components/Editor.tsx` |
| TextStyleKit: TextStyle, Color, BackgroundColor, FontFamily, FontSize, LineHeight | Used | toolbar font, size, colour, line height |
| Highlight, Subscript, Superscript, TextAlign, Typography | Used | toolbar, input rules |
| TableKit: Table, TableRow, TableHeader, TableCell (resize, merge/split) | Used | table menu |
| TaskList, TaskItem | Used | slash menu |
| Image, FileHandler | Used | upload, paste and drop images |
| Youtube | Used | slash "YouTube video" |
| **Twitch** | Used (new) | slash "Twitch video"; link in PDF |
| **Audio** | Used (new) | slash "Audio"; https only; link in PDF |
| **RubyText** | Used (new) | slash "Ruby annotation"; `<ruby>` in PDF |
| **Markdown** (`@tiptap/markdown`) | Used (new) | import `.md`, slash "Paste Markdown", **MD** export button |
| Mention, Emoji (data) | Used | @teammates; `:shortcode:` becomes plain emoji so PDF and DOCX keep it |
| Mathematics (KaTeX) | Used | inline and block formulas |
| Details, DetailsSummary, DetailsContent | Used | collapsible sections |
| TableOfContents | Used | outline and TOC block |
| UniqueID | Used | stable ids (off under collaboration) |
| InvisibleCharacters | Used | toggle |
| CharacterCount, Focus, Placeholder, Selection | Used | `@tiptap/extensions` |
| CodeBlockLowlight | Used | syntax highlighting |
| DragHandle (React), NodeRange | Used | drag blocks |
| BubbleMenu, FloatingMenu | Used | selection menu |
| Collaboration, CollaborationCaret (Yjs) | Used | own Hocuspocus server (`collab-server/`) |
| FindAndReplace (`@tiptap/extension-find-and-replace`) | Not used | Our own search and replace (`components/editor/search.ts`) came first and has tests (case sensitivity, replace-all as one undo step). |
| Vue 2 / Vue 3 drag handle | Not used | The app is React. |
| Legacy single packages (`extension-bold`, `extension-history`, `extension-collaboration-cursor` …) | Not used | Superseded in v3 by StarterKit, UndoRedo and CollaborationCaret, which we use. |

## Paid Tiptap features and our own versions

| Tiptap Pro / Platform feature | Our version | Status |
|---|---|---|
| Comments (threads) | Anchored comments with replies, resolve and mentions | Own build, tested (Phase 3) |
| Track changes / suggestions | `components/editor/track.ts`: suggesting mode, accept/reject, redline PDF | Own build, e2e tested |
| Snapshot / version history and compare | `/documents/{id}/versions`, restore, `/compare`, `/redline.pdf` | Own build, tested |
| Import DOCX | `lib/docx.ts`: styles, tables, images, tracked changes, comments, header and footer | Own build, Vitest tested |
| Export DOCX | `lib/docx.ts` (`docx` MIT library), **DOCX** button | Own build, tested |
| Export PDF | Gotenberg (Chromium) render of `richhtml.rs`, with page size, headers, footers, page numbers and watermark | Own build, verified end to end |
| Pages (true pagination) | Page sheets with boundary guides; the reflowing pagination spike is behind a flag | **Partial**: live reflow into separate pages is not production quality yet |
| AI Generation / Content AI | Grounded AI assistant (`routes/ai_grounded.rs`), self-hosted model option | Own build; quality figures in `docs/PHASE4_AI_EVALUATION_REPORT.md` |
| Collaboration history (Cloud) | Version history above, plus the audit trail | Own build |
| Document templates | Template gallery, content library, merge fields, conditional sections | Own build |
| Tiptap Cloud hosting | Self-hosted Hocuspocus | Own build |

## What this does not claim

- Pixel-identical behaviour with Tiptap's paid extensions has not been checked against them, because we do not license them.
- True live pagination is still partial (see above and `docs/KNOWN_LIMITATIONS.md`).
