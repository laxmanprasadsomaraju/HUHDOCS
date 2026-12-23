"use client";
import React, { createContext, useCallback, useContext, useEffect, useState } from "react";
import { FileX2, Loader2, X } from "lucide-react";
import { api } from "@/lib/api";

export function useApi<T = any>(path: string | null, deps: any[] = []) {
  const [data, setData] = useState<T | null>(null); const [error, setError] = useState<string | null>(null); const [loading, setLoading] = useState(!!path);
  const load = useCallback(async () => { if (!path) return; setLoading(true); setError(null); try { setData(await api<T>(path)); } catch (e: any) { setError(e.message); } finally { setLoading(false); } }, [path, ...deps]);
  useEffect(() => { load(); }, [load]);
  return { data, error, loading, reload: load, setData };
}

const ToastCtx = createContext<(msg: string, err?: boolean) => void>(() => {});
export function ToastProvider({ children }: { children: React.ReactNode }) {
  const [items, setItems] = useState<{ id: number; msg: string; err?: boolean }[]>([]);
  const push = useCallback((msg: string, err?: boolean) => { const id = Date.now() + Math.random(); setItems(i => [...i, { id, msg, err }]); setTimeout(() => setItems(i => i.filter(x => x.id !== id)), 3600); }, []);
  return <ToastCtx.Provider value={push}>{children}<div className="toasts" role="status">{items.map(t => <div key={t.id} className={`toast ${t.err ? "err" : ""}`}>{t.msg}</div>)}</div></ToastCtx.Provider>;
}
export const useToast = () => useContext(ToastCtx);

export function PageHead({ title, sub, actions }: { title: React.ReactNode; sub?: React.ReactNode; actions?: React.ReactNode }) {
  return <div className="page-head"><div><h1 className="page-title">{title}</h1>{sub && <div className="page-sub">{sub}</div>}</div><div className="row">{actions}</div></div>;
}

const STATUS: Record<string, string> = { draft: "", scheduled: "b-brass", sending: "b-info", cancelled: "", queued: "b-info", skipped: "", awaiting_approval: "b-warn", approved: "b-info", sent: "b-info", viewed: "b-brass", partially_signed: "b-brass", completed: "b-ok", declined: "b-bad", expired: "b-bad", voided: "", pending_approval: "b-warn", rejected: "b-bad", accepted: "b-ok", superseded: "", active: "b-ok", expiring: "b-warn", renewed: "b-info", terminated: "b-bad", succeeded: "b-ok", failed: "b-bad", pending: "b-warn", running: "b-info", waiting: "b-brass", open: "b-info", won: "b-ok", lost: "b-bad", signed: "b-ok", connected: "b-ok", implemented: "b-ok", planned: "", partial: "b-brass", credentials_saved: "b-warn", done: "b-ok", overdue: "b-bad", refunded: "" };
export function Status({ s }: { s?: string | null }) { if (!s) return <span className="faint">—</span>; return <span className={`badge ${STATUS[s] ?? ""}`}>{s.replace(/_/g, " ")}</span>; }

export function Empty({ icon, title, body, action }: { icon?: React.ReactNode; title: string; body?: string; action?: React.ReactNode }) {
  return <div className="empty"><div className="empty-mark">{icon || <FileX2 size={20} />}</div><h3>{title}</h3>{body && <p style={{ margin: "0 auto 14px", maxWidth: 380 }}>{body}</p>}{action}</div>;
}
export function Loading({ rows = 5 }: { rows?: number }) { return <div className="panel panel-body col">{Array.from({ length: rows }).map((_, i) => <div key={i} className="skeleton" style={{ width: `${90 - i * 9}%` }} />)}</div>; }
export function ErrorBox({ msg }: { msg: string }) { return <div className="error-box">{msg}</div>; }
export function Spinner() { return <Loader2 size={14} className="spin" style={{ animation: "spin 1s linear infinite" }} />; }

export function Modal({ title, onClose, children, footer, wide }: { title: string; onClose: () => void; children: React.ReactNode; footer?: React.ReactNode; wide?: boolean }) {
  useEffect(() => { const k = (e: KeyboardEvent) => e.key === "Escape" && onClose(); window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k); }, [onClose]);
  return <div className="overlay" onMouseDown={e => e.target === e.currentTarget && onClose()}><div className={`modal ${wide ? "wide" : ""}`} role="dialog" aria-label={title}>
    <div className="modal-head"><strong>{title}</strong><button className="btn ghost icon" onClick={onClose} aria-label="Close"><X /></button></div>
    <div className="modal-body">{children}</div>{footer && <div className="modal-foot">{footer}</div>}</div></div>;
}

/** Labelled form field. The label is programmatically associated with a single child control (a11y). */
export function Field({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  const auto = React.useId(); const single = React.isValidElement(children) && typeof children.type === "string" ? children as React.ReactElement<any> : null;
  const id = single?.props.id || auto;
  return <div className="field"><label className="label" htmlFor={single ? id : undefined}>{label}</label>{single ? React.cloneElement(single, { id }) : children}{hint && <div className="hint">{hint}</div>}</div>;
}

/** Generic form modal driven by a field list. */
export function FormModal({ title, fields, initial = {}, onSubmit, onClose, submitLabel = "Save" }: { title: string; fields: { key: string; label: string; type?: string; options?: (string | { value: string; label: string })[]; hint?: string; required?: boolean }[]; initial?: any; onSubmit: (v: any) => Promise<any>; onClose: () => void; submitLabel?: string }) {
  const [v, setV] = useState<any>(initial); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const submit = async (e?: React.FormEvent) => { e?.preventDefault(); setBusy(true); setErr(null); try { await onSubmit(v); onClose(); } catch (x: any) { setErr(x.message); } finally { setBusy(false); } };
  return <Modal title={title} onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy} onClick={() => submit()}>{busy ? "Saving…" : submitLabel}</button></>}>
    <form onSubmit={submit}>{err && <div className="error-box mb-16">{err}</div>}
      {fields.map(f => <Field key={f.key} label={f.label + (f.required ? " *" : "")} hint={f.hint}>
        {f.type === "select" ? <select className="select" value={v[f.key] ?? ""} onChange={e => setV({ ...v, [f.key]: e.target.value })}><option value="">—</option>{f.options!.map(o => typeof o === "string" ? <option key={o} value={o}>{o}</option> : <option key={o.value} value={o.value}>{o.label}</option>)}</select>
          : f.type === "textarea" ? <textarea className="textarea" value={v[f.key] ?? ""} onChange={e => setV({ ...v, [f.key]: e.target.value })} />
          : f.type === "checkbox" ? <label className="check"><input type="checkbox" checked={!!v[f.key]} onChange={e => setV({ ...v, [f.key]: e.target.checked })} /> Enabled</label>
          : <input className="input" type={f.type || "text"} value={v[f.key] ?? ""} onChange={e => setV({ ...v, [f.key]: e.target.value })} />}
      </Field>)}<button type="submit" hidden /></form>
  </Modal>;
}

export function Unavailable({ title, reason }: { title: string; reason: string }) { return <div className="panel"><Empty title={`${title} is not available yet`} body={reason} /></div>; }
