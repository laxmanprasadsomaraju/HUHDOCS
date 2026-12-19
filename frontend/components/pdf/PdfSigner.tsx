"use client";
// Recipient view of an uploaded PDF: pages rendered with PDF.js at the device width, the
// recipient's own fields overlaid at their stored fractions, a "next required field" guide,
// and accessible native inputs inside each field (keyboard and screen-reader operable).
import { useEffect, useRef, useState } from "react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { loadPdf, renderPage, displaySize, PdfField, imageToPng } from "@/lib/pdf";

export type SignerValues = Record<string, string>;
export function PdfSigner({ token, fields, values, setValue, signature, initials, onSignatureField, brand }: {
  token: string; fields: PdfField[]; values: SignerValues; setValue: (id: string, v: string) => void;
  signature: string | null; initials: string; onSignatureField: (kind: "signature" | "initials") => void; brand: string;
}) {
  const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null); const [sizes, setSizes] = useState<{ w: number; h: number }[]>([]); const [err, setErr] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null); const [width, setWidth] = useState(360);
  useEffect(() => { (async () => { try { const d = await loadPdf(`/api/v1/public/sign/${token}/source.pdf`); setPdf(d); const s = []; for (let i = 1; i <= d.numPages; i++) s.push(displaySize(await d.getPage(i))); setSizes(s); } catch (e: any) { setErr(e.message); } })(); }, [token]);
  useEffect(() => { const el = box.current; if (!el) return; const ro = new ResizeObserver(() => setWidth(Math.min(900, el.clientWidth))); ro.observe(el); return () => ro.disconnect(); }, []);
  const missing = fields.filter(f => f.required && !filled(f, values, signature, initials, fields));
  const need = Math.max(missing.length, fields.filter(f => f.required && !["date", "name", "email"].includes(f.kind) && !(f.kind === "radio" && fields.some(g => g.kind === "radio" && g.group_name === f.group_name && g.id < f.id))).length);
  const next = () => { const f = missing[0]; if (!f) return; const el = document.querySelector(`[data-field="${f.id}"]`) as HTMLElement | null; el?.scrollIntoView({ behavior: "smooth", block: "center" }); (el?.querySelector("input,select,button") as HTMLElement | null)?.focus({ preventScroll: true }); };
  if (err) return <div className="error-box">{err}</div>;
  return <div ref={box} className="pdfsign">
    <div className="pdfsign-guide" role="status" aria-live="polite">
      <span>{missing.length ? <>Step {need - missing.length + 1} of {need}: <strong>{missing[0].label}</strong> · {missing.length} required field{missing.length > 1 ? "s" : ""} left</> : "All required fields complete — sign below"}</span>
      {missing.length > 0 && <button className="btn sm" style={{ background: brand, borderColor: brand, color: "#fff" }} onClick={next} data-testid="next-field">{missing.length === need ? "Start" : "Next field"}</button>}
    </div>
    {pdf && sizes.map((s, i) => <SignPage key={i} pdf={pdf} n={i + 1} width={width} size={s}>
      {fields.filter(f => f.page === i + 1).map(f => <SignField key={f.id} f={f} group={fields} values={values} setValue={setValue} signature={signature} initials={initials} onSignatureField={onSignatureField} />)}
    </SignPage>)}
    {!pdf && <div className="sheet skeleton-sheet" />}
  </div>;
}

export function filled(f: PdfField, v: SignerValues, signature: string | null, initials: string, all: PdfField[]) {
  if (f.kind === "signature") return !!signature;
  if (f.kind === "initials") return !!initials.trim();
  if (["date", "name", "email"].includes(f.kind)) return true; // filled by the platform from the signing record
  if (f.kind === "checkbox") return v[f.id] === "true";
  if (f.kind === "radio") return all.some(g => g.kind === "radio" && g.group_name === f.group_name && v[g.id] === "true");
  if (f.kind === "multiple") { try { return (JSON.parse(v[f.id] || "[]") as string[]).length > 0; } catch { return false; } }
  return !!(v[f.id] || "").trim();
}

/** Turns the signer's local values into the API shape (multiple choice → list, file → {name, data}). */
export function apiValues(fields: PdfField[], v: SignerValues) {
  const out: Record<string, any> = {};
  for (const [k, val] of Object.entries(v)) {
    const f = fields.find(x => x.id === k);
    if (f?.kind === "multiple") { try { out[k] = JSON.parse(val || "[]"); } catch { out[k] = []; } }
    else if (f?.kind === "file") { try { out[k] = val ? JSON.parse(val) : null; } catch { out[k] = null; } }
    else out[k] = val;
  }
  return out;
}

function SignPage({ pdf, n, width, size, children }: { pdf: PDFDocumentProxy; n: number; width: number; size: { w: number; h: number }; children: any }) {
  const c = useRef<HTMLCanvasElement>(null); const wrap = useRef<HTMLDivElement>(null); const [shown, setShown] = useState(n <= 2);
  useEffect(() => { const io = new IntersectionObserver(([e]) => e.isIntersecting && setShown(true), { rootMargin: "600px 0px" }); io.observe(wrap.current!); return () => io.disconnect(); }, []);
  useEffect(() => { if (!shown) return; let dead = false; pdf.getPage(n).then(p => { if (!dead && c.current) renderPage(p, c.current, width); }); return () => { dead = true; }; }, [shown, width]);
  return <div ref={wrap} className="pdfed-page" style={{ width, height: width * size.h / size.w }} data-testid={`sign-page-${n}`}><canvas ref={c} aria-label={`Page ${n}`} />{children}</div>;
}

function SignField({ f, group, values, setValue, signature, initials, onSignatureField }: { f: PdfField; group: PdfField[]; values: SignerValues; setValue: (id: string, v: string) => void; signature: string | null; initials: string; onSignatureField: (k: "signature" | "initials") => void }) {
  const style = { left: `${f.x * 100}%`, top: `${f.y * 100}%`, width: `${f.w * 100}%`, height: `${f.h * 100}%` } as const;
  const ok = filled(f, values, signature, initials, group);
  const cls = `pdfsign-field k-${f.kind} ${ok ? "done" : f.required ? "req" : ""}`;
  const label = `${f.label}${f.required ? " (required)" : ""}`;
  if (f.kind === "signature" || f.kind === "initials") {
    const val = f.kind === "signature" ? signature : initials;
    return <div className={cls} style={style} data-field={f.id}><button type="button" aria-label={label} onClick={() => onSignatureField(f.kind as any)} data-testid={`sign-${f.kind}`}>
      {val ? (val.startsWith("data:image") ? <img src={val} alt="Your signature" /> : <span className="sig-typed">{val}</span>) : <span>{f.kind === "signature" ? "Sign" : "Initial"}</span>}</button></div>;
  }
  if (f.kind === "date" || f.kind === "name" || f.kind === "email") return <div className={cls} style={style} data-field={f.id}><span className="auto" aria-label={label}>{f.kind === "date" ? new Date().toISOString().slice(0, 10) : f.label}</span></div>;
  if (f.kind === "checkbox") return <div className={cls} style={style} data-field={f.id}><input type="checkbox" aria-label={label} checked={values[f.id] === "true"} onChange={e => setValue(f.id, String(e.target.checked))} /></div>;
  if (f.kind === "radio") return <div className={cls} style={style} data-field={f.id}><input type="radio" name={`g-${f.group_name}`} aria-label={`${f.group_name}: ${f.option_value}`} checked={values[f.id] === "true"}
    onChange={() => group.filter(g => g.kind === "radio" && g.group_name === f.group_name).forEach(g => setValue(g.id, g.id === f.id ? "true" : "false"))} /></div>;
  if (f.kind === "dropdown") return <div className={cls} style={style} data-field={f.id}><select aria-label={label} value={values[f.id] || ""} onChange={e => setValue(f.id, e.target.value)}><option value="">Choose…</option>{f.options.map(o => <option key={o}>{o}</option>)}</select></div>;
  if (f.kind === "multiple") return <div className={cls} style={style} data-field={f.id}><MultiPick f={f} label={label} value={values[f.id]} setValue={v => setValue(f.id, v)} /></div>;
  if (f.kind === "image" || f.kind === "stamp") return <div className={cls} style={style} data-field={f.id}><label className="pdfsign-upload" aria-label={label}>
    {values[f.id] ? <img src={values[f.id]} alt={f.label} /> : <span>{f.kind === "stamp" ? "Add stamp" : "Add image"}</span>}
    <input type="file" accept="image/png,image/jpeg,image/webp" hidden data-testid={`upload-${f.kind}`} onChange={async e => { const file = e.target.files?.[0]; if (!file) return; try { setValue(f.id, await imageToPng(file)); } catch (er: any) { alert(er.message); } }} /></label></div>;
  if (f.kind === "file") { let name = ""; try { name = values[f.id] ? JSON.parse(values[f.id]).name : ""; } catch {}
    return <div className={cls} style={style} data-field={f.id}><label className="pdfsign-upload" aria-label={label}><span>{name ? `📎 ${name}` : "Attach file"}</span>
      <input type="file" accept="application/pdf,image/png,image/jpeg" hidden data-testid="upload-file" onChange={e => { const file = e.target.files?.[0]; if (!file) return; if (file.size > 5 * 1024 * 1024) { alert("Files must be under 5 MB"); return; }
        const r = new FileReader(); r.onload = () => setValue(f.id, JSON.stringify({ name: file.name, data: r.result })); r.readAsDataURL(file); }} /></label></div>; }
  const type = f.kind === "phone" ? "tel" : undefined; const mode = f.kind === "number" ? "decimal" : f.kind === "phone" ? "tel" : undefined;
  return <div className={cls} style={style} data-field={f.id}><input type={type} inputMode={mode as any} aria-label={label} placeholder={f.label} maxLength={f.max_length || 500} value={values[f.id] || ""} onChange={e => setValue(f.id, e.target.value)} /></div>;
}

function MultiPick({ f, label, value, setValue }: { f: PdfField; label: string; value?: string; setValue: (v: string) => void }) {
  const [open, setOpen] = useState(false); let picked: string[] = []; try { picked = JSON.parse(value || "[]"); } catch {}
  const toggle = (o: string) => setValue(JSON.stringify(picked.includes(o) ? picked.filter(p => p !== o) : [...picked, o]));
  return <div className="pdfsign-multi"><button type="button" aria-label={label} aria-expanded={open} onClick={() => setOpen(!open)} data-testid="multi-toggle">{picked.length ? picked.join(", ") : `${f.label}…`}</button>
    {open && <div className="pdfsign-multi-list" role="group" aria-label={f.label}>{f.options.map(o => <label key={o} className="check small"><input type="checkbox" checked={picked.includes(o)} onChange={() => toggle(o)} /> {o}</label>)}
      <button type="button" className="btn xs" onClick={() => setOpen(false)}>Done</button></div>}</div>;
}
