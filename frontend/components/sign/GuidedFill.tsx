"use client";
// Guided signing: a card at the bottom of the screen that walks the signer through their fields
// one at a time (scrolling to and highlighting each), then asks for consent and signs.
import { useEffect, useMemo, useState } from "react";
import { ChevronLeft, ChevronRight, Minimize2, Maximize2, PenLine, ImagePlus, CheckCircle2 } from "lucide-react";
import { PdfField, imageToPng } from "@/lib/pdf";
import { filled } from "@/components/pdf/PdfSigner";

type Step = { key: string; fields: PdfField[] };

export function GuidedFill({ fields, values, setValue, signature, initials, setInitials, onOpenPad, consentText, consent, setConsent, brand, busy, blocked, onSubmit, error }: {
  fields: PdfField[]; values: Record<string, string>; setValue: (id: string, v: string) => void; signature: string | null; initials: string; setInitials: (v: string) => void;
  onOpenPad: (k: "signature" | "initials") => void; consentText: string; consent: boolean; setConsent: (v: boolean) => void; brand: string; busy: boolean; blocked: boolean; onSubmit: () => void; error?: string | null;
}) {
  // One step per field the signer fills (radio buttons grouped); name/email/date are filled automatically.
  const steps = useMemo<Step[]>(() => {
    const out: Step[] = []; const seen = new Set<string>();
    for (const f of [...fields].sort((a, b) => a.page - b.page || a.y - b.y || a.x - b.x)) {
      if (["date", "name", "email"].includes(f.kind)) continue;
      if (f.kind === "radio") { const g = f.group_name || f.id; if (seen.has(g)) continue; seen.add(g); out.push({ key: `g:${g}`, fields: fields.filter(x => x.kind === "radio" && (x.group_name || x.id) === g) }); }
      else out.push({ key: f.id, fields: [f] });
    }
    return out;
  }, [fields]);
  const [i, setI] = useState(0); const [min, setMin] = useState(false); const [imgErr, setImgErr] = useState<string | null>(null);
  const last = steps.length; // index `last` is the final "review & sign" step
  const step = steps[i]; const f = step?.fields[0];
  const ok = (s: Step) => s.fields.every(x => !x.required || filled(x, values, signature, initials, fields));
  const firstMissing = steps.findIndex(s => !ok(s));

  // Scroll to and highlight the current field.
  useEffect(() => {
    document.querySelectorAll(".pdfsign-field.current").forEach(e => e.classList.remove("current"));
    if (!step) return;
    const els = step.fields.map(x => document.querySelector(`[data-field="${x.id}"]`)).filter(Boolean) as HTMLElement[];
    els.forEach(e => e.classList.add("current")); els[0]?.scrollIntoView({ behavior: "smooth", block: "center" });
  }, [i, step]);

  const go = (n: number) => { setImgErr(null); setI(Math.max(0, Math.min(last, n))); };
  const next = () => { if (step && !ok(step)) return; const nextMissing = steps.findIndex((s, j) => j > i && !ok(s)); go(nextMissing >= 0 ? nextMissing : i + 1); };
  if (!steps.length && !fields.length) return null;
  const req = f?.required ? " *" : "";
  return <div className={`guided ${min ? "min" : ""}`} role="region" aria-label="Guided signing">
    <div className="guided-head">
      <span className="guided-progress" aria-live="polite">{i < last ? `Step ${i + 1} of ${last}` : "Review and sign"}</span>
      <div className="guided-dots" aria-hidden>{steps.map((s, j) => <span key={s.key} className={`${j === i ? "on" : ""} ${ok(s) ? "ok" : ""}`} onClick={() => go(j)} />)}<span className={i === last ? "on" : ""} onClick={() => go(last)} /></div>
      <button className="btn xs ghost" onClick={() => setMin(m => !m)} aria-label={min ? "Expand" : "Minimise"}>{min ? <Maximize2 size={14} /> : <Minimize2 size={14} />}</button>
    </div>
    {!min && <div className="guided-body">
      {i < last && f ? <>
        <label className="guided-label" htmlFor="guided-input">{f.kind === "radio" ? (f.group_name || f.label) : f.label}{req}</label>
        {(f.kind === "signature" || f.kind === "initials") && <button className="guided-sig" onClick={() => onOpenPad(f.kind as any)} data-testid={`guided-${f.kind}`}>
          {(f.kind === "signature" ? signature : initials) ? ((f.kind === "signature" ? signature! : initials).startsWith("data:image") ? <img src={f.kind === "signature" ? signature! : initials} alt="Your signature" /> : <span className="sig-typed">{f.kind === "signature" ? signature : initials}</span>)
            : <span className="row gap-8"><PenLine size={16} /> {f.kind === "signature" ? "Click to sign" : "Click to add initials"}</span>}</button>}
        {f.kind === "initials" && <input className="input mt-8" style={{ width: 120 }} maxLength={8} aria-label="Initials" placeholder="Or type initials" value={initials} onChange={e => setInitials(e.target.value)} />}
        {["text", "number", "phone"].includes(f.kind) && <input id="guided-input" className="input" autoFocus inputMode={f.kind === "number" ? "decimal" : f.kind === "phone" ? "tel" : undefined} type={f.kind === "phone" ? "tel" : "text"} placeholder={f.label}
          maxLength={f.kind === "phone" ? 24 : f.max_length || 500} value={values[f.id] || ""} onChange={e => setValue(f.id, f.kind === "number" ? e.target.value.replace(/[^0-9.,\-]/g, "") : e.target.value)} onKeyDown={e => { if (e.key === "Enter") next(); }} />}
        {f.kind === "dropdown" && <select id="guided-input" className="select" value={values[f.id] || ""} onChange={e => setValue(f.id, e.target.value)}><option value="">Choose…</option>{f.options.map(o => <option key={o}>{o}</option>)}</select>}
        {f.kind === "checkbox" && <label className="check"><input type="checkbox" checked={values[f.id] === "true"} onChange={e => setValue(f.id, String(e.target.checked))} /> {f.label}</label>}
        {f.kind === "radio" && <div className="col gap-4">{step.fields.map(r => <label key={r.id} className="check"><input type="radio" name={`gd-${f.group_name}`} checked={values[r.id] === "true"} onChange={() => step.fields.forEach(g => setValue(g.id, g.id === r.id ? "true" : "false"))} /> {r.option_value || r.label}</label>)}</div>}
        {f.kind === "image" && <div className="row gap-8"><label className="btn"><ImagePlus size={15} /> {values[f.id] ? "Replace image" : "Upload image"}<input type="file" hidden accept="image/png,image/jpeg,image/webp" onChange={async e => { const fl = e.target.files?.[0]; if (!fl) return; try { setImgErr(null); setValue(f.id, await imageToPng(fl, 900)); } catch (er: any) { setImgErr(er.message); } e.target.value = ""; }} /></label>{values[f.id] && <img src={values[f.id]} alt="" style={{ maxHeight: 48 }} />}</div>}
        {imgErr && <div className="tiny" style={{ color: "var(--bad)" }}>{imgErr}</div>}
        {step && !ok(step) && f.kind === "phone" && (values[f.id] || "") !== "" && <div className="tiny" style={{ color: "var(--bad)" }}>Enter a phone number (6–15 digits)</div>}
        <div className="row gap-8 mt-16">
          <button className="btn" disabled={i === 0} onClick={() => go(i - 1)} aria-label="Previous field"><ChevronLeft size={15} /></button>
          <button className="btn primary grow" style={{ background: brand, borderColor: brand, justifyContent: "center" }} disabled={!ok(step)} onClick={next} data-testid="guided-next">{f.required ? "Next" : (filled(f, values, signature, initials, fields) ? "Next" : "Skip")} <ChevronRight size={15} /></button>
        </div>
      </> : <>
        <div className="row gap-8 mb-8">{firstMissing >= 0 ? <span className="small" style={{ color: "var(--bad)" }}>Some required fields are still empty.</span> : <span className="row gap-4 small" style={{ color: "var(--ok)" }}><CheckCircle2 size={15} /> All fields complete</span>}
          {firstMissing >= 0 && <button className="btn xs" onClick={() => go(firstMissing)}>Go to field</button>}</div>
        <label className="check small" style={{ alignItems: "flex-start" }}><input type="checkbox" checked={consent} onChange={e => setConsent(e.target.checked)} style={{ marginTop: 3 }} data-testid="guided-consent" /><span>{consentText}</span></label>
        {error && <div className="error-box mt-8">{error}</div>}
        <div className="row gap-8 mt-16">
          <button className="btn" onClick={() => go(i - 1)} aria-label="Previous field" disabled={last === 0}><ChevronLeft size={15} /></button>
          <button className="btn primary grow" style={{ background: brand, borderColor: brand, justifyContent: "center", height: 40 }} disabled={!consent || busy || firstMissing >= 0 || blocked} onClick={onSubmit} data-testid="guided-submit">{busy ? "Signing…" : "Sign and complete"}</button>
        </div>
      </>}
    </div>}
  </div>;
}
