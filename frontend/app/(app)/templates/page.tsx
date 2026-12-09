"use client";
import { useState } from "react";
import { useRouter } from "next/navigation";
import { Scale, ShieldCheck } from "lucide-react";
import { api } from "@/lib/api";
import { useApi, PageHead, Loading, Modal, useToast } from "@/components/ui";

// Pinterest-style masonry gallery: each pin previews the template's structure.
function Sheet({ t }: { t: any }) {
  const seed = t.name.length; const lines = 4 + (seed % 5) + (t.is_legal ? 4 : 0);
  return <div className="pin-sheet"><div className="l1" style={{ width: `${48 + (seed * 7) % 40}%` }} /><div className="acc" />
    {Array.from({ length: lines }).map((_, i) => <div key={i} className="l" style={{ width: `${70 + ((seed + i * 13) % 30)}%` }} />)}
    {t.category.includes("Quot") || t.category.includes("Invoice") || t.category.includes("Proposal") ? <div style={{ marginTop: 8, border: "1px solid var(--line)", borderRadius: 2 }}>{[0, 1, 2].map(i => <div key={i} className="row" style={{ padding: "4px 6px", borderBottom: i < 2 ? "1px solid var(--line)" : 0 }}><div className="l" style={{ width: "50%", margin: 0 }} /><div className="l" style={{ width: "18%", margin: "0 0 0 auto" }} /></div>)}</div> : null}
    <div style={{ marginTop: 10, borderBottom: "1px solid var(--ink)", width: "45%", height: 12, opacity: .6 }} /></div>;
}

export default function Templates() {
  const router = useRouter(); const toast = useToast(); const [cat, setCat] = useState(""); const [q, setQ] = useState(""); const [preview, setPreview] = useState<any>(null);
  const { data, loading } = useApi<any[]>("/templates");
  const cats = Array.from(new Set((data || []).map(t => t.category)));
  const list = (data || []).filter(t => (!cat || t.category === cat) && (!q || t.name.toLowerCase().includes(q.toLowerCase())));
  const use = async (t: any) => { const d: any = await api("/documents", { body: { template_id: t.id } }); toast("Document created from template"); router.push(`/documents/${d.id}`); };
  return <div className="page">
    <PageHead title="Templates" sub={`${(data || []).length} templates · ${(data || []).filter(t => t.starter).length} starter templates written for Wigmore Doc`} actions={<input className="input" style={{ width: 240 }} placeholder="Search templates" value={q} onChange={e => setQ(e.target.value)} />} />
    <div className="toolbar"><button className={`chip ${!cat ? "on" : ""}`} onClick={() => setCat("")}>All</button>{cats.map(c => <button key={c} className={`chip ${cat === c ? "on" : ""}`} onClick={() => setCat(c)}>{c}</button>)}</div>
    {loading ? <Loading /> : <div className="masonry">{list.map(t => <div key={t.id} className="pin" onClick={() => setPreview(t)} role="button" tabIndex={0}>
      <div className="pin-cover"><Sheet t={t} />{t.is_legal && <span className="badge b-brass plain" style={{ position: "absolute", top: 10, right: 10 }}><Scale size={11} /> Legal example</span>}</div>
      <div className="pin-meta"><div className="pin-title">{t.name}</div><div className="pin-desc">{t.description}</div><div className="row mt-8 wrap"><span className="tag">{t.category}</span>{t.requires_approval && <span className="tag">approval required</span>}{!t.starter && <span className="tag">v{t.version} · custom</span>}</div></div>
    </div>)}</div>}
    {preview && <TemplatePreview t={preview} onClose={() => setPreview(null)} onUse={() => use(preview)} />}
  </div>;
}

function TemplatePreview({ t, onClose, onUse }: { t: any; onClose: () => void; onUse: () => void }) {
  const { data } = useApi<any>(`/templates/${t.id}`);
  const [tab, setTab] = useState<"preview" | "settings">("preview");
  return <Modal title={t.name} wide onClose={onClose} footer={<><button className="btn" onClick={onClose}>Close</button><button className="btn primary" onClick={onUse}>Use this template</button></>}>
    {!t.starter && <div className="seg mb-16"><button className={tab === "preview" ? "on" : ""} onClick={() => setTab("preview")}>Preview</button><button className={tab === "settings" ? "on" : ""} onClick={() => setTab("settings")}>Roles &amp; settings</button></div>}
    {tab === "settings" ? <TemplateSettings id={t.id} /> : <>
    {t.is_legal && <div className="notice mb-16 row"><ShieldCheck size={14} /> Example template — not legal advice. Have it reviewed by a qualified lawyer before use.</div>}
    <div className="small muted mb-8">Merge fields: {(t.variables || []).map((v: string) => <span key={v} className="tag" style={{ margin: 2 }}>{v}</span>)}</div>
    {data && <div className="doc-frame" style={{ padding: 32, minHeight: 0 }}>{(data.content.content || []).slice(0, 18).map((n: any, i: number) => {
      const txt = (n.content || []).map((c: any) => c.text || (c.content || []).map((x: any) => x.text || (x.content || []).map((y: any) => y.text).join(" ")).join(" ")).join(" ");
      if (n.type === "heading") return <div key={i} style={{ fontWeight: 600, fontSize: n.attrs.level === 1 ? 22 : 15, fontFamily: n.attrs.level === 1 ? "var(--serif)" : undefined, margin: "10px 0 6px", color: "#17191a" }}>{txt}</div>;
      if (n.type === "signatureField") return <div key={i} style={{ borderBottom: "1px solid #17191a", width: "50%", margin: "22px 0 4px", height: 20 }} />;
      if (n.type === "pricingTable" || n.type === "table") return <div key={i} className="tag" style={{ margin: "8px 0" }}>{n.type === "pricingTable" ? "Pricing table" : "Table"}</div>;
      return <p key={i} style={{ color: "#3d4144", fontSize: 13, margin: "0 0 8px" }}>{txt}</p>; })}</div>}</>}
  </Modal>;
}

const AUTHS = [["email_link", "Email link"], ["email_otp", "Email code"], ["sms_otp", "SMS code"], ["id_verification", "ID check"]];
function TemplateSettings({ id }: { id: string }) {
  const toast = useToast(); const { data, reload } = useApi<any>(`/templates/${id}/settings`);
  const [st, setSt] = useState<any>(null); const [roles, setRoles] = useState<any[] | null>(null);
  const s = st ?? data?.settings ?? {}; const r = roles ?? data?.roles ?? [];
  const set = (k: string, v: any) => setSt({ ...s, [k]: v === "" || Number.isNaN(v) ? undefined : v });
  const save = async () => { try { await api(`/templates/${id}/settings`, { method: "PUT", body: { settings: Object.fromEntries(Object.entries(s).filter(([, v]) => v !== undefined)), roles: r } }); toast("Template settings saved — new documents inherit them"); setSt(null); setRoles(null); reload(); } catch (e: any) { toast(e.message, true); } };
  if (!data) return <Loading rows={3} />;
  return <div data-testid="template-settings">
    <div className="panel-title mb-8">Defaults inherited by new documents</div>
    <div className="grid g3">
      <label className="field"><span className="label">Signing order</span><select className="select" value={s.signing_mode || ""} onChange={e => set("signing_mode", e.target.value)}><option value="">Document default</option><option value="sequential">In order</option><option value="parallel">Any order</option></select></label>
      <label className="field"><span className="label">Expires after (days)</span><input className="input" type="number" min={1} max={365} value={s.expires_in_days ?? ""} onChange={e => set("expires_in_days", parseInt(e.target.value))} /></label>
      <label className="field"><span className="label">Remind every (days)</span><input className="input" type="number" min={1} max={30} value={s.reminder_days ?? ""} onChange={e => set("reminder_days", parseInt(e.target.value))} /></label>
      <label className="field"><span className="label">Default authentication</span><select className="select" value={s.default_auth_method || ""} onChange={e => set("default_auth_method", e.target.value)}><option value="">Email link</option>{AUTHS.slice(1).map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select></label>
      <label className="check small" style={{ alignSelf: "end" }}><input type="checkbox" checked={s.allow_delegation !== false} onChange={e => set("allow_delegation", e.target.checked)} /> Signers may delegate</label>
    </div>
    <label className="field"><span className="label">Default email message</span><textarea className="textarea" rows={2} value={s.message || ""} onChange={e => set("message", e.target.value)} /></label>
    <div className="panel-title mt-16 mb-8">Roles</div>
    {r.map((x: any, i: number) => <div key={i} className="row mb-8 gap-8">
      <input className="input" aria-label="Role name" placeholder="Role (e.g. Client)" value={x.role} onChange={e => setRoles(r.map((y: any, j: number) => j === i ? { ...y, role: e.target.value } : y))} />
      <select className="select" aria-label="Role kind" value={x.kind || "signer"} onChange={e => setRoles(r.map((y: any, j: number) => j === i ? { ...y, kind: e.target.value } : y))}><option value="signer">Signer</option><option value="approver">Approver</option><option value="cc">CC</option><option value="viewer">Viewer</option></select>
      <select className="select" aria-label="Role authentication" value={x.auth_method || "email_link"} onChange={e => setRoles(r.map((y: any, j: number) => j === i ? { ...y, auth_method: e.target.value } : y))}>{AUTHS.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>
      <input className="input" style={{ width: 70 }} type="number" aria-label="Signing order" value={x.signing_order ?? i + 1} onChange={e => setRoles(r.map((y: any, j: number) => j === i ? { ...y, signing_order: parseInt(e.target.value) } : y))} />
      <label className="check tiny"><input type="checkbox" checked={x.required !== false} onChange={e => setRoles(r.map((y: any, j: number) => j === i ? { ...y, required: e.target.checked } : y))} /> required</label>
      <button className="btn sm ghost danger" onClick={() => setRoles(r.filter((_: any, j: number) => j !== i))}>Remove</button></div>)}
    <div className="row gap-8"><button className="btn sm" onClick={() => setRoles([...r, { role: "", kind: "signer", signing_order: r.length + 1 }])}>Add role</button><button className="btn sm primary" onClick={save}>Save settings</button></div>
  </div>;
}
