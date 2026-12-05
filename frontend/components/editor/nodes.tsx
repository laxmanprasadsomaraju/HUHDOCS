"use client";
// Wigmore business blocks for Tiptap. The JSON schema of every node mirrors the backend
// renderers (backend/src/richhtml.rs for Gotenberg/preview, render.rs for the fallback PDF).
import React, { useEffect, useRef, useState } from "react";
import { Node, mergeAttributes, NodeViewWrapper, NodeViewContent, ReactNodeViewRenderer } from "@tiptap/react";
import { api, money } from "@/lib/api";

const ROLES = ["Client", "Signer 1", "Signer 2", "Sender", "Witness"];
const Wrap = ({ kind, selected, children, tone }: any) => <NodeViewWrapper><div className={`node-card ${selected ? "sel" : ""} ${tone || ""}`} contentEditable={false} data-drag-handle><div className="k">{kind}</div>{children}</div></NodeViewWrapper>;
const RoleSelect = ({ value, onChange, editable }: any) => <select className="select xs" disabled={!editable} value={value} onChange={e => onChange(e.target.value)} aria-label="Assigned recipient">{Array.from(new Set([value, ...ROLES])).map(r => <option key={r}>{r}</option>)}</select>;
const Req = ({ value, onChange, editable }: any) => <label className="tiny row gap-4"><input type="checkbox" disabled={!editable} checked={!!value} onChange={e => onChange(e.target.checked)} /> Required</label>;

function attr(name: string, def: any, opts: { json?: boolean } = {}) {
  return { [name]: { default: def, parseHTML: (el: HTMLElement) => { const v = el.getAttribute(`data-${name}`); if (v === null) return def; if (opts.json) { try { return JSON.parse(v); } catch { return def; } } return v === "true" ? true : v === "false" ? false : v; },
    renderHTML: (a: any) => a[name] === null || a[name] === undefined ? {} : { [`data-${name}`]: opts.json ? JSON.stringify(a[name]) : String(a[name]) } } };
}

export const SignatureField = Node.create({ name: "signatureField", group: "block", atom: true, draggable: true, selectable: true,
  addAttributes: () => ({ ...attr("role", "Client"), ...attr("required", true), signedBy: { default: null }, signedDetail: { default: null }, image: { default: null } }),
  parseHTML: () => [{ tag: "div[data-signature]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-signature": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <Wrap kind="Signature" selected={p.selected} tone="sig-card">
    {p.node.attrs.signedBy ? <div><div className="sig-script">{p.node.attrs.signedBy}</div><div className="tiny muted">{p.node.attrs.signedDetail}</div></div> : <div className="sig-line" />}
    <div className="row gap-8 mt-8"><span className="tiny muted">Signer</span><RoleSelect editable={p.editor.isEditable} value={p.node.attrs.role} onChange={(v: string) => p.updateAttributes({ role: v })} /><Req editable={p.editor.isEditable} value={p.node.attrs.required} onChange={(v: boolean) => p.updateAttributes({ required: v })} /></div></Wrap>); } });

export const InitialsField = Node.create({ name: "initialsField", group: "block", atom: true, draggable: true,
  addAttributes: () => ({ ...attr("role", "Client"), ...attr("required", true), signedBy: { default: null }, signedDetail: { default: null } }),
  parseHTML: () => [{ tag: "div[data-initials]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-initials": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <Wrap kind="Initials" selected={p.selected}><div className="row gap-8"><div className="initials-box">{p.node.attrs.signedBy || ""}</div><RoleSelect editable={p.editor.isEditable} value={p.node.attrs.role} onChange={(v: string) => p.updateAttributes({ role: v })} /><Req editable={p.editor.isEditable} value={p.node.attrs.required} onChange={(v: boolean) => p.updateAttributes({ required: v })} /></div></Wrap>); } });

export const FIELD_KINDS = ["text", "date", "number", "email", "checkbox", "dropdown", "attachment"] as const;
export function validateField(a: any): string | null {
  if (!a.label?.trim()) return "Label is required";
  if (a.kind === "dropdown" && String(a.options || "").split(",").map((s: string) => s.trim()).filter(Boolean).length < 2) return "Dropdown needs at least two options";
  return null;
}
export const FormField = Node.create({ name: "formField", group: "block", atom: true, draggable: true,
  addAttributes: () => ({ ...attr("label", "Field"), ...attr("kind", "text"), ...attr("options", ""), ...attr("required", false), ...attr("role", "Client"), ...attr("placeholder", ""), value: { default: null } }),
  parseHTML: () => [{ tag: "div[data-form-field]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-form-field": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => { const a = p.node.attrs; const ed = p.editor.isEditable; const err = validateField(a);
    return <Wrap kind={`Field · ${a.kind}`} selected={p.selected}>
      <div className="row gap-8 wrap"><select className="select xs" disabled={!ed} value={a.kind} onChange={e => p.updateAttributes({ kind: e.target.value })} aria-label="Field type">{FIELD_KINDS.map(k => <option key={k}>{k}</option>)}</select>
        <input className="input xs" style={{ width: 180 }} disabled={!ed} value={a.label} onChange={e => p.updateAttributes({ label: e.target.value })} aria-label="Field label" />
        {a.kind === "dropdown" && <input className="input xs" style={{ width: 200 }} disabled={!ed} placeholder="Option A, Option B" value={a.options} onChange={e => p.updateAttributes({ options: e.target.value })} aria-label="Dropdown options" />}
        <RoleSelect editable={ed} value={a.role} onChange={(v: string) => p.updateAttributes({ role: v })} /><Req editable={ed} value={a.required} onChange={(v: boolean) => p.updateAttributes({ required: v })} /></div>
      {err && <div className="tiny" style={{ color: "var(--bad)", marginTop: 4 }}>{err}</div>}</Wrap>; }); } });

/** Pricing table: rows always come from the CPQ engine via a linked quote, never typed. */
export const PricingTable = Node.create({ name: "pricingTable", group: "block", atom: true, draggable: true,
  addAttributes: () => ({ rows: { default: [] }, total: { default: "" }, quote_id: { default: null }, note: { default: null }, optional: { default: [] } }),
  parseHTML: () => [{ tag: "div[data-pricing]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-pricing": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <Wrap kind="Pricing table · calculated by the quote engine" selected={p.selected}><PricingBody p={p} /></Wrap>); } });

export function quoteToPricing(q: any) {
  const out = q.output || q.result || {}; const cur = q.currency || out.currency || "EUR";
  const lines = out.lines || [];
  const rows = lines.map((l: any) => [l.name || l.product_name || "Item", String(l.quantity ?? l.qty ?? 1), money(l.unit_price ?? l.list_price ?? 0, cur), money(l.line_total ?? l.total ?? l.amount ?? 0, cur)]);
  const total = money(out.grand_total ?? out.total ?? q.total ?? 0, cur);
  const optional = lines.filter((l: any) => l.optional).map((l: any) => l.name);
  return { rows, total, quote_id: q.id, note: `Quote ${q.number || q.id?.slice(0, 8)} · ${q.status}${out.engine_version ? " · " + out.engine_version : ""}`, optional };
}
function PricingBody({ p }: any) {
  const [quotes, setQuotes] = useState<any[] | null>(null); const a = p.node.attrs;
  const link = async (id: string) => { const a2: any = await api(`/quotes/${id}/pricing-table`); p.updateAttributes({ rows: a2.rows, total: a2.total, quote_id: a2.quote_id, optional: a2.optional, note: a2.note }); setQuotes(null); };
  return <div>
    {(a.rows || []).length === 0 ? <div className="muted">Link a quote to fill this table. Prices are never typed by hand.</div> :
      <table className="mini-table"><thead><tr><th>Item</th><th>Qty</th><th>Unit</th><th>Amount</th></tr></thead><tbody>{a.rows.map((r: string[], i: number) => <tr key={i}>{r.map((c, j) => <td key={j}>{c}{j === 0 && (a.optional || []).includes(c) ? <span className="badge plain" style={{ marginLeft: 6 }}>optional</span> : null}</td>)}</tr>)}
        <tr><td colSpan={3}><strong>Total</strong></td><td><strong>{a.total}</strong></td></tr></tbody></table>}
    {a.note && <div className="tiny muted mt-8">{a.note}</div>}
    {p.editor.isEditable && <div className="mt-8">{quotes === null ? <button className="btn sm" onClick={async () => { const r: any = await api("/quotes"); setQuotes(r.items || r); }}>{a.quote_id ? "Change quote" : "Link quote…"}</button> :
      <select className="select xs" autoFocus onChange={e => e.target.value && link(e.target.value)} defaultValue=""><option value="">Choose a quote</option>{quotes.map(q => <option key={q.id} value={q.id}>{q.number || q.id.slice(0, 8)} · {q.title || q.name || ""} · {q.status}</option>)}</select>}</div>}
  </div>;
}

export const PaymentBlock = Node.create({ name: "paymentBlock", group: "block", atom: true, draggable: true, addAttributes: () => ({ amount: { default: null } }),
  parseHTML: () => [{ tag: "div[data-payment]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-payment": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <Wrap kind="Payment" selected={p.selected}><div>Recipient pays online after signing. The amount comes from the linked quote's payment schedule (deposit first).</div></Wrap>); } });

export const ApprovalBlock = Node.create({ name: "approvalBlock", group: "block", atom: true, draggable: true,
  addAttributes: () => ({ ...attr("approver", "Sales manager"), decision: { default: null }, decidedAt: { default: null } }),
  parseHTML: () => [{ tag: "div[data-approval]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-approval": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <Wrap kind="Internal approval" selected={p.selected}><div className="row gap-8"><span className="small">Approver role</span><input className="input xs" disabled={!p.editor.isEditable} value={p.node.attrs.approver} onChange={e => p.updateAttributes({ approver: e.target.value })} aria-label="Approver" />
    {p.node.attrs.decision && <span className="badge">{p.node.attrs.decision}</span>}</div><div className="tiny muted mt-8">Not shown to recipients until decided. Sending is blocked while approval is pending.</div></Wrap>); } });

function embedUrl(src: string): string | null {
  const y = src.match(/(?:youtube\.com\/watch\?v=|youtu\.be\/)([\w-]{11})/); if (y) return `https://www.youtube-nocookie.com/embed/${y[1]}`;
  const v = src.match(/vimeo\.com\/(\d+)/); if (v) return `https://player.vimeo.com/video/${v[1]}`; return null;
}
export const Video = Node.create({ name: "video", group: "block", atom: true, draggable: true, addAttributes: () => ({ ...attr("src", "") }),
  parseHTML: () => [{ tag: "div[data-video]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-video": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => { const e = embedUrl(p.node.attrs.src || ""); return <Wrap kind="Video (web, signing view & deal rooms; a link in PDF)" selected={p.selected}>
    <input className="input xs" disabled={!p.editor.isEditable} placeholder="YouTube or Vimeo URL" value={p.node.attrs.src} onChange={ev => p.updateAttributes({ src: ev.target.value })} aria-label="Video URL" />
    {e && <iframe className="mt-8" src={e} title="Video preview" style={{ width: "100%", aspectRatio: "16/9", border: 0, borderRadius: 4 }} allow="encrypted-media; picture-in-picture" sandbox="allow-scripts allow-same-origin allow-presentation" />}</Wrap>; }); } });

export const Columns = Node.create({ name: "columns", group: "block", content: "column{2,4}", draggable: true, defining: true, isolating: true,
  addAttributes: () => ({ ...attr("widths", null) }),
  parseHTML: () => [{ tag: "div[data-columns]" }],
  renderHTML: ({ HTMLAttributes, node }) => ["div", mergeAttributes(HTMLAttributes, { "data-columns": "", class: "doc-cols", style: `grid-template-columns:${node.attrs.widths || Array(node.childCount).fill("1fr").join(" ")}` }), 0] });
export const Column = Node.create({ name: "column", content: "block+", isolating: true, parseHTML: () => [{ tag: "div[data-column]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-column": "", class: "doc-col" }), 0] });

export const Conditional = Node.create({ name: "conditional", group: "block", content: "block+", draggable: true,
  addAttributes: () => ({ ...attr("variable", "include_section"), ...attr("equals", "yes") }),
  parseHTML: () => [{ tag: "div[data-conditional]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-conditional": "" }), 0],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <NodeViewWrapper><div className="node-card cond"><div className="k" contentEditable={false}>Shown only when <input className="input xs" disabled={!p.editor.isEditable} value={p.node.attrs.variable} onChange={e => p.updateAttributes({ variable: e.target.value })} style={{ width: 140 }} aria-label="Condition variable" /> = <input className="input xs" disabled={!p.editor.isEditable} value={p.node.attrs.equals} onChange={e => p.updateAttributes({ equals: e.target.value })} style={{ width: 80 }} aria-label="Condition value" /></div><NodeViewContent /></div></NodeViewWrapper>); } });

export const MERGE_FIELDS = ["client.company", "client.name", "client.email", "client.address", "client.vat", "sender.name", "sender.company", "sender.email", "deal.name", "deal.amount", "deal.close_date", "quote.number", "quote.total", "quote.valid_until", "document.date", "document.expires"];
export const Variable = Node.create({ name: "variable", group: "inline", inline: true, atom: true, addAttributes: () => ({ ...attr("name", "client.company") }),
  parseHTML: () => [{ tag: "span[data-variable]" }],
  renderHTML: ({ node, HTMLAttributes }) => ["span", mergeAttributes(HTMLAttributes, { "data-variable": "", class: "var" }), `{{${node.attrs.name}}}`],
  renderText: ({ node }) => `{{${node.attrs.name}}}`,
  addNodeView() { return ReactNodeViewRenderer((p: any) => <NodeViewWrapper as="span" className="var" contentEditable={false}>{p.editor.isEditable ? <select className="var-select" value={p.node.attrs.name} onChange={e => p.updateAttributes({ name: e.target.value })} aria-label="Merge field">{Array.from(new Set([p.node.attrs.name, ...MERGE_FIELDS])).map(f => <option key={f} value={f}>{`{{${f}}}`}</option>)}</select> : `{{${p.node.attrs.name}}}`}</NodeViewWrapper>); } });

export const PageBreak = Node.create({ name: "pageBreak", group: "block", atom: true, parseHTML: () => [{ tag: "div[data-page-break]" }], renderHTML: () => ["div", { "data-page-break": "", class: "page-break" }] });
export const SectionBreak = Node.create({ name: "sectionBreak", group: "block", atom: true, addAttributes: () => ({ ...attr("orientation", "portrait") }),
  parseHTML: () => [{ tag: "div[data-section-break]" }], renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-section-break": "" })],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <NodeViewWrapper><div className="section-break" contentEditable={false}><span>Section break · next pages</span><select className="select xs" disabled={!p.editor.isEditable} value={p.node.attrs.orientation} onChange={e => p.updateAttributes({ orientation: e.target.value })} aria-label="Section orientation"><option value="portrait">Portrait</option><option value="landscape">Landscape</option></select></div></NodeViewWrapper>); } });

export const CoverPage = Node.create({ name: "coverPage", group: "block", content: "block+", defining: true, isolating: true, draggable: true,
  addAttributes: () => ({ ...attr("background", "#ffffff"), ...attr("image", null) }),
  parseHTML: () => [{ tag: "section[data-cover]" }], renderHTML: ({ HTMLAttributes }) => ["section", mergeAttributes(HTMLAttributes, { "data-cover": "" }), 0],
  addNodeView() { return ReactNodeViewRenderer((p: any) => <NodeViewWrapper><div className="cover-card" style={{ background: p.node.attrs.background }}>
    <div className="k" contentEditable={false}>Cover page <input type="color" disabled={!p.editor.isEditable} value={p.node.attrs.background || "#ffffff"} onChange={e => p.updateAttributes({ background: e.target.value })} aria-label="Cover background" /> <input className="input xs" disabled={!p.editor.isEditable} placeholder="Cover image URL (optional)" value={p.node.attrs.image || ""} onChange={e => p.updateAttributes({ image: e.target.value || null })} style={{ width: 260 }} aria-label="Cover image" /></div>
    {p.node.attrs.image && <img src={p.node.attrs.image} alt="" className="cover-img" contentEditable={false} />}<NodeViewContent /></div></NodeViewWrapper>); } });

/** Image with drag-to-resize, alignment and caption (rendered as <figure> in PDF/preview). */
export const Figure = Node.create({ name: "image", group: "block", atom: true, draggable: true,
  addAttributes: () => ({ src: { default: null }, alt: { default: "" }, title: { default: null }, width: { default: null, parseHTML: el => Number(el.getAttribute("width")) || null }, ...attr("align", "center"), ...attr("caption", "") }),
  parseHTML: () => [{ tag: "img[src]" }],
  renderHTML: ({ HTMLAttributes }) => ["img", mergeAttributes(HTMLAttributes)],
  addCommands() { return { setImage: (o: any) => ({ commands }: any) => commands.insertContent({ type: this.name, attrs: o }) } as any; },
  addNodeView() { return ReactNodeViewRenderer(FigureView); } });
function FigureView(p: any) {
  const a = p.node.attrs; const ref = useRef<HTMLDivElement>(null); const ed = p.editor.isEditable;
  const start = (e: React.PointerEvent) => { e.preventDefault(); const sx = e.clientX; const sw = ref.current?.offsetWidth || 300;
    const mv = (ev: PointerEvent) => { const w = Math.max(40, Math.min(1400, Math.round(sw + (ev.clientX - sx) * (a.align === "right" ? -1 : 1)))); if (ref.current) ref.current.style.width = `${w}px`; };
    const up = (ev: PointerEvent) => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); p.updateAttributes({ width: Math.max(40, Math.round(sw + (ev.clientX - sx) * (a.align === "right" ? -1 : 1))) }); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up); };
  const margin = a.align === "left" ? "0 auto 0 0" : a.align === "right" ? "0 0 0 auto" : "0 auto";
  return <NodeViewWrapper><figure className={`fig ${p.selected ? "sel" : ""}`} style={{ margin: "10px 0" }} data-drag-handle>
    <div ref={ref} className="fig-box" style={{ width: a.width ? `${a.width}px` : "100%", maxWidth: "100%", margin }}>
      <img src={a.src} alt={a.alt || ""} draggable={false} style={{ width: "100%", display: "block" }} />
      {ed && p.selected && <span className="fig-handle" onPointerDown={start} aria-label="Resize image" role="separator" />}
    </div>
    {ed && p.selected && <div className="fig-tools" contentEditable={false}>{["left", "center", "right"].map(al => <button key={al} type="button" className={`btn xs ${a.align === al ? "on" : ""}`} onClick={() => p.updateAttributes({ align: al })}>{al}</button>)}
      <input className="input xs" placeholder="Alt text" value={a.alt || ""} onChange={e => p.updateAttributes({ alt: e.target.value })} aria-label="Alt text" /><button type="button" className="btn xs" onClick={() => p.updateAttributes({ width: null })}>Reset size</button></div>}
    {(ed || a.caption) && <figcaption contentEditable={false}><input className="caption-input" disabled={!ed} placeholder={ed ? "Add a caption" : ""} value={a.caption || ""} onChange={e => p.updateAttributes({ caption: e.target.value })} aria-label="Caption" /></figcaption>}
  </figure></NodeViewWrapper>;
}

export async function uploadImage(file: File): Promise<string> {
  const fd = new FormData(); fd.append("file", file);
  const r: any = await api("/assets", { body: fd }); return r.url;
}
