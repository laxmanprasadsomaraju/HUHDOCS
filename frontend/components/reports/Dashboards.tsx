"use client";
// Custom dashboards: each widget is a saved report definition run live by the backend
// (/dashboards/{id}/data). Charts render the returned rows only — no placeholder data.
import { useEffect, useState } from "react";
import { api, money } from "@/lib/api";
import { useApi, useToast } from "@/components/ui";

const MONEY = new Set(["tcv", "mrr", "acv", "discount", "revenue", "value", "amount", "succeeded_amount", "outstanding_amount"]);
const fmt = (m: string, v: any) => v == null ? "—" : MONEY.has(m) ? money(v) : (typeof v === "number" ? v.toLocaleString() : String(v));

function Widget({ w }: { w: any }) {
  if (w.error) return <div className="panel panel-body"><div className="panel-title">{w.title}</div><div className="error-box mt-8">{w.error}</div></div>;
  const m = w.metrics[0]; const g = w.group_by[0]; const rows = w.rows || [];
  const max = Math.max(1, ...rows.map((r: any) => Math.abs(+r[m] || 0)));
  return <div className="panel panel-body" data-testid="dash-widget"><div className="panel-title mb-8">{w.title}</div>
    {w.chart === "kpi" || !g ? <div className="stat-value">{fmt(m, rows[0]?.[m])}</div> :
      w.chart === "table" ? <table className="t"><thead><tr>{w.group_by.map((x: string) => <th key={x}>{x}</th>)}{w.metrics.map((x: string) => <th key={x} className="r">{x}</th>)}</tr></thead><tbody>{rows.slice(0, 12).map((r: any, i: number) => <tr key={i}>{w.group_by.map((x: string) => <td key={x}>{String(r[x] ?? "—")}</td>)}{w.metrics.map((x: string) => <td key={x} className="r num">{fmt(x, r[x])}</td>)}</tr>)}</tbody></table> :
      w.chart === "line" ? <svg viewBox="0 0 300 100" className="spark" role="img" aria-label={`${w.title} trend`}><polyline fill="none" stroke="var(--accent)" strokeWidth="2" points={rows.map((r: any, i: number) => `${rows.length > 1 ? i * 300 / (rows.length - 1) : 150},${96 - (+r[m] || 0) / max * 90}`).join(" ")} /></svg> :
      <div>{rows.slice(0, 10).map((r: any, i: number) => <div key={i} className="hbar"><span className="hbar-l ellipsis">{String(r[g] ?? "—")}</span><div className="bar"><span style={{ width: `${Math.abs(+r[m] || 0) / max * 100}%` }} /></div><span className="hbar-v num">{fmt(m, r[m])}</span></div>)}</div>}
    {rows.length === 0 && <div className="small muted">No data in this range.</div>}
  </div>;
}

export function Dashboards({ schema, current }: { schema: any[]; current: any }) {
  const toast = useToast(); const { data: list, reload } = useApi<any[]>("/dashboards"); const [sel, setSel] = useState<string | null>(null); const [data, setData] = useState<any>(null);
  const [title, setTitle] = useState(""); const [chart, setChart] = useState("bar");
  const load = async (id: string) => { setSel(id); setData(await api(`/dashboards/${id}/data`)); };
  useEffect(() => { if (!sel && list?.length) load(list[0].id); }, [list]);
  const addWidget = async () => {
    if (!sel) return; const d: any = await api(`/dashboards/${sel}`);
    try { await api(`/dashboards/${sel}`, { method: "PUT", body: { widgets: [...d.widgets, { title: title || `${current.metrics.join(", ")} by ${current.group_by[0] || "total"}`, chart, definition: current }] } }); setTitle(""); load(sel); reload(); toast("Widget added"); } catch (e: any) { toast(e.message, true); } };
  return <div>
    <div className="row mb-16 gap-8">
      <select className="select" style={{ width: 240 }} aria-label="Dashboard" value={sel || ""} onChange={e => load(e.target.value)}>{(list || []).map(d => <option key={d.id} value={d.id}>{d.name} ({d.widgets})</option>)}{!list?.length && <option value="">No dashboards yet</option>}</select>
      <button className="btn" onClick={async () => { const n = prompt("Dashboard name"); if (!n) return; const r: any = await api("/dashboards", { body: { name: n, widgets: [] } }); await reload(); load(r.id); }}>New dashboard</button>
      {sel && <><span className="sep" /><input className="input" style={{ width: 220 }} placeholder="Widget title" value={title} onChange={e => setTitle(e.target.value)} aria-label="Widget title" />
        <select className="select" style={{ width: 110 }} value={chart} onChange={e => setChart(e.target.value)} aria-label="Chart type">{["bar", "line", "table", "kpi"].map(c => <option key={c}>{c}</option>)}</select>
        <button className="btn primary" onClick={addWidget}>Add current report</button></>}
    </div>
    {data && <><div className="tiny muted mb-8">Generated {new Date(data.generated_at).toLocaleString()} from live data.</div><div className="grid g2">{data.widgets.map((w: any, i: number) => <Widget key={i} w={w} />)}</div>{data.widgets.length === 0 && <div className="notice">Build a report in the Report builder tab, then add it here as a widget.</div>}</>}
  </div>;
}
