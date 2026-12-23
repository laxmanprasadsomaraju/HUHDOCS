"use client";
// DocuSeal-style field editor for uploaded PDFs (PDF.js rendering; independent implementation).
// Fields are stored as fractions of the displayed page (after /Rotate, CropBox-relative), so
// placement survives zoom, device size, page size and rotation. Coordinates are saved to the API
// and the server flattens values into the original PDF at exactly those positions.
//
// Placing a field: drag a field type onto a page, or click a type to arm it and then click
// (default size) or click-and-drag (draw the box) on a page. Changes save automatically.
import { useCallback, useEffect, useRef, useState } from "react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { PenLine, Type, CalendarDays, CheckSquare, CircleDot, ChevronDownSquare, User, AtSign, Signature, Copy, Trash2, AlignLeft, AlignCenter, AlignRight, AlignStartVertical, AlignCenterVertical, AlignEndVertical, ZoomIn, ZoomOut, ChevronLeft, ChevronRight, Maximize2, Hash, Phone, Image as ImageIcon, Plus, Eye, X, Asterisk, Wand2, Pencil, Check } from "lucide-react";
import { api } from "@/lib/api";
import { loadPdf, renderPage, displaySize, PdfField, FieldKind, FIELD_SIZE, FIELD_LABEL, RECIPIENT_COLORS, clamp01, uid, pageTextRuns, detectFields } from "@/lib/pdf";
import { useToast } from "@/components/ui";
import { PdfSigner } from "@/components/pdf/PdfSigner";

type Recipient = { id: string; name: string; email: string; role: string };
const PALETTE: { kind: FieldKind; icon: any }[] = [
  { kind: "signature", icon: Signature }, { kind: "initials", icon: PenLine }, { kind: "name", icon: User }, { kind: "date", icon: CalendarDays },
  { kind: "text", icon: Type }, { kind: "email", icon: AtSign }, { kind: "number", icon: Hash }, { kind: "phone", icon: Phone },
  { kind: "checkbox", icon: CheckSquare }, { kind: "radio", icon: CircleDot }, { kind: "dropdown", icon: ChevronDownSquare }, { kind: "image", icon: ImageIcon },
];
const ICON = Object.fromEntries(PALETTE.map(p => [p.kind, p.icon])) as Record<FieldKind, any>;

export function PdfFieldEditor({ docId, editable, recipients, onAddParty, onRenameParty }: { docId: string; editable: boolean; recipients: Recipient[]; onAddParty?: (name: string, email?: string) => Promise<string | undefined>; onRenameParty?: (id: string, name: string) => Promise<void> }) {
  const toast = useToast();
  const signers = recipients.filter(r => r.role === "signer");
  const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null); const [err, setErr] = useState<string | null>(null);
  const [sizes, setSizes] = useState<{ w: number; h: number }[]>([]);
  const [fields, setFields] = useState<PdfField[]>([]); const [sel, setSel] = useState<string[]>([]);
  const [zoom, setZoom] = useState(1); const [fitW, setFitW] = useState(800); const [pageNo, setPageNo] = useState(1);
  const [assignee, setAssignee] = useState<string>(""); const [armed, setArmed] = useState<FieldKind | null>(null);
  const [dirty, setDirty] = useState(false); const [saving, setSaving] = useState(false); const [saveErr, setSaveErr] = useState<string | null>(null);
  const [preview, setPreview] = useState(false);
  const clip = useRef<PdfField[]>([]); const scroller = useRef<HTMLDivElement>(null); const latest = useRef<PdfField[]>([]); latest.current = fields;
  const color = useCallback((rid: string) => RECIPIENT_COLORS[Math.max(0, signers.findIndex(s => s.id === rid)) % RECIPIENT_COLORS.length], [signers]);
  const who = (rid: string) => signers.find(s => s.id === rid)?.name || "Unassigned";

  useEffect(() => { (async () => {
    try {
      const d = await loadPdf(`/api/v1/documents/${docId}/source.pdf`); setPdf(d);
      const s = []; for (let i = 1; i <= d.numPages; i++) s.push(displaySize(await d.getPage(i))); setSizes(s);
      const f: any = await api(`/documents/${docId}/fields`); setFields((f.items || f).filter((x: any) => x.page));
    } catch (e: any) { setErr(e.message); }
  })(); }, [docId]);
  useEffect(() => { if ((!assignee || !signers.some(s => s.id === assignee)) && signers[0]) setAssignee(signers[0].id); }, [signers.map(s => s.id).join()]);
  useEffect(() => { const el = scroller.current; if (!el) return; const ro = new ResizeObserver(() => setFitW(Math.min(1000, el.clientWidth - 48))); ro.observe(el); return () => ro.disconnect(); }, [pdf]);
  const width = Math.round(fitW * zoom);

  // Autosave: persist 700 ms after the last change; the page's Send button also flushes through window.__wdFlushFields.
  const saveNow = useCallback(async () => {
    if (!editable) return;
    setSaving(true);
    try { await api(`/documents/${docId}/fields`, { method: "PUT", body: { fields: latest.current.map(({ value, ...f }) => f) } }); setDirty(false); setSaveErr(null); }
    catch (e: any) { setSaveErr(e.message); toast(e.message, true); } finally { setSaving(false); }
  }, [docId, editable]);
  useEffect(() => { if (!dirty) return; const t = setTimeout(saveNow, 700); return () => clearTimeout(t); }, [fields, dirty, saveNow]);
  useEffect(() => { (window as any).__wdFlushFields = async () => { if (dirty) await saveNow(); }; return () => { delete (window as any).__wdFlushFields; }; }, [dirty, saveNow]);
  useEffect(() => { const b = (e: BeforeUnloadEvent) => { if (dirty) { saveNow(); e.preventDefault(); } }; window.addEventListener("beforeunload", b); return () => window.removeEventListener("beforeunload", b); }, [dirty, saveNow]);

  const change = (ids: string[], f: (x: PdfField) => Partial<PdfField>) => { setFields(fs => fs.map(x => ids.includes(x.id) ? { ...x, ...f(x) } : x)); setDirty(true); };
  /** Returns the party new fields go to, creating "First party" when there is none (no email needed until sending). */
  const ensureParty = async (): Promise<string> => {
    if (assignee && signers.some(x => x.id === assignee)) return assignee;
    if (signers[0]) { setAssignee(signers[0].id); return signers[0].id; }
    if (!onAddParty) return "";
    try { const id = await onAddParty("First party"); if (id) setAssignee(id); return id || ""; } catch (e: any) { toast(e.message, true); return ""; }
  };
  /** Adds a field. With fx/fy the field is centred on that point; with a box it takes the drawn size. */
  const add = (kind: FieldKind, page: number, fx?: number, fy?: number, box?: { x: number; y: number; w: number; h: number }, who = assignee) => {
    if (!editable) return; if (!who) { toast("Add a party first, then place their fields.", true); return; }
    const ps = sizes[page - 1]; const [pw, ph] = FIELD_SIZE[kind]; let w = Math.min(0.9, pw / ps.w), h = Math.min(0.5, ph / ps.h);
    let x = clamp01((fx ?? 0.5) - w / 2), y = clamp01((fy ?? 0.4) - h / 2);
    if (box) { x = box.x; y = box.y; w = Math.max(0.012, box.w); h = Math.max(0.01, box.h); }
    else if (fx === undefined) { // add without a position: cascade below existing fields instead of stacking on them
      const hits = (yy: number) => fields.some(f => f.page === page && x < f.x + f.w && x + w > f.x && yy < f.y + f.h && yy + h > f.y);
      for (let i = 0; i < 60 && hits(y); i++) y = y + h + 0.008 > 1 - h ? 0.05 : y + Math.max(h, 0.02) + 0.008;
    }
    const group = kind === "radio" ? (fields.filter(f => f.kind === "radio" && f.recipient_id === who).at(-1)?.group_name || "Choice 1") : null;
    const nf: PdfField = { id: uid(), recipient_id: who, kind, label: FIELD_LABEL[kind], required: !["checkbox"].includes(kind), options: kind === "dropdown" ? ["Option A", "Option B"] : [],
      group_name: group, option_value: kind === "radio" ? `Option ${fields.filter(f => f.group_name === group).length + 1}` : null, font_size: 11, page, x: Math.min(x, 1 - w), y: Math.min(y, 1 - h), w: Math.min(w, 1), h: Math.min(h, 1) };
    setFields(fs => fs.some(f => f.id === nf.id) ? fs : [...fs, nf]); setSel([nf.id]); setDirty(true);
  };
  const [detecting, setDetecting] = useState(false);
  /** Auto-detect: text tags ({{Signature;role=Client}}), labelled blanks ("Signature: ____") and underscore lines. */
  const autoDetect = async () => {
    if (!pdf || !editable) return; const who = await ensureParty(); if (!who) return;
    setDetecting(true);
    try {
      const added: PdfField[] = []; const all = [...fields];
      for (let n = 1; n <= pdf.numPages; n++) {
        const runs = await pageTextRuns(await pdf.getPage(n)); const ps = sizes[n - 1];
        for (const d of detectFields(runs, ps.w, ps.h)) {
          // Duplicate only if it covers most of an existing field (touching edges is fine).
          const overlap = all.some(f => { if (f.page !== n) return false; const ix = Math.min(d.x + d.w, f.x + f.w) - Math.max(d.x, f.x), iy = Math.min(d.y + d.h, f.y + f.h) - Math.max(d.y, f.y);
            return ix > 0 && iy > 0 && ix * iy > 0.5 * Math.min(d.w * d.h, f.w * f.h); });
          if (overlap) continue;
          const party = (d.role && signers.find(s => s.name.toLowerCase() === d.role!.toLowerCase() || s.email.toLowerCase() === d.role!.toLowerCase())) || (signers.find(s => s.id === who) || { id: who } as Recipient);
          const group = d.kind === "radio" ? (d.label || "Choice 1") : null;
          const nf: PdfField = { id: uid(), recipient_id: party.id, kind: d.kind, label: d.label, required: d.required, options: d.kind === "dropdown" ? (d.options?.length ? d.options : ["Option A", "Option B"]) : [],
            group_name: group, option_value: d.kind === "radio" ? (d.options?.[0] || "Yes") : null, font_size: 11, page: n, x: clamp01(d.x), y: clamp01(d.y), w: Math.min(d.w, 1 - clamp01(d.x)), h: Math.min(d.h, 1 - clamp01(d.y)), mask: d.source === "tag" };
          all.push(nf); added.push(nf);
        }
      }
      if (!added.length) toast("No fields found. Add text tags like {{Signature;role=Client}} or labels like “Signature: ____” to the PDF, or place fields by hand.");
      else { setFields(fs => [...fs, ...added]); setSel(added.map(f => f.id)); setDirty(true); toast(`Detected ${added.length} field${added.length > 1 ? "s" : ""} — review and adjust`); }
    } catch (e: any) { toast(e.message, true); } finally { setDetecting(false); }
  };
  const remove = (ids = sel) => { setFields(fs => fs.filter(f => !ids.includes(f.id))); setSel(s => s.filter(x => !ids.includes(x))); setDirty(true); };
  const duplicate = (src = fields.filter(f => sel.includes(f.id)), offset = 0.015) => {
    const copies = src.map(f => ({ ...f, id: uid(), x: clamp01(Math.min(f.x + offset, 1 - f.w)), y: clamp01(Math.min(f.y + offset, 1 - f.h)) }));
    setFields(fs => [...fs, ...copies]); setSel(copies.map(c => c.id)); setDirty(true);
  };
  const align = (mode: "left" | "center" | "right" | "top" | "middle" | "bottom") => {
    const s = fields.filter(f => sel.includes(f.id)); if (s.length < 2) return; const a = s[0];
    change(sel, f => mode === "left" ? { x: a.x } : mode === "right" ? { x: clamp01(a.x + a.w - f.w) } : mode === "center" ? { x: clamp01(a.x + a.w / 2 - f.w / 2) }
      : mode === "top" ? { y: a.y } : mode === "bottom" ? { y: clamp01(a.y + a.h - f.h) } : { y: clamp01(a.y + a.h / 2 - f.h / 2) });
  };

  // Keyboard: Delete, Esc, arrows (Shift = 10×), Ctrl/Cmd+C / V / D, Ctrl/Cmd+S.
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement; if (["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName) || t.isContentEditable || preview) return;
      const mod = e.metaKey || e.ctrlKey;
      if (e.key === "Escape") { setArmed(null); setSel([]); return; }
      if (mod && e.key === "s") { e.preventDefault(); saveNow(); return; }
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
  const focusField = (f: PdfField) => { setSel([f.id]); setPageNo(f.page); scroller.current?.querySelector(`[data-id="${f.id}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" }); };
  const one = fields.find(f => f.id === sel[0]);
  if (err) return <div className="error-box" style={{ margin: 24 }}>{err}</div>;
  return <div className={`pdfed ${armed ? "armed" : ""}`} data-testid="pdf-editor">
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
        <button className="btn xs ghost" aria-label="Delete field" disabled={!sel.length || !editable} onClick={() => remove()}><Trash2 size={14} /></button>
        <span className="grow" />
        <span className="small faint" data-testid="fields-save-state">{saveErr ? "Not saved — " + saveErr : saving ? "Saving…" : dirty ? "Unsaved changes" : "All changes saved"}</span>
        <button className="btn sm" disabled={!pdf || !editable || detecting} onClick={autoDetect} data-testid="auto-detect" title="Find {{tags}}, “Signature: ____” labels and blank lines"><Wand2 size={14} /> {detecting ? "Detecting…" : "Auto-detect"}</button>
        <button className="btn sm" disabled={!pdf || fields.length === 0} onClick={async () => { if (dirty) await saveNow(); setPreview(true); }} data-testid="preview-signer"><Eye size={14} /> Preview as signer</button>
      </div>
      {armed && <div className="pdfed-armed" role="status"><span className="dot" style={{ background: color(assignee) }} />Click on a page to place <strong>{FIELD_LABEL[armed]}</strong> for {assignee ? who(assignee) : "the first party"}, or click and drag to draw its size. <button className="btn xs ghost" onClick={() => setArmed(null)}>Cancel (Esc)</button><button className="btn xs ghost" style={{ textDecoration: "underline" }} onClick={async () => { const k = armed; setArmed(null); const who = await ensureParty(); add(k, pageNo, undefined, undefined, undefined, who); }}>Or add without drawing</button></div>}
      <div className="pdfed-scroll" ref={scroller} onClick={e => { if (e.target === e.currentTarget) setSel([]); }}>
        {pdf && sizes.length > 0 && Array.from({ length: pdf.numPages }, (_, i) => i + 1).map(n =>
          <PageView key={n} pdf={pdf} n={n} width={width} size={sizes[n - 1]} editable={editable} armed={armed} armedColor={color(assignee)} onVisible={() => setPageNo(n)}
            onDrop={async (kind, fx, fy) => { const who = await ensureParty(); add(kind, n, fx, fy, undefined, who); }} onBackground={() => setSel([])}
            onDraw={async (box, shift) => { if (!armed) return; const k = armed; if (!shift) setArmed(null); const who = await ensureParty(); if (box.w < 0.01 && box.h < 0.008) add(k, n, box.x, box.y, undefined, who); else add(k, n, undefined, undefined, box, who); }}>
            {fields.filter(f => f.page === n).map(f => <FieldBox key={f.id} f={f} color={color(f.recipient_id)} selected={sel.includes(f.id)} single={sel.length === 1} editable={editable}
              who={who(f.recipient_id)} signers={signers} colorOf={color}
              onSelect={(add) => setSel(s => add ? (s.includes(f.id) ? s.filter(x => x !== f.id) : [...s, f.id]) : (s.includes(f.id) ? s : [f.id]))}
              onMove={(dx, dy) => change(sel.includes(f.id) ? sel : [f.id], g => ({ x: clamp01(Math.min(1 - g.w, g.x + dx)), y: clamp01(Math.min(1 - g.h, g.y + dy)) }))}
              onResize={(dw, dh) => change([f.id], g => ({ w: Math.max(0.01, Math.min(1 - g.x, g.w + dw)), h: Math.max(0.008, Math.min(1 - g.y, g.h + dh)) }))}
              onPatch={p => change([f.id], () => p)} onDelete={() => remove([f.id])} onCopy={() => duplicate([f])} />)}
          </PageView>)}
        {!pdf && <div className="sheet skeleton-sheet" />}
      </div>
    </section>
    <aside className="pdfed-side">
      <div className="panel-title mb-8">Parties</div>
      {signers.length === 0 && <div className="small faint mb-8">No parties yet — place a field and “First party” is created for you, or add one. Emails are asked for when you send.</div>}
      <div className="pdfed-recipients mb-8" role="radiogroup" aria-label="Assign new fields to">{signers.map(s => <PartyRow key={s.id} s={s} on={assignee === s.id} color={color(s.id)} count={fields.filter(f => f.recipient_id === s.id).length} editable={editable && !!onRenameParty}
        onPick={() => { setAssignee(s.id); if (sel.length) change(sel, () => ({ recipient_id: s.id })); }} onRename={n => onRenameParty!(s.id, n)} />)}</div>
      {editable && onAddParty && <AddParty next={signers.length === 0 ? "First party" : signers.length === 1 ? "Second party" : `Party ${signers.length + 1}`} onAdd={async (n, e) => { const id = await onAddParty(n, e); if (id) setAssignee(id); }} />}
      <div className="panel-title mb-8 mt-16">Fields</div>
      <div className="pdfed-palette">{PALETTE.map(({ kind, icon: I }) =>
        <button key={kind} className={`pdfed-tool ${armed === kind ? "on" : ""}`} draggable={editable && sizes.length > 0} disabled={!editable || sizes.length === 0} data-testid={`tool-${kind}`} aria-pressed={armed === kind}
          title={`Click, then click or draw on a page — or drag onto a page`}
          onDragStart={e => { e.dataTransfer.setData("application/x-wigmore-field", kind); e.dataTransfer.effectAllowed = "copy"; }}
          onClick={() => { setArmed(a => a === kind ? null : kind); setSel([]); }}><span className="pdfed-grip" aria-hidden>⠿</span><I size={20} style={{ color: assignee ? color(assignee) : undefined }} /><span>{FIELD_LABEL[kind]}</span></button>)}</div>
      {one && <FieldProps f={one} signers={signers} editable={editable} onChange={p => change([one.id], () => p)} />}
      {sel.length > 1 && <div className="small faint mt-16">{sel.length} fields selected — drag to move together, or use the align buttons.</div>}
      {fields.length > 0 && <><div className="panel-title mb-8 mt-16">On this document ({fields.length})</div>
        <div className="pdfed-list">{[...fields].sort((a, b) => a.page - b.page || a.y - b.y || a.x - b.x).map(f => { const I = ICON[f.kind] || Type;
          return <button key={f.id} className={`pdfed-list-item ${sel.includes(f.id) ? "on" : ""}`} onClick={() => focusField(f)}>
            <span className="dot" style={{ background: color(f.recipient_id) }} /><I size={13} /><span className="grow ellipsis">{f.label}</span><span className="tiny faint">p{f.page}</span></button>; })}</div></>}
      <div className="small faint mt-16">Tip: click a field type, then click or draw on the page. Arrow keys nudge (Shift ×10). Ctrl/⌘ C, V, D copy, paste and duplicate. Esc cancels.</div>
    </aside>
    {preview && pdf && <div className="overlay" onMouseDown={e => { if (e.target === e.currentTarget) setPreview(false); }}><div className="pdfed-preview" role="dialog" aria-label="Signer preview">
      <PreviewPane docId={docId} fields={fields} signers={signers} colorOf={color} onClose={() => setPreview(false)} />
    </div></div>}
  </div>;
}

function PartyRow({ s, on, color, count, editable, onPick, onRename }: { s: Recipient; on: boolean; color: string; count: number; editable: boolean; onPick: () => void; onRename: (name: string) => Promise<void> }) {
  const [edit, setEdit] = useState(false); const [name, setName] = useState(s.name);
  const pending = s.email.endsWith("@role.invalid");
  if (edit) return <form className="pdfed-recipient on" onSubmit={async e => { e.preventDefault(); if (name.trim() && name.trim() !== s.name) await onRename(name.trim()); setEdit(false); }}>
    <span className="dot" style={{ background: color }} /><input className="pdfed-party-input" autoFocus aria-label="Party name" value={name} onChange={e => setName(e.target.value)} onBlur={e => e.currentTarget.form?.requestSubmit()} onKeyDown={e => { if (e.key === "Escape") { setName(s.name); setEdit(false); } }} />
    <button type="submit" className="btn xs ghost" aria-label="Save name"><Check size={13} /></button></form>;
  return <div role="radio" aria-checked={on} tabIndex={0} className={`pdfed-recipient ${on ? "on" : ""}`} onClick={onPick} onKeyDown={e => { if (e.key === "Enter" || e.key === " ") onPick(); }} title={pending ? "Email is asked for when you send" : s.email}>
    <span className="dot" style={{ background: color }} /><span className="grow ellipsis">{s.name}{!pending && <span className="tiny faint"> · {s.email}</span>}</span>
    <span className="tiny faint">{count}</span>
    {editable && <button type="button" className="btn xs ghost" aria-label={`Rename ${s.name}`} onClick={e => { e.stopPropagation(); setName(s.name); setEdit(true); }}><Pencil size={12} /></button>}
  </div>;
}

function AddParty({ next, onAdd }: { next: string; onAdd: (name: string, email?: string) => Promise<void> }) {
  const [open, setOpen] = useState(false); const [name, setName] = useState(""); const [email, setEmail] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const go = async (n: string, e?: string) => { setBusy(true); setErr(null); try { await onAdd(n, e); setName(""); setEmail(""); setOpen(false); } catch (er: any) { setErr(er.message); } finally { setBusy(false); } };
  if (!open) return <div className="row gap-4"><button className="btn sm ghost" disabled={busy} onClick={() => go(next)} data-testid="add-party"><Plus size={13} /> Add {next}</button><button className="btn sm ghost" onClick={() => setOpen(true)}>Custom…</button></div>;
  const emailOk = !email.trim() || /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim());
  return <form className="pdfed-addparty" onSubmit={e => { e.preventDefault(); if (name.trim() && emailOk) go(name.trim(), email.trim() || undefined); }}>
    <input className="input mb-8" placeholder="Role or name, e.g. Client" aria-label="Party name" value={name} onChange={e => setName(e.target.value)} autoFocus />
    <input className="input mb-8" placeholder="Email (optional — asked when sending)" aria-label="Party email" type="email" value={email} onChange={e => setEmail(e.target.value)} />
    {err && <div className="tiny mb-8" style={{ color: "var(--bad)" }}>{err}</div>}
    <div className="row gap-8"><button className="btn sm primary" disabled={!name.trim() || !emailOk || busy} type="submit">{busy ? "Adding…" : "Add party"}</button><button className="btn sm ghost" type="button" onClick={() => setOpen(false)}>Cancel</button></div>
  </form>;
}

function PreviewPane({ docId, fields, signers, colorOf, onClose }: { docId: string; fields: PdfField[]; signers: Recipient[]; colorOf: (id: string) => string; onClose: () => void }) {
  const [rid, setRid] = useState(signers[0]?.id || ""); const [values, setValues] = useState<Record<string, string>>({});
  const r = signers.find(s => s.id === rid);
  return <div className="col" style={{ height: "100%" }}>
    <div className="row between" style={{ padding: "10px 14px", borderBottom: "1px solid var(--line)" }}>
      <div className="row gap-8"><Eye size={15} /><strong>Preview as signer</strong>
        <select className="select" style={{ width: 200 }} aria-label="Preview as" value={rid} onChange={e => { setRid(e.target.value); setValues({}); }}>{signers.map(s => <option key={s.id} value={s.id}>{s.name}</option>)}</select>
        <span className="dot" style={{ background: colorOf(rid) }} /><span className="tiny muted">Nothing you type here is saved or sent.</span></div>
      <button className="btn sm ghost" onClick={onClose} aria-label="Close preview"><X size={15} /></button>
    </div>
    <div style={{ flex: 1, overflow: "auto", padding: 16, background: "#e9e7e2" }}>
      <PdfSigner src={`/api/v1/documents/${docId}/source.pdf`} fields={fields.filter(f => f.recipient_id === rid)} masks={fields.filter(f => f.mask && f.recipient_id !== rid)} values={values} setValue={(id, v) => setValues(o => ({ ...o, [id]: v }))}
        signature={values.__sig || null} initials={values.__ini || ""} recipient={r ? { name: r.name, email: r.email } : undefined}
        onSignatureField={k => { const v = k === "signature" ? (r?.name || "Signature") : (r?.name || "S").split(/\s+/).map(p => p[0]).join("").toUpperCase(); setValues(o => ({ ...o, [k === "signature" ? "__sig" : "__ini"]: o[k === "signature" ? "__sig" : "__ini"] ? "" : v })); }} brand="#1f3a2e" />
    </div>
  </div>;
}

function Thumb({ pdf, n, active, count, onClick }: { pdf: PDFDocumentProxy; n: number; active: boolean; count: number; onClick: () => void }) {
  const c = useRef<HTMLCanvasElement>(null);
  useEffect(() => { let dead = false; pdf.getPage(n).then(p => { if (!dead && c.current) renderPage(p, c.current, 80); }); return () => { dead = true; }; }, [pdf, n]);
  return <button className={`pdfed-thumb ${active ? "on" : ""}`} onClick={onClick} aria-label={`Page ${n}`} aria-current={active ? "page" : undefined}>
    <canvas ref={c} /><span className="tiny">{n}{count ? ` · ${count}` : ""}</span></button>;
}

function PageView({ pdf, n, width, size, editable, armed, armedColor, onDrop, onDraw, onVisible, onBackground, children }: { pdf: PDFDocumentProxy; n: number; width: number; size: { w: number; h: number }; editable: boolean; armed: FieldKind | null; armedColor: string; onDrop: (k: FieldKind, fx: number, fy: number) => void; onDraw: (box: { x: number; y: number; w: number; h: number }, shift: boolean) => void; onVisible: () => void; onBackground: () => void; children: any }) {
  const wrap = useRef<HTMLDivElement>(null); const c = useRef<HTMLCanvasElement>(null); const [shown, setShown] = useState(false);
  const [draft, setDraft] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  const height = width * size.h / size.w;
  useEffect(() => { const el = wrap.current!; const io = new IntersectionObserver(([e]) => { if (e.isIntersecting) { setShown(true); if (e.intersectionRatio > 0.5) onVisible(); } }, { threshold: [0, 0.5], rootMargin: "400px 0px" }); io.observe(el); return () => io.disconnect(); }, []);
  useEffect(() => { if (!shown) return; let dead = false; pdf.getPage(n).then(p => { if (!dead && c.current) renderPage(p, c.current, width); }); return () => { dead = true; }; }, [shown, width, pdf, n]);
  const startDraw = (e: React.PointerEvent) => {
    const bg = e.target === e.currentTarget || e.target === c.current; if (!bg) return;
    if (!armed || !editable) { onBackground(); return; }
    e.preventDefault(); const r = wrap.current!.getBoundingClientRect(); const x0 = clamp01((e.clientX - r.left) / r.width), y0 = clamp01((e.clientY - r.top) / r.height);
    let box = { x: x0, y: y0, w: 0, h: 0 }; setDraft(box);
    const mv = (ev: PointerEvent) => { const x1 = clamp01((ev.clientX - r.left) / r.width), y1 = clamp01((ev.clientY - r.top) / r.height); box = { x: Math.min(x0, x1), y: Math.min(y0, y1), w: Math.abs(x1 - x0), h: Math.abs(y1 - y0) }; setDraft(box); };
    const up = (ev: PointerEvent) => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); setDraft(null); onDraw(box, ev.shiftKey); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
  };
  return <div ref={wrap} className={`pdfed-page ${armed && editable ? "drawing" : ""}`} data-page={n} data-testid={`pdf-page-${n}`} style={{ width, height }}
    onPointerDown={startDraw}
    onDragOver={e => { if (editable && e.dataTransfer.types.includes("application/x-wigmore-field")) { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; } }}
    onDrop={e => { const k = e.dataTransfer.getData("application/x-wigmore-field") as FieldKind; if (!k) return; e.preventDefault(); const r = wrap.current!.getBoundingClientRect(); onDrop(k, (e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height); }}>
    <canvas ref={c} aria-label={`PDF page ${n}`} />
    {children}
    {draft && <div className="pdfed-draft" style={{ left: `${draft.x * 100}%`, top: `${draft.y * 100}%`, width: `${draft.w * 100}%`, height: `${draft.h * 100}%`, borderColor: armedColor, background: `${armedColor}22` }} />}
  </div>;
}

function FieldBox({ f, color, selected, single, editable, who, signers, colorOf, onSelect, onMove, onResize, onPatch, onDelete, onCopy }: { f: PdfField; color: string; selected: boolean; single: boolean; editable: boolean; who: string; signers: Recipient[]; colorOf: (id: string) => string; onSelect: (add: boolean) => void; onMove: (dx: number, dy: number) => void; onResize: (dw: number, dh: number) => void; onPatch: (p: Partial<PdfField>) => void; onDelete: () => void; onCopy: () => void }) {
  const ref = useRef<HTMLDivElement>(null); const [editing, setEditing] = useState(false);
  const drag = (e: React.PointerEvent, mode: "move" | "resize") => {
    if (editing) return;
    e.stopPropagation(); onSelect(e.shiftKey); if (!editable) return;
    const page = ref.current!.parentElement!.getBoundingClientRect(); let lx = e.clientX, ly = e.clientY;
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
    const mv = (ev: PointerEvent) => { const dx = (ev.clientX - lx) / page.width, dy = (ev.clientY - ly) / page.height; lx = ev.clientX; ly = ev.clientY; mode === "move" ? onMove(dx, dy) : onResize(dx, dy); };
    const up = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", mv); window.addEventListener("pointerup", up);
  };
  const I = ICON[f.kind] || Type; const tiny = f.kind === "checkbox" || f.kind === "radio";
  return <div ref={ref} className={`pdfed-field k-${f.kind} ${selected ? "sel" : ""}`} data-testid="pdf-field" data-kind={f.kind} data-id={f.id}
    style={{ left: `${f.x * 100}%`, top: `${f.y * 100}%`, width: `${f.w * 100}%`, height: `${f.h * 100}%`, borderColor: color, background: `${color}1f`, color }}
    onPointerDown={e => drag(e, "move")} onDoubleClick={e => { e.stopPropagation(); if (editable && !tiny) setEditing(true); }}
    tabIndex={0} role="button" aria-label={`${f.label} for ${who}${f.required ? ", required" : ""}`} title={`${f.label} · ${who} — double-click to rename`}>
    {tiny ? <span className="pdfed-field-label">{f.kind === "checkbox" ? "☐" : "◯"}</span>
      : editing ? <input className="pdfed-field-input" autoFocus defaultValue={f.label} aria-label="Field name" onPointerDown={e => e.stopPropagation()}
          onBlur={e => { onPatch({ label: e.target.value.trim() || f.label }); setEditing(false); }} onKeyDown={e => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") setEditing(false); e.stopPropagation(); }} />
      : <span className="pdfed-field-label"><I size={11} style={{ flex: "none" }} />{f.label}{f.required ? " *" : ""}</span>}
    {selected && single && editable && !editing && <div className="pdfed-mini" onPointerDown={e => e.stopPropagation()} role="toolbar" aria-label="Field actions">
      <select aria-label="Party" value={f.recipient_id} onChange={e => onPatch({ recipient_id: e.target.value })} style={{ color: colorOf(f.recipient_id) }}>{signers.map(s => <option key={s.id} value={s.id}>{s.name}</option>)}</select>
      {!tiny && <button title={f.required ? "Required — click to make optional" : "Optional — click to make required"} aria-pressed={f.required} className={f.required ? "on" : ""} onClick={() => onPatch({ required: !f.required })}><Asterisk size={12} /></button>}
      <button title="Duplicate" aria-label="Duplicate field" onClick={onCopy}><Copy size={12} /></button>
      <button title="Delete" aria-label="Delete this field" onClick={onDelete}><Trash2 size={12} /></button>
    </div>}
    {selected && editable && <span className="pdfed-handle" onPointerDown={e => drag(e, "resize")} aria-hidden />}
  </div>;
}

function FieldProps({ f, signers, editable, onChange }: { f: PdfField; signers: Recipient[]; editable: boolean; onChange: (p: Partial<PdfField>) => void }) {
  return <div className="pdfed-props mt-16" data-testid="field-props">
    <div className="panel-title mb-8">{FIELD_LABEL[f.kind]} properties</div>
    <label className="lbl">Name shown to the signer<input className="input" disabled={!editable} value={f.label} onChange={e => onChange({ label: e.target.value })} /></label>
    <label className="lbl">Party<select className="select" disabled={!editable} value={f.recipient_id} onChange={e => onChange({ recipient_id: e.target.value })}>{signers.map(s => <option key={s.id} value={s.id}>{s.name}</option>)}</select></label>
    <label className="check small"><input type="checkbox" disabled={!editable} checked={f.required} onChange={e => onChange({ required: e.target.checked })} /> Required</label>
    <label className="check small" title="Paint the box white in the signed PDF — hides {{tag}} text or anything under the field"><input type="checkbox" disabled={!editable} checked={!!f.mask} onChange={e => onChange({ mask: e.target.checked })} /> Cover what's underneath</label>
    {f.kind === "radio" && <><label className="lbl">Group<input className="input" disabled={!editable} value={f.group_name || ""} onChange={e => onChange({ group_name: e.target.value })} /></label>
      <label className="lbl">Value<input className="input" disabled={!editable} value={f.option_value || ""} onChange={e => onChange({ option_value: e.target.value })} /></label></>}
    {f.kind === "dropdown" && <label className="lbl">Options (one per line)<textarea className="textarea" rows={4} disabled={!editable} value={f.options.join("\n")} onChange={e => onChange({ options: e.target.value.split("\n").map(s => s.trim()).filter(Boolean) })} /></label>}
    {f.kind === "text" && <label className="lbl">Max length<input className="input" type="number" min={1} max={2000} disabled={!editable} value={f.max_length ?? ""} onChange={e => onChange({ max_length: e.target.value ? +e.target.value : null })} /></label>}
    {["text", "date", "name", "email", "dropdown", "number", "phone"].includes(f.kind) && <label className="lbl">Font size<input className="input" type="number" min={6} max={24} disabled={!editable} value={f.font_size} onChange={e => onChange({ font_size: +e.target.value || 11 })} /></label>}
    <div className="tiny faint mono mt-8" data-testid="field-geom">p{f.page} x {f.x.toFixed(4)} y {f.y.toFixed(4)} w {f.w.toFixed(4)} h {f.h.toFixed(4)}</div>
  </div>;
}
