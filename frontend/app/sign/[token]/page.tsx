"use client";
import { use, useEffect, useRef, useState } from "react";
import { ShieldCheck, CheckCircle2, PenLine, Type, Upload, XCircle } from "lucide-react";
import { api } from "@/lib/api";
import { QuoteOptions } from "@/components/sign/QuoteOptions";
import { PdfSigner, filled } from "@/components/pdf/PdfSigner";

export default function Sign({ params }: { params: Promise<{ token: string }> }) {
  const { token } = use(params);
  const [d, setD] = useState<any>(null); const [err, setErr] = useState<string | null>(null); const [done, setDone] = useState<string | null>(null);
  const [mode, setMode] = useState<"typed" | "drawn" | "uploaded">("typed"); const [typed, setTyped] = useState(""); const [img, setImg] = useState<string | null>(null); const [initials, setInitials] = useState("");
  const [consent, setConsent] = useState(false); const [quoteState, setQuoteState] = useState<string | null>(null); const [fields, setFields] = useState<any>({}); const [code, setCode] = useState(""); const [busy, setBusy] = useState(false); const [decline, setDecline] = useState(false); const [reason, setReason] = useState("");
  const canvas = useRef<HTMLCanvasElement>(null); const drawing = useRef(false);
  const load = () => api(`/public/sign/${token}`).then(x => { setD(x); setTyped(x.recipient?.name || ""); }).catch(e => setErr(e.status === 401 ? "This signing link is invalid, expired or has already been used." : e.message));
  useEffect(() => { load(); }, [token]);
  useEffect(() => { const c = canvas.current; if (!c) return; const ctx = c.getContext("2d")!; ctx.lineWidth = 2.2; ctx.lineCap = "round"; ctx.strokeStyle = "#17191a";
    const pos = (e: PointerEvent) => { const r = c.getBoundingClientRect(); return [(e.clientX - r.left) * (c.width / r.width), (e.clientY - r.top) * (c.height / r.height)]; };
    const down = (e: PointerEvent) => { drawing.current = true; const [x, y] = pos(e); ctx.beginPath(); ctx.moveTo(x, y); }; const move = (e: PointerEvent) => { if (!drawing.current) return; const [x, y] = pos(e); ctx.lineTo(x, y); ctx.stroke(); }; const up = () => { if (drawing.current) { drawing.current = false; setImg(c.toDataURL("image/png")); } };
    c.addEventListener("pointerdown", down); c.addEventListener("pointermove", move); window.addEventListener("pointerup", up); return () => { c.removeEventListener("pointerdown", down); c.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); }; }, [mode, d]);
  const sigValue = mode === "typed" ? typed : img;
  const submit = async () => { setBusy(true); setErr(null); try { const r: any = await api(`/public/sign/${token}/complete`, { body: { consent, initials, fields, signature: { method: mode, value: sigValue } } }); setDone(r.status); } catch (e: any) { setErr(e.message); } finally { setBusy(false); } };
  const brand = d?.brand_color || "#1f3a2e";
  if (done || err && !d) return <div className="public"><div className="public-wrap" style={{ maxWidth: 560, paddingTop: 80, textAlign: "center" }}>
    {done ? <><CheckCircle2 size={44} color="var(--ok)" /><h1 className="serif" style={{ fontSize: 28, margin: "12px 0" }}>{done === "declined" ? "You declined to sign" : "Thank you — you've signed"}</h1><p className="muted">{done === "completed" ? "All parties have signed. A copy of the completed document with its certificate is on its way to your inbox." : done === "declined" ? "The sender has been notified." : "We'll let you know when everyone has signed."}</p></>
      : <><XCircle size={44} color="var(--bad)" /><h1 className="serif" style={{ fontSize: 26, margin: "12px 0" }}>Link unavailable</h1><p className="muted">{err}</p></>}</div></div>;
  if (!d) return <div className="public"><div className="public-wrap"><div className="skeleton" style={{ width: 300 }} /></div></div>;
  if (d.requires_verification) return <div className="public"><div className="public-top"><div className="brand-mark" style={{ background: brand }}>{d.organization[0]}</div><strong>{d.organization}</strong></div><div className="public-wrap" style={{ maxWidth: 420, paddingTop: 60 }}>
    <h1 className="serif" style={{ fontSize: 24 }}>Verify it's you</h1><p className="muted">{d.organization} asked us to confirm your identity before you view “{d.title}”.</p>
    {err && <div className="error-box mb-16">{err}</div>}
    {d.method === "email_otp" && <button className="btn mb-16" onClick={async () => { try { const r: any = await api(`/public/sign/${token}/otp`, { body: {} }); setErr(null); alert(`Code sent to ${r.sent_to}`); } catch (e: any) { setErr(e.message); } }}>Email me a code</button>}
    <div className="field"><label className="label">{d.method === "email_otp" ? "6-digit code" : "Access code from the sender"}</label><input className="input mono" value={code} onChange={e => setCode(e.target.value)} /></div>
    <button className="btn primary" onClick={async () => { try { await api(`/public/sign/${token}/verify`, { body: { code } }); setErr(null); load(); } catch (e: any) { setErr("That code didn't match. Try again."); } }}>Continue</button></div></div>;
  const isPdf = d.kind === "pdf"; const placed = isPdf ? d.fields.filter((f: any) => f.page) : [];
  const otherFields = isPdf ? [] : d.fields.filter((f: any) => !["signature", "initials", "date"].includes(f.kind));
  const pdfMissing = placed.filter((f: any) => f.required && !filled(f, fields, sigValue, initials, placed)).length;
  const sigPanel = () => { const el = document.getElementById("signature-panel"); el?.scrollIntoView({ behavior: "smooth", block: "center" }); (el?.querySelector("[aria-label=\"Typed signature\"], canvas, input[type=file]") as HTMLElement | null)?.focus({ preventScroll: true }); };
  return <div className="public">
    <div className="public-top"><div className="brand-mark" style={{ background: brand }}>{d.organization[0]}</div><div className="grow"><strong>{d.title}</strong><div className="tiny muted">from {d.organization}</div></div><span className="badge b-ok plain"><ShieldCheck size={12} /> Secure signing · {d.signature_level}</span></div>
    <div className="public-wrap sign-grid">
      {isPdf ? <PdfSigner token={token} fields={placed} values={fields} setValue={(id, v) => setFields((o: any) => ({ ...o, [id]: v }))} signature={sigValue} initials={initials} onSignatureField={sigPanel} brand={brand} />
        : <iframe className="doc-frame" title="Document" sandbox="" srcDoc={d.html} style={{ height: "80vh" }} />}
      <div className="col gap-16">
        <div className="panel panel-body"><div className="small muted">Signing as</div><div style={{ fontWeight: 600 }}>{d.recipient.name}</div><div className="small muted">{d.recipient.email}</div><div className="tiny faint mt-8 mono" style={{ wordBreak: "break-all" }}>Document SHA-256 {d.document_hash}</div></div>
        <QuoteOptions token={token} onChange={st => { setQuoteState(st); api(`/public/sign/${token}`).then(x => setD((o: any) => ({ ...o, html: x.html }))).catch(() => {}); }} />
        {otherFields.length > 0 && <div className="panel panel-body"><div className="panel-title mb-8">Your fields</div>{otherFields.map((f: any) => <div key={f.id} className="field"><label className="label">{f.label}{f.required ? " *" : ""}</label>
          {f.kind === "checkbox" ? <label className="check small"><input type="checkbox" checked={fields[f.id] === true} onChange={e => setFields({ ...fields, [f.id]: e.target.checked })} /> {f.label}</label>
            : f.kind === "dropdown" ? <select className="select" value={fields[f.id] || ""} onChange={e => setFields({ ...fields, [f.id]: e.target.value })}><option value="">Choose…</option>{f.options.map((o: string) => <option key={o}>{o}</option>)}</select>
            : <input className="input" value={fields[f.id] || ""} onChange={e => setFields({ ...fields, [f.id]: e.target.value })} />}</div>)}</div>}
        <div className="panel panel-body" id="signature-panel"><div className="panel-title mb-8">Your signature</div>
          <div className="seg mb-8" style={{ width: "100%" }}>{[["typed", <Type key="t" size={13} />, "Type"], ["drawn", <PenLine key="d" size={13} />, "Draw"], ["uploaded", <Upload key="u" size={13} />, "Upload"]].map(([k, ic, l]) => <button key={k as string} style={{ flex: 1 }} className={mode === k ? "on" : ""} onClick={() => { setMode(k as any); setImg(null); }}>{ic} {l}</button>)}</div>
          {mode === "typed" && <><input className="input" value={typed} onChange={e => setTyped(e.target.value)} aria-label="Typed signature" /><div style={{ fontFamily: "'Brush Script MT', 'Segoe Script', cursive", fontSize: 30, padding: "8px 4px", borderBottom: "1px solid var(--ink)", marginTop: 8 }}>{typed}</div></>}
          {mode === "drawn" && <><canvas ref={canvas} width={600} height={180} className="sig-pad" style={{ width: "100%", height: 110 }} aria-label="Draw your signature" /><button className="btn sm ghost" onClick={() => { const c = canvas.current!; c.getContext("2d")!.clearRect(0, 0, c.width, c.height); setImg(null); }}>Clear</button></>}
          {mode === "uploaded" && <><input type="file" accept="image/png,image/jpeg" onChange={e => { const f = e.target.files?.[0]; if (!f) return; if (f.size > 500000) { setErr("Image must be under 500 KB"); return; } const r = new FileReader(); r.onload = () => setImg(r.result as string); r.readAsDataURL(f); }} />{img && <img src={img} alt="Uploaded signature" style={{ maxWidth: "100%", maxHeight: 90, marginTop: 8 }} />}</>}
          {d.fields.some((f: any) => f.kind === "initials") && <div className="field mt-16"><label className="label">Initials *</label><input className="input" style={{ width: 100 }} maxLength={8} value={initials} onChange={e => setInitials(e.target.value)} /></div>}
        </div>
        <label className="check small panel panel-body" style={{ alignItems: "flex-start" }}><input type="checkbox" checked={consent} onChange={e => setConsent(e.target.checked)} style={{ marginTop: 3 }} /><span>{d.consent_text}</span></label>
        {err && <div className="error-box">{err}</div>}
        <button className="btn primary" style={{ height: 40, justifyContent: "center", background: brand, borderColor: brand }} disabled={!consent || !sigValue || busy || pdfMissing > 0 || quoteState === "needs_approval" || quoteState === "rejected"} onClick={submit}>{busy ? "Signing…" : "Sign document"}</button>
        {!decline ? <button className="btn ghost small" onClick={() => setDecline(true)}>Decline to sign</button> : <div className="panel panel-body"><textarea className="textarea" placeholder="Tell the sender why (required)" value={reason} onChange={e => setReason(e.target.value)} /><button className="btn danger mt-8" disabled={!reason} onClick={async () => { await api(`/public/sign/${token}/decline`, { body: { reason } }); setDone("declined"); }}>Decline</button></div>}
      </div>
    </div></div>;
}
