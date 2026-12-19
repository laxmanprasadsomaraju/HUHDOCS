"use client";
// DocuSign-style field editor for uploaded PDFs (PDF.js rendering; independent implementation).
// Fields are stored as fractions of the displayed page (after /Rotate, CropBox-relative), so
// placement survives zoom, device size, page size and rotation. Coordinates are saved to the API
// and the server flattens values into the original PDF at exactly those positions.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { Hash, Phone, ListChecks, Image as ImageIcon, Stamp, Paperclip, PenLine, Type, CalendarDays, CheckSquare, CircleDot, ChevronDownSquare, User, AtSign, Signature, Copy, Trash2, AlignLeft, AlignCenter, AlignRight, AlignStartVertical, AlignCenterVertical, AlignEndVertical, ZoomIn, ZoomOut, ChevronLeft, ChevronRight, Save, Maximize2 } from "lucide-react";
import { api } from "@/lib/api";
import { loadPdf, renderPage, displaySize, PdfField, FieldKind, FIELD_SIZE, FIELD_LABEL, RECIPIENT_COLORS, clamp01, uid } from "@/lib/pdf";
import { useToast } from "@/components/ui";

type Recipient = { id: string; name: string; email: string; role: string };
const PALETTE: { kind: FieldKind; icon: any }[] = [
  { kind: "signature", icon: Signature }, { kind: "initials", icon: PenLine }, { kind: "date", icon: CalendarDays }, { kind: "name", icon: User },
  { kind: "email", icon: AtSign }, { kind: "text", icon: Type }, { kind: "checkbox", icon: CheckSquare }, { kind: "radio", icon: CircleDot }, { kind: "dropdown", icon: ChevronDownSquare },
  { kind: "number", icon: Hash }, { kind: "phone", icon: Phone }, { kind: "multiple", icon: ListChecks }, { kind: "image", icon: ImageIcon }, { kind: "stamp", icon: Stamp }, { kind: "file", icon: Paperclip },
];

export function PdfFieldEditor({ docId, editable, recipients }: { docId: string; editable: boolean; recipients: Recipient[] }) {
  const toast = useToast();
  const signers = recipients.filter(r => r.role === "signer");
  const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null); const [err, setErr] = useState<string | null>(null);
  const [sizes, setSizes] = useState<{ w: number; h: number }[]>([]);
  const [fields, setFields] = useState<PdfField[]>([]); const [sel, setSel] = useState<string[]>([]);
  const [zoom, setZoom] = useState(1); const [fitW, setFitW] = useState(800); const [pageNo, setPageNo] = useState(1);
  const [assignee, setAssignee] = useState<string>(""); const [dirty, setDirty] = useState(false); const [saving, setSaving] = useState(false);
  const clip = useRef<PdfField[]>([]); const scroller = useRef<HTMLDivElement>(null);
  const color = useCallback((rid: string) => RECIPIENT_COLORS[Math.max(0, signers.findIndex(s => s.id === rid)) % RECIPIENT_COLORS.length], [signers]);

  useEffect(() => { (async () => {
    try {
      const d = await loadPdf(`/api/v1/documents/${docId}/source.pdf`); setPdf(d);
      const s = []; for (let i = 1; i <= d.numPages; i++) s.push(displaySize(await d.getPage(i))); setSizes(s);
      const f: any = await api(`/documents/${docId}/fields`); setFields((f.items || f).filter((x: any) => x.page));
    } catch (e: any) { setErr(e.message); }
  })(); }, [docId]);
  useEffect(() => { if (!assignee && signers[0]) setAssignee(signers[0].id); }, [signers.map(s => s.id).join()]);
  useEffect(() => { const el = scroller.current; if (!el) return; const ro = new ResizeObserver(() => setFitW(Math.min(1000, el.clientWidth - 48))); ro.observe(el); return () => ro.disconnect(); }, [pdf]);
  const width = Math.round(fitW * zoom);

  const change = (ids: string[], f: (x: PdfField) => Partial<PdfField>) => { setFields(fs => fs.map(x => ids.includes(x.id) ? { ...x, ...f(x) } : x)); setDirty(true); };
  const add = (kind: FieldKind, page: number, fx?: number, fy?: number) => {
    if (!editable) return; if (!assignee) { toast("Add a signer first (Signers tab).", true); return; }
    const ps = sizes[page - 1]; const [pw, ph] = FIELD_SIZE[kind]; const w = Math.min(0.9, pw / ps.w), h = Math.min(0.5, ph / ps.h);
    let x = clamp01((fx ?? 0.5) - w / 2), y = clamp01((fy ?? 0.4) - h / 2);
    if (fx === undefined) { // click-to-add: cascade below existing fields instead of stacking on them
      const hits = (yy: number) => fields.some(f => f.page === page && x < f.x + f.w && x + w > f.x && yy < f.y + f.h && yy + h > f.y);
      for (let i = 0; i < 60 && hits(y); i++) y = y + h + 0.008 > 1 - h ? 0.05 : y + Math.max(h, 0.02) + 0.008;
    }
    const group = kind === "radio" ? (fields.filter(f => f.kind === "radio" && f.recipient_id === assignee).at(-1)?.group_name || "Choice 1") : null;
    const nf: PdfField = { id: uid(), recipient_id: assignee, kind, label: FIELD_LABEL[kind], required: !["checkbox"].includes(kind), options: kind === "dropdown" || kind === "multiple" ? ["Option A", "Option B"] : [],
      group_name: group, option_value: kind === "radio" ? `Option ${fields.filter(f => f.group_name === group).length + 1}` : null, font_size: 11, page, x: Math.min(x, 1 - w), y: Math.min(y, 1 - h), w, h };
    setFields(fs => fs.some(f => f.id === nf.id) ? fs : [...fs, nf]); setSel([nf.id]); setDirty(true);
  };
  const remove = () => { setFields(fs => fs.filter(f => !sel.includes(f.id))); setSel([]); setDirty(true); };
  const duplicate = (src = fields.filter(f => sel.includes(f.id)), offset = 0.015) => {
    const copies = src.map(f => ({ ...f, id: uid(), x: clamp01(Math.min(f.x + offset, 1 - f.w)), y: clamp01(Math.min(f.y + offset, 1 - f.h)) }));
    setFields(fs => [...fs, ...copies]); setSel(copies.map(c => c.id)); setDirty(true);
  };
  const align = (mode: "left" | "center" | "right" | "top" | "middle" | "bottom") => {
    const s = fields.filter(f => sel.includes(f.id)); if (s.length < 2) return; const a = s[0];
    change(sel, f => mode === "left" ? { x: a.x } : mode === "right" ? { x: clamp01(a.x + a.w - f.w) } : mode === "center" ? { x: clamp01(a.x + a.w / 2 - f.w / 2) }
      : mode === "top" ? { y: a.y } : mode === "bottom" ? { y: clamp01(a.y + a.h - f.h) } : { y: clamp01(a.y + a.h / 2 - f.h / 2) });
  };
  const save = async () => {
    setSaving(true);
    try { const r: any = await api(`/documents/${docId}/fields`, { method: "PUT", body: { fields: fields.map(({ value, ...f }) => f) } }); setFields((r.items || r).filter((x: any) => x.page)); setDirty(false); toast("Fields saved"); }
    catch (e: any) { toast(e.message, true); } finally { setSaving(false); }
  };

  // Keyboard: Delete, arrows (Shift = 10×), Ctrl/Cmd+C / V / D, Ctrl/Cmd+S.
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement; if (["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName)) return;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key === "s") { e.preventDefault(); save(); return; }
      if (!editable || sel.length === 0) { if (mod && e.key === "v" && clip.current.length) { e.preventDefault(); duplicate(clip.current.map(c => ({ ...c, page: pageNo })), 0.02); } return; }
      if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); remove(); }
      else if (mod && e.key === "c") { clip.current = fields.filter(f => sel.includes(f.id)); }
      else if (mod && e.key === "v") { e.preventDefault(); duplicate(clip.current.map(c => ({ ...c, page: pageNo })), 0.02); }
      else if (mod && e.key === "d") { e.preventDefault(); duplicate(); }
      else if (e.key.startsWith("Arrow")) { e.preventDefault(); const st = (e.shiftKey ? 10 : 1);
        change(sel, f => { const ps = sizes[f.page - 1]; const dx = st / ps.w, dy = st / ps.h;
          return e.key === "ArrowLeft" ? { x: clamp01(f.x - dx) } : e.key === "ArrowRight" ? { x: Math.min(1 - f.w, f.x + dx) } : e.key === "ArrowUp" ? { y: clamp01(f.y - dy) } : { y: Math.min(1 - f.h, f.y + dy) }; }); }
    };
    window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k);
  });

  const goto = (n: number) => { const p = Math.min(Math.max(1, n), pdf?.numPages || 1); setPageNo(p); scroller.current?.querySelector(`[data-page="${p}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" }); };
  const one = fields.find(f => f.id === sel[0]);
  if (err) return <div className="error-box" style={{ margin: 24 }}>{err}</div>;
  return <div className="pdfed" data-testid="pdf-editor">
    <aside className="pdfed-thumbs" aria-label="Pages">
      {pdf && Array.from({ length: pdf.numPages }, (_, i) => <Thumb key={i} pdf={pdf} n={i + 1} active={pageNo === i + 1} count={fields.filter(f => f.page === i + 1).length} onClick={() => goto(i + 1)} />)}
    </aside>
    <section className="pdfed-main">
      <div className="pdfed-toolbar" role="toolbar" aria-label="Field editor">
        <button className="btn xs ghost" aria-label="Previous page" onClick={() => goto(pageNo - 1)}><ChevronLeft size={15} /></button>
        <span className="small" data-testid="page-indicator">Page {pageNo} of {pdf?.numPages ?? "…"}</span>
        <button className="btn xs ghost" aria-label="Next page" onClick={() => goto(pageNo + 1)}><ChevronRight size={15} /></button>
        <span className="sep" />
        <button className="btn xs ghost" aria-label="Zoom out" onClick={() => setZoom(z => Math.max(0.5, +(z - 0.1).toFixed(2)))}><ZoomOut size={15} /></button>
        <span className="small mono" style={{ width: 42, textAlign: "center" }} data-testid="zoom">{Math.round(zoom * 100)}%</span>
        <button className="btn xs ghost" aria-label="Zoom in" onClick={() => setZoom(z => Math.min(3, +(z + 0.1).toFixed(2)))}><ZoomIn size={15} /></button>
        <button className="btn xs ghost" aria-label="Fit width" onClick={() => setZoom(1)}><Maximize2 size={14} /></button>
        <span className="sep" />
        {[["left", AlignLeft], ["center", AlignCenter], ["right", AlignRight], ["top", AlignStartVertical], ["middle", AlignCenterVertical], ["bottom", AlignEndVertical]].map(([m, I]: any) =>
          <button key={m} className="btn xs ghost" aria-label={`Align ${m}`} title={`Align ${m} (to first selected)`} disabled={sel.length < 2} onClick={() => align(m)}><I size={14} /></button>)}
        <button className="btn xs ghost" aria-label="Duplicate field" disabled={!sel.length || !editable} onClick={() => duplicate()}><Copy size={14} /></button>
        <button className="btn xs ghost" aria-label="Delete field" disabled={!sel.length || !editable} onClick={remove}><Trash2 size={14} /></button>
        <span className="grow" />
        <span className="small faint">{dirty ? "Unsaved changes" : "Saved"}</span>
        <button className="btn sm primary" disabled={!editable || saving || !dirty} onClick={save}><Save size={14} /> {saving ? "Saving…" : "Save fields"}</button>
      </div>
      <div className="pdfed-scroll" ref={scroller} onClick={e => { if (e.target === e.currentTarget) setSel([]); }}>
        {pdf && sizes.length > 0 && Array.from({ length: pdf.numPages }, (_, i) => i + 1).map(n =>
          <PageView key={n} pdf={pdf} n={n} width={width} size={sizes[n - 1]} editable={editable} onVisible={() => setPageNo(n)}
            onDrop={(kind, fx, fy) => add(kind, n, fx, fy)} onBackground={() => setSel([])}>
            {fields.filter(f => f.page === n).map(f => <FieldBox key={f.id} f={f} color={color(f.recipient_id)} selected={sel.includes(f.id)} editable={editable}
              who={signers.find(s => s.id === f.recipient_id)?.name || "Unassigned"}
              onSelect={(add) => setSel(s => add ? (s.includes(f.id) ? s.filter(x => x !== f.id) : [...s, f.id]) : (s.includes(f.id) ? s : [f.id]))}
              onMove={(dx, dy) => change(sel.includes(f.id) ? sel : [f.id], g => ({ x: clamp01(Math.min(1 - g.w, g.x + dx)), y: clamp01(Math.min(1 - g.h, g.y + dy)) }))}
              onResize={(dw, dh) => change([f.id], g => ({ w: Math.max(0.01, Math.min(1 - g.x, g.w + dw)), h: Math.max(0.008, Math.min(1 - g.y, g.h + dh)) }))} />)}
          </PageView>)}
        {!pdf && <div className="sheet skeleton-sheet" />}
      </div>
    </section>
    <aside className="pdfed-side">
      <div className="panel-title mb-8">Recipient</div>
      {signers.length === 0 ? <div className="small faint mb-16">Add signers in the Signers tab, then place their fields.</div> :
        <div className="pdfed-recipients mb-16" role="radiogroup" aria-label="Assign new fields to">{signers.map(s => <button key={s.id} role="radio" aria-checked={assignee === s.id} className={`pdfed-recipient ${assignee === s.id ? "on" : ""}`} onClick={() => { setAssignee(s.id); if (sel.length) change(sel, () => ({ recipient_id: s.id })); }}>
          <span className="dot" style={{ background: color(s.id) }} />{s.name}</button>)}</div>}
      <div className="panel-title mb-8">Fields</div>
      <div className="pdfed-palette">{PALETTE.map(({ kind, icon: I }) =>
        <button key={kind} className="pdfed-tool" draggable={editable && sizes.length > 0} disabled={!editable || sizes.length === 0} data-testid={`tool-${kind}`}
          onDragStart={e => { e.dataTransfer.setData("application/x-wigmore-field", kind); e.dataTransfer.effectAllowed = "copy"; }}
          onClick={() => add(kind, pageNo)}><I size={15} style={{ color: assignee ? color(assignee) : undefined }} />{FIELD_LABEL[kind]}</button>)}</div>
      {one && <FieldProps f={one} signers={signers} editable={editable} onChange={p => change([one.id], () => p)} />}
      {sel.length > 1 && <div className="small faint mt-16">{sel.length} fields selected — drag to move together, or use the align buttons.</div>}
      <div className="small faint mt-16">Tip: drag a field from the list onto a page. Arrow keys nudge (Shift ×10). Ctrl/⌘ C, V, D copy, paste and duplicate.</div>
    </aside>
  </div>;
}

function Thumb({ pdf, n, active, count, onClick }: { pdf: PDFDocumentProxy; n: number; active: boolean; count: number; onClick: () => void }) {
  const c = useRef<HTMLCanvasElement>(null);
  useEffect(() => { let dead = false; pdf.getPage(n).then(p => { if (!dead && c.current) renderPage(p, c.current, 96); }); return () => { dead = true; }; }, [pdf, n]);
  return <button className={`pdfed-thumb ${active ? "on" : ""}`} onClick={onClick} aria-label={`Page ${n}`} aria-current={active ? "page" : undefined}>
    <canvas ref={c} /><span className="tiny">{n}{count ? ` · ${count}` : ""}</span></button>;
}

function PageView({ pdf, n, width, size, editable, onDrop, onVisible, onBackground, children }: { pdf: PDFDocumentProxy; n: number; width: number; size: { w: number; h: number }; editable: boolean; onDrop: (k: FieldKind, fx: number, fy: number) => void; onVisible: () => void; onBackground: () => void; children: any }) {
  const wrap = useRef<HTMLDivElement>(null); const c = useRef<HTMLCanvasElement>(null); const [shown, setShown] = useState(false);
  const height = width * size.h / size.w;
  useEffect(() => { const el = wrap.current!; const io = new IntersectionObserver(([e]) => { if (e.isIntersecting) { setShown(true); if (e.intersectionRatio > 0.5) onVisible(); } }, { threshold: [0, 0.5], rootMargin: "400px 0px" }); io.observe(el); return () => io.disconnect(); }, []);
  useEffect(() => { if (!shown) return; let dead = false; pdf.getPage(n).then(p => { if (!dead && c.current) renderPage(p, c.current, width); }); return () => { dead = true; }; }, [shown, width, pdf, n]);
  return <div ref={wrap} className="pdfed-page" data-page={n} data-testid={`pdf-page-${n}`} style={{ width, height }}
    onMouseDown={e => { if (e.target === e.currentTarget || e.target === c.current) onBackground(); }}
    onDragOver={e => { if (editable && e.dataTransfer.types.includes("application/x-wigmore-field")) { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; } }}
    onDrop={e => { const k = e.dataTransfer.getData("application/x-wigmore-field") as FieldKind; if (!k) return; e.preventDefault(); const r = wrap.current!.getBoundingClientRect(); onDrop(k, (e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height); }}>
    <canvas ref={c} aria-label={`PDF page ${n}`} />
    {children}
  </div>;
}

function FieldBox({ f, color, selected, editable, who, onSelect, onMove, onResize }: { f: PdfField; color: string; selected: boolean; editable: boolean; who: string; onSelect: (add: boolean) => void; onMove: (dx: number, dy: number) => void; onResize: (dw: number, dh: number) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const drag = (e: React.PointerEvent, mode: "move" | "resize") => {
    e.stopPropagation(); onSelect(e.shiftKey); if (!editable) return;
    const page = ref.current!.parentElement!.getBoundingClientRect(); let lx = e.clientX, ly = e.clientY;
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    const mv = (ev: PointerEvent) => { const dx = (ev.clientX - lx) / page.width, dy = (ev.clientY - ly) / page.height; lx = ev.clientX; ly = ev.clientY; mode === "move" ? onMove(dx, dy) : onResize(dx, dy); };
    const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
  };
  return <div ref={ref} className={`pdfed-field k-${f.kind} ${selected ? "sel" : ""}`} data-testid="pdf-field" data-kind={f.kind} data-id={f.id}
    style={{ left: `${f.x * 100}%`, top: `${f.y * 100}%`, width: `${f.w * 100}%`, height: `${f.h * 100}%`, borderColor: color, background: `${color}1f`, color }}
    onPointerDown={e => drag(e, "move")} tabIndex={0} role="button" aria-label={`${f.label} for ${who}${f.required ? ", required" : ""}`} title={`${f.label} · ${who}`}>
    <span className="pdfed-field-label">{f.kind === "checkbox" ? "☐" : f.kind === "radio" ? "◯" : f.label}{f.required && f.kind !== "checkbox" && f.kind !== "radio" ? " *" : ""}</span>
    {selected && editable && <span className="pdfed-handle" onPointerDown={e => drag(e, "resize")} aria-hidden />}
  </div>;
}

function FieldProps({ f, signers, editable, onChange }: { f: PdfField; signers: Recipient[]; editable: boolean; onChange: (p: Partial<PdfField>) => void }) {
  return <div className="pdfed-props mt-16" data-testid="field-props">
    <div className="panel-title mb-8">{FIELD_LABEL[f.kind]} properties</div>
    <label className="lbl">Label<input className="input" disabled={!editable} value={f.label} onChange={e => onChange({ label: e.target.value })} /></label>
    <label className="lbl">Recipient<select className="select" disabled={!editable} value={f.recipient_id} onChange={e => onChange({ recipient_id: e.target.value })}>{signers.map(s => <option key={s.id} value={s.id}>{s.name}</option>)}</select></label>
    <label className="check small"><input type="checkbox" disabled={!editable} checked={f.required} onChange={e => onChange({ required: e.target.checked })} /> Required</label>
    {f.kind === "radio" && <><label className="lbl">Group<input className="input" disabled={!editable} value={f.group_name || ""} onChange={e => onChange({ group_name: e.target.value })} /></label>
      <label className="lbl">Value<input className="input" disabled={!editable} value={f.option_value || ""} onChange={e => onChange({ option_value: e.target.value })} /></label></>}
    {(f.kind === "dropdown" || f.kind === "multiple") && <label className="lbl">Options (one per line)<textarea className="textarea" rows={4} disabled={!editable} value={f.options.join("\n")} onChange={e => onChange({ options: e.target.value.split("\n").map(s => s.trim()).filter(Boolean) })} /></label>}
    {f.kind === "text" && <label className="lbl">Max length<input className="input" type="number" min={1} max={2000} disabled={!editable} value={f.max_length ?? ""} onChange={e => onChange({ max_length: e.target.value ? +e.target.value : null })} /></label>}
    {["text", "date", "name", "email", "dropdown"].includes(f.kind) && <label className="lbl">Font size<input className="input" type="number" min={6} max={24} disabled={!editable} value={f.font_size} onChange={e => onChange({ font_size: +e.target.value || 11 })} /></label>}
    <div className="tiny faint mono mt-8" data-testid="field-geom">p{f.page} x {f.x.toFixed(4)} y {f.y.toFixed(4)} w {f.w.toFixed(4)} h {f.h.toFixed(4)}</div>
  </div>;
}
