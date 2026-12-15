"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { FilePlus2, Receipt, ScrollText, ArrowRight } from "lucide-react";
import { api, ago, money } from "@/lib/api";
import { useApi, Status, Loading, PageHead, Empty } from "@/components/ui";
import { useMe } from "@/components/Shell";
import { OnboardingChecklist, SampleDataNotice } from "@/components/Onboarding";

export default function Home() {
  const router = useRouter(); const me = useMe();
  const { data: h, loading } = useApi<any>("/home");
  const { data: k } = useApi<any>("/reports/kpis?relative=last_30_days");
  const newDoc = async () => { const d: any = await api("/documents", { body: { title: "Untitled document" } }); router.push(`/documents/${d.id}`); };
  const hour = new Date().getHours(); const greet = hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";
  return <div className="page">
    <PageHead title={<span className="serif" style={{ fontSize: 28 }} suppressHydrationWarning>{greet}{me?.user?.name ? `, ${me.user.name.split(" ")[0]}` : ""}.</span>} sub="Here's what needs your attention today."
      actions={<><Link className="btn" href="/quotes/new"><Receipt /> New quote</Link><button className="btn primary" onClick={newDoc}><FilePlus2 /> New document</button></>} />
    <SampleDataNotice /><OnboardingChecklist />
    {loading || !h ? <Loading /> : <>
      <div className="grid g4 mb-16">
        {[["Drafts", h.drafts, "in progress"], ["Awaiting signature", h.awaiting_signature, "sent or viewed"], ["Completed · 30d", h.completed_30d, "fully signed"], ["Open pipeline", money(h.open_pipeline), "approved & sent quotes, TCV"]].map(([l, v, n]) =>
          <div key={l as string} className="panel stat"><div className="stat-label">{l}</div><div className="stat-value">{v as any}</div><div className="stat-note">{n}</div></div>)}
      </div>
      <div className="split">
        <div className="col gap-16">
          <div className="panel"><div className="panel-head"><span className="panel-title">Recently edited</span><Link href="/documents" className="small muted row gap-4">All documents <ArrowRight size={13} /></Link></div>
            {h.recent.length === 0 ? <Empty title="No documents yet" body="Start from one of 30 templates or a blank page." action={<button className="btn primary" onClick={newDoc}>Create a document</button>} /> :
              <table className="t"><tbody>{h.recent.map((d: any) => <tr key={d.id} className="click" onClick={() => router.push(`/documents/${d.id}`)}><td style={{ fontWeight: 500 }}>{d.title}</td><td><Status s={d.status} /></td><td className="r muted small">{ago(d.updated_at)}</td></tr>)}</tbody></table>}
          </div>
          {k && <div className="panel"><div className="panel-head"><span className="panel-title">Last 30 days</span><Link href="/reports" className="small muted">Reports</Link></div><div className="panel-body">
            <div className="spark" aria-label="Documents created and completed per day">{(k.series || []).slice(-30).map((s: any, i: number) => <span key={i} title={`${s.day}: ${s.created} created`} style={{ height: `${Math.min(100, s.created * 18 + 4)}%` }} />)}</div>
            <div className="grid g3 mt-16">
              <div><div className="stat-label">Conversion</div><div className="stat-value" style={{ fontSize: 18 }}>{k.conversion_rate_pct ?? "—"}{k.conversion_rate_pct != null && "%"}</div></div>
              <div><div className="stat-label">Avg time to sign</div><div className="stat-value" style={{ fontSize: 18 }}>{k.values.avg_hours_to_signature ?? "—"}{k.values.avg_hours_to_signature != null && " h"}</div></div>
              <div><div className="stat-label">Payments received</div><div className="stat-value" style={{ fontSize: 18 }}>{money(k.values.payments_received)}</div></div>
            </div></div></div>}
        </div>
        <div className="col gap-16">
          <div className="panel"><div className="panel-head"><span className="panel-title">Approvals waiting</span><span className="badge b-warn">{h.pending_approvals}</span></div>
            {h.approvals.length === 0 ? <div className="panel-body muted small">Nothing to approve.</div> : h.approvals.map((a: any) => <Link key={a.id} href={a.subject_type === "quote" ? `/quotes/${a.subject_id}` : `/documents/${a.subject_id}`} className="cmdk-item" style={{ margin: 4 }}><span className="tag">{a.subject_type}</span><span className="grow ellipsis">{a.label}</span><span className="tiny faint">{ago(a.created_at)}</span></Link>)}
          </div>
          <div className="panel"><div className="panel-head"><span className="panel-title">Renewals</span><ScrollText size={14} className="muted" /></div><div className="panel-body"><div className="stat-value">{h.contracts_expiring_90d}</div><div className="stat-note">contracts expire in the next 90 days</div><Link href="/contracts" className="btn sm mt-16">Open renewal pipeline</Link></div></div>
          <div className="panel panel-body small muted"><div className="row mb-8"><span className="kbd">⌘K</span> search anything</div><div className="row mb-8"><span className="kbd">n</span> new document</div><div className="row"><span className="kbd">g</span><span className="kbd">d</span> go to documents</div></div>
        </div>
      </div>
    </>}
  </div>;
}
