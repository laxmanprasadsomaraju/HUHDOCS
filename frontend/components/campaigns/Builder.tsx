"use client";
// Drag-and-drop email builder.
// - Left: the block palette (drag a block in, or click to add it at the end) and the outline,
//   which can be reordered by drag or with Alt+↑/↓.
// - Centre: the live preview, rendered by the server's real email renderer, so the preview is
//   exactly what recipients get. Desktop/phone widths. Click a block in the preview to edit it.
// - Right: the selected block's settings.
import { useEffect, useMemo, useRef, useState } from "react";
import { GripVertical, Copy, Trash2, Monitor, Smartphone, ArrowUp, ArrowDown, Plus } from "lucide-react";
import { api } from "@/lib/api";
import { Block, BlockType, Design, PALETTE, newBlock, insertAt, move, duplicate, remove, summary } from "@/lib/email-blocks";
import { MiniEditor } from "./MiniEditor";
import { Field } from "@/components/ui";

const PICK_SCRIPT = `<script>document.addEventListener('click',function(e){e.preventDefault();var t=e.target.closest('[data-block]');if(t)parent.postMessage({wdBlock:t.getAttribute('data-block')},'*')},true)</script>`;

export function Builder({ design, onChange, theme, brandKitId, subject, preheader, documents, readOnly }: {
  design: Design; onChange: (d: Design) => void; theme: string; brandKitId?: string | null; subject: string; preheader: string; documents: { id: string; title: string }[]; readOnly?: boolean;
}) {
  const [sel, setSel] = useState<string | null>(design.blocks[0]?.id ?? null);
  const [mode, setMode] = useState<"desktop" | "mobile">("desktop");
  const [html, setHtml] = useState(""); const [err, setErr] = useState("");
  const [dropAt, setDropAt] = useState<number | null>(null);
  const frame = useRef<HTMLIFrameElement>(null);
  const blocks = design.blocks;
  const set = (b: Block[]) => onChange({ blocks: b });
  const idx = blocks.findIndex(b => b.id === sel); const cur = idx >= 0 ? blocks[idx] : null;
  const patch = (props: Record<string, any>) => cur && set(blocks.map(b => b.id === cur.id ? { ...b, props: { ...b.props, ...props } } : b));

  // live preview (debounced)
  const key = useMemo(() => JSON.stringify({ design, theme, brandKitId, subject, preheader }), [design, theme, brandKitId, subject, preheader]);
  useEffect(() => {
    const t = setTimeout(async () => {
      try { const r = await api("/email-campaigns/preview", { body: { design, theme, brand_kit_id: brandKitId || undefined, subject, preheader } }); setHtml(r.html); setErr(""); }
      catch (e: any) { setErr(e.message); }
    }, 300);
    return () => clearTimeout(t);
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const on = (e: MessageEvent) => { if (e.source === frame.current?.contentWindow && e.data?.wdBlock) setSel(String(e.data.wdBlock)); };
    window.addEventListener("message", on); return () => window.removeEventListener("message", on);
  }, []);
  const srcDoc = useMemo(() => html.replace("</head>", `<style>[data-block]{cursor:pointer;outline-offset:2px}[data-block]:hover{outline:1px dashed #9aa4ad}[data-block="${sel ?? ""}"]{outline:2px solid #2f6fed}</style>${PICK_SCRIPT}</head>`), [html, sel]);

  const add = (type: BlockType, at = blocks.length) => { if (readOnly) return; const b = newBlock(type); set(insertAt(blocks, at, b)); setSel(b.id); };
  const onDrop = (e: React.DragEvent, at: number) => {
    e.preventDefault(); setDropAt(null); if (readOnly) return;
    const t = e.dataTransfer.getData("application/x-email-block"); const from = e.dataTransfer.getData("application/x-email-move");
    if (t) add(t as BlockType, at); else if (from !== "") set(move(blocks, Number(from), at));
  };
  const zone = (at: number) => <div className={`eb-drop${dropAt === at ? " on" : ""}`} data-testid={`eb-drop-${at}`} onDragOver={e => { e.preventDefault(); setDropAt(at); }} onDragLeave={() => setDropAt(null)} onDrop={e => onDrop(e, at)} />;

  return <div className="eb">
    <aside className="eb-left">
      <div className="lbl">Blocks</div>
      <div className="eb-palette">{PALETTE.map(p => <button key={p.type} type="button" className="eb-pal" draggable={!readOnly} disabled={readOnly} title={p.hint} data-testid={`eb-pal-${p.type}`}
        onDragStart={e => { e.dataTransfer.setData("application/x-email-block", p.type); e.dataTransfer.effectAllowed = "copy"; }} onClick={() => add(p.type, idx >= 0 ? idx + 1 : blocks.length)}><Plus size={12} />{p.label}</button>)}</div>
      <div className="lbl mt-16">Outline</div>
      <div className="eb-outline" role="list" aria-label="Email blocks">
        {zone(0)}
        {blocks.map((b, i) => <div key={b.id} role="listitem">
          <div className={`eb-row${b.id === sel ? " on" : ""}`} draggable={!readOnly} data-testid={`eb-row-${i}`} tabIndex={0}
            onDragStart={e => { e.dataTransfer.setData("application/x-email-move", String(i)); e.dataTransfer.effectAllowed = "move"; }}
            onClick={() => setSel(b.id)}
            onKeyDown={e => { if (readOnly) return; if (e.altKey && e.key === "ArrowUp" && i > 0) { e.preventDefault(); set(move(blocks, i, i - 1)); } if (e.altKey && e.key === "ArrowDown" && i < blocks.length - 1) { e.preventDefault(); set(move(blocks, i, i + 2)); } if (e.key === "Delete" && e.target === e.currentTarget) set(remove(blocks, i)); }}>
            <GripVertical size={13} className="faint" aria-hidden />
            <span className="eb-type">{PALETTE.find(p => p.type === b.type)?.label}</span>
            <span className="eb-sum">{summary(b)}</span>
          </div>
          {zone(i + 1)}
        </div>)}
        {!blocks.length && <div className="tiny muted" style={{ padding: 8 }}>Drag a block here or click one above.</div>}
      </div>
      <div className="tiny faint mt-8">Drag to reorder · Alt+↑/↓ moves the selected block · Click the preview to select</div>
    </aside>

    <section className="eb-center">
      <div className="row between mb-8">
        <div className="seg" role="group" aria-label="Preview width">
          <button className={mode === "desktop" ? "on" : ""} onClick={() => setMode("desktop")} aria-label="Desktop preview"><Monitor size={13} /> Desktop</button>
          <button className={mode === "mobile" ? "on" : ""} onClick={() => setMode("mobile")} aria-label="Phone preview" data-testid="eb-mobile"><Smartphone size={13} /> Phone</button>
        </div>
        <span className="tiny faint">Preview uses sample contact “Alex Morgan”</span>
      </div>
      {err && <div className="error-box mb-8">{err}</div>}
      <div className={`eb-frame-wrap ${mode}`}><iframe ref={frame} title="Email preview" data-testid="eb-preview" sandbox="allow-scripts" srcDoc={srcDoc} /></div>
    </section>

    <aside className="eb-right">
      {!cur ? <div className="muted small">Select a block to edit it.</div> : <>
        <div className="row between mb-8"><strong>{PALETTE.find(p => p.type === cur.type)?.label}</strong>
          {!readOnly && <div className="row" style={{ gap: 2 }}>
            <button className="btn xs ghost icon" aria-label="Move up" disabled={idx === 0} onClick={() => set(move(blocks, idx, idx - 1))}><ArrowUp size={13} /></button>
            <button className="btn xs ghost icon" aria-label="Move down" disabled={idx === blocks.length - 1} onClick={() => set(move(blocks, idx, idx + 2))}><ArrowDown size={13} /></button>
            <button className="btn xs ghost icon" aria-label="Duplicate block" onClick={() => { const nb = duplicate(blocks, idx); set(nb); setSel(nb[idx + 1].id); }}><Copy size={13} /></button>
            <button className="btn xs ghost icon danger" aria-label="Delete block" data-testid="eb-delete" onClick={() => { set(remove(blocks, idx)); setSel(blocks[idx + 1]?.id ?? blocks[idx - 1]?.id ?? null); }}><Trash2 size={13} /></button>
          </div>}
        </div>
        <fieldset disabled={readOnly} style={{ border: 0, padding: 0, margin: 0 }}><BlockSettings b={cur} patch={patch} documents={documents} /></fieldset>
      </>}
    </aside>
  </div>;
}

function Align({ v, on }: { v: string; on: (a: string) => void }) {
  return <div className="seg">{["left", "center", "right"].map(a => <button type="button" key={a} className={(v || "left") === a ? "on" : ""} onClick={() => on(a)}>{a === "center" ? "Centre" : a[0].toUpperCase() + a.slice(1)}</button>)}</div>;
}

function BlockSettings({ b, patch, documents }: { b: Block; patch: (p: Record<string, any>) => void; documents: { id: string; title: string }[] }) {
  const p = b.props;
  switch (b.type) {
    case "heading": return <div className="col">
      <Field label="Text"><input className="input" data-testid="eb-heading-text" value={p.text || ""} onChange={e => patch({ text: e.target.value })} /></Field>
      <Field label="Size"><div className="seg">{[1, 2].map(l => <button type="button" key={l} className={p.level === l ? "on" : ""} onClick={() => patch({ level: l })}>{l === 1 ? "Large" : "Medium"}</button>)}</div></Field>
      <Field label="Alignment"><Align v={p.align} on={align => patch({ align })} /></Field>
    </div>;
    case "text": return <Field label="Text"><MiniEditor value={p.content} onChange={content => patch({ content })} testId="eb-text-editor" /></Field>;
    case "button": return <div className="col">
      <Field label="Label"><input className="input" data-testid="eb-button-label" value={p.label || ""} onChange={e => patch({ label: e.target.value })} /></Field>
      <Field label="Link" hint="https://… or mailto:…"><input className="input" data-testid="eb-button-url" value={p.url || ""} onChange={e => patch({ url: e.target.value })} /></Field>
      <Field label="Colour"><div className="seg"><button type="button" className={p.style !== "accent" ? "on" : ""} onClick={() => patch({ style: "primary" })}>Primary</button><button type="button" className={p.style === "accent" ? "on" : ""} onClick={() => patch({ style: "accent" })}>Accent</button></div></Field>
      <Field label="Alignment"><Align v={p.align} on={align => patch({ align })} /></Field>
    </div>;
    case "image": return <div className="col">
      <Field label="Image address" hint="Must start with https://; PNG, JPG or GIF"><input className="input" value={p.src || ""} onChange={e => patch({ src: e.target.value })} /></Field>
      <Field label="Alt text"><input className="input" value={p.alt || ""} onChange={e => patch({ alt: e.target.value })} /></Field>
      <Field label="Link (optional)"><input className="input" value={p.url || ""} onChange={e => patch({ url: e.target.value })} /></Field>
      <Field label={`Width ${p.width ?? 100}%`}><input type="range" min={20} max={100} step={5} value={p.width ?? 100} onChange={e => patch({ width: Number(e.target.value) })} /></Field>
      <Field label="Alignment"><Align v={p.align} on={align => patch({ align })} /></Field>
    </div>;
    case "document": return <div className="col">
      <Field label="Document" hint="Each recipient gets their own link to the PDF; you can also attach PDFs in Settings.">
        <select className="select" data-testid="eb-doc-select" value={p.document_id || ""} onChange={e => patch({ document_id: e.target.value })}>
          <option value="">Choose a document…</option>{documents.map(d => <option key={d.id} value={d.id}>{d.title}</option>)}
        </select></Field>
      <Field label="Button label"><input className="input" value={p.label || ""} onChange={e => patch({ label: e.target.value })} /></Field>
      <Field label="Note (optional)"><input className="input" value={p.note || ""} placeholder="Prepared for {{company}}" onChange={e => patch({ note: e.target.value })} /></Field>
    </div>;
    case "columns": return <div className="col">
      <Field label="Left column"><MiniEditor value={p.left} onChange={left => patch({ left })} /></Field>
      <Field label="Right column"><MiniEditor value={p.right} onChange={right => patch({ right })} /></Field>
    </div>;
    case "spacer": return <Field label={`Height ${p.height ?? 24}px`}><input type="range" min={4} max={120} step={4} value={p.height ?? 24} onChange={e => patch({ height: Number(e.target.value) })} /></Field>;
    case "social": return <div className="col"><Field label="Alignment"><Align v={p.align} on={align => patch({ align })} /></Field><div className="tiny muted">Links come from your brand kit.</div></div>;
    default: return <div className="tiny muted">No settings for this block.</div>;
  }
}
