"use client";
import { useState } from "react";
import { Wand2 } from "lucide-react";
import { api } from "@/lib/api";
import { useApi, useToast } from "@/components/ui";

const EXAMPLE = { questions: [
  { id: "users", kind: "number", text: "How many users?", min: 1, max: 10000, required: true, adds: [{ sku: "SEAT", per_unit: 1 }] },
  { id: "support", kind: "choice", text: "Support level", options: [{ value: "standard", label: "Standard", adds: [] }, { value: "premium", label: "Premium", adds: [{ sku: "SUPPORT-PREMIUM", quantity: "1" }] }] }] };

/** Guided selling: answers → catalogue lines (tenant rules) → priced by the CPQ engine. */
export function GuidedSelling({ onApply, companyId }: { onApply: (items: any[]) => void; companyId?: string }) {
  const toast = useToast(); const { data: cfg, reload } = useApi<any>("/cpq/guided");
  const [ans, setAns] = useState<Record<string, any>>({}); const [needs, setNeeds] = useState(""); const [rec, setRec] = useState<any>(null); const [busy, setBusy] = useState(false);
  const [edit, setEdit] = useState(false); const [json, setJson] = useState("");
  const run = async (withNeeds: boolean) => { setBusy(true); try { const r: any = await api("/cpq/guided/recommend", { body: { answers: ans, needs: withNeeds ? needs : undefined, company_id: companyId } }); setRec(r); setAns(r.answers || ans); } catch (e: any) { toast(e.message, true); } finally { setBusy(false); } };
  const save = async () => { try { await api("/cpq/guided", { method: "PUT", body: JSON.parse(json) }); toast("Questionnaire saved"); setEdit(false); reload(); } catch (e: any) { toast(e.message, true); } };
  return <div className="panel mb-16" data-testid="guided-selling"><div className="panel-head"><span className="panel-title row gap-4"><Wand2 size={14} /> Guided selling</span><button className="btn xs ghost" onClick={() => { setJson(JSON.stringify(cfg || EXAMPLE, null, 2)); setEdit(!edit); }}>{edit ? "Close editor" : "Edit questionnaire"}</button></div><div className="panel-body">
    {edit ? <><textarea className="textarea mono" rows={12} aria-label="Questionnaire JSON" value={json} onChange={e => setJson(e.target.value)} /><div className="row gap-8 mt-8"><button className="btn sm primary" onClick={save}>Save</button><span className="tiny muted">Each answer adds catalogue SKUs; prices always come from the price book and the engine.</span></div></>
    : !cfg ? <div className="small muted">No questionnaire yet. An administrator can add one with “Edit questionnaire”.</div> : <>
      <div className="grid g2">{cfg.questions.map((q: any) => <label key={q.id} className="field"><span className="label">{q.text}{q.required ? " *" : ""}</span>
        {q.kind === "number" ? <input className="input" type="number" aria-label={q.text} min={q.min} max={q.max} value={ans[q.id] ?? ""} onChange={e => setAns({ ...ans, [q.id]: e.target.value === "" ? undefined : Number(e.target.value) })} />
          : <select className="select" aria-label={q.text} value={ans[q.id] ?? ""} onChange={e => setAns({ ...ans, [q.id]: e.target.value || undefined })}><option value="">—</option>{q.options.map((o: any) => <option key={o.value} value={o.value}>{o.label || o.value}</option>)}</select>}</label>)}</div>
      <div className="row gap-8 mb-8"><input className="input" aria-label="Describe the customer's needs" placeholder="Or describe the customer's needs, e.g. “40 people, premium support”" value={needs} onChange={e => setNeeds(e.target.value)} /><button className="btn sm" disabled={busy || !needs.trim()} onClick={() => run(true)}>Interpret</button><button className="btn sm primary" disabled={busy} onClick={() => run(false)}>Recommend</button></div>
      {rec && <div className="small">
        {rec.interpreted?.accepted && Object.keys(rec.interpreted.accepted).length > 0 && <div className="notice tiny mb-8">Filled from your description: {Object.entries(rec.interpreted.accepted).map(([k, v]) => `${k} = ${v}`).join(", ")}{rec.interpreted.discarded_invalid?.length ? ` · ignored ${rec.interpreted.discarded_invalid.length} invalid value(s)` : ""}. Check before quoting.</div>}
        <ul className="mb-8">{rec.reasons.map((r: string, i: number) => <li key={i}>{r}</li>)}</ul>
        {rec.totals && <div className="row between"><span>Engine total <strong>{rec.totals.total} {rec.totals.currency || ""}</strong> · MRR {rec.totals.mrr}</span><button className="btn sm primary" onClick={() => onApply(rec.items.map((it: any) => ({ sku: it.sku, quantity: it.quantity })))}>Use these lines</button></div>}
      </div>}
    </>}
  </div></div>;
}
