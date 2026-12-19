"use client";
// Quick Sign template builder (DocuSeal-style): parties in the editor, draw or drag fields,
// autodetect, right-click menu, autosave. Fields are stored per party (role) as fractions of
// the displayed page, the same geometry as document fields.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { Signature, PenLine, CalendarDays, User, AtSign, Type, CheckSquare, CircleDot, ChevronDownSquare, Hash, Phone, ListChecks, Image as ImageIcon, Stamp, Paperclip,
  Pencil, Plus, Trash2, Copy, Wand2, X, Check, ChevronDown, GripVertical } from "lucide-react";
import { api } from "@/lib/api";
import { loadPdf, renderPage, displaySize, FieldKind, FIELD_SIZE, FIELD_LABEL, RECIPIENT_COLORS, OPTION_KINDS, clamp01, uid } from "@/lib/pdf";
import { useToast } from "@/components/ui";
import { autodetect } from "./autodetect";

export type QField = { id: string; role: string; kind: FieldKind; label: string; required: boolean; options: string[]; page: number; x: number; y: number; w: number; h: number;
  group_name?: string | null; option_value?: string | null; font_size?: number };
export type QTemplate = { id: string; name: string; roles: string[]; fields: QField[]; pdf_pages: any[]; message?: string | null; submissions: number; archived_at?: string | null };

export const PALETTE: { kind: FieldKind; icon: any; name: string }[] = [
  { kind: "text", icon: Type, name: "Text" }, { kind: "signature", icon: Signature, name: "Signature" }, { kind: "initials", icon: PenLine, name: "Initials" },
  { kind: "date", icon: CalendarDays, name: "Date" }, { kind: "number", icon: Hash, name: "Number" }, { kind: "image", icon: ImageIcon, name: "Image" },
  { kind: "checkbox", icon: CheckSquare, name: "Checkbox" }, { kind: "multiple", icon: ListChecks, name: "Multiple" }, { kind: "file", icon: Paperclip, name: "File" },
  { kind: "radio", icon: CircleDot, name: "Radio" }, { kind: "dropdown", icon: ChevronDownSquare, name: "Select" }, { kind: "stamp", icon: Stamp, name: "Stamp" },
  { kind: "phone", icon: Phone, name: "Phone" }, { kind: "name", icon: User, name: "Full name" }, { kind: "email", icon: AtSign, name: "Email" },
];
const ICON = Object.fromEntries(PALETTE.map(p => [p.kind, p.icon])) as Record<FieldKind, any>;
const MIME = "application/x-quicksign-field";
export const roleColor = (roles: string[], r: string) => RECIPIENT_COLORS[Math.max(0, roles.indexOf(r)) % RECIPIENT_COLORS.length];
const ORDINAL = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth", "Ninth", "Tenth"];

export function Builder({ tpl, onSaved }: { tpl: QTemplate; onSaved: (t: QTemplate) => void }) {
  const toast = useToast();
  const [roles, setRoles] = useState<string[]>(tpl.roles); const [fields, setFields] = useState<QField[]>(tpl.fields);
  const [active, setActive] = useState(tpl.roles[0]); const [tool, setTool] = useState<FieldKind>("text"); const [sel, setSel] = useState<string | null>(null);
  const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null); const [sizes, setSizes] = useState<{ w: number; h: number }[]>([]); const [err, setErr] = useState<string | null>(null);
  const [width, setWidth] = useState(760); const [state, setState] = useState<"saved" | "dirty" | "saving" | "error">("saved");
  const [menu, setMenu] = useState<{ x: number; y: number; page: number; fx: number; fy: number; field?: string } | null>(null);
  const [partyOpen, setPartyOpen] = useState(false); const [renaming, setRenaming] = useState<string | null>(null); const [detecting, setDetecting] = useState(false);
  const clip = useRef<QField | null>(null); const scroller = useRef<HTMLDivElement>(null); const first = useRef(true);

  useEffect(() => { (async () => {
    try { const d = await loadPdf(`/api/v1/sign-templates/${tpl.id}/source.pdf`); setPdf(d); const s = []; for (let i = 1; i <= d.numPages; i++) s.push(displaySize(await d.getPage(i))); setSizes(s); }
    catch (e: any) { setErr(e.message); }
  })(); }, [tpl.id]);
  useEffect(() => { const el = scroller.current; if (!el) return; const ro = new ResizeObserver(() => setWidth(Math.max(320, Math.min(900, el.clientWidth - 40)))); ro.observe(el); return () => ro.disconnect(); }, [pdf]);

  // Autosave 700 ms after the last change.
  useEffect(() => {
    if (first.current) { first.current = false; return; }
    setState("dirty");
    const t = setTimeout(async () => {
      setState("saving");
      try { const r: any = await api(`/sign-templates/${tpl.id}`, { method: "PUT", body: { roles, fields } }); setState("saved"); onSaved(r); }
      catch (e: any) { setState("error"); toast(e.message, true); }
    }, 700);
    return () => clearTimeout(t);
  }, [roles, fields]);

  const color = useCallback((r: string) => roleColor(roles, r), [roles]);
  const selected = fields.find(f => f.id === sel) || null;
  const change = (id: string, p: Partial<QField>) => setFields(fs => fs.map(f => f.id === id ? { ...f, ...p } : f));
  const nextLabel = (kind: FieldKind, role: string) => {
    const base = FIELD_LABEL[kind]; const n = fields.filter(f => f.role === role && f.kind === kind).length;
    return n === 0 ? base : `${base} ${n + 1}`;
  };
  const add = (kind: FieldKind, page: number, box?: { x: number; y: number; w: number; h: number }, cx?: number, cy?: number) => {
    const ps = sizes[page - 1]; if (!ps) return;
    const [pw, ph] = FIELD_SIZE[kind]; const w = box?.w ?? Math.min(0.9, pw / ps.w), h = box?.h ?? Math.min(0.5, ph / ps.h);
    const x = clamp01(Math.min(1 - w, box?.x ?? (cx ?? 0.5) - w / 2)), y = clamp01(Math.min(1 - h, box?.y ?? (cy ?? 0.4) - h / 2));
    const f: QField = { id: uid(), role: active, kind, label: nextLabel(kind, active), required: !["checkbox", "image", "file", "stamp"].includes(kind),
      options: OPTION_KINDS.includes(kind) ? ["Option 1", "Option 2"] : [], page, x, y, w, h,
      ...(kind === "radio" ? { group_name: "Choice", option_value: `Option ${fields.filter(g => g.kind === "radio").length + 1}` } : {}) };
    setFields(fs => [...fs, f]); setSel(f.id); return f;
  };
  const remove = (id: string) => { setFields(fs => fs.filter(f => f.id !== id)); if (sel === id) setSel(null); };
  const duplicate = (src: QField, dy = 0.03) => { const f = { ...src, id: uid(), y: clamp01(Math.min(1 - src.h, src.y + dy)), label: nextLabel(src.kind, src.role) }; setFields(fs => [...fs, f]); setSel(f.id); };

  // Keyboard: Delete, arrows (Shift ×10), Ctrl/⌘ C, V, D.
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement; if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
      const mod = e.ctrlKey || e.metaKey;
      if (e.key === "Escape") { setMenu(null); setSel(null); return; }
      if (!selected) { if (mod && e.key.toLowerCase() === "v" && clip.current) { e.preventDefault(); duplicate(clip.current, 0.03); } return; }
      if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); remove(selected.id); }
      else if (mod && e.key.toLowerCase() === "c") { clip.current = selected; toast("Field copied"); }
      else if (mod && e.key.toLowerCase() === "v" && clip.current) { e.preventDefault(); duplicate(clip.current); }
      else if (mod && e.key.toLowerCase() === "d") { e.preventDefault(); duplicate(selected); }
      else if (e.key.startsWith("Arrow")) {
        e.preventDefault(); const st = (e.shiftKey ? 10 : 1) / 1000;
        const dx = e.key === "ArrowLeft" ? -st : e.key === "ArrowRight" ? st : 0, dy = e.key === "ArrowUp" ? -st : e.key === "ArrowDown" ? st : 0;
        change(selected.id, { x: clamp01(Math.min(1 - selected.w, selected.x + dx)), y: clamp01(Math.min(1 - selected.h, selected.y + dy)) });
      }
    };
    window.addEventListener("keydown", on); return () => window.removeEventListener("keydown", on);
  }, [selected, fields]);
  useEffect(() => { const c = () => setMenu(null); window.addEventListener("click", c); return () => window.removeEventListener("click", c); }, []);

  const runDetect = async () => {
    if (!pdf) return; setDetecting(true);
    try {
      const found = await autodetect(pdf, roles, active, fields);
      if (!found.length) { toast("No fields found. Draw them on the page instead."); return; }
      setFields(fs => [...fs, ...found.map(d => ({ id: uid(), role: d.role, kind: d.kind, label: d.label, required: !["checkbox"].includes(d.kind), options: [], page: d.page, x: d.x, y: d.y, w: d.w, h: d.h }))]);
      toast(`Added ${found.length} field${found.length > 1 ? "s" : ""}. Check each party's fields before sending.`);
    } catch (e: any) { toast(e.message, true); } finally { setDetecting(false); }
  };
  const addParty = () => { const used = new Set(roles.map(r => r.toLowerCase())); let i = roles.length; let name = `${ORDINAL[i] || "Next"} party`; while (used.has(name.toLowerCase())) name = `Party ${++i + 1}`;
    if (roles.length >= 10) { toast("A template can have up to 10 parties.", true); return; } setRoles([...roles, name]); setActive(name); setPartyOpen(false); };
  const renameParty = (from: string, to: string) => {
    to = to.trim(); setRenaming(null); if (!to || to === from) return;
    if (roles.some(r => r.toLowerCase() === to.toLowerCase())) { toast(`There's already a party called ${to}.`, true); return; }
    setRoles(rs => rs.map(r => r === from ? to : r)); setFields(fs => fs.map(f => f.role === from ? { ...f, role: to } : f)); if (active === from) setActive(to);
  };
  const removeParty = (r: string) => {
    if (roles.length === 1) return; const n = fields.filter(f => f.role === r).length;
    if (n && !confirm(`Remove ${r} and their ${n} field(s)?`)) return;
    setRoles(rs => rs.filter(x => x !== r)); setFields(fs => fs.filter(f => f.role !== r)); if (active === r) setActive(roles.find(x => x !== r)!);
  };

  const mine = fields.filter(f => f.role === active);
  return <div className="qs-builder">
    <aside className="qs-thumbs" aria-label="Pages">
      {pdf && sizes.map((s, i) => <Thumb key={i} pdf={pdf} n={i + 1} onClick={() => document.querySelector(`[data-qs-page="${i + 1}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" })} />)}
      <div className="tiny faint mt-8">{state === "saving" ? "Saving…" : state === "dirty" ? "Unsaved changes" : state === "error" ? "Not saved" : "All changes saved"}</div>
    </aside>
    <section className="qs-pages" ref={scroller} onClick={e => { if (e.target === e.currentTarget) setSel(null); }}>
      {err && <div className="error-box">{err}</div>}
      {pdf && sizes.map((s, i) => <QPage key={i} pdf={pdf} n={i + 1} width={width} size={s} tool={tool}
        onDraw={(box) => add(tool, i + 1, box)} onDrop={(kind, fx, fy) => add(kind, i + 1, undefined, fx, fy)} onBackground={() => setSel(null)}
        onMenu={(x, y, fx, fy) => setMenu({ x, y, page: i + 1, fx, fy })}>
        {fields.filter(f => f.page === i + 1).map(f => <QBox key={f.id} f={f} color={color(f.role)} selected={sel === f.id} dim={f.role !== active}
          onSelect={() => { setSel(f.id); if (f.role !== active) setActive(f.role); }} onRemove={() => remove(f.id)}
          onMenu={(x, y) => { setSel(f.id); setMenu({ x, y, page: f.page, fx: f.x, fy: f.y, field: f.id }); }}
          onChange={p => change(f.id, p)} />)}
      </QPage>)}
      {!pdf && !err && <div className="sheet skeleton-sheet" />}
    </section>
    <aside className="qs-side">
      <div className="qs-party">
        <div className="qs-party-head">
          <span className="dot" style={{ background: color(active) }} />
          {renaming === active ? <input autoFocus className="input sm" defaultValue={active} aria-label="Party name" onBlur={e => renameParty(active, e.target.value)} onKeyDown={e => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") setRenaming(null); }} />
            : <button className="qs-party-name" onClick={e => { e.stopPropagation(); setPartyOpen(!partyOpen); }} aria-haspopup="menu" aria-expanded={partyOpen} data-testid="party-switch">{active} <ChevronDown size={13} /></button>}
          <button className="btn xs ghost" aria-label="Rename party" onClick={() => setRenaming(active)} data-testid="party-rename"><Pencil size={13} /></button>
          <button className="btn xs ghost" aria-label="Add party" onClick={addParty} data-testid="party-add"><Plus size={14} /></button>
        </div>
        {partyOpen && <div className="qs-party-menu" role="menu" onClick={e => e.stopPropagation()}>
          {roles.map(r => <div key={r} className={`qs-party-item ${r === active ? "on" : ""}`}><button role="menuitem" onClick={() => { setActive(r); setPartyOpen(false); }}><span className="dot" style={{ background: color(r) }} />{r}</button>
            {roles.length > 1 && <button className="btn xs ghost" aria-label={`Remove ${r}`} onClick={() => removeParty(r)}><X size={12} /></button>}</div>)}
          <button role="menuitem" className="qs-party-add" onClick={addParty}><Plus size={13} /> Add {ORDINAL[roles.length]?.toLowerCase() || "another"} party</button>
        </div>}
        <ul className="qs-fieldlist" aria-label={`${active}'s fields`}>
          {mine.map(f => { const I = ICON[f.kind]; return <li key={f.id} className={sel === f.id ? "on" : ""}><button onClick={() => { setSel(f.id); document.querySelector(`[data-qs-field="${f.id}"]`)?.scrollIntoView({ behavior: "smooth", block: "center" }); }}><I size={13} /> {f.label}</button></li>; })}
          {mine.length === 0 && <li className="tiny faint">No fields for {active} yet.</li>}
        </ul>
      </div>
      <div className="qs-palette" role="toolbar" aria-label="Field types">
        {PALETTE.map(({ kind, icon: I, name }) => <button key={kind} className={`qs-tool ${tool === kind ? "on" : ""}`} draggable data-testid={`qs-tool-${kind}`}
          onDragStart={e => { e.dataTransfer.setData(MIME, kind); e.dataTransfer.effectAllowed = "copy"; }} onClick={() => setTool(kind)} title={`Draw a ${name} field`}>
          <GripVertical size={11} className="grip" /><I size={17} style={{ color: tool === kind ? color(active) : undefined }} /><span>{name}</span></button>)}
      </div>
      <ul className="qs-hints tiny muted">
        <li>Draw a {PALETTE.find(p => p.kind === tool)?.name.toLowerCase()} field on the page with the mouse</li>
        <li>Drag and drop any field type onto the page</li>
        <li>Click a field type above to start drawing it</li>
      </ul>
      <button className="btn sm qs-detect" onClick={runDetect} disabled={!pdf || detecting} data-testid="autodetect"><Wand2 size={14} /> {detecting ? "Detecting…" : "Autodetect fields"}</button>
      {selected && <Props f={selected} roles={roles} color={color} onChange={p => change(selected.id, p)} onRemove={() => remove(selected.id)} onDuplicate={() => duplicate(selected)} />}
    </aside>
    {menu && <div className="qs-menu" style={{ left: menu.x, top: menu.y }} role="menu" onClick={e => e.stopPropagation()}>
      {menu.field ? <>
        <button role="menuitem" onClick={() => { const f = fields.find(x => x.id === menu.field)!; clip.current = f; setMenu(null); toast("Field copied"); }}><Copy size={13} /> Copy <kbd>⌘C</kbd></button>
        <button role="menuitem" onClick={() => { duplicate(fields.find(x => x.id === menu.field)!); setMenu(null); }}><Copy size={13} /> Duplicate <kbd>⌘D</kbd></button>
        <button role="menuitem" onClick={() => { const f = fields.find(x => x.id === menu.field)!; change(f.id, { required: !f.required }); setMenu(null); }}><Check size={13} /> {fields.find(x => x.id === menu.field)?.required ? "Make optional" : "Make required"}</button>
        <button role="menuitem" className="danger" onClick={() => { remove(menu.field!); setMenu(null); }}><Trash2 size={13} /> Delete <kbd>Del</kbd></button>
      </> : <>
        <button role="menuitem" disabled={!clip.current} onClick={() => { const c = clip.current!; const f = { ...c, id: uid(), page: menu.page, x: clamp01(Math.min(1 - c.w, menu.fx)), y: clamp01(Math.min(1 - c.h, menu.fy)) }; setFields(fs => [...fs, f]); setSel(f.id); setMenu(null); }}><Copy size={13} /> Paste <kbd>⌘V</kbd></button>
        <button role="menuitem" onClick={() => { add(tool, menu.page, undefined, menu.fx, menu.fy); setMenu(null); }}><Plus size={13} /> Add {PALETTE.find(p => p.kind === tool)?.name.toLowerCase()} here</button>
        <button role="menuitem" onClick={() => { setMenu(null); runDetect(); }}><Wand2 size={13} /> Autodetect fields</button>
      </>}
    </div>}
  </div>;
}

function Thumb({ pdf, n, onClick }: { pdf: PDFDocumentProxy; n: number; onClick: () => void }) {
  const c = useRef<HTMLCanvasElement>(null);
  useEffect(() => { pdf.getPage(n).then(p => c.current && renderPage(p, c.current, 120)); }, [pdf, n]);
  return <button className="qs-thumb" onClick={onClick} aria-label={`Go to page ${n}`}><canvas ref={c} /><span className="tiny faint">{n}</span></button>;
}

function QPage({ pdf, n, width, size, tool, onDraw, onDrop, onBackground, onMenu, children }: { pdf: PDFDocumentProxy; n: number; width: number; size: { w: number; h: number }; tool: FieldKind;
  onDraw: (b: { x: number; y: number; w: number; h: number }) => void; onDrop: (k: FieldKind, fx: number, fy: number) => void; onBackground: () => void; onMenu: (x: number, y: number, fx: number, fy: number) => void; children: any }) {
  const c = useRef<HTMLCanvasElement>(null); const wrap = useRef<HTMLDivElement>(null); const [draft, setDraft] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  useEffect(() => { let dead = false; pdf.getPage(n).then(p => { if (!dead && c.current) renderPage(p, c.current, width); }); return () => { dead = true; }; }, [pdf, n, width]);
  const frac = (e: { clientX: number; clientY: number }) => { const r = wrap.current!.getBoundingClientRect(); return [clamp01((e.clientX - r.left) / r.width), clamp01((e.clientY - r.top) / r.height)]; };
  const down = (e: React.PointerEvent) => {
    if (e.button !== 0 || e.target !== e.currentTarget) return;
    const [sx, sy] = frac(e); let moved = false; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => { const [x, y] = frac(ev); if (Math.abs(x - sx) * width > 6 || Math.abs(y - sy) * width > 6) moved = true;
      if (moved) setDraft({ x: Math.min(sx, x), y: Math.min(sy, y), w: Math.abs(x - sx), h: Math.abs(y - sy) }); };
    const up = (ev: PointerEvent) => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up);
      const [x, y] = frac(ev); setDraft(null);
      if (moved) { const b = { x: Math.min(sx, x), y: Math.min(sy, y), w: Math.max(0.012, Math.abs(x - sx)), h: Math.max(0.01, Math.abs(y - sy)) }; onDraw(b); } else onBackground(); };
    window.addEventListener("pointermove", move); window.addEventListener("pointerup", up);
  };
  return <div ref={wrap} className={`qs-page tool-${tool}`} data-qs-page={n} data-testid={`qs-page-${n}`} style={{ width, height: width * size.h / size.w }}
    onPointerDown={down} onDragOver={e => { if (e.dataTransfer.types.includes(MIME)) { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; } }}
    onDrop={e => { const k = e.dataTransfer.getData(MIME) as FieldKind; if (!k) return; e.preventDefault(); const [fx, fy] = frac(e); onDrop(k, fx, fy); }}
    onContextMenu={e => { if (e.target !== e.currentTarget) return; e.preventDefault(); const [fx, fy] = frac(e); onMenu(e.clientX, e.clientY, fx, fy); }}>
    <canvas ref={c} aria-label={`Page ${n}`} style={{ pointerEvents: "none" }} />
    {children}
    {draft && <div className="qs-draft" style={{ left: `${draft.x * 100}%`, top: `${draft.y * 100}%`, width: `${draft.w * 100}%`, height: `${draft.h * 100}%` }} />}
  </div>;
}

function QBox({ f, color, selected, dim, onSelect, onRemove, onMenu, onChange }: { f: QField; color: string; selected: boolean; dim: boolean; onSelect: () => void; onRemove: () => void;
  onMenu: (x: number, y: number) => void; onChange: (p: Partial<QField>) => void }) {
  const ref = useRef<HTMLDivElement>(null); const I = ICON[f.kind];
  const drag = (e: React.PointerEvent, mode: "move" | "resize") => {
    if (e.button !== 0) return; e.stopPropagation(); onSelect();
    const page = ref.current!.parentElement!.getBoundingClientRect(); const sx = e.clientX, sy = e.clientY; const o = { x: f.x, y: f.y, w: f.w, h: f.h };
    const move = (ev: PointerEvent) => { const dx = (ev.clientX - sx) / page.width, dy = (ev.clientY - sy) / page.height;
      if (mode === "move") onChange({ x: clamp01(Math.min(1 - o.w, o.x + dx)), y: clamp01(Math.min(1 - o.h, o.y + dy)) });
      else onChange({ w: Math.max(0.012, Math.min(1 - o.x, o.w + dx)), h: Math.max(0.008, Math.min(1 - o.y, o.h + dy)) }); };
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move); window.addEventListener("pointerup", up);
  };
  return <div ref={ref} className={`qs-field ${selected ? "sel" : ""} ${dim ? "dim" : ""}`} data-qs-field={f.id} data-testid="qs-field" data-kind={f.kind} data-role={f.role}
    style={{ left: `${f.x * 100}%`, top: `${f.y * 100}%`, width: `${f.w * 100}%`, height: `${f.h * 100}%`, borderColor: color, background: `${color}1f` }}
    onPointerDown={e => drag(e, "move")} onContextMenu={e => { e.preventDefault(); e.stopPropagation(); onMenu(e.clientX, e.clientY); }} tabIndex={0} role="button" aria-label={`${f.label} for ${f.role}`}>
    {selected && <div className="qs-chip" style={{ background: color }} onPointerDown={e => e.stopPropagation()}><I size={11} /> {f.label}<button aria-label="Delete field" onClick={onRemove}><X size={11} /></button></div>}
    <span className="qs-field-in" style={{ color }}><I size={13} className="qs-field-icon" /><span className="qs-field-label">{f.label}</span></span>
    {selected && <span className="qs-handle" style={{ background: color }} onPointerDown={e => drag(e, "resize")} aria-hidden />}
  </div>;
}

function Props({ f, roles, color, onChange, onRemove, onDuplicate }: { f: QField; roles: string[]; color: (r: string) => string; onChange: (p: Partial<QField>) => void; onRemove: () => void; onDuplicate: () => void }) {
  return <div className="qs-props" data-testid="qs-props">
    <div className="row between mb-8"><strong className="small">{FIELD_LABEL[f.kind]}</strong><span className="row gap-4">
      <button className="btn xs ghost" aria-label="Duplicate" onClick={onDuplicate}><Copy size={13} /></button><button className="btn xs ghost" aria-label="Delete" onClick={onRemove}><Trash2 size={13} /></button></span></div>
    <label className="lbl">Name<input className="input sm" value={f.label} onChange={e => onChange({ label: e.target.value })} data-testid="qs-prop-label" /></label>
    <label className="lbl">Party<select className="select sm" value={f.role} onChange={e => onChange({ role: e.target.value })}>{roles.map(r => <option key={r}>{r}</option>)}</select></label>
    <label className="check small"><input type="checkbox" checked={f.required} onChange={e => onChange({ required: e.target.checked })} /> Required</label>
    {OPTION_KINDS.includes(f.kind) && <label className="lbl">Options, one per line<textarea className="textarea" rows={4} value={f.options.join("\n")} onChange={e => onChange({ options: e.target.value.split("\n").map(s => s.trimStart()).slice(0, 100) })} /></label>}
    {f.kind === "radio" && <><label className="lbl">Group<input className="input sm" value={f.group_name || ""} onChange={e => onChange({ group_name: e.target.value })} /></label>
      <label className="lbl">Value<input className="input sm" value={f.option_value || ""} onChange={e => onChange({ option_value: e.target.value })} /></label></>}
    <div className="tiny faint mt-8" style={{ borderLeft: `3px solid ${color(f.role)}`, paddingLeft: 6 }}>Page {f.page} · arrows nudge, Shift ×10</div>
  </div>;
}
