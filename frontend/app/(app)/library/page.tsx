"use client";
import { useState } from "react";
import { CheckCircle2, Plus } from "lucide-react";
import { api, ago } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, FormModal, useToast } from "@/components/ui";

export default function Library() {
  const [kind, setKind] = useState(""); const [modal, setModal] = useState(false); const toast = useToast();
  const { data, loading, reload } = useApi<any[]>(`/content-blocks${kind ? `?kind=${kind}` : ""}`, [kind]);
  return <div className="page">
    <PageHead title="Content Library" sub="Reusable sections and an approved clause library. Approved blocks are the only content AI may suggest as replacements." actions={<button className="btn primary" onClick={() => setModal(true)}><Plus /> New block</button>} />
    <div className="toolbar"><div className="seg">{[["", "All"], ["section", "Sections"], ["clause", "Clauses"]].map(([k, l]) => <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{l}</button>)}</div></div>
    {loading ? <Loading /> : (data || []).length === 0 ? <div className="panel"><Empty title="No content blocks yet" body="Save boilerplate like ‘About us’ or a standard liability clause once, reuse it everywhere." /></div> :
      <div className="grid g3">{(data || []).map(b => <div key={b.id} className="panel panel-body">
        <div className="row between"><span className="tag">{b.kind}</span>{b.approved ? <span className="badge b-ok plain"><CheckCircle2 size={11} /> Approved</span> : <button className="btn sm" onClick={async () => { try { await api(`/content-blocks/${b.id}`, { method: "PUT", body: { approved: true } }); reload(); } catch (e: any) { toast(e.message, true); } }}>Approve</button>}</div>
        <div style={{ fontWeight: 600, marginTop: 10 }}>{b.name}</div>
        <div className="small muted mt-8" style={{ minHeight: 36 }}>{(b.content.content || []).map((n: any) => (n.content || []).map((c: any) => c.text).join(" ")).join(" ").slice(0, 140)}</div>
        <div className="row between mt-8 tiny faint"><span>Risk: {b.risk_level}</span><span>{ago(b.created_at)}</span></div></div>)}</div>}
    {modal && <FormModal title="New content block" fields={[{ key: "name", label: "Name", required: true }, { key: "kind", label: "Type", type: "select", options: ["section", "clause"] }, { key: "text", label: "Content", type: "textarea" }, { key: "risk_level", label: "Risk level", type: "select", options: ["standard", "elevated", "high"] }]}
      onClose={() => setModal(false)} onSubmit={async v => { await api("/content-blocks", { body: { name: v.name, kind: v.kind || "section", risk_level: v.risk_level || "standard", content: { type: "doc", content: (v.text || "").split("\n\n").map((p: string) => ({ type: "paragraph", content: p ? [{ type: "text", text: p }] : [] })) } } }); reload(); }} />}
  </div>;
}
