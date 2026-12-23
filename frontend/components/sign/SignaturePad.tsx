"use client";
// Signature / initials dialog opened from a field on the document (type, draw or upload).
import { useEffect, useRef, useState } from "react";
import { PenLine, Type, Upload, X, Eraser } from "lucide-react";
import { imageToPng } from "@/lib/pdf";

export type SigResult = { method: "typed" | "drawn" | "uploaded"; value: string };

export function SignaturePad({ kind, name, initial, brand, onApply, onClose }: { kind: "signature" | "initials"; name: string; initial?: SigResult | null; brand: string; onApply: (r: SigResult) => void; onClose: () => void }) {
  const auto = kind === "initials" ? name.split(/\s+/).filter(Boolean).map(p => p[0]).join("").toUpperCase().slice(0, 4) : name;
  const [mode, setMode] = useState<SigResult["method"]>(kind === "initials" ? "typed" : initial?.method || "typed");
  const [typed, setTyped] = useState(initial?.method === "typed" ? initial.value : auto);
  const [img, setImg] = useState<string | null>(initial && initial.method !== "typed" ? initial.value : null);
  const [err, setErr] = useState<string | null>(null);
  const c = useRef<HTMLCanvasElement>(null); const drawing = useRef(false); const inked = useRef(false);
  useEffect(() => {
    const cv = c.current; if (!cv || mode !== "drawn") return;
    const ctx = cv.getContext("2d")!; ctx.lineWidth = 3; ctx.lineCap = "round"; ctx.lineJoin = "round"; ctx.strokeStyle = "#0d1f59";
    const pos = (e: PointerEvent) => { const r = cv.getBoundingClientRect(); return [(e.clientX - r.left) * (cv.width / r.width), (e.clientY - r.top) * (cv.height / r.height)]; };
    const down = (e: PointerEvent) => { e.preventDefault(); cv.setPointerCapture(e.pointerId); drawing.current = true; const [x, y] = pos(e); ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(x + 0.1, y + 0.1); ctx.stroke(); inked.current = true; };
    const move = (e: PointerEvent) => { if (!drawing.current) return; const [x, y] = pos(e); ctx.lineTo(x, y); ctx.stroke(); };
    const up = () => { if (!drawing.current) return; drawing.current = false; setImg(cv.toDataURL("image/png")); };
    cv.addEventListener("pointerdown", down); cv.addEventListener("pointermove", move); cv.addEventListener("pointerup", up); cv.addEventListener("pointercancel", up);
    return () => { cv.removeEventListener("pointerdown", down); cv.removeEventListener("pointermove", move); cv.removeEventListener("pointerup", up); cv.removeEventListener("pointercancel", up); };
  }, [mode]);
  useEffect(() => { const k = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); }; window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k); }, [onClose]);
  const clear = () => { const cv = c.current; if (cv) cv.getContext("2d")!.clearRect(0, 0, cv.width, cv.height); inked.current = false; setImg(null); };
  const value = mode === "typed" ? typed.trim() : img;
  const valid = mode === "typed" ? (kind === "initials" ? value!.length >= 1 && value!.length <= 8 : value!.length >= 2 && value!.length <= 120) : !!value;
  const title = kind === "initials" ? "Add your initials" : "Add your signature";
  return <div className="overlay" onMouseDown={e => e.target === e.currentTarget && onClose()}>
    <div className="modal sigpad" role="dialog" aria-label={title}>
      <div className="modal-head"><strong>{title}</strong><button className="btn ghost icon" onClick={onClose} aria-label="Close"><X /></button></div>
      <div className="modal-body">
        {kind === "signature" && <div className="seg mb-16" style={{ width: "100%" }}>{([["typed", Type, "Type"], ["drawn", PenLine, "Draw"], ["uploaded", Upload, "Upload"]] as const).map(([k, I, l]) =>
          <button key={k} style={{ flex: 1 }} className={mode === k ? "on" : ""} onClick={() => { setMode(k); setErr(null); if (k !== "typed") setImg(null); }}><I size={13} /> {l}</button>)}</div>}
        {mode === "typed" && <>
          <input className="input" autoFocus aria-label={kind === "initials" ? "Initials" : "Typed signature"} maxLength={kind === "initials" ? 8 : 120} value={typed} onChange={e => setTyped(e.target.value)} />
          <div className="sigpad-preview">{typed || <span className="faint">Preview</span>}</div></>}
        {mode === "drawn" && <><canvas ref={c} width={900} height={300} className="sigpad-canvas" aria-label="Draw your signature" />
          <div className="row between mt-8"><span className="tiny muted">Draw with your mouse, finger or stylus.</span><button className="btn sm ghost" onClick={clear}><Eraser size={13} /> Clear</button></div></>}
        {mode === "uploaded" && <><input type="file" accept="image/png,image/jpeg,image/webp" aria-label="Signature image" onChange={async e => { const f = e.target.files?.[0]; if (!f) return; try { setErr(null); setImg(await imageToPng(f, 800)); } catch (er: any) { setErr(er.message); } }} />
          {img && <img src={img} alt="Uploaded signature" className="sigpad-img" />}</>}
        {err && <div className="error-box mt-8">{err}</div>}
        <div className="tiny muted mt-16">By applying, you agree this is the electronic representation of your {kind === "initials" ? "initials" : "signature"}.</div>
      </div>
      <div className="modal-foot"><button className="btn" onClick={onClose}>Cancel</button>
        <button className="btn primary" style={{ background: brand, borderColor: brand }} disabled={!valid} data-testid="apply-signature" onClick={() => onApply({ method: mode, value: value! })}>Apply</button></div>
    </div>
  </div>;
}
