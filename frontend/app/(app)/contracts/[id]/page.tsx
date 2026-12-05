"use client";
import { use, useState } from "react";
import { CheckCircle2, AlertTriangle, RefreshCw, Plus } from "lucide-react";
import { api, money, fmtDate, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Loading, Status, FormModal, useToast } from "@/components/ui";

export default function Contract({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const toast = useToast(); const { data: c, reload } = useApi<any>(`/contracts/${id}`); const [modal, setModal] = useState<string | null>(null);
  if (!c) return <div className="page"><Loading /></div>;
  const confirm = async (e: any, value?: string) => { await api(`/contracts/${id}/extractions/${e.id}/confirm`, { body: value ? { value } : {} }); toast(`${e.field.replace(/_/g, " ")} confirmed`); reload(); };
  return <div className="page">
    <PageHead title={c.title} sub={<span className="row"><Status s={c.status} />{c.counterparty && <span>{c.counterparty}</span>}<span>Owner: {c.owner_name}</span></span>} actions={<>
      <button className="btn" onClick={() => setModal("amend")}>Record amendment</button><button className="btn" onClick={() => setModal("reminder")}>Add reminder</button>
      <button className="btn primary" onClick={async () => { try { await api(`/contracts/${id}/renew`, { body: {} }); toast("Renewal created"); reload(); } catch (e: any) { toast(e.message, true); } }}><RefreshCw /> Renew</button></>} />
    <div className="grid g4 mb-16">{[["Effective", fmtDate(c.effective_date)], ["Expires", fmtDate(c.expiration_date)], ["Notice deadline", fmtDate(c.notice_deadline)], ["Value", money(c.value, c.currency)]].map(([l, v]) => <div key={l} className="panel stat"><div className="stat-label">{l}</div><div className="stat-value" style={{ fontSize: 18 }}>{v}</div></div>)}</div>
    <div className="split">
      <div className="col gap-16">
        {c.extractions.length > 0 && <div className="panel"><div className="panel-head"><span className="panel-title">Extracted terms</span><span className="tiny muted">Rule-based extraction · confirm each value</span></div>
          <table className="t"><tbody>{c.extractions.map((e: any) => <tr key={e.id}><td style={{ width: 150 }}><div className="small" style={{ fontWeight: 600 }}>{e.field.replace(/_/g, " ")}</div><div className="tiny faint">offset {e.source_offset}</div></td>
            <td><div style={{ fontWeight: 500 }}>{e.value}</div><blockquote className="tiny muted" style={{ margin: "4px 0 0", borderLeft: "2px solid var(--brass)", paddingLeft: 8 }}>“…{e.source_excerpt}…”</blockquote></td>
            <td className="r" style={{ width: 170 }}>{e.confirmed_at ? <span className="badge b-ok plain"><CheckCircle2 size={11} /> {e.confirmed_by_name}</span> : <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn sm" onClick={() => { const v = prompt("Correct value", e.value); if (v) confirm(e, v); }}>Edit</button><button className="btn sm primary" onClick={() => confirm(e)}>Confirm</button></div>}</td></tr>)}</tbody></table></div>}
        <div className="panel"><div className="panel-head"><span className="panel-title">Obligations</span><button className="btn sm" onClick={() => setModal("obl")}><Plus size={13} /> Add</button></div>
          {c.obligations.length === 0 ? <div className="panel-body small muted">No obligations tracked.</div> : <table className="t"><tbody>{c.obligations.map((o: any) => <tr key={o.id}><td>{o.description}<div className="tiny faint">{o.owner_name}</div></td><td className="small">{fmtDate(o.due_date)}</td><td><Status s={o.status} /></td>
            <td className="r">{o.status !== "done" && <button className="btn sm" onClick={async () => { await api(`/obligations/${o.id}`, { method: "PUT", body: { status: "done" } }); reload(); }}>Mark done</button>}</td></tr>)}</tbody></table>}</div>
        <div className="panel"><div className="panel-head"><span className="panel-title">Amendments & negotiation history</span></div>
          {c.amendments.length === 0 ? <div className="panel-body small muted">No amendments.</div> : <div className="panel-body timeline">{c.amendments.map((a: any) => <div key={a.id} className="tl-item"><div style={{ fontWeight: 500 }}>{a.summary}</div><div className="tiny muted">{fmtDateTime(a.created_at)}</div>
            <div className="tiny mono mt-8">{Object.entries(a.changes).filter(([k]) => k !== "_before").map(([k, v]) => <div key={k}>{k}: {String(a.changes._before?.[k] ?? "—")} → {String(v)}</div>)}</div></div>)}</div>}</div>
      </div>
      <div className="col gap-16">
        <div className="panel"><div className="panel-head"><span className="panel-title">Risk review</span>{c.risk_score != null && <span className="badge">{c.risk_score}/100</span>}</div><div className="panel-body">
          {(c.risks || []).length === 0 ? <div className="small muted">No source text to review.</div> : c.risks.map((r: any, i: number) => <div key={i} className="mb-8"><div className="row small" style={{ fontWeight: 600 }}><AlertTriangle size={13} color={r.severity === "high" ? "var(--bad)" : r.severity === "medium" ? "var(--warn)" : "var(--muted)"} />{r.title}</div><div className="tiny muted">{r.explanation}</div></div>)}
          <div className="tiny faint mt-8">Automated review highlights potential issues only; it is not legal advice.</div></div></div>
        <div className="panel"><div className="panel-head"><span className="panel-title">Reminders</span></div>{c.reminders.map((r: any) => <div key={r.id} className="cmdk-item small"><span className="grow">{r.message}</span><span className="tiny muted">{r.sent_at ? "sent" : fmtDate(r.remind_at)}</span></div>)}{c.reminders.length === 0 && <div className="panel-body small muted">None scheduled.</div>}</div>
        <div className="panel panel-body small"><div className="row between mb-8"><span className="muted">Auto-renew</span><strong>{c.auto_renew ? "Yes" : "No"}</strong></div><div className="row between mb-8"><span className="muted">Renewal term</span><strong>{c.renewal_term_months} months</strong></div><div className="row between"><span className="muted">Notice period</span><strong>{c.notice_period_days} days</strong></div></div>
      </div>
    </div>
    {modal === "obl" && <FormModal title="Add obligation" fields={[{ key: "description", label: "Description", required: true }, { key: "due_date", label: "Due date", type: "date" }]} onClose={() => setModal(null)} onSubmit={async v => { await api(`/contracts/${id}/obligations`, { body: v }); reload(); }} />}
    {modal === "reminder" && <FormModal title="Add reminder" fields={[{ key: "remind_at", label: "Remind on", type: "datetime-local", required: true }, { key: "message", label: "Message", required: true }]} onClose={() => setModal(null)} onSubmit={async v => { await api(`/contracts/${id}/reminders`, { body: { ...v, remind_at: new Date(v.remind_at).toISOString() } }); reload(); }} />}
    {modal === "amend" && <FormModal title="Record amendment" fields={[{ key: "summary", label: "Summary", required: true }, { key: "expiration_date", label: "New expiration date", type: "date" }, { key: "value", label: "New value (€)" }, { key: "notice_period_days", label: "New notice period (days)", type: "number" }, { key: "effective_date", label: "Amendment effective", type: "date" }]}
      onClose={() => setModal(null)} onSubmit={async v => { const changes: any = {}; if (v.expiration_date) changes.expiration_date = v.expiration_date; if (v.value) changes.value = v.value; if (v.notice_period_days) changes.notice_period_days = +v.notice_period_days; await api(`/contracts/${id}/amendments`, { body: { summary: v.summary, effective_date: v.effective_date || undefined, changes } }); reload(); }} />}
  </div>;
}
