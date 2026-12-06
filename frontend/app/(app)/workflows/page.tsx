"use client";
import { useState } from "react";
import { Plus, Play, ArrowDown, GitBranch, Trash2, RotateCcw } from "lucide-react";
import { api, ago, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, Modal, Field, Status, useToast } from "@/components/ui";
import dynamic from "next/dynamic";
const Designer = dynamic(() => import("@/components/workflows/Designer").then(m => m.Designer), { ssr: false });

const CONFIG: Record<string, string[]> = { send_email: ["to", "subject", "body"], create_task: ["title"], generate_document: ["template_id", "title"], send_document: ["document_id", "recipient_email", "recipient_name"], request_approval: ["subject_type", "subject_id"], send_reminder: ["document_id"], send_webhook: ["url"], update_crm: ["provider", "contact_email"], generate_invoice: ["quote_id"], create_renewal: ["contract_id"], delay: ["seconds"], condition: ["field", "op", "value"], ai_action: ["document_id"] };

export default function Workflows() {
  const toast = useToast(); const { data, loading, reload } = useApi<any[]>("/workflows"); const { data: cat } = useApi<any>("/workflows/catalog");
  const [edit, setEdit] = useState<any>(null); const [runs, setRuns] = useState<any>(null);
  return <div className="page">
    <PageHead title="Workflows" sub="Visual designer: triggers, conditions and branches, delays, approvals, documents, email, CRM, webhooks and authorised AI actions — versioned, retried, idempotent and testable." actions={<button className="btn primary" onClick={() => setEdit({ name: "New workflow", trigger: "document.completed", active: true, definition: { steps: [{ id: "s1", type: "create_task", config: { title: "Follow up on {{payload.document_id}}" } }] } })}><Plus /> New workflow</button>} />
    {loading ? <Loading /> : (data || []).length === 0 ? <div className="panel"><Empty title="No workflows yet" body="Automate what happens when a form is submitted, a document is signed or a payment arrives." /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Workflow</th><th>Trigger</th><th>Version</th><th>Status</th><th className="r">Succeeded</th><th className="r">Failed</th><th className="r">Last run</th><th /></tr></thead>
        <tbody>{(data || []).map(w => <tr key={w.id}><td style={{ fontWeight: 500 }}>{w.name}</td><td><span className="tag">{w.trigger}</span></td><td className="num">v{w.version}</td><td>{w.active ? <span className="badge b-ok">active</span> : <span className="badge">paused</span>}</td><td className="r num">{w.succeeded}</td><td className="r num" style={{ color: w.failed ? "var(--bad)" : undefined }}>{w.failed}</td><td className="r small muted">{ago(w.last_run)}</td>
          <td className="r"><div className="row" style={{ justifyContent: "flex-end" }}><button className="btn sm" onClick={async () => setRuns({ w, rows: await api(`/workflows/${w.id}/runs`) })}>Runs</button><button className="btn sm" onClick={async () => setEdit(await api(`/workflows/${w.id}`))}>Edit</button></div></td></tr>)}</tbody></table></div>}
    {edit && cat && <Designer wf={edit} cat={cat} onClose={() => setEdit(null)} onSaved={() => { setEdit(null); reload(); toast("Workflow saved"); }} />}
    {runs && <Modal title={`Runs · ${runs.w.name}`} wide onClose={() => setRuns(null)}>{runs.rows.length === 0 ? <div className="muted">No runs yet.</div> : runs.rows.map((r: any) => <div key={r.id} className="panel panel-body mb-8" style={{ padding: 10 }}>
      <div className="row between"><div className="row"><Status s={r.status} />{r.test_mode && <span className="tag">test</span>}<span className="small muted">v{r.workflow_version} · {r.attempts} attempt(s) · {fmtDateTime(r.created_at)}</span></div>{["running", "waiting"].includes(r.status) && <button className="btn sm danger" onClick={async () => { await api(`/workflow-runs/${r.id}/cancel`, { body: {} }); setRuns({ w: runs.w, rows: await api(`/workflows/${runs.w.id}/runs`) }); }}>Cancel</button>}{r.status === "failed" && <button className="btn sm" onClick={async () => { await api(`/workflow-runs/${r.id}/retry`, { body: {} }); toast("Retry queued"); }}><RotateCcw size={13} /> Retry</button>}</div>
      {r.error && <div className="error-box mt-8 small">{r.error}</div>}
      <div className="mt-8">{(r.log || []).map((l: any, i: number) => <div key={i} className="row small" style={{ padding: "3px 0" }}><Status s={l.status === "ok" ? "succeeded" : l.status === "simulated" ? "waiting" : "failed"} /><span className="mono">{l.step}</span><span className="muted">{l.type}</span><span className="tiny faint ellipsis grow">{l.error || JSON.stringify(l.output)}</span></div>)}</div></div>)}</Modal>}
  </div>;
}

function Builder({ wf, cat, onClose, onSaved }: { wf: any; cat: any; onClose: () => void; onSaved: () => void }) {
  const [w, setW] = useState<any>(wf); const [err, setErr] = useState<string | null>(null); const [test, setTest] = useState<any>(null); const [payload, setPayload] = useState('{\n  "document_id": "…",\n  "data": { "email": "test@example.com" }\n}');
  const steps: any[] = w.definition.steps;
  const setSteps = (s: any[]) => setW({ ...w, definition: { ...w.definition, steps: s } });
  const upd = (i: number, p: any) => setSteps(steps.map((s, j) => j === i ? { ...s, ...p } : s));
  const add = (type: string) => { const id = `s${Date.now() % 100000}`; const n = [...steps]; if (n.length && !n[n.length - 1].next && n[n.length - 1].type !== "condition") n[n.length - 1] = { ...n[n.length - 1], next: id }; n.push({ id, type, config: type === "delay" ? { seconds: 3600 } : type === "condition" ? { field: "payload.amount", op: "gt", value: "1000" } : {} }); setSteps(n); };
  const save = async () => { try { if (w.id) await api(`/workflows/${w.id}`, { method: "PUT", body: { name: w.name, definition: w.definition, active: w.active } }); else { const r: any = await api("/workflows", { body: w }); if (r.webhook_url) alert(`Incoming webhook URL (store it now):\n${location.origin}${r.webhook_url}`); } onSaved(); } catch (e: any) { setErr(e.message); } };
  const runTest = async () => { try { if (!w.id) { setErr("Save the workflow before testing"); return; } setTest(await api(`/workflows/${w.id}/test`, { body: { payload: JSON.parse(payload) } })); } catch (e: any) { setErr(e.message); } };
  return <Modal title="Workflow builder" wide onClose={onClose} footer={<><button className="btn" onClick={runTest}><Play size={14} /> Test run</button><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" onClick={save}>Save{w.id ? ` as v${(w.version || 1) + 1}` : ""}</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}
    <div className="grid g3"><Field label="Name"><input className="input" value={w.name} onChange={e => setW({ ...w, name: e.target.value })} /></Field>
      <Field label="Trigger"><select className="select" disabled={!!w.id} value={w.trigger} onChange={e => setW({ ...w, trigger: e.target.value })}>{cat.triggers.map((t: string) => <option key={t}>{t}</option>)}</select></Field>
      <Field label="Status"><label className="check"><input type="checkbox" checked={w.active} onChange={e => setW({ ...w, active: e.target.checked })} /> Active</label></Field></div>
    <div className="col" style={{ alignItems: "stretch" }}>
      <div className="badge b-info plain" style={{ alignSelf: "center" }}>When {w.trigger}</div>
      {steps.map((s, i) => <div key={s.id}><div style={{ textAlign: "center", color: "var(--faint)" }}><ArrowDown size={14} /></div>
        <div className="panel panel-body" style={{ padding: 10, borderColor: s.type === "condition" ? "var(--brass)" : undefined }}>
          <div className="row"><span className="mono tiny faint">{s.id}</span><select className="select" style={{ width: 170 }} value={s.type} onChange={e => upd(i, { type: e.target.value, config: {} })}>{cat.actions.map((a: string) => <option key={a}>{a}</option>)}</select>{s.type === "condition" && <GitBranch size={14} color="var(--brass)" />}
            <span className="grow" /><button className="btn ghost icon sm" onClick={() => setSteps(steps.filter((_, j) => j !== i).map(x => ({ ...x, next: x.next === s.id ? s.next : x.next, on_true: x.on_true === s.id ? undefined : x.on_true, on_false: x.on_false === s.id ? undefined : x.on_false })))} aria-label="Remove step"><Trash2 size={13} /></button></div>
          <div className="grid g3 mt-8">{(CONFIG[s.type] || []).map(k => <input key={k} className="input" placeholder={k} value={s.config?.[k] ?? ""} onChange={e => upd(i, { config: { ...s.config, [k]: k === "seconds" ? +e.target.value : e.target.value } })} title={k} />)}</div>
          {s.type === "ai_action" && <label className="check small mt-8"><input type="checkbox" checked={!!s.config?.authorised} onChange={e => upd(i, { config: { ...s.config, authorised: e.target.checked } })} /> I authorise this AI action (admin)</label>}
          <div className="row mt-8 small muted">{s.type === "condition" ? <>if true → <select className="select" style={{ width: 90, height: 26 }} value={s.on_true || ""} onChange={e => upd(i, { on_true: e.target.value || undefined })}><option value="">end</option>{steps.filter(x => x.id !== s.id).map(x => <option key={x.id}>{x.id}</option>)}</select> else → <select className="select" style={{ width: 90, height: 26 }} value={s.on_false || ""} onChange={e => upd(i, { on_false: e.target.value || undefined })}><option value="">end</option>{steps.filter(x => x.id !== s.id).map(x => <option key={x.id}>{x.id}</option>)}</select></>
            : <>then → <select className="select" style={{ width: 90, height: 26 }} value={s.next || ""} onChange={e => upd(i, { next: e.target.value || undefined })}><option value="">end</option>{steps.filter(x => x.id !== s.id).map(x => <option key={x.id}>{x.id}</option>)}</select></>}</div>
        </div></div>)}
      <div className="row wrap mt-16" style={{ justifyContent: "center" }}>{["create_task", "send_email", "generate_document", "send_document", "update_crm", "send_webhook", "delay", "condition"].map(a => <button key={a} className="chip" onClick={() => add(a)}><Plus size={12} /> {a.replace("_", " ")}</button>)}</div>
      <div className="tiny muted mt-8" style={{ textAlign: "center" }}>Use {"{{payload.field}}"} and {"{{steps.<id>.document_id}}"} to pass data between steps.</div>
    </div>
    {w.id && <><div className="divider" /><Field label="Test payload (test mode simulates email, webhooks, CRM and document creation)"><textarea className="textarea mono" rows={5} value={payload} onChange={e => setPayload(e.target.value)} /></Field>
      {test && <div className="panel panel-body small">{test.run.log.map((l: any, i: number) => <div key={i} className="row"><Status s={l.status === "error" ? "failed" : "succeeded"} /><span className="mono">{l.step}</span><span className="muted ellipsis">{l.error || l.status}</span></div>)}{test.run.error && <div className="error-box mt-8">{test.run.error}</div>}</div>}</>}
  </Modal>;
}
