"use client";
import { useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Plus } from "lucide-react";
import { money, fmtDate } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, Status } from "@/components/ui";

export default function Quotes() {
  const router = useRouter(); const [status, setStatus] = useState("");
  const { data, loading } = useApi<any[]>(`/quotes${status ? `?status=${status}` : ""}`, [status]);
  return <div className="page">
    <PageHead title="Quotes" sub="Every total is calculated by the backend pricing engine." actions={<Link className="btn primary" href="/quotes/new"><Plus /> New quote</Link>} />
    <div className="toolbar">{["", "draft", "pending_approval", "approved", "sent", "accepted", "declined"].map(s => <button key={s} className={`chip ${status === s ? "on" : ""}`} onClick={() => setStatus(s)}>{s ? s.replace("_", " ") : "All"}</button>)}</div>
    {loading ? <Loading /> : (data || []).length === 0 ? <div className="panel"><Empty title="No quotes" action={<Link className="btn primary" href="/quotes/new">Build a quote</Link>} /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Number</th><th>Customer</th><th>Status</th><th>Owner</th><th className="r">MRR</th><th className="r">TCV</th><th className="r">Margin</th><th className="r">Created</th></tr></thead>
        <tbody>{(data || []).map(q => <tr key={q.id} className="click" onClick={() => router.push(`/quotes/${q.id}`)}><td className="mono">{q.number} <span className="faint">v{q.version}</span></td><td style={{ fontWeight: 500 }}>{q.company_name || "—"}</td><td><Status s={q.status} />{q.approval_reasons?.length > 0 && q.status !== "approved" && <div className="tiny" style={{ color: "var(--warn)" }}>needs approval</div>}</td><td className="muted small">{q.owner_name}</td>
          <td className="r num">{money(q.mrr, q.currency)}</td><td className="r num" style={{ fontWeight: 600 }}>{money(q.tcv, q.currency)}</td><td className="r num">{q.margin}%</td><td className="r small muted">{fmtDate(q.created_at)}</td></tr>)}</tbody></table></div>}
  </div>;
}
