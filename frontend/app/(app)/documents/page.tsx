"use client";
import { useState, useRef, useEffect } from "react";
import { useRouter } from "next/navigation";
import { FilePlus2, Upload, Trash2, Archive, Tag, RotateCcw, FolderPlus, Search, Download } from "lucide-react";
import { api, ago } from "@/lib/api";
import { useApi, Status, Loading, PageHead, Empty, ErrorBox, useToast, FormModal } from "@/components/ui";

const STATUSES = ["draft", "awaiting_approval", "approved", "sent", "viewed", "partially_signed", "completed", "declined", "expired", "voided"];

export default function Documents() {
  const router = useRouter(); const toast = useToast(); const fileRef = useRef<HTMLInputElement>(null);
  const [view, setView] = useState("active"); const [status, setStatus] = useState(""); const [q, setQ] = useState(""); useEffect(() => { const v = new URLSearchParams(window.location.search).get("q"); if (v) setQ(v); }, []); const [sort, setSort] = useState("updated"); const [folder, setFolder] = useState(""); const [tag, setTag] = useState(""); const [mine, setMine] = useState(false); const [ws, setWs] = useState("");
  const [sel, setSel] = useState<string[]>([]); const [modal, setModal] = useState<string | null>(null);
  const qs = new URLSearchParams({ view, sort, ...(status && { status }), ...(q && { q }), ...(folder && { folder_id: folder }), ...(tag && { tag }), ...(mine && { owner: "me" }), ...(ws && { workspace_id: ws }) }).toString();
  const { data, loading, error, reload } = useApi<any>(`/documents?${qs}`, [qs]);
  const { data: folders, reload: reloadFolders } = useApi<any[]>("/folders"); const { data: workspaces } = useApi<any[]>("/workspaces");
  const bulk = async (action: string, extra: any = {}) => { const r: any = await api("/documents/bulk", { body: { ids: sel, action, ...extra } }); toast(`${r.affected} document(s) updated`); setSel([]); reload(); };
  const upload = async (f: File) => { const fd = new FormData(); fd.append("file", f); try { const r: any = await api("/documents/upload", { body: fd }); toast(r.note || "Uploaded"); router.push(`/documents/${r.id}`); } catch (e: any) { toast(e.message, true); } };
  const items = data?.items || [];
  const downloadSigned = async (ids: string[]) => { try { const r: any = await api("/documents/bulk-download", { body: { document_ids: ids }, raw: true }); const skipped = r.headers.get("x-skipped-documents"); const b = await r.blob(); const a = document.createElement("a"); a.href = URL.createObjectURL(b); a.download = `signed-documents.zip`; a.click(); toast(skipped && skipped !== "0" ? `Downloaded; ${skipped} not-yet-completed document(s) skipped` : "Downloaded"); } catch (e: any) { toast(e.message.includes("400") ? "None of the selected documents are completed yet" : e.message, true); } };
  return <div className="page">
    <PageHead title="Documents" sub={data ? `${data.total} documents` : " "} actions={<>
      <input ref={fileRef} type="file" hidden accept=".pdf,.docx" onChange={e => e.target.files?.[0] && upload(e.target.files[0])} />
      <button className="btn" onClick={() => fileRef.current?.click()}><Upload /> Upload PDF / Word</button>
      {status === "completed" && <button className="btn" onClick={() => downloadSigned([])}><Download /> Download all signed</button>}
      <button className="btn" onClick={() => router.push("/templates")}>From template</button>
      <button className="btn primary" onClick={async () => { const d: any = await api("/documents", { body: { title: "Untitled document" } }); router.push(`/documents/${d.id}`); }}><FilePlus2 /> New</button></>} />
    <div className="toolbar">
      <div className="seg">{[["active", "Active"], ["archived", "Archived"], ["trash", "Recycle bin"]].map(([k, l]) => <button key={k} className={view === k ? "on" : ""} onClick={() => { setView(k); setSel([]); }}>{l}</button>)}</div>
      <div className="row" style={{ position: "relative" }}><Search size={14} style={{ position: "absolute", left: 9, color: "var(--faint)" }} /><input className="input" style={{ width: 240, paddingLeft: 28 }} placeholder="Search title and content" value={q} onChange={e => setQ(e.target.value)} /></div>
      {(workspaces || []).length > 1 && <select className="select" style={{ width: 150 }} value={ws} onChange={e => setWs(e.target.value)} aria-label="Workspace"><option value="">All workspaces</option>{(workspaces || []).map(w => <option key={w.id} value={w.id}>{w.name}</option>)}</select>}
      <select className="select" style={{ width: 150 }} value={folder} onChange={e => setFolder(e.target.value)} aria-label="Folder"><option value="">All folders</option>{(folders || []).map(f => <option key={f.id} value={f.id}>{f.name} ({f.documents})</option>)}</select>
      <input className="input" style={{ width: 120 }} placeholder="Tag" value={tag} onChange={e => setTag(e.target.value.toLowerCase())} />
      <label className="check small"><input type="checkbox" checked={mine} onChange={e => setMine(e.target.checked)} /> Owned by me</label>
      <select className="select" style={{ width: 150, marginLeft: "auto" }} value={sort} onChange={e => setSort(e.target.value)} aria-label="Sort"><option value="updated">Last updated</option><option value="created">Newest</option><option value="title">Title A–Z</option><option value="status">Status</option></select>
      <button className="btn icon" title="New folder" aria-label="New folder" onClick={() => setModal("folder")}><FolderPlus /></button>
    </div>
    <div className="toolbar"><button className={`chip ${status === "" ? "on" : ""}`} onClick={() => setStatus("")}>All</button>{STATUSES.map(s => <button key={s} className={`chip ${status === s ? "on" : ""}`} onClick={() => setStatus(s)}>{s.replace(/_/g, " ")} <span className="n">{data?.status_counts?.[s] || 0}</span></button>)}</div>
    {sel.length > 0 && <div className="toolbar panel" style={{ padding: 8 }}><strong className="small">{sel.length} selected</strong>
      {view === "trash" ? <button className="btn sm" onClick={() => bulk("restore")}><RotateCcw /> Restore</button> : <><button className="btn sm" onClick={() => bulk("archive")}><Archive /> Archive</button><button className="btn sm" onClick={() => setModal("tag")}><Tag /> Tag</button>
        {(workspaces || []).length > 1 && <select className="select" style={{ width: 170, height: 26 }} aria-label="Move to workspace" onChange={e => e.target.value && bulk("workspace", { workspace_id: e.target.value })} defaultValue=""><option value="">Move to workspace…</option>{(workspaces || []).map(w => <option key={w.id} value={w.id}>{w.name}</option>)}</select>}
        <select className="select" style={{ width: 160, height: 26 }} onChange={e => e.target.value && bulk("move", { folder_id: e.target.value })} defaultValue=""><option value="">Move to folder…</option>{(folders || []).map(f => <option key={f.id} value={f.id}>{f.name}</option>)}</select>
        <button className="btn sm" onClick={() => downloadSigned(sel)}><Download /> Download signed PDFs</button>
        <button className="btn sm danger" onClick={() => bulk("trash")}><Trash2 /> Move to recycle bin</button></>}</div>}
    {error ? <ErrorBox msg={error} /> : loading && !data ? <Loading rows={8} /> : items.length === 0 ? <div className="panel"><Empty title={view === "trash" ? "Recycle bin is empty" : "No documents match"} body={view === "trash" ? "Deleted documents stay here for 30 days." : "Try clearing filters, or create a new document."} /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th className="sel"><input type="checkbox" aria-label="Select all" checked={sel.length === items.length} onChange={e => setSel(e.target.checked ? items.map((d: any) => d.id) : [])} /></th><th>Title</th><th>Status</th><th>Signers</th><th>Owner</th><th>Tags</th><th className="r">Updated</th></tr></thead>
        <tbody>{items.map((d: any) => <tr key={d.id} className="click" onClick={() => router.push(`/documents/${d.id}`)}>
          <td className="sel" onClick={e => e.stopPropagation()}><input type="checkbox" aria-label={`Select ${d.title}`} checked={sel.includes(d.id)} onChange={e => setSel(e.target.checked ? [...sel, d.id] : sel.filter(x => x !== d.id))} /></td>
          <td><div style={{ fontWeight: 500 }}>{d.title}</div><div className="tiny faint">{d.kind}{d.expires_at && ` · expires ${new Date(d.expires_at).toLocaleDateString()}`}</div></td>
          <td><Status s={d.status} /></td><td className="num small">{d.signers > 0 ? `${d.signed}/${d.signers}` : "—"}</td><td className="small muted">{d.owner_name}</td>
          <td>{(d.tags || []).map((t: string) => <span key={t} className="tag" style={{ marginRight: 4 }}>{t}</span>)}</td><td className="r small muted">{ago(d.updated_at)}</td></tr>)}</tbody></table></div>}
    {modal === "folder" && <FormModal title="New folder" fields={[{ key: "name", label: "Name", required: true }]} onClose={() => setModal(null)} onSubmit={async v => { await api("/folders", { body: v }); reloadFolders(); toast("Folder created"); }} />}
    {modal === "tag" && <FormModal title="Add tag" fields={[{ key: "tag", label: "Tag", required: true }]} onClose={() => setModal(null)} onSubmit={v => bulk("tag", { tag: v.tag })} />}
  </div>;
}
