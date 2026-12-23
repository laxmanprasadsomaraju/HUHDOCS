"use client";
// Wigmore document editor: Tiptap 3 (MIT) + official MIT extensions + Wigmore business nodes.
// No paid Tiptap packages are used (see docs/TIPTAP_LICENSE_MATRIX.md).
import React, { useEffect, useImperativeHandle, forwardRef, useMemo, useRef, useState } from "react";
import { EditorContent, useEditor, useEditorState } from "@tiptap/react";
import { BubbleMenu } from "@tiptap/react/menus";
import StarterKit from "@tiptap/starter-kit";
import { TableKit } from "@tiptap/extension-table";
import TextAlign from "@tiptap/extension-text-align";
import { TextStyleKit } from "@tiptap/extension-text-style";
import Highlight from "@tiptap/extension-highlight";
import Subscript from "@tiptap/extension-subscript";
import Superscript from "@tiptap/extension-superscript";
import Typography from "@tiptap/extension-typography";
import { TaskList, TaskItem } from "@tiptap/extension-list";
import { CharacterCount, Placeholder, Focus, Dropcursor } from "@tiptap/extensions";
import DragHandle from "@tiptap/extension-drag-handle-react";
import FileHandler from "@tiptap/extension-file-handler";
import Collaboration from "@tiptap/extension-collaboration";
import CollaborationCaret from "@tiptap/extension-collaboration-caret";
import { Bold, Italic, Underline as U, Strikethrough, List, ListOrdered, ListChecks, AlignLeft, AlignCenter, AlignRight, AlignJustify, Undo2, Redo2, Table as TableIcon, Minus, Quote, Highlighter, Link2, Image as ImageIcon, Search, Subscript as SubI, Superscript as SupI, RemoveFormatting, GripVertical, Code, Plus, Code2, ChevronsDownUp, Sigma, Pilcrow } from "lucide-react";
import { Pagination } from "./editor/pagination";
import { extraExtensions, EXTRA_BLOCKS } from "./editor/extras";
import { SignatureField, InitialsField, FormField, PricingTable, PaymentBlock, ApprovalBlock, Video, Columns, Column, Conditional, Variable, PageBreak, SectionBreak, CoverPage, Figure, uploadImage, MERGE_FIELDS } from "./editor/nodes";
import { SearchReplace } from "./editor/search";
import { slashExtension, SlashItem } from "./editor/slash";
import { TrackChanges, TrackUser } from "./editor/track";
export { listChanges } from "./editor/track";
export { SignatureField, PricingTable, PageBreak, PaymentBlock, FormField, Video, Columns, Column, Conditional, Variable } from "./editor/nodes";

const para = (text: string) => ({ type: "paragraph", content: text ? [{ type: "text", text }] : [] });
const col = (i: number) => ({ type: "column", content: [para(`Column ${i + 1}`)] });
export const BLOCKS: { key: string; label: string; group: string; content: any }[] = [
  { key: "h1", label: "Title", group: "Text", content: { type: "heading", attrs: { level: 1 }, content: [{ type: "text", text: "Title" }] } },
  { key: "h2", label: "Heading", group: "Text", content: { type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: "Section heading" }] } },
  { key: "h3", label: "Subheading", group: "Text", content: { type: "heading", attrs: { level: 3 }, content: [{ type: "text", text: "Subheading" }] } },
  { key: "p", label: "Paragraph", group: "Text", content: para("Write something…") },
  { key: "list", label: "Bullet list", group: "Text", content: { type: "bulletList", content: [{ type: "listItem", content: [para("Item")] }] } },
  { key: "olist", label: "Numbered list", group: "Text", content: { type: "orderedList", content: [{ type: "listItem", content: [para("Step")] }] } },
  { key: "tasks", label: "Checklist", group: "Text", content: { type: "taskList", content: [{ type: "taskItem", attrs: { checked: false }, content: [para("To do")] }] } },
  { key: "quote", label: "Quote", group: "Text", content: { type: "blockquote", content: [para("Quote")] } },
  { key: "table", label: "Table", group: "Layout", content: { type: "table", content: [0, 1, 2].map(r => ({ type: "tableRow", content: [0, 1, 2].map(c => ({ type: r === 0 ? "tableHeader" : "tableCell", content: [para(r === 0 ? `Column ${c + 1}` : "")] })) })) } },
  { key: "columns", label: "Two columns", group: "Layout", content: { type: "columns", content: [0, 1].map(col) } },
  { key: "columns3", label: "Three columns", group: "Layout", content: { type: "columns", content: [0, 1, 2].map(col) } },
  { key: "cover", label: "Cover page", group: "Layout", content: { type: "coverPage", attrs: { background: "#f6f3ec" }, content: [{ type: "heading", attrs: { level: 1 }, content: [{ type: "text", text: "Proposal title" }] }, { type: "paragraph", content: [{ type: "text", text: "Prepared for " }, { type: "variable", attrs: { name: "client.company" } }] }] } },
  { key: "break", label: "Page break", group: "Layout", content: { type: "pageBreak" } },
  { key: "section", label: "Section break (landscape)", group: "Layout", content: { type: "sectionBreak", attrs: { orientation: "landscape" } } },
  { key: "hr", label: "Divider", group: "Layout", content: { type: "horizontalRule" } },
  { key: "video", label: "Video embed", group: "Media", content: { type: "video", attrs: { src: "" } } },
  { key: "pricing", label: "Pricing table", group: "Commerce", content: { type: "pricingTable", attrs: { rows: [], total: "" } } },
  { key: "payment", label: "Payment", group: "Commerce", content: { type: "paymentBlock" } },
  { key: "signature", label: "Signature", group: "Fields", content: { type: "signatureField", attrs: { role: "Client", required: true } } },
  { key: "initials", label: "Initials", group: "Fields", content: { type: "initialsField", attrs: { role: "Client", required: true } } },
  { key: "field", label: "Text field", group: "Fields", content: { type: "formField", attrs: { label: "PO number", kind: "text", role: "Client" } } },
  { key: "date", label: "Date field", group: "Fields", content: { type: "formField", attrs: { label: "Start date", kind: "date", role: "Client", required: true } } },
  { key: "checkbox", label: "Checkbox", group: "Fields", content: { type: "formField", attrs: { label: "I accept the terms", kind: "checkbox", role: "Client", required: true } } },
  { key: "dropdown", label: "Dropdown", group: "Fields", content: { type: "formField", attrs: { label: "Billing frequency", kind: "dropdown", options: "Monthly, Quarterly, Annually", role: "Client" } } },
  { key: "approval", label: "Approval block", group: "Workflow", content: { type: "approvalBlock", attrs: { approver: "Sales manager" } } },
  { key: "conditional", label: "Conditional section", group: "Workflow", content: { type: "conditional", attrs: { variable: "include_case_study", equals: "yes" }, content: [para("Visible only when the condition matches.")] } },
  { key: "var", label: "Merge field", group: "Workflow", content: { type: "paragraph", content: [{ type: "variable", attrs: { name: "client.company" } }] } },
];
BLOCKS.push(...EXTRA_BLOCKS);

export const FONTS = [["Default", ""], ["Inter", "Inter, sans-serif"], ["Georgia", "Georgia, serif"], ["Times", "'Times New Roman', serif"], ["Helvetica", "Helvetica, Arial, sans-serif"], ["Garamond", "Garamond, serif"], ["Mono", "'JetBrains Mono', monospace"]];
export const SIZES = ["", "9pt", "10pt", "11pt", "12pt", "14pt", "16pt", "18pt", "24pt", "32pt"];
export const LINE_HEIGHTS = ["", "1", "1.15", "1.5", "2"];

export type Collab = { doc: any; provider: any; user: { name: string; color: string } };
export type PageSettings = { size?: string; orientation?: string; margin_mm?: number; background?: string; header_text?: string; footer_text?: string; page_numbers?: boolean; watermark_text?: string; font_family?: string; paginate?: boolean };
export type EditorHandle = { insert: (content: any, pos?: number) => void; editor: any };
export type Outline = { level: number; text: string; pos: number }[];

const MM = 3.7795; // CSS px per mm at 96 dpi
export function pageDims(p: PageSettings) {
  const base = p.size === "Letter" ? [215.9, 279.4] : p.size === "Legal" ? [215.9, 355.6] : [210, 297];
  return p.orientation === "landscape" ? { w: base[1] * MM, h: base[0] * MM } : { w: base[0] * MM, h: base[1] * MM };
}

export const DocEditor = forwardRef<EditorHandle, { content: any; editable: boolean; onChange: (json: any) => void; page?: PageSettings; zoom?: number; collab?: Collab | null; onOutline?: (o: Outline) => void; onToc?: (items: any[]) => void; onStats?: (s: { words: number; characters: number }) => void; user?: TrackUser; suggesting?: boolean; onSuggestingChange?: (on: boolean) => void; pageSize?: string; margin?: number; bg?: string }>(function DocEditor(props, ref) {
  const { content, editable, onChange, collab, onOutline, onStats } = props;
  const page: PageSettings = props.page || { size: props.pageSize, margin_mm: props.margin, background: props.bg };
  const userZoom = props.zoom || 1;
  // Fit-to-width: on narrow canvases the page scales down so it never slides under the side panels.
  const [fitEl, setFitEl] = useState<HTMLDivElement | null>(null); const [avail, setAvail] = useState(0);
  useEffect(() => { const el = fitEl?.parentElement; if (!el || typeof ResizeObserver === "undefined") return; const ro = new ResizeObserver(([e]) => setAvail(e.contentRect.width)); ro.observe(el); return () => ro.disconnect(); }, [fitEl]);
  const [findOpen, setFindOpen] = useState(false);
  const editorRef = useRef<any>(null);
  // Pagination spike: on when the document's page settings ask for it, or for everyone with
  // NEXT_PUBLIC_EDITOR_PAGINATION=1. Off = the established single-sheet editor (safe fallback).
  const paginate = page.paginate ?? process.env.NEXT_PUBLIC_EDITOR_PAGINATION === "1";
  const [pages, setPages] = useState(1);
  const pdims = pageDims(page); const ppad = (page.margin_mm ?? 20) * MM;
  const items = useMemo<SlashItem[]>(() => [
    ...BLOCKS.map(b => ({ key: b.key, label: b.label, group: b.group, run: (e: any) => e.chain().focus().insertContent(b.content).run() })),
    { key: "image", label: "Image (upload)", group: "Media", run: (e: any) => pickImage(e) },
    { key: "youtube", label: "YouTube video", group: "Media", run: (e: any) => { const u = prompt("YouTube link"); if (u) e.chain().focus().setYoutubeVideo({ src: u }).run(); } },
    { key: "twitch", label: "Twitch video", group: "Media", run: (e: any) => { const u = prompt("Twitch video, clip or channel link"); if (u) e.chain().focus().setTwitchVideo({ src: u }).run(); } },
    { key: "audio", label: "Audio (MP3/OGG link)", group: "Media", run: (e: any) => { const u = prompt("https link to an audio file"); if (u && /^https:\/\//.test(u)) e.chain().focus().setAudio({ src: u }).run(); } },
    { key: "ruby", label: "Ruby annotation", group: "Text", run: (e: any) => { const rt = prompt("Annotation shown above the selected text (for example a pronunciation)"); if (rt) e.chain().focus().setRubyText({ rt }).run(); } },
    { key: "markdown", label: "Paste Markdown", group: "Text", run: (e: any) => { const md = prompt("Paste Markdown"); if (md) e.chain().focus().insertContent(md, { contentType: "markdown" }).run(); } },
    { key: "imath", label: "Formula (inline)", group: "Text", run: (e: any) => { const l = prompt("LaTeX formula", "E = mc^2"); if (l) e.chain().focus().insertInlineMath({ latex: l }).run(); } },
  ], []);
  const editor = useEditor({
    immediatelyRender: false,
    extensions: [
      StarterKit.configure({ codeBlock: false, link: { openOnClick: false, autolink: true, defaultProtocol: "https" }, undoRedo: collab ? false : undefined, dropcursor: false }),
      Dropcursor.configure({ color: "#1f3a2e", width: 2 }),
      TableKit.configure({ table: { resizable: true, lastColumnResizable: true, allowTableNodeSelection: true } }),
      TextAlign.configure({ types: ["heading", "paragraph"] }),
      TextStyleKit, Highlight.configure({ multicolor: true }), Subscript, Superscript, Typography,
      TaskList, TaskItem.configure({ nested: true }),
      CharacterCount, Focus.configure({ className: "has-focus", mode: "shallowest" }),
      Placeholder.configure({ placeholder: ({ node }) => node.type.name === "heading" ? "Heading" : "Type / for blocks, or start writing…", includeChildren: false }),
      FileHandler.configure({ allowedMimeTypes: ["image/png", "image/jpeg", "image/gif", "image/webp"],
        onDrop: (e: any, files: File[], pos: number) => files.forEach(async f => { const url = await uploadImage(f); e.chain().insertContentAt(pos, { type: "image", attrs: { src: url, alt: f.name } }).focus().run(); }),
        onPaste: (e: any, files: File[]) => files.forEach(async f => { const url = await uploadImage(f); e.chain().focus().insertContent({ type: "image", attrs: { src: url, alt: f.name } }).run(); }) }),
      SearchReplace, slashExtension(() => items), TrackChanges.configure({ user: props.user || { id: "anon", name: "Someone" } }),
      SignatureField, InitialsField, FormField, PricingTable, PaymentBlock, ApprovalBlock, Video, Columns, Column, Conditional, Variable, PageBreak, SectionBreak, CoverPage, Figure,
      ...extraExtensions({ collab: !!collab, onToc: props.onToc }),
      ...(paginate ? [Pagination.configure({ pageHeight: pdims.h, margin: ppad, gap: 24, headerText: page.header_text, footerText: page.footer_text, pageNumbers: page.page_numbers !== false, onPages: setPages })] : []),
      ...(collab ? [Collaboration.configure({ document: collab.doc }), CollaborationCaret.configure({ provider: collab.provider, user: collab.user })] : []),
    ],
    content: collab ? undefined : content, editable,
    onUpdate: ({ editor, transaction }) => { if (editor.isEditable && transaction.docChanged) onChange(editor.getJSON()); },
    editorProps: {
      attributes: { "aria-label": "Document body", spellcheck: "true" },
      handleDrop: (view, event) => {
        const key = event.dataTransfer?.getData("application/x-wigmore-block"); const lib = event.dataTransfer?.getData("application/x-wigmore-content");
        const c = key ? BLOCKS.find(x => x.key === key)?.content : lib ? JSON.parse(lib) : null; if (!c) return false;
        const pos = view.posAtCoords({ left: event.clientX, top: event.clientY });
        if (pos) { event.preventDefault(); editorRef.current?.chain().focus().insertContentAt(pos.pos, c).run(); return true; } return false; } },
  }, [collab?.doc, paginate]);
  editorRef.current = editor;
  useEffect(() => { editor?.setEditable(editable); }, [editable, editor]);
  useEffect(() => { if (!editor) return; (editor.storage as any).trackChanges.user = props.user || { id: "anon", name: "Someone" }; editor.commands.setSuggesting(!!props.suggesting); }, [editor, props.suggesting, props.user?.id]);
  useEffect(() => { const f = () => setFindOpen(true); window.addEventListener("wigmore:find", f); return () => window.removeEventListener("wigmore:find", f); }, []);
  // outline + statistics
  useEffect(() => { if (!editor) return; const upd = () => {
    const o: Outline = []; editor.state.doc.descendants((n: any, pos: number) => { if (n.type.name === "heading") o.push({ level: n.attrs.level, text: n.textContent, pos }); return n.type.name !== "heading"; });
    onOutline?.(o); onStats?.({ words: editor.storage.characterCount.words(), characters: editor.storage.characterCount.characters() }); };
    upd(); editor.on("update", upd); return () => { editor.off("update", upd); }; }, [editor]);
  useImperativeHandle(ref, () => ({ editor, insert: (c: any, pos?: number) => { if (!editor) return; pos !== undefined ? editor.chain().focus().insertContentAt(pos, c).run() : editor.chain().focus().insertContent(c).run(); } }), [editor]);
  const dims = pageDims(page); const pad = (page.margin_mm ?? 20) * MM;
  const fit = avail > 0 ? Math.min(1, (avail - 8) / dims.w) : 1; const zoom = +(userZoom * fit).toFixed(3);
  if (!editor) return <div className="sheet" style={{ width: dims.w, minHeight: dims.h, padding: pad }}><div className="skeleton" style={{ width: "60%" }} /></div>;
  return <div className="doc-editor">
    {editable && <Toolbar editor={editor} onFind={() => setFindOpen(o => !o)} suggesting={!!props.suggesting} onSuggesting={props.onSuggestingChange} />}
    {findOpen && <FindBar editor={editor} onClose={() => setFindOpen(false)} />}
    {editable && <DragHandle editor={editor}><div className="drag-handle" title="Drag to move · click for options" aria-label="Drag block"><GripVertical size={14} /></div></DragHandle>}
    {editable && <BubbleMenu editor={editor} shouldShow={({ editor: e, state }) => !state.selection.empty && !e.isActive("image") && !e.isActive("table") && e.isEditable} options={{ placement: "top" }}>
      <div className="bubble" role="toolbar" aria-label="Selection formatting">
        <B label="Bold" on={editor.isActive("bold")} cmd={() => editor.chain().focus().toggleBold().run()}><Bold /></B>
        <B label="Italic" on={editor.isActive("italic")} cmd={() => editor.chain().focus().toggleItalic().run()}><Italic /></B>
        <B label="Underline" on={editor.isActive("underline")} cmd={() => editor.chain().focus().toggleUnderline().run()}><U /></B>
        <B label="Highlight" on={editor.isActive("highlight")} cmd={() => editor.chain().focus().toggleHighlight({ color: "#fde68a" }).run()}><Highlighter /></B>
        <B label="Link" on={editor.isActive("link")} cmd={() => setLink(editor)}><Link2 /></B>
        <B label="Comment" cmd={() => window.dispatchEvent(new CustomEvent("wigmore:comment", { detail: { text: editor.state.doc.textBetween(editor.state.selection.from, editor.state.selection.to, " "), from: editor.state.selection.from, to: editor.state.selection.to } }))}><Plus /></B>
      </div></BubbleMenu>}
    {editable && <BubbleMenu editor={editor} pluginKey="tableMenu" shouldShow={({ editor: e }) => e.isActive("table") && e.isEditable} options={{ placement: "top-start" }}>
      <div className="bubble" role="toolbar" aria-label="Table">
        {[["+ Row", () => editor.chain().focus().addRowAfter().run()], ["− Row", () => editor.chain().focus().deleteRow().run()], ["+ Col", () => editor.chain().focus().addColumnAfter().run()], ["− Col", () => editor.chain().focus().deleteColumn().run()],
          ["Merge", () => editor.chain().focus().mergeCells().run()], ["Split", () => editor.chain().focus().splitCell().run()], ["Header row", () => editor.chain().focus().toggleHeaderRow().run()],
          ["Shade", () => editor.chain().focus().setCellAttribute("backgroundColor", "#f1ede4").run()], ["Clear shade", () => editor.chain().focus().setCellAttribute("backgroundColor", null).run()], ["Delete table", () => editor.chain().focus().deleteTable().run()]].map(([l, f]: any) =>
          <button key={l} type="button" className="txt" onMouseDown={e => { e.preventDefault(); f(); }}>{l}</button>)}
      </div></BubbleMenu>}
    <div ref={setFitEl} className="page-zoom" data-fit={fit.toFixed(2)} style={{ zoom }}>
      <div className={`sheet${paginate ? " paginated" : ""}`} data-testid="sheet" data-pages={paginate ? pages : undefined} style={{ width: dims.w, minHeight: dims.h, padding: pad, background: page.background || "#fff", fontFamily: page.font_family || undefined, ["--page-h" as any]: `${dims.h}px`, ["--pg-bleed" as any]: `${pad}px` }}>
        {page.watermark_text && <div className="sheet-wm" aria-hidden>{page.watermark_text}</div>}
        {page.header_text && <div className="sheet-hf top" style={{ left: pad, right: pad }}>{page.header_text}</div>}
        <EditorContent editor={editor} />
        <div className="sheet-hf bottom" style={{ left: pad, right: pad }}>{paginate ? (page.footer_text ? page.footer_text.replace("{page}", String(pages)).replace("{pages}", String(pages)) : page.page_numbers === false ? "" : `Page ${pages} of ${pages}`)
          : page.footer_text ? page.footer_text.replace("{page}", "1").replace("{pages}", "n") : page.page_numbers === false ? "" : "Page 1 of n"}</div>
      </div>
    </div>
  </div>;
});

const B = ({ on, cmd, children, label, disabled }: any) => <button type="button" className={on ? "on" : ""} disabled={disabled} onMouseDown={e => { e.preventDefault(); cmd(); }} title={label} aria-label={label} aria-pressed={!!on}>{children}</button>;
function setLink(editor: any) { const prev = editor.getAttributes("link").href || ""; const url = window.prompt("Link URL (leave empty to remove)", prev); if (url === null) return; if (!url) editor.chain().focus().unsetLink().run(); else if (/^(https?:|mailto:|tel:)/i.test(url) || !/^[a-z]+:/i.test(url)) editor.chain().focus().extendMarkRange("link").setLink({ href: /^[a-z]+:/i.test(url) ? url : `https://${url}` }).run(); }
function pickImage(editor: any) { const i = document.createElement("input"); i.type = "file"; i.accept = "image/png,image/jpeg,image/gif,image/webp"; i.onchange = async () => { const f = i.files?.[0]; if (!f) return; try { const url = await uploadImage(f); editor.chain().focus().insertContent({ type: "image", attrs: { src: url, alt: f.name.replace(/\.[^.]+$/, "") } }).run(); } catch (e: any) { alert(e.message); } }; i.click(); }

function Toolbar({ editor, onFind, suggesting, onSuggesting }: { editor: any; onFind: () => void; suggesting?: boolean; onSuggesting?: (on: boolean) => void }) {
  const s = useEditorState({ editor, selector: ({ editor: e }) => ({
    block: e.isActive("heading", { level: 1 }) ? "h1" : e.isActive("heading", { level: 2 }) ? "h2" : e.isActive("heading", { level: 3 }) ? "h3" : e.isActive("heading", { level: 4 }) ? "h4" : "p",
    font: e.getAttributes("textStyle").fontFamily || "", size: e.getAttributes("textStyle").fontSize || "", lh: e.getAttributes("paragraph").lineHeight || e.getAttributes("textStyle").lineHeight || "",
    bold: e.isActive("bold"), italic: e.isActive("italic"), underline: e.isActive("underline"), strike: e.isActive("strike"), sub: e.isActive("subscript"), sup: e.isActive("superscript"), code: e.isActive("code"), hl: e.isActive("highlight"), link: e.isActive("link"),
    ul: e.isActive("bulletList"), ol: e.isActive("orderedList"), task: e.isActive("taskList"), quote: e.isActive("blockquote"),
    al: ["left", "center", "right", "justify"].find(a => e.isActive({ textAlign: a })) || "", undo: e.can().undo?.() ?? true, redo: e.can().redo?.() ?? true }) });
  const setBlock = (v: string) => { const c = editor.chain().focus(); v === "p" ? c.setParagraph().run() : c.toggleHeading({ level: Number(v[1]) as any }).run(); };
  return <div className="etoolbar" role="toolbar" aria-label="Formatting">
    <B label="Undo (Ctrl+Z)" disabled={!s.undo} cmd={() => editor.chain().focus().undo().run()}><Undo2 /></B><B label="Redo (Ctrl+Shift+Z)" disabled={!s.redo} cmd={() => editor.chain().focus().redo().run()}><Redo2 /></B><span className="sep" />
    <select className="tsel" aria-label="Text style" value={s.block} onChange={e => setBlock(e.target.value)}><option value="p">Paragraph</option><option value="h1">Title</option><option value="h2">Heading</option><option value="h3">Subheading</option><option value="h4">Heading 4</option></select>
    <select className="tsel" aria-label="Font" value={s.font} onChange={e => e.target.value ? editor.chain().focus().setFontFamily(e.target.value).run() : editor.chain().focus().unsetFontFamily().run()}>{FONTS.map(([l, v]) => <option key={l} value={v}>{l}</option>)}</select>
    <select className="tsel narrow" aria-label="Font size" value={s.size} onChange={e => e.target.value ? editor.chain().focus().setFontSize(e.target.value).run() : editor.chain().focus().unsetFontSize().run()}>{SIZES.map(v => <option key={v} value={v}>{v || "Size"}</option>)}</select>
    <span className="sep" />
    <B label="Bold (Ctrl+B)" on={s.bold} cmd={() => editor.chain().focus().toggleBold().run()}><Bold /></B><B label="Italic (Ctrl+I)" on={s.italic} cmd={() => editor.chain().focus().toggleItalic().run()}><Italic /></B>
    <B label="Underline (Ctrl+U)" on={s.underline} cmd={() => editor.chain().focus().toggleUnderline().run()}><U /></B><B label="Strikethrough" on={s.strike} cmd={() => editor.chain().focus().toggleStrike().run()}><Strikethrough /></B>
    <B label="Subscript" on={s.sub} cmd={() => editor.chain().focus().toggleSubscript().run()}><SubI /></B><B label="Superscript" on={s.sup} cmd={() => editor.chain().focus().toggleSuperscript().run()}><SupI /></B><B label="Inline code" on={s.code} cmd={() => editor.chain().focus().toggleCode().run()}><Code /></B>
    <label className="tcolor" title="Text colour"><span style={{ borderBottomColor: editor.getAttributes("textStyle").color || "#1b1d1c" }}>A</span><input type="color" aria-label="Text colour" onChange={e => editor.chain().focus().setColor(e.target.value).run()} /></label>
    <label className="tcolor" title="Highlight colour"><Highlighter size={14} /><input type="color" aria-label="Highlight colour" defaultValue="#fde68a" onChange={e => editor.chain().focus().setHighlight({ color: e.target.value }).run()} /></label>
    <B label="Clear formatting" cmd={() => editor.chain().focus().unsetAllMarks().clearNodes().run()}><RemoveFormatting /></B>
    <span className="sep" />
    <B label="Align left" on={s.al === "left"} cmd={() => editor.chain().focus().setTextAlign("left").run()}><AlignLeft /></B><B label="Align centre" on={s.al === "center"} cmd={() => editor.chain().focus().setTextAlign("center").run()}><AlignCenter /></B>
    <B label="Align right" on={s.al === "right"} cmd={() => editor.chain().focus().setTextAlign("right").run()}><AlignRight /></B><B label="Justify" on={s.al === "justify"} cmd={() => editor.chain().focus().setTextAlign("justify").run()}><AlignJustify /></B>
    <select className="tsel narrow" aria-label="Line spacing" value={s.lh} onChange={e => e.target.value ? editor.chain().focus().setLineHeight(e.target.value).run() : editor.chain().focus().unsetLineHeight().run()}>{LINE_HEIGHTS.map(v => <option key={v} value={v}>{v ? `${v}×` : "Spacing"}</option>)}</select>
    <span className="sep" />
    <B label="Bullet list" on={s.ul} cmd={() => editor.chain().focus().toggleBulletList().run()}><List /></B><B label="Numbered list" on={s.ol} cmd={() => editor.chain().focus().toggleOrderedList().run()}><ListOrdered /></B>
    <B label="Checklist" on={s.task} cmd={() => editor.chain().focus().toggleTaskList().run()}><ListChecks /></B><B label="Quote" on={s.quote} cmd={() => editor.chain().focus().toggleBlockquote().run()}><Quote /></B>
    <B label="Code block" on={editor.isActive("codeBlock")} cmd={() => editor.chain().focus().toggleCodeBlock().run()}><Code2 /></B>
    <B label="Collapsible section" cmd={() => editor.chain().focus().setDetails().run()}><ChevronsDownUp /></B>
    <B label="Formula" cmd={() => { const l = prompt("LaTeX formula", "\\frac{a}{b}"); if (l) editor.chain().focus().insertInlineMath({ latex: l }).run(); }}><Sigma /></B>
    <B label="Show invisible characters" on={!!(editor.storage as any).invisibleCharacters?.visibility?.()} cmd={() => editor.commands.toggleInvisibleCharacters()}><Pilcrow /></B>
    <span className="sep" />
    <B label="Link (Ctrl+K)" on={s.link} cmd={() => setLink(editor)}><Link2 /></B><B label="Image" cmd={() => pickImage(editor)}><ImageIcon /></B>
    <B label="Insert table" cmd={() => editor.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run()}><TableIcon /></B><B label="Divider" cmd={() => editor.chain().focus().setHorizontalRule().run()}><Minus /></B>
    <select className="tsel" aria-label="Insert merge field" value="" onChange={e => e.target.value && editor.chain().focus().insertContent({ type: "variable", attrs: { name: e.target.value } }).run()}><option value="">{"{{ }} Field"}</option>{MERGE_FIELDS.map(f => <option key={f} value={f}>{f}</option>)}</select>
    <span className="sep" /><B label="Find and replace (Ctrl+F)" cmd={onFind}><Search /></B>
    {onSuggesting && <><span className="sep" /><button type="button" className={`txt mode-toggle ${suggesting ? "on" : ""}`} aria-pressed={!!suggesting} onMouseDown={e => { e.preventDefault(); onSuggesting(!suggesting); }} title="Suggesting: edits are tracked for review">{suggesting ? "Suggesting" : "Editing"}</button></>}
  </div>;
}

function FindBar({ editor, onClose }: { editor: any; onClose: () => void }) {
  const [term, setTerm] = useState(""); const [rep, setRep] = useState(""); const [cs, setCs] = useState(false); const ref = useRef<HTMLInputElement>(null);
  useEffect(() => { ref.current?.focus(); return () => { editor.commands.setSearch(""); }; }, []);
  useEffect(() => { editor.commands.setSearch(term, cs); }, [term, cs]);
  const { n, idx } = useEditorState({ editor, selector: ({ editor: e }) => { const st: any = (e.storage as any).searchReplace; return { n: st?.matches?.length || 0, idx: st?.index || 0 }; } });
  return <div className="findbar" role="search" aria-label="Find and replace">
    <input ref={ref} className="input xs" placeholder="Find" value={term} onChange={e => setTerm(e.target.value)} onKeyDown={e => { if (e.key === "Enter") e.shiftKey ? editor.commands.searchPrev() : editor.commands.searchNext(); if (e.key === "Escape") onClose(); }} aria-label="Find" />
    <span className="tiny muted" data-testid="find-count">{term ? `${n ? idx + 1 : 0} / ${n}` : ""}</span>
    <input className="input xs" placeholder="Replace with" value={rep} onChange={e => setRep(e.target.value)} aria-label="Replace with" />
    <label className="tiny row gap-4"><input type="checkbox" checked={cs} onChange={e => setCs(e.target.checked)} /> Aa</label>
    <button type="button" className="btn xs" onClick={() => editor.commands.searchPrev()}>Prev</button><button type="button" className="btn xs" onClick={() => editor.commands.searchNext()}>Next</button>
    <button type="button" className="btn xs" disabled={!editor.isEditable} onClick={() => editor.commands.replaceCurrent(rep)}>Replace</button><button type="button" className="btn xs" disabled={!editor.isEditable} onClick={() => editor.commands.replaceAll(rep)}>Replace all</button>
    <button type="button" className="btn xs ghost" onClick={onClose} aria-label="Close find">✕</button>
  </div>;
}

/** Move a heading's whole section (the heading and everything up to the next heading of the same
 *  or a higher level) so it starts before the heading at `beforePos`. Used by Outline drag-and-drop.
 *  Works on top-level headings; returns false when the move is not possible (e.g. into itself). */
export function moveSection(editor: any, fromPos: number, beforePos: number): boolean {
  if (!editor) return false; const doc = editor.state.doc;
  const tops: { pos: number; node: any }[] = []; doc.forEach((node: any, pos: number) => tops.push({ pos, node }));
  const fi = tops.findIndex(t => t.pos === fromPos && t.node.type.name === "heading"); const ti = tops.findIndex(t => t.pos === beforePos);
  if (fi < 0 || ti < 0 || fi === ti) return false;
  const level = tops[fi].node.attrs.level; let ei = fi + 1;
  while (ei < tops.length && !(tops[ei].node.type.name === "heading" && tops[ei].node.attrs.level <= level)) ei++;
  if (ti > fi && ti < ei) return false; // target inside the moving section
  const start = tops[fi].pos; const end = ei < tops.length ? tops[ei].pos : doc.content.size;
  const slice = doc.slice(start, end); const tr = editor.state.tr.delete(start, end);
  tr.insert(tr.mapping.map(tops[ti].pos), slice.content);
  editor.view.dispatch(tr.scrollIntoView()); return true;
}
