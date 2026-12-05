"use client";
import { use, useEffect, useState } from "react";
import { CheckCircle2 } from "lucide-react";
import { api } from "@/lib/api";

export default function PublicForm({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = use(params); const [f, setF] = useState<any>(null); const [v, setV] = useState<any>({}); const [err, setErr] = useState<string | null>(null); const [done, setDone] = useState(false);
  useEffect(() => { api(`/public/forms/${slug}`).then(setF).catch(e => setErr(e.message)); }, [slug]);
  if (done) return <div className="public"><div className="public-wrap" style={{ maxWidth: 520, textAlign: "center", paddingTop: 80 }}><CheckCircle2 size={40} color="var(--ok)" /><h1 className="serif" style={{ fontSize: 26 }}>Thank you</h1><p className="muted">Your response has been received.</p></div></div>;
  if (!f) return <div className="public"><div className="public-wrap">{err && <div className="error-box">{err}</div>}</div></div>;
  const visible = (fl: any) => !fl.show_if || String(v[fl.show_if.field] ?? "") === String(fl.show_if.equals);
  return <div className="public"><div className="public-wrap" style={{ maxWidth: 560, paddingTop: 40 }}>
    <div className="brand-mark mb-16" style={{ background: f.brand_color }}>{f.organization[0]}</div><h1 className="serif" style={{ fontSize: 26 }}>{f.name}</h1><p className="muted mb-16">{f.organization}</p>
    <form className="panel panel-body" onSubmit={async e => { e.preventDefault(); try { await api(`/public/forms/${slug}`, { body: { data: v, _hp: (e.target as any).website?.value } }); setDone(true); } catch (x: any) { setErr(x.message); } }}>
      {err && <div className="error-box mb-16">{err}</div>}
      <input name="website" tabIndex={-1} autoComplete="off" style={{ position: "absolute", left: -9999 }} aria-hidden />
      {f.schema.fields.filter(visible).map((fl: any) => <div key={fl.key} className="field"><label className="label" htmlFor={fl.key}>{fl.label}{fl.required ? " *" : ""}</label>
        {fl.type === "textarea" ? <textarea id={fl.key} className="textarea" value={v[fl.key] || ""} onChange={e => setV({ ...v, [fl.key]: e.target.value })} />
          : fl.type === "select" ? <select id={fl.key} className="select" value={v[fl.key] || ""} onChange={e => setV({ ...v, [fl.key]: e.target.value })}><option value="">Choose…</option>{(fl.options || []).map((o: string) => <option key={o}>{o}</option>)}</select>
          : fl.type === "checkbox" ? <input id={fl.key} type="checkbox" checked={!!v[fl.key]} onChange={e => setV({ ...v, [fl.key]: e.target.checked })} />
          : <input id={fl.key} className="input" type={fl.type === "phone" ? "tel" : fl.type} value={v[fl.key] || ""} onChange={e => setV({ ...v, [fl.key]: e.target.value })} required={fl.required} />}</div>)}
      <button className="btn primary" style={{ background: f.brand_color, borderColor: f.brand_color }}>Submit</button>
      <p className="tiny faint mt-16">Your data is processed by {f.organization} using Wigmore Doc.</p></form></div></div>;
}
