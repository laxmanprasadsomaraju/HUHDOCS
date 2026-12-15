"use client";
import { useState } from "react";
import { Plus, GripVertical, Trash2, Copy, ExternalLink } from "lucide-react";
import { api, ago, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Loading, Empty, Modal, Field, useToast } from "@/components/ui";

const TYPES = ["text", "email", "number", "textarea", "select", "checkbox", "date", "phone"];

export default function Forms() {
  const toast = useToast(); const { data, loading, reload } = useApi<any[]>("/forms"); const [edit, setEdit] = useState<any>(null); const [subs, setSubs] = useState<any>(null);
  return <div className="page">
    <PageHead title="Forms" sub="Public and embeddable forms with conditional logic. Submissions can trigger workflows." actions={<button className="btn primary" onClick={() => setEdit({ name: "New form", schema: { fields: [{ key: "name", label: "Full name", type: "text", required: true }, { key: "email", label: "Email", type: "email", required: true }] } })}><Plus /> New form</button>} />
    {loading ? <Loading /> : (data || []).length === 0 ? <div className="panel"><Empty title="No forms" body="Collect requests, onboarding details or intake data and turn them into documents automatically." /></div> :
      <div className="table-wrap"><table className="t"><thead><tr><th>Form</th><th>Public link</th><th className="r">Submissions</th><th className="r">Created</th><th /></tr></thead>
        <tbody>{(data || []).map(f => <tr key={f.id}><td style={{ fontWeight: 500 }}>{f.name}</td><td className="mono tiny">/f/{f.public_slug}</td><td className="r num">{f.submissions}</td><td className="r small muted">{ago(f.created_at)}</td>
          <td className="r"><div className="row" style={{ justifyContent: "flex-end" }}><a className="btn sm" href={`/f/${f.public_slug}`} target="_blank"><ExternalLink size={13} /></a><button className="btn sm" onClick={() => { navigator.clipboard.writeText(`<iframe src="${location.origin}/f/${f.public_slug}?embed=1" width="100%" height="640" style="border:0"></iframe>`); toast("Embed code copied"); }}><Copy size={13} /> Embed</button>
            <button className="btn sm" onClick={async () => setSubs({ f, rows: await api(`/forms/${f.id}/submissions`) })}>Submissions</button><button className="btn sm" onClick={async () => setEdit(await api(`/forms/${f.id}`))}>Edit</button></div></td></tr>)}</tbody></table></div>}
    {edit && <Designer form={edit} onClose={() => setEdit(null)} onSaved={() => { setEdit(null); reload(); toast("Form saved"); }} />}
    {subs && <Modal title={`Submissions · ${subs.f.name}`} wide onClose={() => setSubs(null)}>{subs.rows.length === 0 ? <div className="muted">No submissions yet.</div> : <table className="t"><thead><tr><th>When</th>{Object.keys(subs.rows[0].data).map(k => <th key={k}>{k}</th>)}</tr></thead><tbody>{subs.rows.map((s: any) => <tr key={s.id}><td className="small muted">{fmtDateTime(s.created_at)}</td>{Object.keys(subs.rows[0].data).map(k => <td key={k} className="small">{String(s.data[k] ?? "")}</td>)}</tr>)}</tbody></table>}</Modal>}
  </div>;
}

function Designer({ form, onClose, onSaved }: { form: any; onClose: () => void; onSaved: () => void }) {
  const [name, setName] = useState(form.name); const [fields, setFields] = useState<any[]>(form.schema.fields); const [drag, setDrag] = useState<number | null>(null); const [err, setErr] = useState<string | null>(null);
  const upd = (i: number, p: any) => setFields(fields.map((f, j) => j === i ? { ...f, ...p } : f));
  const save = async () => { try { if (form.id) await api(`/forms/${form.id}`, { method: "PUT", body: { name, schema: { fields } } }); else await api("/forms", { body: { name, schema: { fields } } }); onSaved(); } catch (e: any) { setErr(e.message); } };
  return <Modal title="Form designer" wide onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" onClick={save}>Save form</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}
    <Field label="Form name"><input className="input" value={name} onChange={e => setName(e.target.value)} /></Field>
    <div className="label">Field types — drag into the form or click to add</div>
    <div className="product-chips mb-8">{TYPES.map(t => <button type="button" key={t} className="chip" draggable data-testid={`form-type-${t}`} onDragStart={e => { setDrag(null); e.dataTransfer.setData("application/x-form-type", t); }}
      onClick={() => setFields([...fields, { key: `${t}_${fields.length + 1}`, label: `New ${t} field`, type: t }])}>+ {t}</button>)}</div>
    <div className="label">Fields — drag to reorder</div>
    {fields.map((f, i) => <div key={i} className="panel panel-body mb-8" style={{ padding: 10, opacity: drag === i ? .5 : 1 }} draggable onDragStart={() => setDrag(i)} onDragOver={e => e.preventDefault()} onDrop={e => { const t = e.dataTransfer.getData("application/x-form-type"); if (t) { const n = [...fields]; n.splice(i, 0, { key: `${t}_${fields.length + 1}`, label: `New ${t} field`, type: t }); setFields(n); return; } if (drag === null) return; const n = [...fields]; const [m] = n.splice(drag, 1); n.splice(i, 0, m); setFields(n); setDrag(null); }}>
      <div className="row"><GripVertical size={14} className="muted" style={{ cursor: "grab" }} /><input className="input" style={{ width: 130 }} value={f.key} onChange={e => upd(i, { key: e.target.value.toLowerCase().replace(/[^a-z0-9_]/g, "_") })} aria-label="Key" /><input className="input grow" value={f.label} onChange={e => upd(i, { label: e.target.value })} aria-label="Label" />
        <select className="select" style={{ width: 110 }} value={f.type} onChange={e => upd(i, { type: e.target.value })}>{TYPES.map(t => <option key={t}>{t}</option>)}</select>
        <label className="check small"><input type="checkbox" checked={!!f.required} onChange={e => upd(i, { required: e.target.checked })} /> Req.</label><button className="btn ghost icon sm" onClick={() => setFields(fields.filter((_, j) => j !== i))} aria-label="Remove field"><Trash2 size={13} /></button></div>
      {f.type === "select" && <input className="input mt-8" placeholder="Options, comma separated" value={(f.options || []).join(", ")} onChange={e => upd(i, { options: e.target.value.split(",").map((s: string) => s.trim()).filter(Boolean) })} />}
      <div className="row mt-8 small muted">Show only if <select className="select" style={{ width: 130, height: 26 }} value={f.show_if?.field || ""} onChange={e => upd(i, { show_if: e.target.value ? { field: e.target.value, equals: f.show_if?.equals || "" } : undefined })}><option value="">(always)</option>{fields.filter((_, j) => j !== i).map(o => <option key={o.key} value={o.key}>{o.key}</option>)}</select>
        {f.show_if && <>equals <input className="input" style={{ width: 120, height: 26 }} value={f.show_if.equals} onChange={e => upd(i, { show_if: { ...f.show_if, equals: e.target.value } })} /></>}</div>
    </div>)}
    <div className="drop-zone small muted" onDragOver={e => e.preventDefault()} onDrop={e => { const t = e.dataTransfer.getData("application/x-form-type"); if (t) setFields([...fields, { key: `${t}_${fields.length + 1}`, label: `New ${t} field`, type: t }]); }}>Drop a field type here to add it at the end</div>
    <button className="btn sm" onClick={() => setFields([...fields, { key: `field_${fields.length + 1}`, label: "New field", type: "text" }])}><Plus size={13} /> Add field</button>
  </Modal>;
}
