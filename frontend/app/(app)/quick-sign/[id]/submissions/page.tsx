"use client";
import { use, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { ArrowLeft, Copy, Download, Pencil, UserPlus, Archive, Eye, PenLine, Bell, FileDown } from "lucide-react";
import { api, ago } from "@/lib/api";
import { useApi, Loading, ErrorBox, Empty, useToast, PageHead } from "@/components/ui";
import { useMe } from "@/components/Shell";
import { SendDialog } from "@/components/quicksign/SendDialog";
import { roleColor } from "@/components/quicksign/Builder";

const BADGE: Record<string, [string, string]> = { pending: ["AWAITING", ""], sent: ["SENT", "b-info"], viewed: ["OPENED", "b-brass"], signed: ["SIGNED", "b-ok"], declined: ["DECLINED", "b-bad"] };

export default function Submissions({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const router = useRouter(); const toast = useToast(); const me: any = useMe();
  const { data: t } = useApi<any>(`/sign-templates/${id}`, [id]);
  const [archived, setArchived] = useState(false); const [add, setAdd] = useState(false);
  const { data, loading, error, reload } = useApi<any>(`/sign-templates/${id}/submissions${archived ? "?archived=1" : ""}`, [id, archived]);
  const copyLink = async (doc: string, r: any) => {
    try { const x: any = await api(`/documents/${doc}/recipients/${r.id}/link`, { body: {} }); await navigator.clipboard?.writeText(x.url).catch(() => {}); toast(`New link for ${r.email} copied. The previous link no longer works.`); reload(); return x.url; }
    catch (e: any) { toast(e.message, true); }
  };
  const signNow = async (doc: string, r: any) => { const u = await copyLink(doc, r); if (u) window.location.href = u; };
  const items = data?.items || [];
  return <div className="page">
    <PageHead title={<span className="row gap-8"><Link href={`/quick-sign/${id}`} className="btn sm ghost" aria-label="Back to template"><ArrowLeft size={15} /></Link>{t?.name || "Submissions"}</span>}
      sub={t ? `${t.roles.join(" · ")} · ${t.submissions} sent · ${t.completed} completed` : " "} actions={<>
      <Link className="btn sm" href={`/quick-sign/${id}`}><Pencil size={13} /> Edit</Link>
      <a className="btn sm" href={`/api/v1/sign-templates/${id}/submissions.csv`}><Download size={13} /> Export</a>
      <button className="btn sm primary" disabled={!t} onClick={() => setAdd(true)} data-testid="add-recipients"><UserPlus size={13} /> Add recipients</button></>} />
    <div className="row between mb-8"><h2 className="panel-title" style={{ margin: 0 }}>{archived ? "Archived submissions" : "Submissions"}</h2>
      <button className="btn xs ghost" onClick={() => setArchived(!archived)}>{archived ? "Back to active" : "Archived"}</button></div>
    {loading ? <Loading /> : error ? <ErrorBox msg={error} /> : items.length === 0 ? <div className="panel"><Empty title="Nothing sent yet" body="Add recipients to send this template." action={<button className="btn primary" onClick={() => setAdd(true)}><UserPlus /> Add recipients</button>} /></div> :
      <div className="col gap-8" data-testid="submissions">{items.map((d: any) => <div key={d.id} className="panel panel-body qs-sub" data-testid="submission">
        <div className="col gap-4 grow">{d.recipients.map((r: any) => { const [label, cls] = BADGE[r.status] || [r.status.toUpperCase(), ""]; const turn = (r.status === "sent" || r.status === "viewed") && !["completed", "voided", "declined", "expired"].includes(d.status);
          return <div key={r.id} className="row gap-8 small" data-testid="submission-recipient">
            <span className={`badge ${cls}`} style={{ minWidth: 78, justifyContent: "center" }}>{label}</span>
            <span className="dot" style={{ background: t ? roleColor(t.roles, r.role) : undefined }} title={r.role} /><span className="muted" style={{ minWidth: 80 }}>{r.role}</span>
            <span className="grow">{r.email}</span>
            {turn && <button className="btn xs" onClick={() => copyLink(d.id, r)} data-testid="copy-link"><Copy size={12} /> Copy link</button>}
            {turn && me?.user?.email?.toLowerCase() === r.email && <button className="btn xs" onClick={() => signNow(d.id, r)}><PenLine size={12} /> Sign now</button>}
          </div>; })}</div>
        <div className="col gap-4" style={{ alignItems: "flex-end" }}>
          <span className="tiny faint">{d.status === "completed" ? "Completed" : "Sent"} {ago(d.updated_at || d.sent_at)}{d.delivery === "none" ? " · links only" : d.delivery === "sms" ? " · by SMS" : ""}</span>
          <div className="row gap-4">
            {d.status === "completed" && <a className="btn xs" href={`/api/v1/documents/${d.id}/export.pdf`}><FileDown size={12} /> Download</a>}
            {["sent", "viewed", "partially_signed"].includes(d.status) && <button className="btn xs ghost" title="Email a reminder to whoever's turn it is" onClick={async () => { try { const r: any = await api(`/documents/${d.id}/remind`, { body: {} }); toast(r.reminded ? "Reminder sent" : "Already reminded in the last hour"); } catch (e: any) { toast(e.message, true); } }}><Bell size={12} /> Remind</button>}
            <button className="btn xs ghost" onClick={() => router.push(`/documents/${d.id}`)} data-testid="view-submission"><Eye size={12} /> View</button>
            {!archived && <button className="btn xs ghost" aria-label="Archive submission" onClick={async () => { await api("/documents/bulk", { body: { ids: [d.id], action: "archive" } }); reload(); }}><Archive size={12} /></button>}
          </div>
        </div>
      </div>)}</div>}
    {add && t && <SendDialog tpl={t} me={me?.user} onClose={() => setAdd(false)} onSent={() => { setAdd(false); reload(); }} />}
  </div>;
}
