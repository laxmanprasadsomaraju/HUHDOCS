# Tiptap ecosystem licence matrix (checked 2026-12-05)

Sources: npm registry metadata (`npm view <pkg> license`, 2026-12-05), https://tiptap.dev/docs/ui-components/getting-started/overview ("License and source code"), https://github.com/ueberdosis/tiptap-ui-components (README, LICENSE), https://github.com/ueberdosis/hocuspocus, https://github.com/yjs/yjs.

| Package / item | Licence | Paid? | Used in Wigmore | Notes |
|---|---|---|---|---|
| @tiptap/core, @tiptap/react, @tiptap/pm, @tiptap/starter-kit 3.35.1 | MIT | No | Yes | Editor framework |
| @tiptap/extension-table (TableKit: table, row, cell, header; resizing, merge/split) | MIT | No | Yes | |
| @tiptap/extension-text-style (TextStyleKit: Color, FontFamily, FontSize, LineHeight, BackgroundColor) | MIT | No | Yes | |
| @tiptap/extension-text-align, -highlight, -subscript, -superscript, -typography | MIT | No | Yes | |
| @tiptap/extension-list (TaskList, TaskItem) | MIT | No | Yes | |
| @tiptap/extensions (CharacterCount, Placeholder, Focus, Dropcursor, UndoRedo, TrailingNode) | MIT | No | Yes (first four) | |
| @tiptap/extension-drag-handle, -drag-handle-react, -node-range | MIT | No | Yes | Open-sourced in v3 |
| @tiptap/extension-file-handler | MIT | No | Yes | Image paste/drop upload |
| @tiptap/extension-bubble-menu / floating-menu (`@tiptap/react/menus`) | MIT | No | Yes (bubble) | Needs @floating-ui/dom (MIT) |
| @tiptap/suggestion | MIT | No | Yes | Slash command menu |
| @tiptap/extension-collaboration, -collaboration-caret, @tiptap/y-tiptap | MIT | No | Yes | Yjs binding |
| @tiptap/extension-table-of-contents, -unique-id, -details, -mathematics, -emoji, -invisible-characters, -youtube, -mention | MIT | No | Not yet | Evaluated; outline is built from headings directly; mention/unique-id planned for inline comments |
| Tiptap UI Components: Simple Editor template and public components (mark/heading/list/align/undo buttons, link & colour popovers, image upload node, primitives) | MIT | No | Not copied | Our toolbar implements the same controls in the app's design system; copying via `@tiptap/cli add` remains an option |
| Tiptap UI Components: Notion-like Editor template | Tiptap Pro licence | **Yes** | No | Not used |
| Tiptap UI Components: DOCX Editor template | Tiptap Pro licence | **Yes** | No | Not used |
| Tiptap Pro extensions: Pages (pagination), Import/Export DOCX (conversion service), Comments (cloud), AI, Snapshot/Version history (cloud) | Commercial / Tiptap Cloud | **Yes** | No | Replaced by own implementations listed in TIPTAP_FEATURE_AUDIT.md |
| @hocuspocus/server, @hocuspocus/provider 4.9.0 | MIT | No | Provider installed; server in collab-server/ (M3) | Self-hosted |
| yjs 13.6 | MIT | No | Yes | CRDT |
| docx 9.16 | MIT | No | Yes | DOCX export |
| mammoth 1.13 | BSD-2-Clause | No | Yes | DOCX import |
| BlockNote (@blocknote/core, react, mantine) | MPL-2.0; some packages (e.g. xl-*) GPL-3.0 or commercial | Partly | No | Reference only. GPL packages excluded by project rule |
| umo-editor | MIT (Vue 3) | No | No | Vue-based; reference for page layout ideas only |

No paid Tiptap dependency is installed. `package.json` contains only MIT/BSD packages listed above.
