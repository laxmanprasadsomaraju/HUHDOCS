"use client";
import { useState } from "react";
import { useRouter } from "next/navigation";
import { Plus } from "lucide-react";
import { api, ago } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, Status, FormModal } from "@/components/ui";

export default function DealRooms() {
  const router = useRouter(); const [modal, setModal] = useState(false); const { data, loading } = useApi<any[]>("/deal-rooms");
  return <div className="page">
    <PageHead title="Deal Rooms" sub="Secure buyer portals: proposals, contracts, a mutual action plan, comments, signing and payment in one link." actions={<button className="btn primary" onClick={() => setModal(true)}><Plus /> New deal room</button>} />
    {loading ? <Loading /> : (data || []).length === 0 ? <div className="panel"><Empty title="No deal rooms yet" body="Give your buyers one place to review, negotiate, sign and pay." /></div> :
      <div className="grid g3">{(data || []).map(r => <div key={r.id} className="panel panel-body" style={{ cursor: "pointer" }} onClick={() => router.push(`/deal-rooms/${r.id}`)}>
        <div className="row between"><strong>{r.name}</strong><Status s={r.status} /></div><div className="small muted mt-8">{r.company_name || "No company"}</div>
        <div className="grid g3 mt-16 small"><div><div className="tiny muted">Docs</div><strong>{r.documents}</strong></div><div><div className="tiny muted">People</div><strong>{r.stakeholders}</strong></div><div><div className="tiny muted">Views</div><strong>{r.views}</strong></div></div>
        <div className="tiny faint mt-8">Last viewed {ago(r.last_viewed)}</div></div>)}</div>}
    {modal && <FormModal title="New deal room" fields={[{ key: "name", label: "Name", required: true }, { key: "welcome_message", label: "Welcome message", type: "textarea" }, { key: "video_url", label: "Intro video URL (https)" }, { key: "password", label: "Password (optional)", type: "password" }, { key: "expires_at", label: "Expires", type: "date" }, { key: "allow_download", label: "Allow downloads", type: "checkbox" }]}
      onClose={() => setModal(false)} onSubmit={async v => { const r: any = await api("/deal-rooms", { body: { ...v, expires_at: v.expires_at ? new Date(v.expires_at).toISOString() : undefined } }); router.push(`/deal-rooms/${r.id}`); }} />}
  </div>;
}
