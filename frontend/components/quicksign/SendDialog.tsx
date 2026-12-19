"use client";
// "Add new recipients": via email, via phone (SMS), detailed (names), or upload a CSV list.
import { useState } from "react";
import { Copy, UserPlus, Upload, X, ExternalLink } from "lucide-react";
import { api } from "@/lib/api";
import { Modal, useToast } from "@/components/ui";
import { roleColor } from "./Builder";

type Row = Record<string, { email: string; name: string; phone: string }>;
const blank = (roles: string[]): Row => Object.fromEntries(roles.map(r => [r, { email: "", name: "", phone: "" }]));

export function SendDialog({ tpl, me, selfSign, onClose, onSent }: { tpl: { id: string; name: string; roles: string[]; message?: string | null }; me?: { email: string; name: string };
  selfSign?: boolean; onClose: () => void; onSent: () => void }) {
  const toast = useToast(); const roles = tpl.roles;
  const [tab, setTab] = useState<"email" | "phone" | "detailed" | "list">(selfSign ? "detailed" : "email");
  const [rows, setRows] = useState<Row[]>(() => { const r = blank(roles); if (selfSign && me) r[roles[0]] = { email: me.email, name: me.name, phone: "" }; return [r]; });
  const [preserve, setPreserve] = useState(true); const [sendEmail, setSendEmail] = useState(!selfSign || roles.length > 1);
  const [editMsg, setEditMsg] = useState(false); const [message, setMessage] = useState(tpl.message || `Hi,\n\nPlease review and sign “${tpl.name}”.\n\nThank you.`);
  const [csv, setCsv] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null); const [res, setRes] = useState<any>(null);
  const set = (i: number, role: string, k: "email" | "name" | "phone", v: string) => setRows(rs => rs.map((r, j) => j === i ? { ...r, [role]: { ...r[role], [k]: v } } : r));
  const header = roles.flatMap(r => [`${r} email`, `${r} name`]).join(",");
  const sample = `${header}\n${roles.map((r, i) => `person${i + 1}@example.com,Person ${i + 1}`).join(",")}\n`;

  const submit = async () => {
    setBusy(true); setErr(null);
    const opts = { preserve_order: preserve, message: editMsg ? message : undefined, via: tab === "phone" ? "sms" : "email", send_email: tab === "phone" ? true : sendEmail };
    try {
      const r: any = tab === "list" ? await api(`/sign-templates/${tpl.id}/bulk-send`, { body: { csv, ...opts } })
        : await api(`/sign-templates/${tpl.id}/send`, { body: { ...opts, submissions: rows.map(row => ({ recipients: roles.map(role => ({ role, email: row[role].email, name: row[role].name || undefined, phone: row[role].phone || undefined })) })) } });
      setRes(r);
      if (selfSign && me) {
        const mine = r.submissions?.[0]?.links?.find((l: any) => l.email === me.email.toLowerCase());
        if (mine) { window.location.href = mine.url; return; }
        toast("Sent. Your link arrives when it's your turn to sign.");
      }
    } catch (e: any) { setErr(e.message); } finally { setBusy(false); }
  };
  const copy = (u: string) => { navigator.clipboard?.writeText(u).then(() => toast("Link copied"), () => toast(u)); };

  if (res) return <Modal title={`Sent ${res.count} ${res.count === 1 ? "submission" : "submissions"}`} onClose={onSent} footer={<button className="btn primary" onClick={onSent} data-testid="send-done">Done</button>}>
    <div className="small muted mb-8">{res.submissions[0]?.delivery === "none" ? "No emails were sent. Share these links yourself:" : res.submissions[0]?.delivery === "sms" ? "Links were texted to each party whose turn it is." : "Links were emailed to each party whose turn it is. Copies:"}</div>
    <div className="col gap-8" data-testid="send-links">{res.submissions.slice(0, 50).map((s: any) => s.links.map((l: any) => <div key={l.url} className="row gap-8 small">
      <span className="dot" style={{ background: roleColor(roles, l.role) }} /><strong style={{ minWidth: 90 }}>{l.role}</strong><span className="grow muted" style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{l.email}</span>
      <button className="btn xs" onClick={() => copy(l.url)}><Copy size={12} /> Copy link</button><a className="btn xs ghost" href={l.url} target="_blank" rel="noopener" aria-label="Open link"><ExternalLink size={12} /></a></div>))}
      {res.count > 50 && <div className="tiny faint">…and {res.count - 50} more. All are listed under Submissions.</div>}</div>
  </Modal>;

  return <Modal title={selfSign ? "Sign yourself" : "Add new recipients"} onClose={onClose} wide footer={<button className="btn primary" style={{ minWidth: 160, justifyContent: "center" }} disabled={busy} onClick={submit} data-testid="send-submit">{busy ? "Sending…" : selfSign ? "Continue to sign" : "Send"}</button>}>
    <div className="seg mb-16" role="tablist" style={{ width: "100%" }}>{([["email", "via Email"], ["phone", "via Phone"], ["detailed", "Detailed"], ["list", "Upload List"]] as const).map(([k, l]) =>
      <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} style={{ flex: 1 }} onClick={() => setTab(k)} data-testid={`send-tab-${k}`}>{l}</button>)}</div>
    {err && <div className="error-box mb-16" role="alert">{err}</div>}
    {tab === "list" ? <div>
      <p className="small muted">One row per submission. Columns: {roles.map((r, i) => <span key={r}>{i > 0 && ", "}<code>{r} email</code></span>)} (required) and optional <code>… name</code> / <code>… phone</code>. Up to 200 rows.</p>
      <div className="row gap-8 mb-8"><label className="btn sm"><Upload size={13} /> Choose CSV<input type="file" accept=".csv,text/csv" hidden data-testid="csv-file" onChange={async e => { const f = e.target.files?.[0]; if (f) setCsv(await f.text()); }} /></label>
        <a className="btn sm ghost" download={`${tpl.name}-recipients.csv`} href={`data:text/csv;charset=utf-8,${encodeURIComponent(sample)}`}>Download example</a></div>
      <textarea className="textarea mono" rows={7} placeholder={sample} value={csv} onChange={e => setCsv(e.target.value)} aria-label="CSV" data-testid="csv-text" />
      {csv && <div className="tiny faint mt-8">{Math.max(0, csv.trim().split(/\r?\n/).length - 1)} row(s)</div>}
    </div> : <div className="col gap-16">
      {rows.map((row, i) => <div key={i} className="qs-sendrow">
        {rows.length > 1 && <button className="btn xs ghost qs-sendrow-x" aria-label="Remove row" onClick={() => setRows(rs => rs.filter((_, j) => j !== i))}><X size={12} /></button>}
        <div className="qs-sendgrid" style={{ gridTemplateColumns: `repeat(${Math.min(roles.length, 3)}, 1fr)` }}>{roles.map(role => <div key={role} className="col gap-4">
          <label className="tiny" style={{ fontWeight: 600 }}><span className="dot" style={{ background: roleColor(roles, role), marginRight: 6 }} />{role}</label>
          {tab === "detailed" && <input className="input sm" placeholder="Name" aria-label={`${role} name`} value={row[role].name} onChange={e => set(i, role, "name", e.target.value)} />}
          <input className="input sm" type="email" placeholder="Email" aria-label={`${role} email`} value={row[role].email} onChange={e => set(i, role, "email", e.target.value)} data-testid={`email-${role}`} />
          {tab === "phone" && <input className="input sm" type="tel" placeholder="+353…" aria-label={`${role} phone`} value={row[role].phone} onChange={e => set(i, role, "phone", e.target.value)} />}
        </div>)}</div></div>)}
      <button className="btn sm ghost" style={{ alignSelf: "center" }} onClick={() => setRows(rs => [...rs, blank(roles)])} data-testid="add-row"><UserPlus size={13} /> Add new</button>
      {tab === "phone" && <div className="tiny muted">Signing links go by text message. An email is still needed for the audit trail and the completed copy. Needs SMS configured on the server.</div>}
    </div>}
    <div className="col gap-8 mt-16">
      {roles.length > 1 && <label className="check small"><input type="checkbox" checked={preserve} onChange={e => setPreserve(e.target.checked)} /> Preserve order <span className="faint">(each party signs after the one before)</span></label>}
      {tab !== "phone" && <div className="row between"><label className="check small"><input type="checkbox" checked={sendEmail} onChange={e => setSendEmail(e.target.checked)} data-testid="send-email-toggle" /> Send email</label>
        <button className="btn xs ghost" onClick={() => setEditMsg(!editMsg)}>{editMsg ? "Use default message" : "Edit message"}</button></div>}
      {editMsg && <textarea className="textarea" rows={4} value={message} onChange={e => setMessage(e.target.value)} aria-label="Message" />}
    </div>
  </Modal>;
}
