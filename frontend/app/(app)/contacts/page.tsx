"use client";
import { useState } from "react";
import { Plus, Download, UserX } from "lucide-react";
import { api, fmtDate } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, FormModal, useToast, Modal } from "@/components/ui";

export default function Contacts() {
  const toast = useToast(); const [q, setQ] = useState(""); const [modal, setModal] = useState<any>(null); const [open, setOpen] = useState<any>(null);
  const { data, loading, reload } = useApi<any>(`/contacts?q=${encodeURIComponent(q)}`, [q]);
  const { data: companies } = useApi<any>("/companies?limit=500");
  const opts = (companies?.items || []);
  return <div className="page">
    <PageHead title="Contacts" sub={data ? `${data.total} people` : " "} actions={<><input className="input" style={{ width: 240 }} placeholder="Search name, email, company" value={q} onChange={e => setQ(e.target.value)} /><button className="btn primary" onClick={() => setModal({})}><Plus /> New contact</button></>} />
    {loading && !data ? <Loading /> : (data?.items || []).length === 0 ? <div className="panel"><Empty title="No contacts yet" body="Add people you send documents to, or sync them from HubSpot." action={<button className="btn primary" onClick={() => setModal({})}>Add contact</button>} /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Name</th><th>Email</th><th>Company</th><th>Title</th><th>Marketing consent</th><th className="r">Added</th></tr></thead>
        <tbody>{data.items.map((c: any) => <tr key={c.id} className="click" onClick={() => setOpen(c)}><td style={{ fontWeight: 500 }}>{c.first_name} {c.last_name}</td><td className="muted">{c.email}</td><td>{c.company_name || "—"}</td><td className="muted">{c.title || "—"}</td><td>{c.marketing_consent ? <span className="badge b-ok">granted</span> : <span className="badge">not granted</span>}</td><td className="r small muted">{fmtDate(c.created_at)}</td></tr>)}</tbody></table></div>}
    {modal && <FormModal title="New contact" fields={[{ key: "first_name", label: "First name", required: true }, { key: "last_name", label: "Last name" }, { key: "email", label: "Email", type: "email", required: true }, { key: "phone", label: "Phone" }, { key: "title", label: "Job title" }, { key: "company_id", label: "Company", type: "select", options: opts.map((c: any) => ({ value: c.id, label: c.name })) }, { key: "marketing_consent", label: "Marketing consent (GDPR)", type: "checkbox" }]}
      onClose={() => setModal(null)} onSubmit={async v => { await api("/contacts", { body: v }); toast("Contact added"); reload(); }} />}
    {open && <Modal title={`${open.first_name} ${open.last_name}`} onClose={() => setOpen(null)} footer={<>
      <button className="btn" onClick={async () => { const d = await api(`/contacts/${open.id}/export`); const blob = new Blob([JSON.stringify(d, null, 2)], { type: "application/json" }); const a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = `contact-${open.id}.json`; a.click(); }}><Download size={14} /> Export data (Art. 15/20)</button>
      <button className="btn danger" onClick={async () => { if (!confirm("Erase this person's personal data? Signed evidence is retained as required by law.")) return; try { await api(`/contacts/${open.id}/erase`, { body: {} }); toast("Personal data erased"); setOpen(null); reload(); } catch (e: any) { toast(e.message, true); } }}><UserX size={14} /> Erase (Art. 17)</button></>}>
      <div className="small"><div className="muted">Email</div><div className="mb-8">{open.email}</div><div className="muted">Company</div><div className="mb-8">{open.company_name || "—"}</div><div className="muted">Phone</div><div>{open.phone || "—"}</div></div></Modal>}
  </div>;
}
