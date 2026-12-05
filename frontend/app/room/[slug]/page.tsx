"use client";
import { Suspense, use, useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";
import { CheckCircle2, Circle, Lock, PenLine } from "lucide-react";
import { api, ago } from "@/lib/api";

function Room({ slug }: { slug: string }) {
  const sp = useSearchParams(); const [meta, setMeta] = useState<any>(null); const [tok, setTok] = useState<string | null>(null); const [c, setC] = useState<any>(null); const [err, setErr] = useState<string | null>(null);
  const [email, setEmail] = useState(""); const [pw, setPw] = useState(""); const [doc, setDoc] = useState(0); const [comment, setComment] = useState("");
  const unlock = async (body: any) => { try { const r: any = await api(`/public/rooms/${slug}/unlock`, { body }); setTok(r.token); sessionStorage.setItem(`room-${slug}`, r.token); } catch (e: any) { setErr(e.status === 401 ? "Those details didn't work." : e.message); } };
  const load = async (t: string) => { try { setC(await api(`/public/rooms/${slug}/content?token=${encodeURIComponent(t)}`)); } catch { setTok(null); } };
  useEffect(() => { api(`/public/rooms/${slug}`).then(setMeta).catch(e => setErr(e.message)); const k = sp.get("k"); const saved = sessionStorage.getItem(`room-${slug}`); if (k) unlock({ key: k }); else if (saved) setTok(saved); }, [slug]);
  useEffect(() => { if (tok) load(tok); }, [tok]);
  const brand = meta?.brand_color || "#1f3a2e";
  if (err && !meta) return <div className="public"><div className="public-wrap"><div className="error-box">{err}</div></div></div>;
  if (!meta) return null;
  if (!tok || !c) return <div className="public"><div className="public-wrap" style={{ maxWidth: 420, paddingTop: 80 }}><div className="brand-mark mb-16" style={{ background: brand }}>{meta.organization[0]}</div><h1 className="serif" style={{ fontSize: 26 }}>{meta.name}</h1><p className="muted">A private deal room from {meta.organization}.</p>
    {err && <div className="error-box mb-16">{err}</div>}
    <div className="field"><label className="label">Your work email</label><input className="input" type="email" value={email} onChange={e => setEmail(e.target.value)} /></div>
    {meta.password_required && <div className="field"><label className="label row"><Lock size={12} /> Password</label><input className="input" type="password" value={pw} onChange={e => setPw(e.target.value)} /></div>}
    <button className="btn primary" style={{ background: brand, borderColor: brand }} onClick={() => unlock({ email, password: pw })}>Enter deal room</button></div></div>;
  const d = c.documents[doc];
  return <div className="public">
    <div className="public-top"><div className="brand-mark" style={{ background: brand }}>{c.organization[0]}</div><div className="grow"><strong>{c.name}</strong><div className="tiny muted">{c.organization} · viewing as {c.viewer}</div></div></div>
    <div className="public-wrap" style={{ maxWidth: 1240, display: "grid", gridTemplateColumns: "240px minmax(0,1fr) 300px", gap: 18 }}>
      <div className="col gap-8">{c.welcome_message && <div className="panel panel-body small">{c.welcome_message}</div>}
        <div className="nav-section" style={{ paddingLeft: 0 }}>Documents</div>{c.documents.map((x: any, i: number) => <button key={x.id} className={`nav-item ${i === doc ? "active" : ""}`} style={{ border: 0, textAlign: "left", cursor: "pointer" }} onClick={() => setDoc(i)}>{x.title}</button>)}
        {c.video_url && <a className="btn sm mt-8" href={c.video_url} target="_blank">Watch intro video</a>}</div>
      <div>{d ? <><div className="row between mb-8"><strong>{d.title}</strong>{d.sign_url && <a className="btn primary" href={d.sign_url} style={{ background: brand, borderColor: brand }}><PenLine size={14} /> Review & sign</a>}</div>
        <iframe className="doc-frame" title={d.title} sandbox="" srcDoc={d.html} style={{ height: "78vh" }} onContextMenu={e => !c.allow_download && e.preventDefault()} /></> : <div className="panel panel-body muted">No documents shared yet.</div>}
        <div className="tiny faint mt-8">{c.notice}</div></div>
      <div className="col gap-16">
        <div className="panel"><div className="panel-head"><span className="panel-title">Mutual action plan</span></div>{c.milestones.map((m: any) => <div key={m.id} className="cmdk-item" onClick={async () => { if (m.owner_side !== "buyer") return; await api(`/public/rooms/${slug}/milestones/${m.id}?token=${encodeURIComponent(tok)}`, { body: {} }); load(tok); }} style={{ cursor: m.owner_side === "buyer" ? "pointer" : "default" }}>{m.done ? <CheckCircle2 size={15} color="var(--ok)" /> : <Circle size={15} className="faint" />}<span className="grow small" style={{ textDecoration: m.done ? "line-through" : "none" }}>{m.title}</span><span className="tag">{m.owner_side}</span></div>)}</div>
        <div className="panel"><div className="panel-head"><span className="panel-title">Questions & comments</span></div><div className="panel-body">{c.comments.map((m: any, i: number) => <div key={i} className="mb-8"><div className="tiny"><strong>{m.author}</strong> <span className="faint">{ago(m.created_at)}</span></div><div className="small">{m.body}</div></div>)}
          <textarea className="textarea" placeholder="Ask a question or propose a change…" value={comment} onChange={e => setComment(e.target.value)} /><button className="btn sm primary mt-8" onClick={async () => { if (!comment) return; await api(`/public/rooms/${slug}/comments?token=${encodeURIComponent(tok)}`, { body: { body: comment } }); setComment(""); load(tok); }}>Send</button></div></div>
      </div>
    </div></div>;
}
export default function Page({ params }: { params: Promise<{ slug: string }> }) { const { slug } = use(params); return <Suspense><Room slug={slug} /></Suspense>; }
