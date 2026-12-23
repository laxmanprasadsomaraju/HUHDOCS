"use client";
// Recipient view of an uploaded PDF: pages rendered with PDF.js at the device width, the
// recipient's own fields overlaid at their stored fractions, a "next required field" guide,
// and accessible native inputs inside each field (keyboard and screen-reader operable).
// Also used by the sender's "Preview as signer" (pass `src` instead of `token`).
import { useEffect, useRef, useState } from "react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { ImagePlus } from "lucide-react";
import { loadPdf, renderPage, displaySize, PdfField, imageToPng } from "@/lib/pdf";

export type SignerValues = Record<string, string>;
export function PdfSigner({ token, src, fields, masks = [], values, setValue, signature, initials, onSignatureField, brand, recipient }: {
  masks?: { page: number; x: number; y: number; w: number; h: number }[];
  token?: string; src?: string; fields: PdfField[]; values: SignerValues; setValue: (id: string, v: string) => void;
  signature: string | null; initials: string; onSignatureField: (kind: "signature" | "initials") => void; brand: string; recipient?: { name: string; email: string };
}) {
  const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null); const [sizes, setSizes] = useState<{ w: number; h: number }[]>([]); const [err, setErr] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null); const [width, setWidth] = useState(360);
  const url = src || `/api/v1/public/sign/${token}/source.pdf`;
  useEffect(() => { (async () => { try { const d = await loadPdf(url); setPdf(d); const s = []; for (let i = 1; i <= d.numPages; i++) s.push(displaySize(await d.getPage(i))); setSizes(s); } catch (e: any) { setErr(e.message); } })(); }, [url]);
  useEffect(() => { const el = box.current; if (!el) return; const ro = new ResizeObserver(() => setWidth(Math.min(900, el.clientWidth))); ro.observe(el); return () => ro.disconnect(); }, []);
  const missing = fields.filter(f => f.required && !filled(f, values, signature, initials, fields));
  const next = () => { const f = missing[0]; if (!f) return; const el = document.querySelector(`[data-field="${f.id}"]`) as HTMLElement | null; el?.scrollIntoView({ behavior: "smooth", block: "center" }); (el?.querySelector("input,select,button") as HTMLElement | null)?.focus({ preventScroll: true }); };
  if (err) return <div className="error-box">{err}</div>;
  return <div ref={box} className="pdfsign">
    <div className="pdfsign-guide" role="status" aria-live="polite">
      <span>{missing.length ? `${missing.length} required field${missing.length > 1 ? "s" : ""} left` : "All required fields complete"}</span>
      {missing.length > 0 && <button className="btn sm" style={{ background: brand, borderColor: brand, color: "#fff" }} onClick={next} data-testid="next-field">Next field</button>}
    </div>
    {pdf && sizes.map((s, i) => <SignPage key={i} pdf={pdf} n={i + 1} width={width} size={s}>
      {masks.filter(m => m.page === i + 1).map((m, j) => <div key={`m${j}`} className="pdfsign-mask" style={{ left: `${m.x * 100}%`, top: `${m.y * 100}%`, width: `${m.w * 100}%`, height: `${m.h * 100}%` }} aria-hidden />)}
      {fields.filter(f => f.page === i + 1).map(f => <SignField key={f.id} f={f} group={fields} values={values} setValue={setValue} signature={signature} initials={initials} onSignatureField={onSignatureField} recipient={recipient} />)}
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
  if (f.kind === "number") return (v[f.id] || "").trim() !== "" && Number.isFinite(Number((v[f.id] || "").replace(/,/g, "")));
  if (f.kind === "phone") { const d = (v[f.id] || "").replace(/\D/g, ""); return d.length >= 6 && d.length <= 15; }
  return !!(v[f.id] || "").trim();
}

function SignPage({ pdf, n, width, size, children }: { pdf: PDFDocumentProxy; n: number; width: number; size: { w: number; h: number }; children: any }) {
  const c = useRef<HTMLCanvasElement>(null); const wrap = useRef<HTMLDivElement>(null); const [shown, setShown] = useState(n <= 2);
  useEffect(() => { const io = new IntersectionObserver(([e]) => e.isIntersecting && setShown(true), { rootMargin: "600px 0px" }); io.observe(wrap.current!); return () => io.disconnect(); }, []);
  useEffect(() => { if (!shown) return; let dead = false; pdf.getPage(n).then(p => { if (!dead && c.current) renderPage(p, c.current, width); }); return () => { dead = true; }; }, [shown, width]);
  return <div ref={wrap} className="pdfed-page" style={{ width, height: width * size.h / size.w }} data-testid={`sign-page-${n}`}><canvas ref={c} aria-label={`Page ${n}`} />{children}</div>;
}

function SignField({ f, group, values, setValue, signature, initials, onSignatureField, recipient }: { f: PdfField; group: PdfField[]; values: SignerValues; setValue: (id: string, v: string) => void; signature: string | null; initials: string; onSignatureField: (k: "signature" | "initials") => void; recipient?: { name: string; email: string } }) {
  const style = { left: `${f.x * 100}%`, top: `${f.y * 100}%`, width: `${f.w * 100}%`, height: `${f.h * 100}%` } as const;
  const ok = filled(f, values, signature, initials, group);
  const cls = `pdfsign-field k-${f.kind} ${ok ? "done" : f.required ? "req" : ""} ${f.mask ? "masked" : ""}`;
  const label = `${f.label}${f.required ? " (required)" : ""}`;
  const file = useRef<HTMLInputElement>(null); const [imgErr, setImgErr] = useState<string | null>(null);
  if (f.kind === "signature" || f.kind === "initials") {
    const val = f.kind === "signature" ? signature : initials;
    return <div className={cls} style={style} data-field={f.id}><button type="button" aria-label={label} onClick={() => onSignatureField(f.kind as any)} data-testid={`sign-${f.kind}`}>
      {val ? (val.startsWith("data:image") ? <img src={val} alt="Your signature" /> : <span className="sig-typed">{val}</span>) : <span>{f.kind === "signature" ? "Click to sign" : "Initial"}</span>}</button></div>;
  }
  if (f.kind === "date" || f.kind === "name" || f.kind === "email") {
    const shown = f.kind === "date" ? new Date().toISOString().slice(0, 10) : f.kind === "name" ? (recipient?.name || f.label) : (recipient?.email || f.label);
    return <div className={cls} style={style} data-field={f.id} title="Filled in automatically"><span className="auto" aria-label={label}>{shown}</span></div>;
  }
  if (f.kind === "checkbox") return <div className={cls} style={style} data-field={f.id}><input type="checkbox" aria-label={label} checked={values[f.id] === "true"} onChange={e => setValue(f.id, String(e.target.checked))} /></div>;
  if (f.kind === "radio") return <div className={cls} style={style} data-field={f.id}><input type="radio" name={`g-${f.group_name}`} aria-label={`${f.group_name}: ${f.option_value}`} checked={values[f.id] === "true"}
    onChange={() => group.filter(g => g.kind === "radio" && g.group_name === f.group_name).forEach(g => setValue(g.id, g.id === f.id ? "true" : "false"))} /></div>;
  if (f.kind === "dropdown") return <div className={cls} style={style} data-field={f.id}><select aria-label={label} value={values[f.id] || ""} onChange={e => setValue(f.id, e.target.value)}><option value="">Choose…</option>{f.options.map(o => <option key={o}>{o}</option>)}</select></div>;
  if (f.kind === "image") return <div className={cls} style={style} data-field={f.id} title={imgErr || f.label}>
    <input ref={file} type="file" hidden accept="image/png,image/jpeg,image/webp" aria-label={label} onChange={async e => { const fl = e.target.files?.[0]; if (!fl) return; try { setImgErr(null); setValue(f.id, await imageToPng(fl, 900)); } catch (er: any) { setImgErr(er.message); } e.target.value = ""; }} />
    <button type="button" aria-label={label} onClick={() => file.current?.click()} data-testid="sign-image">{values[f.id] ? <img src={values[f.id]} alt={f.label} /> : <span className="row gap-4"><ImagePlus size={13} />{f.label}</span>}</button></div>;
  const type = f.kind === "number" ? "text" : f.kind === "phone" ? "tel" : "text";
  return <div className={cls} style={style} data-field={f.id}><input aria-label={label} placeholder={f.label} type={type} inputMode={f.kind === "number" ? "decimal" : f.kind === "phone" ? "tel" : undefined}
    maxLength={f.kind === "phone" ? 24 : f.max_length || 500} value={values[f.id] || ""} onChange={e => setValue(f.id, f.kind === "number" ? e.target.value.replace(/[^0-9.,\-]/g, "") : e.target.value)} /></div>;
}
