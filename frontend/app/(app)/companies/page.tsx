"use client";
import { useState } from "react";
import { useRouter } from "next/navigation";
import { Plus } from "lucide-react";
import { api, money } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, FormModal } from "@/components/ui";

export default function Companies() {
  const router = useRouter(); const [q, setQ] = useState(""); const [modal, setModal] = useState(false);
  const { data, loading, reload } = useApi<any>(`/companies?q=${encodeURIComponent(q)}`, [q]);
  return <div className="page">
    <PageHead title="Companies" sub={data ? `${data.total} accounts` : " "} actions={<><input className="input" style={{ width: 220 }} placeholder="Search companies" value={q} onChange={e => setQ(e.target.value)} /><button className="btn primary" onClick={() => setModal(true)}><Plus /> New company</button></>} />
    {loading && !data ? <Loading /> : (data?.items || []).length === 0 ? <div className="panel"><Empty title="No companies yet" /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Company</th><th>Industry</th><th>Country</th><th>VAT</th><th className="r">Contacts</th><th className="r">Won (TCV)</th></tr></thead>
        <tbody>{data.items.map((c: any) => <tr key={c.id} className="click" onClick={() => router.push(`/companies/${c.id}`)}><td><div style={{ fontWeight: 500 }}>{c.name}</div><div className="tiny faint">{c.domain}</div></td><td>{c.industry || "—"}</td><td>{c.country || "—"}</td><td className="mono">{c.vat_number || "—"}</td><td className="r num">{c.contact_count}</td><td className="r num">{money(c.won_value)}</td></tr>)}</tbody></table></div>}
    {modal && <FormModal title="New company" fields={[{ key: "name", label: "Name", required: true }, { key: "domain", label: "Website domain" }, { key: "industry", label: "Industry" }, { key: "country", label: "Country (ISO)" }, { key: "vat_number", label: "VAT number" }]} onClose={() => setModal(false)} onSubmit={async v => { await api("/companies", { body: v }); reload(); }} />}
  </div>;
}
