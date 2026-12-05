"use client";
import { use } from "react";
import Link from "next/link";
import { money, fmtDate } from "@/lib/api";
import { useApi, PageHead, Loading, Status } from "@/components/ui";

export default function Company({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const { data: c } = useApi<any>(`/companies/${id}`);
  if (!c) return <div className="page"><Loading /></div>;
  return <div className="page">
    <PageHead title={c.name} sub={[c.industry, c.country, c.domain].filter(Boolean).join(" · ")} actions={<Link className="btn primary" href={`/quotes/new?company_id=${id}`}>New quote</Link>} />
    <div className="grid g3">
      <div className="panel"><div className="panel-head"><span className="panel-title">Contacts</span></div>{c.contacts.map((p: any) => <div key={p.id} className="cmdk-item"><div className="grow"><div style={{ fontWeight: 500 }}>{p.first_name} {p.last_name}</div><div className="tiny muted">{p.title} · {p.email}</div></div></div>)}{c.contacts.length === 0 && <div className="panel-body small muted">No contacts</div>}</div>
      <div className="panel"><div className="panel-head"><span className="panel-title">Quotes</span></div>{c.quotes.map((q: any) => <Link key={q.id} href={`/quotes/${q.id}`} className="cmdk-item"><span className="grow mono">{q.number}</span><Status s={q.status} /><span className="num small">{money(q.tcv)}</span></Link>)}{c.quotes.length === 0 && <div className="panel-body small muted">No quotes</div>}</div>
      <div className="panel"><div className="panel-head"><span className="panel-title">Contracts</span></div>{c.contracts.map((k: any) => <Link key={k.id} href={`/contracts/${k.id}`} className="cmdk-item"><span className="grow">{k.title}</span><span className="tiny muted">{fmtDate(k.expiration_date)}</span></Link>)}{c.contracts.length === 0 && <div className="panel-body small muted">No contracts</div>}</div>
    </div>
  </div>;
}
