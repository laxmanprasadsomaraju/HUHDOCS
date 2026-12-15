"use client";
import { useEffect, useState } from "react";
import { Trash2, Plus, AlertTriangle, Info } from "lucide-react";
import { api, money } from "@/lib/api";
import { useApi, Field } from "./ui";

export type QuoteReq = { company_id?: string; contact_id?: string; term_months: number; annual_uplift_pct: string; tax_mode: string; quote_discount: any; items: any[] };

/** Live quote builder: every change is priced by POST /quotes/calculate (server engine). */
export function QuoteBuilder({ value, onChange, readOnly }: { value: QuoteReq; onChange: (v: QuoteReq) => void; readOnly?: boolean }) {
  const { data: products } = useApi<any[]>("/products"); const [dragLine, setDragLine] = useState<number | null>(null); const { data: companies } = useApi<any>("/companies?limit=500");
  const { data: contacts } = useApi<any>(value.company_id ? `/contacts?limit=500` : null, [value.company_id]);
  const [calc, setCalc] = useState<any>(null); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { const t = setTimeout(async () => { if (!value.items.length) { setCalc(null); return; } try { setErr(null); setCalc(await api("/quotes/calculate", { body: value })); } catch (e: any) { setErr(e.message); setCalc(null); } }, 250); return () => clearTimeout(t); }, [JSON.stringify(value)]);
  const set = (k: keyof QuoteReq, v: any) => onChange({ ...value, [k]: v });
  const setItem = (i: number, patch: any) => set("items", value.items.map((x, j) => j === i ? { ...x, ...patch } : x));
  const t = calc?.totals; const cur = t?.currency || "EUR";
  return <div className="split">
    <div className="col gap-16">
      <div className="panel panel-body"><div className="grid g4">
        <Field label="Customer"><select className="select" disabled={readOnly} value={value.company_id || ""} onChange={e => set("company_id", e.target.value || undefined)}><option value="">—</option>{(companies?.items || []).map((c: any) => <option key={c.id} value={c.id}>{c.name}</option>)}</select></Field>
        <Field label="Contact"><select className="select" disabled={readOnly} value={value.contact_id || ""} onChange={e => set("contact_id", e.target.value || undefined)}><option value="">—</option>{(contacts?.items || []).filter((c: any) => !value.company_id || c.company_id === value.company_id).map((c: any) => <option key={c.id} value={c.id}>{c.first_name} {c.last_name}</option>)}</select></Field>
        <Field label="Term (months)"><input className="input num" type="number" min={1} disabled={readOnly} value={value.term_months} onChange={e => set("term_months", +e.target.value || 1)} /></Field>
        <Field label="Annual uplift %"><input className="input num" disabled={readOnly} value={value.annual_uplift_pct} onChange={e => set("annual_uplift_pct", e.target.value)} /></Field>
      </div><div className="row gap-16">
        <Field label="Prices"><div className="seg"><button disabled={readOnly} className={value.tax_mode === "exclusive" ? "on" : ""} onClick={() => set("tax_mode", "exclusive")}>Tax exclusive</button><button disabled={readOnly} className={value.tax_mode === "inclusive" ? "on" : ""} onClick={() => set("tax_mode", "inclusive")}>Tax inclusive</button></div></Field>
        <Field label="Quote discount"><div className="row"><input className="input num" style={{ width: 90 }} placeholder="%" disabled={readOnly} value={value.quote_discount?.percent || ""} onChange={e => set("quote_discount", { ...value.quote_discount, percent: e.target.value || undefined })} /><input className="input num" style={{ width: 110 }} placeholder="€ fixed" disabled={readOnly} value={value.quote_discount?.fixed || ""} onChange={e => set("quote_discount", { ...value.quote_discount, fixed: e.target.value || undefined })} /></div></Field>
      </div></div>
      {!readOnly && (products || []).some(x => x.active) && <div className="product-chips" aria-label="Products — drag onto the quote or click to add">{(products || []).filter(x => x.active).slice(0, 24).map(x =>
        <button type="button" key={x.sku} className="chip" draggable data-testid={`product-chip-${x.sku}`} onDragStart={e => { e.dataTransfer.setData("application/x-wigmore-product", x.sku); e.dataTransfer.effectAllowed = "copy"; }} onClick={() => set("items", [...value.items, { sku: x.sku, quantity: "1" }])}>+ {x.name}</button>)}</div>}
      <div className="table-wrap"><table className="t"><thead><tr><th>Product</th><th style={{ width: 90 }}>Qty</th><th style={{ width: 90 }}>Disc. %</th><th style={{ width: 70 }}>Optional</th><th className="r">Unit</th><th className="r">Net</th><th className="r">Tax</th><th /></tr></thead>
        <tbody onDragOver={e => { if (!readOnly) e.preventDefault(); }} onDrop={e => { if (readOnly) return; const sku = e.dataTransfer.getData("application/x-wigmore-product"); if (sku) { e.preventDefault(); set("items", [...value.items, { sku, quantity: "1" }]); } }}>{value.items.map((it, i) => { const line = t?.lines?.find((l: any) => l.sku === it.sku); const p = (products || []).find(x => x.sku === it.sku); return <tr key={i} data-testid={`quote-line-${i}`} draggable={!readOnly} className={dragLine === i ? "dragging" : ""}
            onDragStart={e => { setDragLine(i); e.dataTransfer.setData("application/x-wigmore-line", String(i)); e.dataTransfer.effectAllowed = "move"; }} onDragEnd={() => setDragLine(null)}
            onDragOver={e => { if (!readOnly && e.dataTransfer.types.includes("application/x-wigmore-line")) e.preventDefault(); }}
            onDrop={e => { const from = Number(e.dataTransfer.getData("application/x-wigmore-line")); if (Number.isNaN(from) || e.dataTransfer.getData("application/x-wigmore-line") === "") return; e.preventDefault(); e.stopPropagation(); const items = [...value.items]; const [m] = items.splice(from, 1); items.splice(i, 0, m); set("items", items); setDragLine(null); }}>
          <td>{!readOnly && <span className="drag-grip" title="Drag to reorder" aria-hidden>⋮⋮</span>}<select className="select" disabled={readOnly} value={it.sku} onChange={e => setItem(i, { sku: e.target.value })}>{(products || []).filter(x => x.active).map(x => <option key={x.sku} value={x.sku}>{x.name} ({x.sku})</option>)}</select>{p && <div className="tiny faint mt-8">{p.charge_type.replace("_", "-")}{p.charge_type === "usage" ? " · quantity = estimated usage" : ""}</div>}</td>
          <td><input className="input num" disabled={readOnly} value={it.quantity} onChange={e => setItem(i, p?.charge_type === "usage" ? { quantity: e.target.value, usage_estimate: e.target.value } : { quantity: e.target.value })} /></td>
          <td><input className="input num" disabled={readOnly} value={it.discount?.percent || ""} onChange={e => setItem(i, { discount: e.target.value ? { percent: e.target.value } : {} })} /></td>
          <td><input type="checkbox" disabled={readOnly} checked={!!it.optional} onChange={e => setItem(i, { optional: e.target.checked, selected: true })} aria-label="Optional" /></td>
          <td className="r num small">{line ? money(line.effective_unit_price, cur) : "—"}</td><td className="r num">{line ? money(line.net_ex_tax, cur) : "—"}</td><td className="r num muted small">{line ? money(line.tax, cur) : "—"}</td>
          <td>{!readOnly && <button className="btn ghost icon sm" aria-label="Remove line" onClick={() => set("items", value.items.filter((_, j) => j !== i))}><Trash2 size={13} /></button>}</td></tr>; })}
          {value.items.length === 0 && <tr><td colSpan={8} className="muted small" style={{ padding: 20, textAlign: "center" }}>Add a product to start pricing.</td></tr>}</tbody></table>
        {!readOnly && <div style={{ padding: 8, borderTop: "1px solid var(--line)" }}><button className="btn sm" disabled={!products?.length} onClick={() => set("items", [...value.items, { sku: products![0].sku, quantity: "1" }])}><Plus size={13} /> Add line</button></div>}</div>
      {err && <div className="error-box row"><AlertTriangle size={14} /> {err}</div>}
    </div>
    <div className="col gap-16" style={{ position: "sticky", top: 70 }}>
      <div className="panel"><div className="panel-head"><span className="panel-title">Totals</span><span className="tiny faint">{t?.engine_version}</span></div><div className="panel-body">
        {!t ? <div className="small muted">Totals appear as you add products.</div> : <>
          {[["Subtotal", t.subtotal], ["Discounts", "-" + t.discount_total], ["Net", t.net_total], ["Tax", t.tax_total]].map(([l, v]) => <div key={l} className="row between small mb-8"><span className="muted">{l}</span><span className="num">{money(v, cur)}</span></div>)}
          <div className="row between" style={{ fontWeight: 600, fontSize: 16, borderTop: "1px solid var(--line)", paddingTop: 8 }}><span>Total due per period</span><span className="num">{money(t.total, cur)}</span></div>
          <div className="divider" /><div className="grid g2 small">
            {[["MRR", t.mrr], ["ARR", t.arr], ["TCV", t.tcv], ["ACV", t.acv], ["One-time", t.one_time_revenue], ["Gross profit", t.gross_profit]].map(([l, v]) => <div key={l}><div className="tiny muted">{l}</div><div className="num" style={{ fontWeight: 600 }}>{money(v, cur)}</div></div>)}
            <div><div className="tiny muted">Gross margin</div><div className="num" style={{ fontWeight: 600 }}>{t.gross_margin_pct}%</div></div><div><div className="tiny muted">Effective discount</div><div className="num" style={{ fontWeight: 600 }}>{t.effective_discount_pct}%</div></div></div>
          {t.estimated_usage_mrr !== "0.00" && <div className="tiny muted mt-8 row"><Info size={12} /> Est. usage {money(t.estimated_usage_mrr, cur)}/mo (excluded from TCV)</div>}
        </>}</div></div>
      {t?.requires_approval && <div className="notice"><strong>Approval required</strong><ul style={{ margin: "6px 0 0", paddingLeft: 18 }}>{t.approval_reasons.map((r: string) => <li key={r}>{r}</li>)}</ul></div>}
      {t?.payment_schedule?.length > 0 && <div className="panel"><div className="panel-head"><span className="panel-title">Payment schedule</span></div><table className="t"><tbody>{t.payment_schedule.map((s: any) => <tr key={s.label}><td className="small">{s.label}<div className="tiny faint">month {s.due_month}</div></td><td className="r num small">{money(s.amount, cur)}</td></tr>)}</tbody></table></div>}
    </div>
  </div>;
}
