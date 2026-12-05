"use client";
import { Suspense, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { Plus, FileUp } from "lucide-react";
import { api, money, fmtDate } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, Status, Modal, Field, FormModal, useToast } from "@/components/ui";

function Contracts() {
  const router = useRouter(); const sp = useSearchParams(); const toast = useToast();
  const [tab, setTab] = useState("all"); const [modal, setModal] = useState<string | null>(sp.get("import") ? "import" : null);
  const { data, loading, reload } = useApi<any[]>("/contracts"); const { data: ren } = useApi<any>("/contracts/renewals?days=180");
  return <div className="page">
    <PageHead title="Contracts" sub="Central repository with renewal tracking, obligations and amendment history." actions={<><button className="btn" onClick={() => setModal("new")}><Plus /> New contract</button><button className="btn primary" onClick={() => setModal("import")}><FileUp /> Import & extract</button></>} />
    {ren && <div className="grid g4 mb-16">
      <div className="panel stat"><div className="stat-label">Renewing in 180 days</div><div className="stat-value">{ren.summary.contracts}</div></div>
      <div className="panel stat"><div className="stat-label">Value at stake</div><div className="stat-value">{money(ren.summary.value_at_stake)}</div></div>
      <div className="panel stat"><div className="stat-label">Auto-renewing</div><div className="stat-value">{ren.summary.auto_renewing}</div></div>
      <div className="panel stat"><div className="stat-label">Notice deadline passed</div><div className="stat-value" style={{ color: "var(--bad)" }}>{ren.items.filter((i: any) => i.bucket === "notice_passed").length}</div></div></div>}
    <div className="toolbar"><div className="seg"><button className={tab === "all" ? "on" : ""} onClick={() => setTab("all")}>Repository</button><button className={tab === "ren" ? "on" : ""} onClick={() => setTab("ren")}>Renewal pipeline</button></div></div>
    {loading ? <Loading /> : tab === "all" ? ((data || []).length === 0 ? <div className="panel"><Empty title="No contracts yet" body="Import an existing agreement and Wigmore Doc will extract dates, renewal terms and obligations — with source references." /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Contract</th><th>Counterparty</th><th>Status</th><th>Effective</th><th>Expires</th><th>Notice deadline</th><th className="r">Value</th><th className="r">Risk</th></tr></thead>
        <tbody>{(data || []).map(c => <tr key={c.id} className="click" onClick={() => router.push(`/contracts/${c.id}`)}><td style={{ fontWeight: 500 }}>{c.title}<div className="tiny faint">{c.category}{c.auto_renew && " · auto-renews"}{c.open_obligations > 0 && ` · ${c.open_obligations} open obligations`}</div></td><td>{c.counterparty || "—"}</td><td><Status s={c.status} /></td>
          <td className="small">{fmtDate(c.effective_date)}</td><td className="small">{fmtDate(c.expiration_date)}</td><td className="small">{fmtDate(c.notice_deadline)}</td><td className="r num">{money(c.value, c.currency)}</td><td className="r">{c.risk_score != null ? <span className={`badge ${c.risk_score >= 50 ? "b-bad" : c.risk_score >= 25 ? "b-warn" : "b-ok"}`}>{c.risk_score}</span> : "—"}</td></tr>)}</tbody></table></div>)
      : <div className="table-wrap"><table className="t"><thead><tr><th>Contract</th><th>Counterparty</th><th>Expires</th><th>Days left</th><th>Notice deadline</th><th>Auto-renew</th><th className="r">Value</th></tr></thead>
        <tbody>{(ren?.items || []).map((c: any) => <tr key={c.id} className="click" onClick={() => router.push(`/contracts/${c.id}`)}><td style={{ fontWeight: 500 }}>{c.title}</td><td>{c.counterparty || "—"}</td><td>{fmtDate(c.expiration_date)}</td><td className="num"><span className={`badge ${c.bucket === "notice_passed" ? "b-bad" : c.bucket === "urgent" ? "b-warn" : "b-info"}`}>{c.days_to_expiry}d</span></td><td>{fmtDate(c.notice_deadline)}</td><td>{c.auto_renew ? "Yes" : "No"}</td><td className="r num">{money(c.value, c.currency)}</td></tr>)}</tbody></table></div>}
    {modal === "new" && <FormModal title="New contract" fields={[{ key: "title", label: "Title", required: true }, { key: "category", label: "Category", type: "select", options: ["Customer", "Vendor", "Partner", "Employment", "NDA"] }, { key: "effective_date", label: "Effective date", type: "date" }, { key: "expiration_date", label: "Expiration date", type: "date" }, { key: "value", label: "Value (€)" }, { key: "notice_period_days", label: "Notice period (days)", type: "number" }, { key: "auto_renew", label: "Auto-renews", type: "checkbox" }]}
      onClose={() => setModal(null)} onSubmit={async v => { const r: any = await api("/contracts", { body: { ...v, notice_period_days: v.notice_period_days ? +v.notice_period_days : undefined } }); router.push(`/contracts/${r.id}`); }} />}
    {modal === "import" && <ImportModal onClose={() => setModal(null)} onDone={id => { toast("Contract imported — review extracted terms"); router.push(`/contracts/${id}`); }} />}
  </div>;
}

function ImportModal({ onClose, onDone }: { onClose: () => void; onDone: (id: string) => void }) {
  const [title, setTitle] = useState(""); const [text, setText] = useState(""); const [err, setErr] = useState<string | null>(null);
  return <Modal title="Import a contract" wide onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={text.length < 40} onClick={async () => { try { const r: any = await api("/contracts/import", { body: { title, text } }); onDone(r.id); } catch (e: any) { setErr(e.message); } }}>Extract terms</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}
    <Field label="Title"><input className="input" value={title} onChange={e => setTitle(e.target.value)} placeholder="e.g. Acme Master Services Agreement" /></Field>
    <Field label="Contract text" hint="Paste the agreement text. Extracted values always cite the source passage and stay unconfirmed until you approve them."><textarea className="textarea" rows={12} value={text} onChange={e => setText(e.target.value)} /></Field>
  </Modal>;
}
export default function Page() { return <Suspense><Contracts /></Suspense>; }
