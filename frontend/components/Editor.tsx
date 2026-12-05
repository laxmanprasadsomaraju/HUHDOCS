"use client";
import React, { useEffect, useImperativeHandle, forwardRef } from "react";
import { EditorContent, useEditor, Node, mergeAttributes, NodeViewWrapper, NodeViewContent, ReactNodeViewRenderer } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { TableKit } from "@tiptap/extension-table";
import TextAlign from "@tiptap/extension-text-align";
import Image from "@tiptap/extension-image";
import Placeholder from "@tiptap/extension-placeholder";
import { TextStyle } from "@tiptap/extension-text-style";
import { Color } from "@tiptap/extension-color";
import Highlight from "@tiptap/extension-highlight";
import { Bold, Italic, Underline as U, Strikethrough, Heading1, Heading2, Heading3, List, ListOrdered, AlignLeft, AlignCenter, AlignRight, Undo2, Redo2, Table as TableIcon, Minus, Quote, Highlighter } from "lucide-react";

// ── Custom block nodes (schema mirrors the backend renderer in render.rs) ──
const card = (kind: string, render: (p: any) => React.ReactNode) => (props: any) => <NodeViewWrapper><div className={`node-card ${props.selected ? "sel" : ""}`} contentEditable={false} data-drag-handle><div className="k">{kind}</div>{render(props)}</div></NodeViewWrapper>;

export const SignatureField = Node.create({ name: "signatureField", group: "block", atom: true, draggable: true,
  addAttributes: () => ({ role: { default: "Signer" } }), parseHTML: () => [{ tag: "div[data-signature]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-signature": "" })],
  addNodeView() { return ReactNodeViewRenderer(card("Signature", p => <><div className="sig-line" /><input className="input" style={{ height: 26, width: 240, marginTop: 6 }} value={p.node.attrs.role} onChange={e => p.updateAttributes({ role: e.target.value })} aria-label="Signer role" /></>)); } });
export const PricingTable = Node.create({ name: "pricingTable", group: "block", atom: true, draggable: true,
  addAttributes: () => ({ rows: { default: [] }, total: { default: "" }, quote_id: { default: null } }), parseHTML: () => [{ tag: "div[data-pricing]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-pricing": "" })],
  addNodeView() { return ReactNodeViewRenderer(card("Pricing table · calculated by the quote engine", p => (p.node.attrs.rows || []).length === 0 ? <div className="muted">Link an approved quote to fill this table. Prices are never typed by hand.</div> :
    <table style={{ width: "100%", borderCollapse: "collapse" }}><thead><tr>{["Item", "Qty", "Unit", "Amount"].map(h => <th key={h} style={{ textAlign: "left", borderBottom: "1px solid #ccc", padding: 4 }}>{h}</th>)}</tr></thead><tbody>{p.node.attrs.rows.map((r: string[], i: number) => <tr key={i}>{r.map((c, j) => <td key={j} style={{ padding: 4, borderBottom: "1px solid #eee" }}>{c}</td>)}</tr>)}<tr><td colSpan={3} style={{ padding: 4, fontWeight: 600 }}>Total</td><td style={{ padding: 4, fontWeight: 600 }}>{p.node.attrs.total}</td></tr></tbody></table>)); } });
export const PageBreak = Node.create({ name: "pageBreak", group: "block", atom: true, parseHTML: () => [{ tag: "div[data-page-break]" }], renderHTML: () => ["div", { "data-page-break": "", class: "page-break" }] });
export const PaymentBlock = Node.create({ name: "paymentBlock", group: "block", atom: true, draggable: true, addAttributes: () => ({ amount: { default: null } }), parseHTML: () => [{ tag: "div[data-payment]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-payment": "" })],
  addNodeView() { return ReactNodeViewRenderer(card("Payment", () => <div>Recipient pays online after signing. Amount comes from the linked quote's payment schedule.</div>)); } });
export const FormField = Node.create({ name: "formField", group: "block", atom: true, draggable: true, addAttributes: () => ({ label: { default: "Field" }, kind: { default: "text" }, options: { default: "" } }), parseHTML: () => [{ tag: "div[data-form-field]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-form-field": "" })],
  addNodeView() { return ReactNodeViewRenderer(card("Fillable field", p => <div className="row"><select className="select" style={{ width: 130, height: 26 }} value={p.node.attrs.kind} onChange={e => p.updateAttributes({ kind: e.target.value })}>{["text", "date", "checkbox", "dropdown", "attachment"].map(k => <option key={k}>{k}</option>)}</select><input className="input" style={{ height: 26 }} value={p.node.attrs.label} onChange={e => p.updateAttributes({ label: e.target.value })} aria-label="Field label" /></div>)); } });
export const Video = Node.create({ name: "video", group: "block", atom: true, draggable: true, addAttributes: () => ({ src: { default: "" } }), parseHTML: () => [{ tag: "div[data-video]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-video": "" })],
  addNodeView() { return ReactNodeViewRenderer(card("Video (web & deal rooms only)", p => <input className="input" style={{ height: 26 }} placeholder="https://…" value={p.node.attrs.src} onChange={e => p.updateAttributes({ src: e.target.value })} />)); } });
export const Columns = Node.create({ name: "columns", group: "block", content: "column{2,3}", draggable: true, parseHTML: () => [{ tag: "div[data-columns]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-columns": "", style: "display:grid;grid-template-columns:1fr 1fr;gap:24px" }), 0] });
export const Column = Node.create({ name: "column", content: "block+", parseHTML: () => [{ tag: "div[data-column]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-column": "" }), 0] });
export const Conditional = Node.create({ name: "conditional", group: "block", content: "block+", draggable: true, addAttributes: () => ({ variable: { default: "include_section" }, equals: { default: "yes" } }), parseHTML: () => [{ tag: "div[data-conditional]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-conditional": "" }), 0],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <NodeViewWrapper><div className="node-card" style={{ borderStyle: "dashed" }}><div className="k" contentEditable={false}>Shown only when <input value={p.node.attrs.variable} onChange={e => p.updateAttributes({ variable: e.target.value })} style={{ width: 120, border: "1px solid #ddd", borderRadius: 3, fontSize: 11 }} /> = <input value={p.node.attrs.equals} onChange={e => p.updateAttributes({ equals: e.target.value })} style={{ width: 70, border: "1px solid #ddd", borderRadius: 3, fontSize: 11 }} /></div><NodeViewContent /></div></NodeViewWrapper>); } });
export const Variable = Node.create({ name: "variable", group: "inline", inline: true, atom: true, addAttributes: () => ({ name: { default: "client.company" } }), parseHTML: () => [{ tag: "span[data-variable]" }],
  renderHTML: ({ node, HTMLAttributes }) => ["span", mergeAttributes(HTMLAttributes, { "data-variable": "", class: "var" }), `{{${node.attrs.name}}}`] });

export const BLOCKS: { key: string; label: string; content: any }[] = [
  { key: "h2", label: "Heading", content: { type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: "Section heading" }] } },
  { key: "p", label: "Paragraph", content: { type: "paragraph", content: [{ type: "text", text: "Write something…" }] } },
  { key: "list", label: "Bullet list", content: { type: "bulletList", content: [{ type: "listItem", content: [{ type: "paragraph", content: [{ type: "text", text: "Item" }] }] }] } },
  { key: "table", label: "Table", content: { type: "table", content: [0, 1, 2].map(r => ({ type: "tableRow", content: [0, 1, 2].map(c => ({ type: r === 0 ? "tableHeader" : "tableCell", content: [{ type: "paragraph", content: r === 0 ? [{ type: "text", text: `Column ${c + 1}` }] : [] }] })) })) } },
  { key: "columns", label: "Two columns", content: { type: "columns", content: [0, 1].map(i => ({ type: "column", content: [{ type: "paragraph", content: [{ type: "text", text: `Column ${i + 1}` }] }] })) } },
  { key: "image", label: "Image", content: { type: "image", attrs: { src: "https://images.unsplash.com/photo-1497366216548-37526070297c?w=1200", alt: "Office" } } },
  { key: "video", label: "Video embed", content: { type: "video", attrs: { src: "" } } },
  { key: "pricing", label: "Pricing table", content: { type: "pricingTable", attrs: { rows: [], total: "" } } },
  { key: "signature", label: "Signature", content: { type: "signatureField", attrs: { role: "Client signature" } } },
  { key: "field", label: "Fillable field", content: { type: "formField", attrs: { label: "PO number", kind: "text" } } },
  { key: "payment", label: "Payment", content: { type: "paymentBlock" } },
  { key: "conditional", label: "Conditional section", content: { type: "conditional", attrs: { variable: "include_case_study", equals: "yes" }, content: [{ type: "paragraph", content: [{ type: "text", text: "Visible only when the condition matches." }] }] } },
  { key: "var", label: "Merge field", content: { type: "paragraph", content: [{ type: "variable", attrs: { name: "client.company" } }] } },
  { key: "hr", label: "Divider", content: { type: "horizontalRule" } },
  { key: "break", label: "Page break", content: { type: "pageBreak" } },
];

export type EditorHandle = { insert: (content: any, pos?: number) => void; editor: any };

export const DocEditor = forwardRef<EditorHandle, { content: any; editable: boolean; onChange: (json: any) => void; pageSize: string; margin: number; bg?: string }>(function DocEditor({ content, editable, onChange, pageSize, margin, bg }, ref) {
  const editor = useEditor({
    immediatelyRender: false,
    extensions: [StarterKit.configure({ link: { openOnClick: false } }), TableKit.configure({ table: { resizable: true } }), TextAlign.configure({ types: ["heading", "paragraph"] }), Image, Placeholder.configure({ placeholder: "Start writing, or drag a block from the left…" }), TextStyle, Color, Highlight,
      SignatureField, PricingTable, PageBreak, PaymentBlock, FormField, Video, Columns, Column, Conditional, Variable],
    content, editable,
    onUpdate: ({ editor, transaction }) => { if (editor.isEditable && transaction.docChanged) onChange(editor.getJSON()); },
    editorProps: { handleDrop: (view, event) => {
      const key = event.dataTransfer?.getData("application/x-wigmore-block"); if (!key) return false;
      const b = BLOCKS.find(x => x.key === key); const pos = view.posAtCoords({ left: event.clientX, top: event.clientY });
      if (b && pos) { event.preventDefault(); editorRef.current?.chain().focus().insertContentAt(pos.pos, b.content).run(); return true; } return false; } },
  });
  const editorRef = React.useRef<any>(null); editorRef.current = editor;
  useEffect(() => { editor?.setEditable(editable); }, [editable, editor]);
  useImperativeHandle(ref, () => ({ editor, insert: (c: any, pos?: number) => { if (!editor) return; pos !== undefined ? editor.chain().focus().insertContentAt(pos, c).run() : editor.chain().focus().insertContent(c).run(); } }), [editor]);
  if (!editor) return <div className={`sheet ${pageSize === "Letter" ? "letter" : "a4"}`} style={{ padding: margin * 3.78 }}><div className="skeleton" style={{ width: "60%" }} /></div>;
  const B = ({ on, cmd, children, label }: any) => <button type="button" className={on ? "on" : ""} onMouseDown={e => { e.preventDefault(); cmd(); }} title={label} aria-label={label}>{children}</button>;
  return <div>
    {editable && <div className="etoolbar" role="toolbar" aria-label="Formatting">
      <B label="Undo" cmd={() => editor.chain().focus().undo().run()}><Undo2 /></B><B label="Redo" cmd={() => editor.chain().focus().redo().run()}><Redo2 /></B><span className="sep" />
      <B label="Heading 1" on={editor.isActive("heading", { level: 1 })} cmd={() => editor.chain().focus().toggleHeading({ level: 1 }).run()}><Heading1 /></B>
      <B label="Heading 2" on={editor.isActive("heading", { level: 2 })} cmd={() => editor.chain().focus().toggleHeading({ level: 2 }).run()}><Heading2 /></B>
      <B label="Heading 3" on={editor.isActive("heading", { level: 3 })} cmd={() => editor.chain().focus().toggleHeading({ level: 3 }).run()}><Heading3 /></B><span className="sep" />
      <B label="Bold" on={editor.isActive("bold")} cmd={() => editor.chain().focus().toggleBold().run()}><Bold /></B><B label="Italic" on={editor.isActive("italic")} cmd={() => editor.chain().focus().toggleItalic().run()}><Italic /></B>
      <B label="Underline" on={editor.isActive("underline")} cmd={() => editor.chain().focus().toggleUnderline().run()}><U /></B><B label="Strike" on={editor.isActive("strike")} cmd={() => editor.chain().focus().toggleStrike().run()}><Strikethrough /></B>
      <B label="Highlight" on={editor.isActive("highlight")} cmd={() => editor.chain().focus().toggleHighlight().run()}><Highlighter /></B><span className="sep" />
      <B label="Bullet list" on={editor.isActive("bulletList")} cmd={() => editor.chain().focus().toggleBulletList().run()}><List /></B><B label="Numbered list" on={editor.isActive("orderedList")} cmd={() => editor.chain().focus().toggleOrderedList().run()}><ListOrdered /></B>
      <B label="Quote" on={editor.isActive("blockquote")} cmd={() => editor.chain().focus().toggleBlockquote().run()}><Quote /></B><span className="sep" />
      <B label="Align left" on={editor.isActive({ textAlign: "left" })} cmd={() => editor.chain().focus().setTextAlign("left").run()}><AlignLeft /></B><B label="Align centre" on={editor.isActive({ textAlign: "center" })} cmd={() => editor.chain().focus().setTextAlign("center").run()}><AlignCenter /></B><B label="Align right" on={editor.isActive({ textAlign: "right" })} cmd={() => editor.chain().focus().setTextAlign("right").run()}><AlignRight /></B><span className="sep" />
      <B label="Insert table" cmd={() => editor.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run()}><TableIcon /></B><B label="Divider" cmd={() => editor.chain().focus().setHorizontalRule().run()}><Minus /></B>
      <input type="color" aria-label="Text colour" title="Text colour" style={{ width: 28, height: 28, border: 0, background: "transparent", cursor: "pointer" }} onChange={e => editor.chain().focus().setColor(e.target.value).run()} />
    </div>}
    <div className={`sheet ${pageSize === "Letter" ? "letter" : "a4"}`} style={{ padding: `${margin * 3.78}px`, background: bg || "#fff" }}><EditorContent editor={editor} /></div>
  </div>;
});
