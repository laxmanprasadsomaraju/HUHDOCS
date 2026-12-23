"use client";
import { useState } from "react";
import { Plus, Download, UserX, Upload } from "lucide-react";
import { parseCsv } from "@/lib/csv";
import { api, fmtDate } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, FormModal, useToast, Modal } from "@/components/ui";

export default function Contacts() {
  const toast = useToast(); const [q, setQ] = useState(""); const [modal, setModal] = useState<any>(null); const [open, setOpen] = useState<any>(null);
  const { data, loading, reload } = useApi<any>(`/contacts?q=${encodeURIComponent(q)}`, [q]);
  const { data: companies } = useApi<any>("/companies?limit=500");
  const opts = (companies?.items || []);
  // CSV import: columns first_name/first name, last_name, email (required), phone, title. Rows are added one by one so a bad row never blocks the rest.
  const importCsv = async (text: string) => {
    const rows = parseCsv(text); if (rows.length < 2) { toast("The CSV has no rows", true); return; }
    const head = rows[0].map(h => h.trim().toLowerCase().replace(/[\s-]+/g, "_"));
    const col = (...names: string[]) => head.findIndex(h => names.includes(h));
    const ci = { first: col("first_name", "firstname", "given_name", "name"), last: col("last_name", "lastname", "surname", "family_name"), email: col("email", "e_mail", "email_address"), phone: col("phone", "mobile", "phone_number"), title: col("title", "job_title"), tags: col("tags", "tag", "labels"), consent: col("marketing_consent", "consent", "opt_in", "subscribed") };
    if (ci.email < 0) { toast("The CSV needs an email column", true); return; }
    let ok = 0; const failed: string[] = [];
    for (const [i, r] of rows.slice(1, 2001).entries()) {
      if (r.every(c => !c.trim())) continue;
      const email = (r[ci.email] || "").trim(); const first = ((ci.first >= 0 ? r[ci.first] : "") || email.split("@")[0]).trim();
      try { await api("/contacts", { body: { first_name: first, last_name: ci.last >= 0 ? r[ci.last]?.trim() : undefined, email, phone: ci.phone >= 0 ? r[ci.phone]?.trim() || undefined : undefined, title: ci.title >= 0 ? r[ci.title]?.trim() || undefined : undefined, tags: ci.tags >= 0 ? (r[ci.tags] || "").split(/[;,|]/).map(t => t.trim()).filter(Boolean) : undefined, marketing_consent: ci.consent >= 0 ? /^(1|y|yes|true|opted[ _-]?in|granted)$/i.test((r[ci.consent] || "").trim()) : undefined } }); ok++; }
      catch (e: any) { failed.push(`row ${i + 2}: ${e.message}`); }
    }
    toast(`Imported ${ok} contact${ok === 1 ? "" : "s"}${failed.length ? `; ${failed.length} skipped (${failed.slice(0, 2).join("; ")})` : ""}`, failed.length > 0 && ok === 0); reload();
  };
  return <div className="page">
    <PageHead title="Contacts" sub={data ? `${data.total} people` : " "} actions={<><input className="input" style={{ width: 240 }} placeholder="Search name, email, company" value={q} onChange={e => setQ(e.target.value)} /><label className="btn" data-testid="contacts-import"><Upload /> Import CSV<input type="file" accept=".csv,text/csv" hidden onChange={async e => { const f = e.target.files?.[0]; e.target.value = ""; if (!f) return; await importCsv(await f.text()); }} /></label><button className="btn primary" onClick={() => setModal({})}><Plus /> New contact</button></>} />
    {loading && !data ? <Loading /> : (data?.items || []).length === 0 ? <div className="panel"><Empty title="No contacts yet" body="Add people you send documents to, or sync them from HubSpot." action={<button className="btn primary" onClick={() => setModal({})}>Add contact</button>} /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Name</th><th>Email</th><th>Company</th><th>Title</th><th>Tags</th><th>Marketing consent</th><th className="r">Added</th></tr></thead>
        <tbody>{data.items.map((c: any) => <tr key={c.id} className="click" onClick={() => setOpen(c)}><td style={{ fontWeight: 500 }}>{c.first_name} {c.last_name}</td><td className="muted">{c.email}</td><td>{c.company_name || "—"}</td><td className="muted">{c.title || "—"}</td><td><div className="tag-list">{(c.tags || []).map((t: string) => <span key={t} className="badge plain">{t}</span>)}</div></td><td>{c.marketing_consent ? <span className="badge b-ok">granted</span> : <span className="badge">not granted</span>}</td><td className="r small muted">{fmtDate(c.created_at)}</td></tr>)}</tbody></table></div>}
    {modal && <FormModal title="New contact" fields={[{ key: "first_name", label: "First name", required: true }, { key: "last_name", label: "Last name" }, { key: "email", label: "Email", type: "email", required: true }, { key: "phone", label: "Phone" }, { key: "title", label: "Job title" }, { key: "company_id", label: "Company", type: "select", options: opts.map((c: any) => ({ value: c.id, label: c.name })) }, { key: "marketing_consent", label: "Marketing consent (GDPR)", type: "checkbox" }]}
      onClose={() => setModal(null)} onSubmit={async v => { await api("/contacts", { body: v }); toast("Contact added"); reload(); }} />}
    {open && <Modal title={`${open.first_name} ${open.last_name}`} onClose={() => setOpen(null)} footer={<>
      <button className="btn" onClick={async () => { const d = await api(`/contacts/${open.id}/export`); const blob = new Blob([JSON.stringify(d, null, 2)], { type: "application/json" }); const a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = `contact-${open.id}.json`; a.click(); }}><Download size={14} /> Export data (Art. 15/20)</button>
      <button className="btn danger" onClick={async () => { if (!confirm("Erase this person's personal data? Signed evidence is retained as required by law.")) return; try { await api(`/contacts/${open.id}/erase`, { body: {} }); toast("Personal data erased"); setOpen(null); reload(); } catch (e: any) { toast(e.message, true); } }}><UserX size={14} /> Erase (Art. 17)</button></>}>
      <div className="small"><div className="muted">Email</div><div className="mb-8">{open.email}</div><div className="muted">Company</div><div className="mb-8">{open.company_name || "—"}</div><div className="muted">Phone</div><div className="mb-8">{open.phone || "—"}</div>
        <div className="muted">Tags</div><input className="input mb-8" data-testid="contact-tags" defaultValue={(open.tags || []).join(", ")} placeholder="customer, ireland" onBlur={async e => { try { await api(`/contacts/${open.id}`, { method: "PUT", body: { tags: e.target.value } }); toast("Tags saved"); reload(); } catch (err: any) { toast(err.message, true); } }} />
        <label className="check"><input type="checkbox" data-testid="contact-consent" defaultChecked={open.marketing_consent} onChange={async e => { try { await api(`/contacts/${open.id}`, { method: "PUT", body: { marketing_consent: e.target.checked } }); toast("Consent updated"); reload(); } catch (err: any) { toast(err.message, true); } }} /> Opted in to marketing email</label></div></Modal>}
  </div>;
}
