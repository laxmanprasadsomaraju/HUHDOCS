"use client";
import { use, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { FileText, GitBranch, CreditCard } from "lucide-react";
import { api } from "@/lib/api";
import { useApi, PageHead, Status, useToast, Loading } from "@/components/ui";
import { QuoteBuilder, QuoteReq } from "@/components/QuoteBuilder";

export default function QuotePage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const router = useRouter(); const toast = useToast();
  const { data: q, reload } = useApi<any>(`/quotes/${id}`); const [req, setReq] = useState<QuoteReq | null>(null); const [dirty, setDirty] = useState(false);
  useEffect(() => { if (q) { const r = q.input.request || {}; setReq({ company_id: q.company_id || undefined, contact_id: q.contact_id || undefined, term_months: q.input.term_months, annual_uplift_pct: String(q.input.annual_uplift_pct), tax_mode: q.input.tax_mode, quote_discount: r.quote_discount || {}, items: r.items || q.input.lines.map((l: any) => ({ sku: l.sku, quantity: l.quantity })) }); setDirty(false); } }, [q]);
  if (!q || !req) return <div className="page"><Loading /></div>;
  const editable = ["draft", "rejected"].includes(q.status);
  const act = async (fn: () => Promise<any>, msg: string) => { try { const r = await fn(); toast(msg); reload(); return r; } catch (e: any) { toast(e.message, true); } };
  return <div className="page">
    <PageHead title={<span className="row"><span className="mono">{q.number}</span><span className="faint" style={{ fontSize: 15 }}>v{q.version}</span><Status s={q.status} /></span>} sub={`${q.company_name || "No customer"}${q.contact_name ? ` · ${q.contact_name}` : ""}`} actions={<>
      {q.versions.length > 1 && <select className="select" style={{ width: 110 }} value={id} onChange={e => router.push(`/quotes/${e.target.value}`)}>{q.versions.map((v: any) => <option key={v.id} value={v.id}>v{v.version} · {v.status}</option>)}</select>}
      {editable && dirty && <button className="btn" onClick={() => act(() => api(`/quotes/${id}`, { method: "PUT", body: req }), "Quote updated")}>Save changes</button>}
      {editable && <button className="btn primary" onClick={() => act(() => api(`/quotes/${id}/submit`, { body: {} }), "Submitted")}>Submit for approval</button>}
      {q.status === "pending_approval" && <><button className="btn" onClick={() => act(() => api(`/quotes/${id}/decision`, { body: { decision: "rejected", comment: prompt("Reason?") || "" } }), "Rejected")}>Reject</button><button className="btn primary" onClick={() => act(() => api(`/quotes/${id}/decision`, { body: { decision: "approved" } }), "Approved")}>Approve</button></>}
      {!editable && q.status !== "accepted" && <button className="btn" onClick={async () => { const r: any = await act(() => api(`/quotes/${id}/versions`, { body: {} }), "New version created"); if (r) router.push(`/quotes/${r.id}`); }}><GitBranch /> Revise</button>}
      {["approved", "sent"].includes(q.status) && (q.document_id ? <button className="btn" onClick={() => router.push(`/documents/${q.document_id}`)}><FileText /> Open proposal</button> : <button className="btn primary" onClick={async () => { const r: any = await act(() => api(`/quotes/${id}/document`, { body: {} }), "Proposal generated"); if (r) router.push(`/documents/${r.document_id}`); }}><FileText /> Generate proposal</button>)}
      {["approved", "sent"].includes(q.status) && <button className="btn" onClick={async () => { const r: any = await act(() => api("/payments/checkout", { body: { quote_id: id }, headers: { "idempotency-key": `ui-${id}` } }), "Payment link ready"); if (r) window.open(r.checkout_url, "_blank"); }}><CreditCard /> Payment link</button>}
    </>} />
    {q.approval_reasons?.length > 0 && q.status === "pending_approval" && <div className="notice mb-16">Waiting for approval: {q.approval_reasons.join("; ")}</div>}
    <QuoteBuilder value={req} readOnly={!editable} onChange={v => { setReq(v); setDirty(true); }} />
  </div>;
}
