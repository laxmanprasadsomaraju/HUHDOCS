"use client";
// Quick Sign home: the four-step flow up front, your templates, and three ready-made ones.
import { useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { Upload, FileSignature, Users, Send, CheckCircle2, Plus, Archive, RotateCcw } from "lucide-react";
import { api, ago } from "@/lib/api";
import { useApi, PageHead, Loading, ErrorBox, useToast } from "@/components/ui";

export default function QuickSign() {
  const router = useRouter(); const toast = useToast(); const file = useRef<HTMLInputElement>(null);
  const [archived, setArchived] = useState(false); const [busy, setBusy] = useState<string | null>(null);
  const { data, loading, error, reload } = useApi<any>(`/sign-templates${archived ? "?archived=1" : ""}`, [archived]);
  const { data: lib } = useApi<any>("/sign-templates/library");
  const upload = async (f: File) => { setBusy("upload"); try { const fd = new FormData(); fd.append("file", f); const t: any = await api("/sign-templates", { body: fd }); router.push(`/quick-sign/${t.id}`); } catch (e: any) { toast(e.message, true); setBusy(null); } };
  const install = async (slug: string) => { setBusy(slug); try { const t: any = await api(`/sign-templates/library/${slug}`, { body: {} }); router.push(`/quick-sign/${t.id}`); } catch (e: any) { toast(e.message, true); setBusy(null); } };
  const items = data?.items || [];
  return <div className="page">
    <PageHead title="Quick Sign" sub="Upload a PDF, place fields for each party, add emails, send." actions={<>
      <input ref={file} type="file" hidden accept="application/pdf,.pdf" data-testid="qs-upload" onChange={e => e.target.files?.[0] && upload(e.target.files[0])} />
      <button className="btn primary" disabled={!!busy} onClick={() => file.current?.click()}><Upload /> {busy === "upload" ? "Uploading…" : "Upload PDF"}</button></>} />
    <ol className="qs-steps" aria-label="How Quick Sign works">
      {[[Upload, "Upload", "a PDF, or start from a ready template"], [FileSignature, "Place fields", "drag, draw or autodetect, per party"], [Users, "Add recipients", "type emails, or upload a list"], [Send, "Send", "each party signs in turn; everyone gets the signed PDF"]].map(([I, t, d]: any, i) =>
        <li key={t}><span className="qs-step-n">{i + 1}</span><I size={16} /><div><strong>{t}</strong><div className="tiny muted">{d}</div></div></li>)}
    </ol>
    <div className="row between mt-24 mb-8"><h2 className="panel-title" style={{ margin: 0 }}>{archived ? "Archived templates" : "Your templates"}</h2>
      <button className="btn xs ghost" onClick={() => setArchived(!archived)}>{archived ? <><RotateCcw size={12} /> Back to active</> : <><Archive size={12} /> Archived</>}</button></div>
    {loading ? <Loading rows={3} /> : error ? <ErrorBox msg={error} /> : items.length === 0 ? <div className="panel panel-body small muted">{archived ? "Nothing archived." : "No templates yet. Upload a PDF, or start from one of the ready templates below."}</div> :
      <div className="qs-cards" data-testid="qs-templates">{items.map((t: any) => <div key={t.id} className="qs-card" role="link" tabIndex={0} onClick={() => router.push(`/quick-sign/${t.id}`)} onKeyDown={e => e.key === "Enter" && router.push(`/quick-sign/${t.id}`)}>
        <div className="row between"><strong>{t.name}</strong>{archived && <button className="btn xs" onClick={async e => { e.stopPropagation(); await api(`/sign-templates/${t.id}?restore=1`, { method: "DELETE" }); reload(); }}>Restore</button>}</div>
        <div className="tiny muted mt-4">{t.roles.join(" · ")}</div>
        <div className="row gap-12 tiny faint mt-8"><span>{t.fields.length} fields</span><span><Send size={11} /> {t.submissions} sent</span><span><CheckCircle2 size={11} /> {t.completed} completed</span><span className="grow" /><span>{ago(t.updated_at)}</span></div>
      </div>)}</div>}
    {!archived && <>
      <h2 className="panel-title mt-24 mb-8">Ready templates</h2>
      <div className="qs-cards" data-testid="qs-library">{(lib?.items || []).map((t: any) => <div key={t.slug} className="qs-card lib">
        <strong>{t.name}</strong><div className="small muted mt-4">{t.description}</div>
        <div className="tiny faint mt-8">{t.roles.join(" · ")} · {t.fields} fields</div>
        <button className="btn sm mt-12" disabled={!!busy} onClick={() => install(t.slug)} data-testid={`use-${t.slug}`}><Plus size={13} /> {busy === t.slug ? "Adding…" : "Use this template"}</button>
      </div>)}</div>
      <p className="tiny faint mt-8">Ready templates are plain-English starting points written for Wigmore Doc, not legal advice. Have them reviewed for your jurisdiction before relying on them.</p>
    </>}
  </div>;
}
