"use client";
import { AskPanel } from "@/components/ai/AskPanel";
import { use, useCallback, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { GitPullRequestArrow } from "lucide-react";
import { Sparkles, Send, Download, Copy, History, MessageSquare, Users, Settings2, Braces, ShieldCheck, CheckCircle2, AlertTriangle, GripVertical, Lock, Eye, Ban, Bell, Stamp, ListTree, FileDown, FileUp, ZoomIn, ZoomOut } from "lucide-react";
import { api, ago, fmtDateTime } from "@/lib/api";
import { useApi, Status, useToast, Modal, Field, ErrorBox } from "@/components/ui";
import { DocEditor, BLOCKS, EditorHandle, Outline, Collab, listChanges } from "@/components/Editor";
import { useCollab } from "@/lib/collab";
import { exportDocx, importDocx } from "@/lib/docx";
import { uploadImage } from "@/components/editor/nodes";
import dynamic from "next/dynamic";
const PdfFieldEditor = dynamic(() => import("@/components/pdf/PdfFieldEditor").then(m => m.PdfFieldEditor), { ssr: false });

export const pendingAnchor: { current: { text: string; from: number; to: number } | null } = { current: null };

export default function DocumentPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const router = useRouter(); const toast = useToast();
  const { data: doc, error, reload, setData } = useApi<any>(`/documents/${id}`); const [pdfSide, setPdfSide] = useState(false);
  const [tab, setTab] = useState("vars"); const [saving, setSaving] = useState<"idle" | "saving" | "saved" | "conflict">("idle");
  const [modal, setModal] = useState<string | null>(null); const [recovery, setRecovery] = useState<any>(null);
  const [outline, setOutline] = useState<Outline>([]); const [stats, setStats] = useState({ words: 0, characters: 0 }); const [zoom, setZoom] = useState(1);
  const ed = useRef<EditorHandle>(null);
  const { data: me } = useApi<any>("/auth/me"); const [suggesting, setSuggesting] = useState(false);
  const user = me?.user ? { id: me.user.id, name: me.user.name } : undefined;
  const live = useCollab(doc?.kind === "pdf" ? undefined : doc?.id, !!doc?.editable); const rev = useRef<number>(0); const pending = useRef<any>(null); const timer = useRef<any>(null); const title = useRef<string>("");
  useEffect(() => { if (doc) { rev.current = doc.revision; title.current = doc.title;
    const local = localStorage.getItem(`wd-draft-${id}`); if (local) { const l = JSON.parse(local); if (l.revision === doc.revision && JSON.stringify(l.content) !== JSON.stringify(doc.content) && doc.editable) setRecovery(l); else localStorage.removeItem(`wd-draft-${id}`); } } }, [doc?.id]);
  const flush = useCallback(async () => { if (!pending.current) return; const body = { ...pending.current, base_revision: rev.current, checkpoint: false }; pending.current = null; setSaving("saving");
    try { const r: any = await api(`/documents/${id}`, { method: "PUT", body }); rev.current = r.revision; localStorage.removeItem(`wd-draft-${id}`); setSaving("saved"); }
    catch (e: any) { if (e.status === 409) { setSaving("conflict"); toast(e.message, true); } else { setSaving("idle"); toast("Autosave failed — your changes are kept locally.", true); } } }, [id]);
  const queue = (patch: any) => { if (!doc?.editable && !("title" in patch && doc?.status === "draft")) return; pending.current = { ...(pending.current || {}), ...patch }; if (patch.content) localStorage.setItem(`wd-draft-${id}`, JSON.stringify({ revision: rev.current, content: patch.content, at: Date.now() })); setSaving("saving"); clearTimeout(timer.current); timer.current = setTimeout(flush, 1100); };
  const checkpoint = async () => { try { await flush(); const c = ed.current?.editor?.getJSON();
    const put = () => api(`/documents/${id}`, { method: "PUT", body: { content: c, base_revision: rev.current, checkpoint: true } });
    // live collaboration saves through the collab server, so our revision can be behind: refresh once and retry
    let r: any; try { r = await put(); } catch (e: any) { if (e.status !== 409) throw e; rev.current = (await api(`/documents/${id}`)).revision; r = await put(); }
    rev.current = r.revision; toast(`Version ${r.revision} saved`); } catch (e: any) { toast(`Could not save a version: ${e.message}`, true); } };
  useEffect(() => { const f = (e: any) => { pendingAnchor.current = e.detail; setTab("chat"); }; window.addEventListener("wigmore:comment", f); return () => window.removeEventListener("wigmore:comment", f); }, []);
  useEffect(() => { const k = (e: KeyboardEvent) => { if ((e.metaKey || e.ctrlKey) && e.key === "s") { e.preventDefault(); checkpoint(); } }; window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k); });
  useEffect(() => { const b = (e: BeforeUnloadEvent) => { if (pending.current) { flush(); e.preventDefault(); } }; window.addEventListener("beforeunload", b); return () => window.removeEventListener("beforeunload", b); }, [flush]);
  if (error) return <div className="page"><ErrorBox msg={error} /></div>;
  if (!doc) return <div className="page"><div className="skeleton" style={{ width: 300, height: 22 }} /></div>;
  const editable = doc.editable; const page = doc.page_settings || {};
  const act = async (fn: () => Promise<any>, msg: string) => { try { await flush(); await fn(); toast(msg); reload(); } catch (e: any) { toast(e.message, true); } };
  return <div>
    <div className="row" style={{ padding: "10px 18px", borderBottom: "1px solid var(--line)", background: "var(--surface)", gap: 10 }}>
      <input className="input" style={{ maxWidth: 420, fontWeight: 600, fontSize: 15, border: "1px solid transparent", background: "transparent" }} defaultValue={doc.title} disabled={!editable && doc.status !== "draft"} aria-label="Document title"
        onChange={e => { title.current = e.target.value; queue({ title: e.target.value }); }} />
      <Status s={doc.status} />{!editable && <span className="badge plain b-brass"><Lock size={11} /> Locked — {doc.status === "draft" ? "read only" : "frozen for signing"}</span>}
      {live.collab && <div className="presence" aria-label="People editing">{live.peers.map(p => <span key={p.clientId} className="av" style={{ background: p.color }} title={p.name}>{p.name.slice(0, 1).toUpperCase()}</span>)}</div>}
      {live.collab && <span className="small faint" data-testid="collab-status">{!live.write ? "Read only — locked for editing" : live.status === "connected" ? (live.unsynced || live.dirty || saving === "saving" ? `Saving… · Live · ${live.peers.length} online` : `All changes saved · Live · ${live.peers.length} online`) : live.status === "locked" ? "Locked — no longer editable" : live.status === "connecting" ? "Connecting…" : "Offline — changes kept locally"}</span>}
      {!live.collab && <span className="small faint">{saving === "saving" ? "Saving…" : saving === "saved" ? "All changes saved" : saving === "conflict" ? "Conflict — reload" : `Revision ${doc.revision}`}</span>}
      <div className="row" style={{ marginLeft: "auto" }}>
        {doc.status === "draft" && <button className="btn sm" onClick={() => act(() => api(`/documents/${id}/request-approval`, { body: {} }), "Approval requested")}><Stamp /> Request approval</button>}
        {doc.status === "awaiting_approval" && <><button className="btn sm" onClick={() => act(() => api(`/documents/${id}/approval-decision`, { body: { decision: "rejected" } }), "Sent back to draft")}>Reject</button><button className="btn sm primary" onClick={() => act(() => api(`/documents/${id}/approval-decision`, { body: { decision: "approved" } }), "Approved")}>Approve</button></>}
        {["sent", "viewed", "partially_signed"].includes(doc.status) && <><button className="btn sm" onClick={() => act(() => api(`/documents/${id}/remind`, { body: {} }), "Reminders sent")}><Bell /> Remind</button><button className="btn sm danger" onClick={() => act(() => api(`/documents/${id}/transition`, { body: { to: "voided" } }), "Document voided")}><Ban /> Void</button></>}
        {doc.status === "completed" && <button className="btn sm" onClick={() => setModal("verify")}><ShieldCheck /> Verify integrity</button>}
        {doc.kind === "pdf" && <button className={`btn sm ${pdfSide ? "on" : ""}`} aria-pressed={pdfSide} onClick={() => setPdfSide(v => !v)} data-testid="toggle-signing-settings"><Users /> Signers, comments & history</button>}
        <button className="btn sm" onClick={async () => { const d: any = await api(`/documents/${id}/duplicate`, { body: {} }); router.push(`/documents/${d.id}`); }}><Copy /> Duplicate</button>
        <a className="btn sm" href={`/api/v1/documents/${id}/export.pdf`} onClick={() => flush()}><Download /> PDF</a>
        {doc.kind !== "pdf" && <button className="btn sm" title="Download as Word" onClick={async () => { await flush(); const b = await exportDocx(doc.title, ed.current?.editor?.getJSON() || doc.content, doc.page_settings || {}, doc.variables || {}); const a = document.createElement("a"); a.href = URL.createObjectURL(b); a.download = `${doc.title}.docx`; a.click(); }}><FileDown /> DOCX</button>}
        {doc.kind !== "pdf" && editable && <label className="btn sm" title="Import a Word document into this draft"><FileUp /> Import<input type="file" hidden accept=".docx,application/vnd.openxmlformats-officedocument.wordprocessingml.document" onChange={async e => { const f = e.target.files?.[0]; if (!f) return; try { const r = await importDocx(f, uploadImage); ed.current?.editor?.chain().focus().insertContent(r.html).run();
              const ps = doc.page_settings || {}; if ((r.header && !ps.header_text) || (r.footer && !ps.footer_text)) { const np = { ...ps, ...(r.header && !ps.header_text ? { header_text: r.header } : {}), ...(r.footer && !ps.footer_text ? { footer_text: r.footer } : {}) }; setData({ ...doc, page_settings: np }); queue({ page_settings: np }); }
              for (const c of r.comments) await api(`/documents/${id}/comments`, { body: { body: `Word comment from ${c.author}: ${c.text}`, anchor_text: c.anchor || undefined } }).catch(() => {});
              toast([`Imported`, r.trackedChanges ? `${r.trackedChanges} tracked change(s) kept as suggestions` : "", r.comments.length ? `${r.comments.length} comment(s)` : "", r.header || r.footer ? "header/footer" : "", r.messages.length ? `${r.messages.length} note(s)` : ""].filter(Boolean).join(" · ")); } catch (er: any) { toast(er.message, true); } e.target.value = ""; }} /></label>}
        {doc.kind !== "pdf" && <button className="btn sm" onClick={() => window.open(`/api/v1/documents/${id}/export.html`, "_blank")}><Eye /> Print preview</button>}
        {(doc.status === "draft" || doc.status === "approved") && <button className="btn sm primary" onClick={async () => { await flush(); await (window as any).__wdFlushFields?.(); setModal("send"); }}><Send /> Send for signature</button>}
      </div>
    </div>
    {recovery && <div className="notice row" style={{ borderRadius: 0 }}><AlertTriangle size={14} /> Unsaved changes from {ago(new Date(recovery.at).toISOString())} were recovered from this browser.
      <button className="btn sm" onClick={() => { ed.current?.editor?.commands.setContent(recovery.content); queue({ content: recovery.content }); setRecovery(null); }}>Restore</button><button className="btn sm ghost" onClick={() => { localStorage.removeItem(`wd-draft-${id}`); setRecovery(null); }}>Discard</button></div>}
    {doc.kind === "pdf" ? <div className={`pdf-layout ${pdfSide ? "with-side" : ""}`}>
      <PdfFieldEditor docId={id} editable={["draft", "approved", "awaiting_approval"].includes(doc.status)} recipients={doc.recipients || []}
        onAddParty={async (name, email) => { const cur = recipientRows(doc);
          const em = (email || `${name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "party"}-${Math.random().toString(36).slice(2, 8)}@role.invalid`).toLowerCase();
          if (cur.some((r: any) => r.email.toLowerCase() === em)) throw new Error("That email is already a party on this document");
          await api(`/documents/${id}/recipients`, { body: { signing_mode: doc.signing_mode, recipients: [...cur, { name, email: em, role: "signer", signing_order: cur.length + 1, auth_method: "email_link" }] } });
          const fresh: any = await api(`/documents/${id}`); setData(fresh); return fresh.recipients.find((r: any) => r.email === em)?.id; }}
        onRenameParty={async (rid, name) => { const cur = recipientRows(doc).map((r: any) => r.id === rid ? { ...r, name } : r); await api(`/documents/${id}/recipients`, { body: { signing_mode: doc.signing_mode, recipients: cur } }); setData(await api(`/documents/${id}`)); }} />
      {pdfSide && <aside className="editor-side pdf-side-tabs">
        <div className="seg mb-16" style={{ width: "100%" }}>{[["people", "Signers"], ["chat", "Comments"], ["hist", "History"]].map(([k, l]) => <button key={k} className={tab === k || (k === "people" && !["chat", "hist"].includes(tab)) ? "on" : ""} style={{ flex: 1 }} onClick={() => setTab(k)}>{l}</button>)}</div>
        {!["chat", "hist"].includes(tab) && <RecipientsPanel key={(doc.recipients || []).map((r: any) => r.id + r.status).join()} doc={doc} reload={reload} />}
        {tab === "chat" && <CommentsPanel id={id} />}
        {tab === "hist" && <HistoryPanel id={id} editable={false} onRestore={() => reload()} />}
      </aside>}
    </div> :
    <div className="editor-layout">
      <aside className="editor-rail">
        <div className="nav-section" style={{ paddingTop: 0 }}>Blocks</div>
        {Array.from(new Set(BLOCKS.map(b => b.group))).map(g => <div key={g}><div className="rail-group">{g}</div>{BLOCKS.filter(b => b.group === g).map(b => <div key={b.key} className="block-tile" draggable={editable} onDragStart={e => e.dataTransfer.setData("application/x-wigmore-block", b.key)} onClick={() => editable && ed.current?.insert(b.content)} onKeyDown={e => { if (e.key === "Enter" && editable) ed.current?.insert(b.content); }} role="button" tabIndex={0} aria-label={`Insert ${b.label}`}><GripVertical />{b.label}</div>)}</div>)}
        <LibraryBlocks editable={editable} onInsert={c => ed.current?.insert(c)} />
      </aside>
      <main className="editor-canvas">
        {live.ready ? <DocEditor key={live.collab ? "collab" : "rest"} ref={ed} content={doc.content} editable={editable && (!live.collab || live.write)} page={page} zoom={zoom} onOutline={setOutline} onStats={setStats} collab={live.collab} user={user} suggesting={suggesting} onSuggestingChange={setSuggesting}
          onChange={c => { if (!live.collab) queue({ content: c }); }} /> : <div className="sheet skeleton-sheet" />}
        <div className="statusbar" role="status"><span>{stats.words.toLocaleString()} words · {stats.characters.toLocaleString()} characters</span><span className="row gap-4"><button className="btn xs ghost" aria-label="Zoom out" onClick={() => setZoom(z => Math.max(.5, +(z - .1).toFixed(2)))}><ZoomOut size={13} /></button><span data-testid="zoom">{Math.round(zoom * 100)}%</span><button className="btn xs ghost" aria-label="Zoom in" onClick={() => setZoom(z => Math.min(2, +(z + .1).toFixed(2)))}><ZoomIn size={13} /></button></span></div>
      </main>
      <aside className="editor-side">
        <div className="seg mb-16" style={{ width: "100%" }}>{[["outline", <ListTree key="o" size={14} />, "Outline"], ["vars", <Braces key="v" size={14} />, "Fields"], ["people", <Users key="p" size={14} />, "Signers"], ["page", <Settings2 key="s" size={14} />, "Page"], ["chat", <MessageSquare key="c" size={14} />, "Comments"], ["changes", <GitPullRequestArrow key="g" size={14} />, "Changes"], ["ask", <Sparkles key="a" size={14} />, "Ask AI"], ["hist", <History key="h" size={14} />, "History"]].map(([k, icon, l]) =>
          <button key={k as string} className={tab === k ? "on" : ""} style={{ flex: 1, padding: 0 }} title={l as string} aria-label={l as string} onClick={() => setTab(k as string)}>{icon}</button>)}</div>
        {tab === "outline" && <div><div className="panel-title mb-8">Outline</div>{outline.length === 0 && <div className="small faint">Add headings to build the outline.</div>}
          {outline.map((o, i) => <button key={i} className="outline-item" style={{ paddingLeft: (o.level - 1) * 12 + 6 }} onClick={() => { const e = ed.current?.editor; if (!e) return; e.chain().focus().setTextSelection(o.pos + 1).scrollIntoView().run(); }}>{o.text || "Untitled heading"}</button>)}</div>}
        {tab === "vars" && <VariablesPanel doc={doc} editable={editable} onSave={v => { setData({ ...doc, variables: v }); queue({ variables: v }); }} />}
        {tab === "people" && <RecipientsPanel doc={doc} reload={reload} />}
        {tab === "page" && <PagePanel doc={doc} editable={editable} onChange={p => { setData({ ...doc, page_settings: p }); queue({ page_settings: p }); }} onMeta={m => queue(m)} />}
        {tab === "chat" && <CommentsPanel id={id} ed={ed} />}
        {tab === "changes" && <ChangesPanel id={id} ed={ed} editable={editable} />}
        {tab === "ask" && <AskPanel documentId={id} />}
        {tab === "hist" && <HistoryPanel id={id} editable={editable} onRestore={() => { reload(); }} />}
      </aside>
    </div>}
    {modal === "send" && <SendModal doc={doc} onClose={() => setModal(null)} onSent={() => { setModal(null); reload(); }} />}
    {modal === "verify" && <VerifyModal id={id} onClose={() => setModal(null)} />}
  </div>;
}

function LibraryBlocks({ editable, onInsert }: { editable: boolean; onInsert: (c: any) => void }) {
  const { data } = useApi<any[]>("/content-blocks");
  if (!data || data.length === 0) return null;
  return <><div className="nav-section">Content library</div>{data.map(b => <div key={b.id} className="block-tile" draggable={editable} onDragStart={e => e.dataTransfer.setData("application/x-wigmore-content", JSON.stringify(b.content.content))} onClick={() => editable && onInsert(b.content.content)} role="button" tabIndex={0}>{b.approved ? <CheckCircle2 color="var(--ok)" /> : <AlertTriangle />}<span className="ellipsis">{b.name}</span></div>)}</>;
}

function VariablesPanel({ doc, editable, onSave }: { doc: any; editable: boolean; onSave: (v: any) => void }) {
  const [v, setV] = useState<any>(doc.variables || {}); const keys = Array.from(new Set([...(doc.detected_variables || []), ...Object.keys(v)]));
  return <div><div className="panel-title mb-8">Merge fields</div><p className="small muted" style={{ marginTop: 0 }}>Values replace {"{{field}}"} placeholders in the preview, PDF and signing view.</p>
    {keys.length === 0 && <div className="small faint">No merge fields in this document. Type {"{{client.company}}"} or insert a merge field block.</div>}
    {keys.map(k => <Field key={k} label={k}><input className="input" disabled={!editable} value={v[k] ?? ""} onChange={e => setV({ ...v, [k]: e.target.value })} onBlur={() => onSave(v)} /></Field>)}
    {editable && <button className="btn sm" onClick={() => { const k = prompt("Field name (e.g. project.goal)"); if (k) { const n = { ...v, [k]: "" }; setV(n); onSave(n); } }}>Add field</button>}</div>;
}

function RecipientsPanel({ doc, reload }: { doc: any; reload: () => void }) {
  const toast = useToast(); const locked = !["draft", "approved", "awaiting_approval"].includes(doc.status);
  const [rows, setRows] = useState<any[]>(doc.recipients?.length ? doc.recipients : [{ name: "", email: "", role: "signer", signing_order: 1, auth_method: "email_link" }]);
  const [mode, setMode] = useState(doc.signing_mode); const [reassign, setReassign] = useState<any>(null); const [roles, setRoles] = useState(false);
  const { data: caps } = useApi<any>("/signing/capabilities");
  const save = async () => { try { await api(`/documents/${doc.id}/recipients`, { body: { signing_mode: mode, recipients: rows.map((r, i) => ({ ...r, signing_order: mode === "parallel" ? 1 : (r.signing_order || i + 1) })) } }); toast("Recipients saved"); reload(); } catch (e: any) { toast(e.message, true); } };
  return <div><div className="row between mb-8"><span className="panel-title">Recipients</span>{!locked && <div className="seg"><button className={mode === "sequential" ? "on" : ""} onClick={() => setMode("sequential")}>In order</button><button className={mode === "parallel" ? "on" : ""} onClick={() => setMode("parallel")}>Any order</button></div>}</div>
    {rows.map((r, i) => <div key={i} className="panel panel-body mb-8" style={{ padding: 10 }}>
      {locked ? <><div className="row between"><div><div style={{ fontWeight: 500 }}>{r.signing_order}. {r.name}</div><div className="tiny muted">{r.email} · {r.auth_method.replace(/_/g, " ")}</div>{r.decline_reason && <div className="tiny" style={{ color: "var(--bad)" }}>“{r.decline_reason}”</div>}</div><Status s={r.status} /></div>
        {["sent", "viewed", "partially_signed"].includes(doc.status) && ["pending", "sent", "viewed"].includes(r.status) && ["signer", "approver"].includes(r.role) && <div className="row mt-8 gap-8">
          <button className="btn sm" data-testid={`in-person-${i}`} onClick={async () => { try { const v: any = await api(`/documents/${doc.id}/recipients/${r.id}/in-person`, { body: {} }); if (confirm(`Hand this device to ${r.name}. The signing session opens now and expires in 30 minutes.`)) window.open(v.url, "_blank"); } catch (e: any) { toast(e.message, true); } }}>Sign in person</button>
          <button className="btn sm ghost" onClick={() => setReassign(r)}>Reassign</button></div>}</> : <>
        <input className="input mb-8" placeholder="Full name" value={r.name} onChange={e => setRows(rows.map((x, j) => j === i ? { ...x, name: e.target.value } : x))} />
        <input className="input mb-8" placeholder="email@company.com" value={r.email} onChange={e => setRows(rows.map((x, j) => j === i ? { ...x, email: e.target.value } : x))} />
        <div className="row"><select className="select" value={r.role} onChange={e => setRows(rows.map((x, j) => j === i ? { ...x, role: e.target.value } : x))}><option value="signer">Signer</option><option value="approver">Approver</option><option value="viewer">Viewer</option><option value="cc">CC</option></select>
          <select className="select" aria-label="Authentication" value={r.auth_method} onChange={e => setRows(rows.map((x, j) => j === i ? { ...x, auth_method: e.target.value } : x))}><option value="email_link">Email link</option><option value="email_otp">Email code (OTP)</option><option value="sms_otp" disabled={caps && !caps.auth_methods?.sms_otp}>SMS code{caps && !caps.auth_methods?.sms_otp ? " (not configured)" : ""}</option><option value="access_code">Access code</option><option value="id_verification" disabled={caps && !caps.auth_methods?.id_verification}>ID document check{caps && !caps.auth_methods?.id_verification ? " (not configured)" : ""}</option></select></div>
        {r.auth_method === "access_code" && <input className="input mt-8" placeholder="Access code to share separately" value={r.access_code || ""} onChange={e => setRows(rows.map((x, j) => j === i ? { ...x, access_code: e.target.value } : x))} />}
        {r.auth_method === "sms_otp" && <input className="input mt-8" aria-label="Mobile number" placeholder="Mobile in international format, e.g. +353871234567" value={r.phone || ""} onChange={e => setRows(rows.map((x, j) => j === i ? { ...x, phone: e.target.value.replace(/[\s()-]/g, "") } : x))} />}
        <button className="btn sm ghost danger mt-8" onClick={() => setRows(rows.filter((_, j) => j !== i))}>Remove</button></>}
    </div>)}
    {!locked && <div className="row"><button className="btn sm" onClick={() => setRows([...rows, { name: "", email: "", role: "signer", signing_order: rows.length + 1, auth_method: "email_link" }])}>Add recipient</button>{doc.template_id && <button className="btn sm ghost" onClick={() => setRoles(true)}>Fill template roles</button>}<button className="btn sm primary" onClick={save}>Save</button></div>}
    {reassign && <ReassignModal doc={doc} r={reassign} onClose={() => setReassign(null)} onDone={() => { setReassign(null); reload(); }} />}
    {roles && <TemplateRolesModal doc={doc} onClose={() => setRoles(false)} onApply={(rs, m) => { setRows(rs); if (m) setMode(m); setRoles(false); toast("Roles filled — review and save"); }} />}
  </div>;
}

function ReassignModal({ doc, r, onClose, onDone }: { doc: any; r: any; onClose: () => void; onDone: () => void }) {
  const toast = useToast(); const [name, setName] = useState(""); const [email, setEmail] = useState(""); const [reason, setReason] = useState("");
  return <Modal title={`Reassign ${r.name}`} onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!name || !email} onClick={async () => { try { await api(`/documents/${doc.id}/recipients/${r.id}/reassign`, { body: { name, email, reason } }); toast(`Reassigned to ${name}`); onDone(); } catch (e: any) { toast(e.message, true); } }}>Reassign</button></>}>
    <div className="small muted mb-16">{r.name}'s link stops working immediately. The new signer gets the same fields; an access code or ID check is replaced by an email code, because it can't carry over to another person. The change is recorded in the audit trail.</div>
    <Field label="New signer name"><input className="input" value={name} onChange={e => setName(e.target.value)} /></Field>
    <Field label="New signer email"><input className="input" type="email" value={email} onChange={e => setEmail(e.target.value)} /></Field>
    <Field label="Reason (shown to both people)"><input className="input" value={reason} onChange={e => setReason(e.target.value)} /></Field>
  </Modal>;
}

function TemplateRolesModal({ doc, onClose, onApply }: { doc: any; onClose: () => void; onApply: (rows: any[], mode?: string) => void }) {
  const { data } = useApi<any>(`/templates/${doc.template_id}/settings`); const [people, setPeople] = useState<Record<string, any>>({}); const [err, setErr] = useState<string | null>(null);
  const roles = (data?.roles || []) as any[];
  return <Modal title="Fill template roles" onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!roles.length} onClick={async () => { try { const v: any = await api(`/documents/${doc.id}/apply-template-roles`, { body: { assignments: Object.fromEntries(Object.entries(people).filter(([, p]: any) => p.email)) } }); onApply(v.recipients, v.signing_mode); } catch (e: any) { setErr(e.message); } }}>Apply</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}
    {!roles.length && <div className="muted small">This template defines no roles. Add them in Templates → Settings.</div>}
    {roles.map(r => <div key={r.role} className="panel panel-body mb-8" style={{ padding: 10 }}><div className="row between mb-8"><strong>{r.role}</strong><span className="tiny muted">{r.kind || "signer"} · {(r.auth_method || "email link").replace(/_/g, " ")}{r.required === false ? " · optional" : ""}</span></div>
      <div className="row"><input className="input" aria-label={`${r.role} name`} placeholder="Name" value={people[r.role]?.name || ""} onChange={e => setPeople({ ...people, [r.role]: { ...people[r.role], name: e.target.value } })} /><input className="input" aria-label={`${r.role} email`} placeholder="Email" value={people[r.role]?.email || ""} onChange={e => setPeople({ ...people, [r.role]: { ...people[r.role], email: e.target.value } })} /></div></div>)}
  </Modal>;
}

const THEMES = [
  { id: "classic", name: "Classic", accent: "#1f3a2e", settings: { background: "#ffffff", font_family: "Georgia, serif", margin_mm: 25, watermark_text: "" } },
  { id: "modern", name: "Modern", accent: "#2563eb", settings: { background: "#ffffff", font_family: "", margin_mm: 20, watermark_text: "" } },
  { id: "warm", name: "Warm paper", accent: "#9a3412", settings: { background: "#fbf7f0", font_family: "Georgia, serif", margin_mm: 22, watermark_text: "" } },
  { id: "compact", name: "Compact", accent: "#0f766e", settings: { background: "#ffffff", font_family: "Arial, sans-serif", margin_mm: 14, watermark_text: "" } },
  { id: "executive", name: "Executive", accent: "#111827", settings: { background: "#f8fafc", font_family: "'Times New Roman', serif", margin_mm: 28, watermark_text: "" } },
  { id: "draft", name: "Draft", accent: "#b91c1c", settings: { background: "#ffffff", font_family: "", margin_mm: 20, watermark_text: "DRAFT" } },
];

function PagePanel({ doc, editable, onChange, onMeta }: { doc: any; editable: boolean; onChange: (p: any) => void; onMeta: (m: any) => void }) {
  const p = doc.page_settings || {}; const set = (k: string, v: any) => onChange({ ...p, [k]: v });
  return <div><div className="panel-title mb-8">Theme</div>
    <div className="theme-gallery mb-16" data-testid="theme-gallery">{THEMES.map(t => <button key={t.id} type="button" disabled={!editable} className={`theme-swatch${p.theme === t.id ? " on" : ""}`} onClick={() => onChange({ ...p, ...t.settings, theme: t.id })} title={t.name} aria-label={`Theme ${t.name}`}>
      <span className="theme-page" style={{ background: t.settings.background, fontFamily: t.settings.font_family }}><span className="theme-h" style={{ color: t.accent }}>Aa</span><span className="theme-l" /><span className="theme-l short" /></span><span className="tiny">{t.name}</span></button>)}</div>
    <div className="panel-title mb-8">Page setup</div>
    <Field label="Size"><select className="select" disabled={!editable} value={p.size || "A4"} onChange={e => set("size", e.target.value)}><option>A4</option><option>Letter</option><option value="custom">Custom</option></select></Field>
    {p.size === "custom" && <div className="row"><Field label="Width (mm)"><input className="input" type="number" value={p.width_mm || 210} onChange={e => set("width_mm", +e.target.value)} /></Field><Field label="Height (mm)"><input className="input" type="number" value={p.height_mm || 297} onChange={e => set("height_mm", +e.target.value)} /></Field></div>}
    <Field label="Orientation"><select className="select" disabled={!editable} value={p.orientation || "portrait"} onChange={e => set("orientation", e.target.value)}><option value="portrait">Portrait</option><option value="landscape">Landscape</option></select></Field>
    <Field label="Margins (mm)"><input className="input" type="number" disabled={!editable} value={p.margin_mm ?? 20} onChange={e => set("margin_mm", +e.target.value)} /></Field>
    <Field label="Background"><input type="color" disabled={!editable} value={p.background || "#ffffff"} onChange={e => set("background", e.target.value)} /></Field>
    <Field label="Body font"><select className="select" disabled={!editable} value={p.font_family || ""} onChange={e => set("font_family", e.target.value)}><option value="">Brand default (Inter)</option><option value="Georgia, serif">Georgia</option><option value="'Times New Roman', serif">Times</option><option value="Helvetica, Arial, sans-serif">Helvetica</option></select></Field>
    <Field label="Header" hint="Shown on every page except a cover page."><input className="input" disabled={!editable} value={p.header_text || ""} onChange={e => set("header_text", e.target.value)} placeholder="e.g. Acme Ltd · Confidential" /></Field>
    <Field label="Footer" hint="Use {page} and {pages} for numbering."><input className="input" disabled={!editable} value={p.footer_text || ""} onChange={e => set("footer_text", e.target.value)} placeholder="Page {page} of {pages}" /></Field>
    <label className="small row gap-4 mb-8"><input type="checkbox" disabled={!editable} checked={p.page_numbers !== false} onChange={e => set("page_numbers", e.target.checked)} /> Page numbers</label>
    <Field label="Watermark"><input className="input" disabled={!editable} value={p.watermark_text || ""} onChange={e => set("watermark_text", e.target.value)} placeholder="e.g. DRAFT" /></Field>
    <div className="divider" /><div className="panel-title mb-8">Signing</div>
    <Field label="Signature level" hint="SES by default. QES requires a configured Qualified Trust Service Provider."><select className="select" disabled={!editable} defaultValue={doc.signature_level} onChange={e => onMeta({ signature_level: e.target.value })}><option value="SES">Simple electronic signature (SES)</option><option value="AES">Advanced-grade controls (AES)</option><option value="QES">Qualified (QES) — needs QTSP</option></select></Field>
    <Field label="Expires"><input className="input" type="date" disabled={!editable} defaultValue={doc.expires_at?.slice(0, 10)} onChange={e => onMeta({ expires_at: new Date(e.target.value).toISOString() })} /></Field>
    <Field label="Tags" hint="Comma separated"><input className="input" defaultValue={(doc.tags || []).join(", ")} onBlur={e => onMeta({ tags: e.target.value.split(",").map(s => s.trim()).filter(Boolean) })} /></Field>
  </div>;
}

function CommentsPanel({ id, ed }: { id: string; ed?: React.RefObject<EditorHandle | null> }) {
  const { data, reload } = useApi<any[]>(`/documents/${id}/comments`); const [body, setBody] = useState(""); const [reply, setReply] = useState<string | null>(null);
  const [anchor, setAnchor] = useState(pendingAnchor.current); useEffect(() => { pendingAnchor.current = null; }, []);
  const post = async () => {
    if (!body.trim()) return; const e = ed?.current?.editor; let anchorId: string | undefined;
    if (anchor && e && !reply) { anchorId = (globalThis.crypto?.randomUUID?.() ?? String(Date.now())).slice(0, 12); e.chain().setTextSelection({ from: anchor.from, to: anchor.to }).addCommentAnchor(anchorId).run(); }
    await api(`/documents/${id}/comments`, { body: { body, parent_id: reply, anchor: anchorId, anchor_text: anchor && !reply ? anchor.text.slice(0, 300) : undefined } }); setBody(""); setReply(null); setAnchor(null); reload();
  };
  const jump = (aid: string) => { const el = document.querySelector(`[data-comment-id="${aid}"]`); el?.scrollIntoView({ behavior: "smooth", block: "center" }); el?.classList.add("flash"); setTimeout(() => el?.classList.remove("flash"), 1200); };
  const roots = (data || []).filter(c => !c.parent_id);
  return <div data-testid="comments-panel"><div className="panel-title mb-8">Comments</div>
    {roots.length === 0 && <div className="small faint mb-8">Select text and choose Comment to discuss a passage. Mention a teammate with @email.</div>}
    {roots.map(c => <div key={c.id} className={`panel panel-body mb-8 comment ${c.anchor ? "anchored" : ""}`} style={{ padding: 10, opacity: c.resolved ? .55 : 1 }} data-testid="comment">
      {c.anchor_text && <button className="quote" onClick={() => jump(c.anchor)} title="Show in document">“{c.anchor_text}”</button>}
      <div className="row between"><strong className="small">{c.author_label}</strong><span className="tiny faint">{ago(c.created_at)}</span></div><div className="small" style={{ whiteSpace: "pre-wrap" }}>{c.body}</div>
      {(data || []).filter(r => r.parent_id === c.id).map(r => <div key={r.id} style={{ borderLeft: "2px solid var(--line)", paddingLeft: 8, marginTop: 6 }}><strong className="tiny">{r.author_label}</strong><div className="small">{r.body}</div></div>)}
      <div className="row mt-8"><button className="btn sm ghost" onClick={() => setReply(c.id)}>Reply</button><button className="btn sm ghost" onClick={async () => { await api(`/documents/${id}/comments/${c.id}/resolve`, { body: {} }); if (!c.resolved && c.anchor) ed?.current?.editor?.commands.removeCommentAnchor(c.anchor); reload(); }}>{c.resolved ? "Reopen" : "Resolve"}</button></div></div>)}
    {reply && <div className="tiny muted mb-8">Replying… <button className="btn sm ghost" onClick={() => setReply(null)}>cancel</button></div>}
    {anchor && !reply && <div className="quote mb-8" data-testid="comment-anchor">On “{anchor.text.slice(0, 120)}” <button className="btn xs ghost" onClick={() => setAnchor(null)}>×</button></div>}
    <textarea className="textarea" aria-label="Comment" placeholder="Write a comment… use @name@company.com to mention" value={body} onChange={e => setBody(e.target.value)} /><button className="btn sm primary mt-8" onClick={post}>Comment</button></div>;
}

function Negotiation({ id }: { id: string }) {
  const { data } = useApi<any>(`/documents/${id}/negotiation`);
  const ev = (data?.events || []) as any[];
  return <><div className="panel-title mt-16 mb-8">Negotiation history</div>
    {ev.length === 0 && <div className="small faint">Accepted and rejected suggestions, redlines and signatures appear here.</div>}
    <div className="timeline" data-testid="negotiation">{ev.slice(-40).reverse().map(e => <div key={e.id} className="tl-item small"><div style={{ fontWeight: 500 }}>{e.action.replace("negotiation.", "suggestion ").replace(/[._]/g, " ")}{e.details?.text ? ` — “${e.details.text}”` : ""}</div><div className="tiny muted">{(e.actor.split("<")[1]?.replace(">", "") || e.actor)}{e.details?.author ? ` · proposed by ${e.details.author}` : ""} · {fmtDateTime(e.created_at)}</div></div>)}</div></>;
}

function ChangesPanel({ id, ed, editable }: { id: string; ed: React.RefObject<EditorHandle | null>; editable: boolean }) {
  const [, force] = useState(0); const toast = useToast();
  useEffect(() => { const e = ed.current?.editor; if (!e) return; const f = () => force(x => x + 1); e.on("update", f); return () => { e.off("update", f); }; }, [ed.current?.editor]);
  const e = ed.current?.editor; const changes = e ? listChanges(e.state.doc) : [];
  const log = (action: string, c: any) => api(`/documents/${id}/negotiation`, { body: { action, change_id: c?.id, change_type: c?.type, author: c?.author, text: c?.text?.slice(0, 500) } }).catch(() => {});
  const act = (fn: () => void, action: string, c?: any) => { fn(); log(action, c); toast(action === "accepted" || action === "accepted_all" ? "Accepted" : "Rejected"); };
  return <div data-testid="changes-panel"><div className="row between mb-8"><div className="panel-title">Suggested changes</div><span className="badge plain">{changes.length}</span></div>
    {changes.length === 0 && <div className="small faint">No pending suggestions. Switch the toolbar to Suggesting to propose edits others can accept or reject.</div>}
    {changes.length > 0 && editable && <div className="row gap-4 mb-8"><button className="btn sm" onClick={() => act(() => e.commands.acceptAll(), "accepted_all")}>Accept all</button><button className="btn sm ghost" onClick={() => act(() => e.commands.rejectAll(), "rejected_all")}>Reject all</button></div>}
    {changes.map(c => <div key={c.id} className={`change ${c.type}`} data-testid="change">
      <div className="row between"><strong className="small">{c.author}</strong><span className="tiny faint">{c.at ? ago(c.at) : ""}</span></div>
      <div className="small"><span className="tiny muted">{c.type === "insertion" ? "Added" : "Deleted"}</span> <span className={c.type === "insertion" ? "tc-ins" : "tc-del"}>{c.text}</span></div>
      {editable && <div className="row gap-4 mt-4"><button className="btn xs" aria-label={`Accept change by ${c.author}`} onClick={() => act(() => e.commands.acceptChange(c.id), "accepted", c)}>Accept</button><button className="btn xs ghost" aria-label={`Reject change by ${c.author}`} onClick={() => act(() => e.commands.rejectChange(c.id), "rejected", c)}>Reject</button>
        <button className="btn xs ghost" onClick={() => { e.chain().focus().setTextSelection(c.from).scrollIntoView().run(); }}>Show</button></div>}
    </div>)}
  </div>;
}

function HistoryPanel({ id, editable, onRestore }: { id: string; editable: boolean; onRestore: () => void }) {
  const { data: versions } = useApi<any[]>(`/documents/${id}/versions`); const { data: acts } = useApi<any[]>(`/documents/${id}/activity`); const [diff, setDiff] = useState<any>(null); const toast = useToast();
  return <div><div className="panel-title mb-8">Versions</div>
    {(versions || []).map(v => <div key={v.revision} className="row between small" style={{ padding: "5px 0", borderBottom: "1px solid var(--line)" }}><div><strong>v{v.revision}</strong> {v.immutable && <Lock size={11} />} <span className="muted">{v.author}</span><div className="tiny faint">{fmtDateTime(v.created_at)}</div></div>
      <div className="row gap-4"><button className="btn sm ghost" onClick={async () => setDiff(await api(`/documents/${id}/compare?from=${v.revision}`))}>Compare</button>{editable && <button className="btn sm ghost" onClick={async () => { await api(`/documents/${id}/versions/${v.revision}/restore`, { body: {} }); toast(`Restored v${v.revision}`); onRestore(); }}>Restore</button>}</div></div>)}
    <div className="panel-title mt-16 mb-8">Activity</div>
    <div className="timeline">{(acts || []).slice(0, 30).map(a => <div key={a.id} className="tl-item small"><div style={{ fontWeight: 500 }}>{a.action.replace(/[._]/g, " ")}</div><div className="tiny muted">{a.actor.split("<")[1]?.replace(">", "") || a.actor} · {fmtDateTime(a.created_at)}</div><div className="tiny faint mono">#{a.hash.slice(0, 10)}</div></div>)}</div>
    <Negotiation id={id} />
    {diff && <Modal title={`Redline: v${diff.from} → v${diff.to}`} wide onClose={() => setDiff(null)}>
      <div className="row between mb-8"><div className="small muted">{diff.stats.blocks_changed} changed · {diff.stats.blocks_added} added · {diff.stats.blocks_removed} removed</div><a className="btn sm" href={`/api/v1/documents/${id}/redline.pdf?from=${diff.from}`}>Redline PDF</a></div>
      <div className="redline" data-testid="redline">{(diff.doc.content || []).map((b: any, i: number) => <p key={i}>{(b.content || []).map((t: any, k: number) => { const m = t.marks?.[0]?.type; return m === "insertion" ? <ins key={k} className="tc-ins">{t.text}</ins> : m === "deletion" ? <del key={k} className="tc-del">{t.text}</del> : <span key={k}>{t.text ?? ""}</span>; })}</p>)}</div>
    </Modal>}
  </div>;
}

function SendModal({ doc, onClose, onSent }: { doc: any; onClose: () => void; onSent: () => void }) {
  const [msg, setMsg] = useState(`Hi,\n\nPlease review and sign “${doc.title}”.\n\nThank you.`); const [days, setDays] = useState(30); const [res, setRes] = useState<any>(null); const [err, setErr] = useState<string | null>(null);
  const [rows, setRows] = useState<any[]>(() => recipientRows(doc).map((r: any) => ({ ...r, email: r.email.endsWith("@role.invalid") ? "" : r.email })));
  const [ordered, setOrdered] = useState(doc.signing_mode !== "parallel"); const [showMsg, setShowMsg] = useState(false); const [busy, setBusy] = useState(false);
  const okEmail = (e: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(e.trim());
  const ready = rows.length > 0 && rows.every(r => r.name.trim() && okEmail(r.email));
  const send = async () => {
    setBusy(true); setErr(null);
    try {
      const mode = ordered ? "sequential" : "parallel";
      await api(`/documents/${doc.id}/recipients`, { body: { signing_mode: mode, recipients: rows.map((r, i) => ({ ...r, email: r.email.trim().toLowerCase(), name: r.name.trim(), signing_order: ordered ? i + 1 : 1 })) } });
      setRes(await api(`/documents/${doc.id}/send`, { body: { message: msg, expires_in_days: days } }));
    } catch (e: any) { setErr(e.message); } finally { setBusy(false); }
  };
  const copy = async (url: string, b: HTMLButtonElement) => { try { await navigator.clipboard.writeText(url); } catch { const t = document.createElement("textarea"); t.value = url; document.body.appendChild(t); t.select(); document.execCommand("copy"); t.remove(); } b.textContent = "Copied"; setTimeout(() => { b.textContent = "Copy link"; }, 1500); };
  return <Modal title={res ? "Sent for signature" : "Send for signature"} onClose={res ? onSent : onClose} footer={res ? <button className="btn primary" onClick={onSent}>Done</button> : <><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!ready || busy} onClick={send} data-testid="send-now"><Send size={14} /> {busy ? "Sending…" : "Send"}</button></>}>
    {res ? <div><div className="row mb-8" style={{ color: "var(--ok)" }}><CheckCircle2 size={16} /> <strong>Sent. Revision {res.frozen_revision} is frozen for signing.</strong></div>
      <div className="small muted mb-16">Each party got an email with their own link. You can also copy a link and share it yourself.</div>
      {res.links.map((l: any) => <div key={l.email} className="send-link mb-8"><div className="grow"><strong className="small">{l.email}</strong><div className="mono tiny ellipsis"><a href={l.url} target="_blank" rel="noreferrer" style={{ color: "var(--accent)" }}>{l.url}</a></div></div>
        <button className="btn sm" data-testid="copy-link" onClick={e => copy(l.url, e.currentTarget)}>Copy link</button>
        <a className="btn sm ghost" href={l.url} target="_blank" rel="noreferrer">Sign now</a></div>)}
      <details className="mt-8"><summary className="tiny faint">Document SHA-256</summary><div className="mono tiny" style={{ wordBreak: "break-all" }}>{res.document_hash}</div></details></div> : <>
      {err && <div className="error-box mb-16">{err}</div>}
      {rows.length === 0 ? <div className="notice mb-16">{doc.kind === "pdf" ? "Place at least one field first — parties are created as you place fields." : "Add recipients in the Signers tab first."}</div> :
        <div className="send-grid mb-8">{rows.map((r, i) => <div key={r.id || i} className="field">
          <label className="label" htmlFor={`em-${i}`}>{ordered && rows.length > 1 ? `${i + 1}. ` : ""}{r.name}{r.role !== "signer" ? ` (${r.role})` : ""}</label>
          <input id={`em-${i}`} className="input" type="email" placeholder="Email" value={r.email} autoFocus={i === 0 && !r.email} aria-invalid={!!r.email && !okEmail(r.email)}
            onChange={e => setRows(rows.map((x, j) => j === i ? { ...x, email: e.target.value } : x))} />
          {r.email.trim() !== "" && !okEmail(r.email) && <div className="tiny" style={{ color: "var(--bad)" }}>Enter a valid email</div>}</div>)}</div>}
      {rows.length > 1 && <label className="check small mb-8"><input type="checkbox" checked={ordered} onChange={e => setOrdered(e.target.checked)} /> Keep signing order (each party gets their link after the previous one signs)</label>}
      <div className="row between mb-8"><span className="small muted">{doc.signature_level}</span><button className="btn xs ghost" style={{ textDecoration: "underline" }} onClick={() => setShowMsg(v => !v)}>{showMsg ? "Hide message" : "Edit message"}</button></div>
      {showMsg && <><Field label="Message"><textarea className="textarea" rows={5} value={msg} onChange={e => setMsg(e.target.value)} /></Field>
        <Field label="Link expires after (days)"><input className="input" type="number" min={1} max={365} value={days} onChange={e => setDays(+e.target.value)} /></Field></>}</>}
  </Modal>;
}

function VerifyModal({ id, onClose }: { id: string; onClose: () => void }) {
  const { data } = useApi<any>(`/documents/${id}/verify`); const { data: cert } = useApi<any>(`/documents/${id}/certificate`);
  return <Modal title="Integrity & evidence" wide onClose={onClose}>{!data ? "Checking…" : <>
    <div className="row mb-16" style={{ color: data.valid ? "var(--ok)" : "var(--bad)" }}>{data.valid ? <CheckCircle2 /> : <AlertTriangle />}<strong>{data.valid ? "All integrity checks passed" : "Integrity check failed"}</strong></div>
    {data.checks.map((c: any, i: number) => <div key={i} className="row small mb-8">{c.ok ? <CheckCircle2 size={14} color="var(--ok)" /> : <AlertTriangle size={14} color="var(--bad)" />}{c.check}{c.events && <span className="faint">({c.events} events)</span>}</div>)}
    <div className="row mb-8"><a className="btn sm" href={`/api/v1/documents/${id}/audit.csv`}><Download size={13} /> Audit trail (CSV)</a></div>
    {cert && <><div className="divider" /><div className="small muted">Signed revision {cert.document.frozen_revision} · SHA-256</div><div className="mono tiny mb-16" style={{ wordBreak: "break-all" }}>{cert.document.document_hash}</div>
      <table className="t"><thead><tr><th>Signer</th><th>Auth</th><th>Method</th><th>Signed</th></tr></thead><tbody>{cert.recipients.map((r: any) => <tr key={r.email}><td>{r.name}<div className="tiny muted">{r.email}</div></td><td className="small">{r.auth_method}</td><td className="small">{r.signature_method || "—"}</td><td className="small">{fmtDateTime(r.signed_at)}</td></tr>)}</tbody></table></>}
  </>}</Modal>;
}

/** Recipients in the shape POST /documents/{id}/recipients accepts; ids keep placed fields when an email changes. */
function recipientRows(doc: any) {
  return (doc.recipients || []).map((r: any) => ({ id: r.id, name: r.name, email: r.email, role: r.role, signing_order: r.signing_order, auth_method: r.auth_method, ...(r.phone ? { phone: r.phone } : {}), ...(r.contact_id ? { contact_id: r.contact_id } : {}) }));
}
