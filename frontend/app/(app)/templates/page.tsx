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
  return <Modal title={t.name} wide onClose={onClose} footer={<><button className="btn" onClick={onClose}>Close</button><button className="btn primary" onClick={onUse}>Use this template</button></>}>
    {t.is_legal && <div className="notice mb-16 row"><ShieldCheck size={14} /> Example template — not legal advice. Have it reviewed by a qualified lawyer before use.</div>}
    <div className="small muted mb-8">Merge fields: {(t.variables || []).map((v: string) => <span key={v} className="tag" style={{ margin: 2 }}>{v}</span>)}</div>
    {data && <div className="doc-frame" style={{ padding: 32, minHeight: 0 }}>{(data.content.content || []).slice(0, 18).map((n: any, i: number) => {
      const txt = (n.content || []).map((c: any) => c.text || (c.content || []).map((x: any) => x.text || (x.content || []).map((y: any) => y.text).join(" ")).join(" ")).join(" ");
      if (n.type === "heading") return <div key={i} style={{ fontWeight: 600, fontSize: n.attrs.level === 1 ? 22 : 15, fontFamily: n.attrs.level === 1 ? "var(--serif)" : undefined, margin: "10px 0 6px", color: "#17191a" }}>{txt}</div>;
      if (n.type === "signatureField") return <div key={i} style={{ borderBottom: "1px solid #17191a", width: "50%", margin: "22px 0 4px", height: 20 }} />;
      if (n.type === "pricingTable" || n.type === "table") return <div key={i} className="tag" style={{ margin: "8px 0" }}>{n.type === "pricingTable" ? "Pricing table" : "Table"}</div>;
      return <p key={i} style={{ color: "#3d4144", fontSize: 13, margin: "0 0 8px" }}>{txt}</p>; })}</div>}
  </Modal>;
}
