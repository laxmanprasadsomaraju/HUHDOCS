"use client";
import { useState } from "react";
import { useRouter } from "next/navigation";
import Link from "next/link";
import { Megaphone, Plus, Palette } from "lucide-react";
import { api, fmtDate } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, Modal, Status, useToast } from "@/components/ui";

const pct = (a: number, b: number) => b ? `${Math.round((a * 1000) / b) / 10}%` : "—";

export default function Campaigns() {
  const router = useRouter(); const toast = useToast();
  const [status, setStatus] = useState(""); const [tag, setTag] = useState(""); const [q, setQ] = useState(""); const [picker, setPicker] = useState(false);
  const { data, loading } = useApi<any>(`/email-campaigns?status=${status}&tag=${encodeURIComponent(tag)}&q=${encodeURIComponent(q)}`, [status, tag, q]);
  const items: any[] = data?.items || [];
  const allTags = [...new Set(items.flatMap((c: any) => c.tags || []))];
  const create = async (body: any) => { try { const c = await api("/email-campaigns", { body }); router.push(`/campaigns/${c.id}`); } catch (e: any) { toast(e.message, true); } };
  return <div className="page">
    <PageHead title="Campaigns" sub="Branded emails to your contacts: design, choose an audience by tags, attach documents, send now or schedule."
      actions={<><Link className="btn" href="/brand"><Palette size={14} /> Brand kit</Link><button className="btn primary" data-testid="new-campaign" onClick={() => setPicker(true)}><Plus size={14} /> New campaign</button></>} />
    <div className="toolbar">
      <div className="seg">{[["", "All"], ["draft", "Drafts"], ["scheduled", "Scheduled"], ["sending", "Sending"], ["sent", "Sent"], ["cancelled", "Cancelled"]].map(([k, l]) => <button key={k} className={status === k ? "on" : ""} onClick={() => setStatus(k)}>{l}</button>)}</div>
      {allTags.length > 0 && <select className="select sm" aria-label="Filter by tag" value={tag} onChange={e => setTag(e.target.value)}><option value="">All tags</option>{allTags.map(t => <option key={t}>{t}</option>)}</select>}
      <input className="input sm" style={{ width: 220 }} placeholder="Search campaigns" value={q} onChange={e => setQ(e.target.value)} />
    </div>
    {loading && !data ? <Loading /> : !items.length ? <div className="panel"><Empty icon={<Megaphone />} title="No campaigns yet" body="Start from a ready design — newsletter, announcement, proposal follow-up, renewal reminder, event invite or welcome — in your brand." action={<button className="btn primary" onClick={() => setPicker(true)}>New campaign</button>} /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Campaign</th><th>Status</th><th>Tags</th><th className="r">Recipients</th><th className="r">Opened</th><th className="r">Clicked</th><th className="r">When</th></tr></thead>
        <tbody>{items.map(c => { const s = c.stats || {}; return <tr key={c.id} className="click" data-testid="campaign-row" onClick={() => router.push(`/campaigns/${c.id}`)}>
          <td><div style={{ fontWeight: 500 }}>{c.name}</div><div className="tiny muted">{c.subject || "No subject yet"}</div></td>
          <td><Status s={c.status} /></td>
          <td>{(c.tags || []).map((t: string) => <span key={t} className="badge plain" style={{ marginRight: 4 }}>{t}</span>)}</td>
          <td className="r tnum">{s.sent || s.total ? `${s.sent}${s.total ? ` / ${s.total - (s.skipped || 0)}` : ""}` : "—"}</td>
          <td className="r tnum">{pct(s.opened, s.sent)}</td><td className="r tnum">{pct(s.clicked, s.sent)}</td>
          <td className="r tiny muted">{c.status === "scheduled" ? `Sends ${new Date(c.scheduled_at).toLocaleString("en-IE", { dateStyle: "medium", timeStyle: "short" })}` : c.sent_at ? `Sent ${fmtDate(c.sent_at)}` : `Edited ${fmtDate(c.updated_at)}`}</td>
        </tr>; })}</tbody></table></div>}
    {picker && <TemplatePicker onClose={() => setPicker(false)} onPick={create} />}
  </div>;
}

function TemplatePicker({ onClose, onPick }: { onClose: () => void; onPick: (body: any) => void }) {
  const { data: lib } = useApi<any[]>("/email-templates/library");
  const { data: saved } = useApi<any[]>("/email-templates");
  return <Modal title="Start a campaign" onClose={onClose} wide>
    <div className="lbl mb-8">Ready designs</div>
    <div className="qs-cards mb-16">
      <button className="qs-card" data-testid="tpl-blank" onClick={() => onPick({ name: "Untitled campaign" })} style={{ textAlign: "left" }}><strong>Blank</strong><div className="small muted mt-4">Start from scratch with your brand kit.</div></button>
      {(lib || []).map(t => <button key={t.slug} className="qs-card" data-testid={`tpl-${t.slug}`} style={{ textAlign: "left" }} onClick={() => onPick({ library_slug: t.slug, name: t.name })}>
        <strong>{t.name}</strong><div className="small muted mt-4">{t.subject.replace(/\{\{(\w+)(\|[^}]*)?\}\}/g, (_: string, k: string) => k === "org_name" ? "your company" : k.replace("_", " "))}</div><div className="tiny faint mt-4">Theme: {t.theme}</div></button>)}
    </div>
    {saved && saved.length > 0 && <><div className="lbl mb-8">Your templates</div><div className="qs-cards">{saved.map(t => <button key={t.id} className="qs-card" style={{ textAlign: "left" }} onClick={() => onPick({ template_id: t.id, name: t.name })}><strong>{t.name}</strong><div className="small muted mt-4">{t.subject || "No subject"}</div></button>)}</div></>}
  </Modal>;
}
