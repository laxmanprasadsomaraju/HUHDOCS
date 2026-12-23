"use client";
import { use, useEffect, useRef, useState } from "react";
import { ShieldCheck, CheckCircle2, PenLine, Type, Upload, XCircle, Download } from "lucide-react";
import { api } from "@/lib/api";
import { QuoteOptions } from "@/components/sign/QuoteOptions";
import { PdfSigner, filled } from "@/components/pdf/PdfSigner";
import { imageToPng } from "@/lib/pdf";
import { SignaturePad } from "@/components/sign/SignaturePad";
import { GuidedFill } from "@/components/sign/GuidedFill";

export default function Sign({ params }: { params: Promise<{ token: string }> }) {
  const { token } = use(params);
  const [d, setD] = useState<any>(null); const [err, setErr] = useState<string | null>(null); const [done, setDone] = useState<string | null>(null);
  const [mode, setMode] = useState<"typed" | "drawn" | "uploaded">("typed"); const [typed, setTyped] = useState(""); const [img, setImg] = useState<string | null>(null); const [initials, setInitials] = useState("");
  const [consent, setConsent] = useState(false); const [quoteState, setQuoteState] = useState<string | null>(null); const [fields, setFields] = useState<any>({}); const [code, setCode] = useState(""); const [busy, setBusy] = useState(false); const [decline, setDecline] = useState(false); const [reason, setReason] = useState(""); const [sentTo, setSentTo] = useState<string | null>(null); const [deleg, setDeleg] = useState(false); const [dg, setDg] = useState({ name: "", email: "", reason: "" });
  const canvas = useRef<HTMLCanvasElement>(null); const drawing = useRef(false); const [pad, setPad] = useState<"signature" | "initials" | null>(null); const [dl, setDl] = useState<string | null>(null);
  const load = () => api(`/public/sign/${token}`).then(x => { setD(x); setTyped(x.recipient?.name || ""); }).catch(e => setErr(e.status === 401 ? "This signing link is invalid, expired or has already been used." : e.message));
  useEffect(() => { load(); }, [token]);
  useEffect(() => { const c = canvas.current; if (!c) return; const ctx = c.getContext("2d")!; ctx.lineWidth = 2.2; ctx.lineCap = "round"; ctx.strokeStyle = "#17191a";
    const pos = (e: PointerEvent) => { const r = c.getBoundingClientRect(); return [(e.clientX - r.left) * (c.width / r.width), (e.clientY - r.top) * (c.height / r.height)]; };
    const down = (e: PointerEvent) => { drawing.current = true; const [x, y] = pos(e); ctx.beginPath(); ctx.moveTo(x, y); }; const move = (e: PointerEvent) => { if (!drawing.current) return; const [x, y] = pos(e); ctx.lineTo(x, y); ctx.stroke(); }; const up = () => { if (drawing.current) { drawing.current = false; setImg(c.toDataURL("image/png")); } };
    c.addEventListener("pointerdown", down); c.addEventListener("pointermove", move); window.addEventListener("pointerup", up); return () => { c.removeEventListener("pointerdown", down); c.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); }; }, [mode, d]);
  const sigValue = mode === "typed" ? typed : img;
  const submit = async () => { setBusy(true); setErr(null); try { const r: any = await api(`/public/sign/${token}/complete`, { body: { consent, initials, fields, signature: { method: mode, value: sigValue } } }); setDl(r.download_url || null); setDone(r.status); window.scrollTo({ top: 0 }); } catch (e: any) { setErr(e.message); } finally { setBusy(false); } };
  const brand = d?.brand_color || "#1f3a2e";
  if (done || err && !d) return <div className="public"><div className="public-wrap" style={{ maxWidth: 560, paddingTop: 80, textAlign: "center" }}>
    {done ? <><CheckCircle2 size={44} color="var(--ok)" /><h1 className="serif" style={{ fontSize: 28, margin: "12px 0" }}>{done === "declined" ? "You declined to sign" : done === "delegated" ? "Sent to your colleague" : "Thank you — you've signed"}</h1><p className="muted">{done === "completed" ? "All parties have signed. A copy of the completed document with its certificate is on its way to your inbox." : done === "declined" ? "The sender has been notified." : done === "delegated" ? "They've been emailed their own secure link, and the sender has been told." : "We'll let you know when everyone has signed."}</p>
      {dl && <a className="btn primary mt-16" style={{ background: brand, borderColor: brand, height: 42, padding: "0 22px" }} href={dl} data-testid="download-signed"><Download size={16} /> Download signed PDF</a>}
      {done === "completed" && <p className="tiny faint mt-16">The download link is also in your email and stays valid for 7 days.</p>}</>
      : <><XCircle size={44} color="var(--bad)" /><h1 className="serif" style={{ fontSize: 26, margin: "12px 0" }}>Link unavailable</h1><p className="muted">{err}</p></>}</div></div>;
  if (!d) return <div className="public"><div className="public-wrap"><div className="skeleton" style={{ width: 300 }} /></div></div>;
  if (d.requires_verification) return <div className="public"><div className="public-top"><div className="brand-mark" style={{ background: brand }}>{d.organization[0]}</div><strong>{d.organization}</strong></div><div className="public-wrap" style={{ maxWidth: 420, paddingTop: 60 }}>
    <h1 className="serif" style={{ fontSize: 24 }}>Verify it's you</h1><p className="muted">{d.organization} asked us to confirm your identity before you view “{d.title}”.</p>
    {err && <div className="error-box mb-16">{err}</div>}
    {sentTo && <div className="notice mb-16" role="status">Code sent to {sentTo}.</div>}
    {(d.method === "email_otp" || d.method === "sms_otp") && <button className="btn mb-16" onClick={async () => { try { const r: any = await api(`/public/sign/${token}/otp`, { body: {} }); setErr(null); setSentTo(r.sent_to); } catch (e: any) { setErr(e.message); } }}>{d.method === "sms_otp" ? "Text me a code" : "Email me a code"}</button>}
    {d.method === "id_verification" ? <>
      <p className="small muted">You'll photograph an ID document and take a selfie with our verification partner (Stripe Identity). {d.organization} receives only the result and your verified name.</p>
      <div className="row gap-8"><button className="btn" onClick={async () => { try { const r: any = await api(`/public/sign/${token}/idv/start`, { body: {} }); window.open(r.verification_url, "_blank", "noopener"); } catch (e: any) { setErr(e.message); } }}>Start ID check</button>
        <button className="btn primary" onClick={async () => { try { await api(`/public/sign/${token}/verify`, { body: {} }); setErr(null); load(); } catch { setErr("Verification isn't complete yet. Finish the ID check, then continue."); } }}>I've finished — continue</button></div></>
    : <><div className="field"><label className="label" htmlFor="code">{d.method === "access_code" ? "Access code from the sender" : "6-digit code"}</label><input id="code" className="input mono" inputMode={d.method === "access_code" ? "text" : "numeric"} autoComplete="one-time-code" value={code} onChange={e => setCode(e.target.value)} /></div>
    <button className="btn primary" onClick={async () => { try { await api(`/public/sign/${token}/verify`, { body: { code } }); setErr(null); load(); } catch (e: any) { setErr("That code didn't match. Try again."); } }}>Continue</button></>}</div></div>;
  const isPdf = d.kind === "pdf"; const placed = isPdf ? d.fields.filter((f: any) => f.page) : [];
  const otherFields = isPdf ? [] : d.fields.filter((f: any) => !["signature", "initials", "date"].includes(f.kind));
  const pdfMissing = placed.filter((f: any) => f.required && !filled(f, fields, sigValue, initials, placed)).length;
  return <div className="public">
    <div className="public-top"><div className="brand-mark" style={{ background: brand }}>{d.organization[0]}</div><div className="grow"><strong>{d.title}</strong><div className="tiny muted">from {d.organization}</div></div><span className="badge b-ok plain"><ShieldCheck size={12} /> Secure signing · {d.signature_level}</span></div>
    <div className="public-wrap sign-grid">
      {isPdf ? <PdfSigner token={token} fields={placed} masks={d.masks || []} values={fields} setValue={(id, v) => setFields((o: any) => ({ ...o, [id]: v }))} signature={sigValue} initials={initials} onSignatureField={k => setPad(k)} brand={brand} recipient={d.recipient} />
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
          {mode === "uploaded" && <><input type="file" accept="image/png,image/jpeg,image/webp" onChange={async e => { const f = e.target.files?.[0]; if (!f) return; if (f.size > 10_000_000) { setErr("Image must be under 10 MB"); return; } try { setErr(null); setImg(await imageToPng(f, 800)); } catch (er: any) { setErr(er.message); } }} />{img && <img src={img} alt="Uploaded signature" style={{ maxWidth: "100%", maxHeight: 90, marginTop: 8 }} />}</>}
          {d.fields.some((f: any) => f.kind === "initials") && <div className="field mt-16"><label className="label">Initials *</label><input className="input" style={{ width: 100 }} maxLength={8} value={initials} onChange={e => setInitials(e.target.value)} /></div>}
        </div>
        <label className="check small panel panel-body" style={{ alignItems: "flex-start" }}><input type="checkbox" checked={consent} onChange={e => setConsent(e.target.checked)} style={{ marginTop: 3 }} /><span>{d.consent_text}</span></label>
        {err && <div className="error-box">{err}</div>}
        <button className="btn primary" style={{ height: 40, justifyContent: "center", background: brand, borderColor: brand }} disabled={!consent || !sigValue || busy || pdfMissing > 0 || quoteState === "needs_approval" || quoteState === "rejected"} onClick={submit}>{busy ? "Signing…" : "Sign document"}</button>
        {!deleg ? <button className="btn ghost small" onClick={() => setDeleg(true)}>Someone else should sign this</button> : <div className="panel panel-body" data-testid="delegate-panel"><div className="panel-title mb-8">Delegate to a colleague</div>
          <input className="input mb-8" aria-label="Delegate name" placeholder="Their full name" value={dg.name} onChange={e => setDg({ ...dg, name: e.target.value })} />
          <input className="input mb-8" aria-label="Delegate email" type="email" placeholder="their@email.com" value={dg.email} onChange={e => setDg({ ...dg, email: e.target.value })} />
          <input className="input mb-8" aria-label="Delegation reason" placeholder="Reason (optional)" value={dg.reason} onChange={e => setDg({ ...dg, reason: e.target.value })} />
          <div className="tiny muted mb-8">Your link stops working and they receive their own. The sender is notified and the change is recorded in the audit trail.</div>
          <button className="btn" disabled={!dg.name || !dg.email} onClick={async () => { try { await api(`/public/sign/${token}/delegate`, { body: dg }); setDone("delegated"); } catch (e: any) { setErr(e.message); } }}>Delegate</button></div>}
        {!decline ? <button className="btn ghost small" onClick={() => setDecline(true)}>Decline to sign</button> : <div className="panel panel-body"><textarea className="textarea" placeholder="Tell the sender why (required)" value={reason} onChange={e => setReason(e.target.value)} /><button className="btn danger mt-8" disabled={!reason} onClick={async () => { await api(`/public/sign/${token}/decline`, { body: { reason } }); setDone("declined"); }}>Decline</button></div>}
      </div>
    </div>
    {isPdf && placed.length > 0 && <GuidedFill fields={placed} values={fields} setValue={(id, v) => setFields((o: any) => ({ ...o, [id]: v }))} signature={sigValue} initials={initials} setInitials={setInitials}
      onOpenPad={k => setPad(k)} consentText={d.consent_text} consent={consent} setConsent={setConsent} brand={brand} busy={busy} error={err}
      blocked={quoteState === "needs_approval" || quoteState === "rejected"} onSubmit={submit} />}
    {pad && <SignaturePad kind={pad} name={d.recipient?.name || ""} brand={brand} initial={pad === "signature" && sigValue ? { method: mode, value: sigValue } : null}
      onClose={() => setPad(null)} onApply={r => { if (pad === "initials") setInitials(r.value); else { setMode(r.method); if (r.method === "typed") { setTyped(r.value); setImg(null); } else setImg(r.value); } setPad(null); }} />}
    </div>;
}
