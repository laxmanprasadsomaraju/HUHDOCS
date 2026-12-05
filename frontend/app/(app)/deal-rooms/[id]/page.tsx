"use client";
import { use, useState } from "react";
import { Copy, ExternalLink, Plus } from "lucide-react";
import { api, ago, fmtDate } from "@/lib/api";
import { useApi, PageHead, Loading, Status, FormModal, useToast, Modal } from "@/components/ui";

export default function Room({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const toast = useToast(); const { data: r, reload } = useApi<any>(`/deal-rooms/${id}`); const [modal, setModal] = useState<string | null>(null); const [comment, setComment] = useState("");
  const { data: docs } = useApi<any>(modal === "doc" ? "/documents?limit=100" : null, [modal]);
  if (!r) return <div className="page"><Loading /></div>;
  return <div className="page">
    <PageHead title={r.name} sub={<span className="row"><Status s={r.status} />{r.password_protected && <span className="tag">password</span>}{r.watermark && <span className="tag">watermark</span>}{!r.allow_download && <span className="tag">downloads off</span>}{r.expires_at && <span className="tag">expires {fmtDate(r.expires_at)}</span>}</span>} actions={<>
      <button className="btn" onClick={() => { navigator.clipboard.writeText(r.url); toast("Link copied"); }}><Copy /> Copy link</button><a className="btn" href={r.url} target="_blank"><ExternalLink /> Open as buyer</a>
      <select className="select" style={{ width: 120 }} value={r.status} onChange={async e => { await api(`/deal-rooms/${id}`, { method: "PUT", body: { status: e.target.value } }); reload(); }}>{["open", "won", "lost", "closed"].map(s => <option key={s}>{s}</option>)}</select></>} />
    <div className="notice mb-16">{r.notice}</div>
    <div className="split">
      <div className="col gap-16">
        <div className="panel"><div className="panel-head"><span className="panel-title">Documents</span><button className="btn sm" onClick={() => setModal("doc")}><Plus size={13} /> Add</button></div>{r.documents.map((d: any) => <div key={d.id} className="cmdk-item"><span className="grow">{d.title}</span><Status s={d.status} /></div>)}{r.documents.length === 0 && <div className="panel-body small muted">Add proposals, contracts or product sheets.</div>}</div>
        <div className="panel"><div className="panel-head"><span className="panel-title">Mutual action plan</span><button className="btn sm" onClick={() => setModal("ms")}><Plus size={13} /> Milestone</button></div>{r.milestones.map((m: any) => <label key={m.id} className="cmdk-item check"><input type="checkbox" checked={m.done} onChange={async () => { await api(`/deal-room-milestones/${m.id}`, { method: "PUT", body: {} }); reload(); }} /><span className="grow" style={{ textDecoration: m.done ? "line-through" : "none" }}>{m.title}</span><span className="tag">{m.owner_side}</span>{m.due_date && <span className="tiny muted">{fmtDate(m.due_date)}</span>}</label>)}</div>
        <div className="panel"><div className="panel-head"><span className="panel-title">Discussion</span></div><div className="panel-body">{r.comments.map((c: any) => <div key={c.id} className="mb-8"><div className="small"><strong>{c.author}</strong> <span className="tiny faint">{ago(c.created_at)}</span></div><div className="small">{c.body}</div></div>)}
          <div className="row mt-8"><input className="input" placeholder="Reply to the buyer…" value={comment} onChange={e => setComment(e.target.value)} /><button className="btn primary" onClick={async () => { if (!comment) return; await api(`/deal-rooms/${id}/comments`, { body: { body: comment } }); setComment(""); reload(); }}>Post</button></div></div></div>
      </div>
      <div className="col gap-16">
        <div className="panel"><div className="panel-head"><span className="panel-title">Stakeholders</span><button className="btn sm" onClick={() => setModal("sh")}><Plus size={13} /> Invite</button></div>{r.stakeholders.map((s: any) => <div key={s.id} className="cmdk-item"><div className="grow"><div style={{ fontWeight: 500 }}>{s.name}</div><div className="tiny muted">{s.email}</div></div><span className="tag">{s.side}</span></div>)}</div>
        <div className="panel"><div className="panel-head"><span className="panel-title">Viewer analytics</span><span className="tiny faint">observed views</span></div>{r.analytics.length === 0 ? <div className="panel-body small muted">No views yet.</div> : <table className="t"><tbody>{r.analytics.map((a: any) => <tr key={a.viewer}><td className="small">{a.viewer}<div className="tiny faint">{a.documents_opened} documents opened</div></td><td className="r num">{a.views}</td><td className="r tiny muted">{ago(a.last_seen)}</td></tr>)}</tbody></table>}</div>
      </div>
    </div>
    {modal === "sh" && <FormModal title="Invite stakeholder" fields={[{ key: "name", label: "Name", required: true }, { key: "email", label: "Email", type: "email", required: true }, { key: "side", label: "Side", type: "select", options: ["buyer", "seller"] }]} onClose={() => setModal(null)} onSubmit={async v => { await api(`/deal-rooms/${id}/stakeholders`, { body: v }); toast("Invitation emailed"); reload(); }} />}
    {modal === "ms" && <FormModal title="Add milestone" fields={[{ key: "title", label: "Title", required: true }, { key: "owner_side", label: "Owner", type: "select", options: ["buyer", "seller"] }, { key: "due_date", label: "Due", type: "date" }]} onClose={() => setModal(null)} onSubmit={async v => { await api(`/deal-rooms/${id}/milestones`, { body: v }); reload(); }} />}
    {modal === "doc" && <Modal title="Add document" onClose={() => setModal(null)}>{(docs?.items || []).map((d: any) => <div key={d.id} className="cmdk-item" onClick={async () => { await api(`/deal-rooms/${id}/documents`, { body: { document_id: d.id } }); setModal(null); reload(); }}><span className="grow">{d.title}</span><Status s={d.status} /></div>)}</Modal>}
  </div>;
}
