"use client";
import { useState } from "react";
import { api, money, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Loading, Unavailable, useToast } from "@/components/ui";
import { useMe } from "@/components/Shell";

export default function Admin() {
  const me = useMe(); const [tab, setTab] = useState("audit");
  return <div className="page"><PageHead title="Administration" sub="Organisation audit log, and — for platform administrators — tenants, revenue and cost." />
    <div className="toolbar"><div className="seg"><button className={tab === "audit" ? "on" : ""} onClick={() => setTab("audit")}>Audit log</button><button className={tab === "platform" ? "on" : ""} onClick={() => setTab("platform")}>Platform</button></div></div>
    {tab === "audit" ? <Audit /> : me?.user?.is_platform_admin ? <Platform /> : <Unavailable title="Platform administration" reason="Only Huhbyte AI platform administrators can view tenant revenue, infrastructure and AI cost data." />}
  </div>;
}

function Audit() {
  const [action, setAction] = useState(""); const { data, error, loading } = useApi<any[]>(`/settings/audit-log${action ? `?action=${action}` : ""}`, [action]);
  if (error) return <Unavailable title="Audit log" reason={error} />;
  return <><div className="toolbar"><input className="input" style={{ width: 260 }} placeholder="Filter by action, e.g. document. or auth." value={action} onChange={e => setAction(e.target.value)} /></div>
    {loading ? <Loading /> : <div className="table-wrap"><table className="t"><thead><tr><th>Time</th><th>Action</th><th>Actor</th><th>IP</th><th>Details</th><th>Hash</th></tr></thead><tbody>{(data || []).map(e => <tr key={e.id}><td className="small muted">{fmtDateTime(e.created_at)}</td><td className="mono small">{e.action}</td><td className="small">{e.actor.split("<")[1]?.replace(">", "") || e.actor}</td><td className="small muted">{e.ip || "—"}</td><td className="tiny muted ellipsis" style={{ maxWidth: 300 }}>{JSON.stringify(e.details)}</td><td className="mono tiny faint">{e.hash.slice(0, 12)}</td></tr>)}</tbody></table></div>}</>;
}

function Platform() {
  const toast = useToast(); const { data: o } = useApi<any>("/platform/overview"); const { data: t, reload } = useApi<any[]>("/platform/tenants");
  if (!o) return <Loading />;
  return <><div className="grid g4 mb-16">{[["Tenants", o.tenants], ["Users", o.users], ["Subscription MRR", money(o.mrr_eur)], ["AI cost (month)", money(o.ai_cost_this_month)], ["Documents (month)", o.documents_this_month], ["Suspended", o.suspended], ["Queued jobs", o.queued_jobs], ["Failed jobs", o.failed_jobs]].map(([l, v]) => <div key={l as string} className="panel stat"><div className="stat-label">{l}</div><div className="stat-value" style={{ fontSize: 19 }}>{v as any}</div></div>)}</div>
    <div className="panel mb-16"><div className="panel-head"><span className="panel-title">Infrastructure consumption (this month)</span></div><table className="t"><tbody>{Object.entries(o.infrastructure_this_month || {}).map(([k, v]: any) => <tr key={k}><td className="mono small">{k}</td><td className="r num">{Number(v.quantity).toLocaleString()}</td><td className="r num">{money(v.cost_eur)}</td></tr>)}</tbody></table></div>
    <div className="table-wrap"><table className="t"><thead><tr><th>Tenant</th><th>Plan</th><th>Region</th><th className="r">Users</th><th className="r">Docs</th><th className="r">Storage</th><th className="r">Revenue</th><th className="r">Cost</th><th className="r">AI cost</th><th /></tr></thead>
      <tbody>{(t || []).map(x => <tr key={x.id} style={{ opacity: x.suspended ? .5 : 1 }}><td style={{ fontWeight: 500 }}>{x.name}</td><td><span className="tag">{x.plan_id}</span></td><td className="small">{x.data_region}</td><td className="r num">{x.users}</td><td className="r num">{x.documents}</td><td className="r num small">{(x.storage_bytes / 1048576).toFixed(1)} MB</td><td className="r num">{money(x.revenue_eur)}</td><td className="r num">{money(x.cost_eur_this_month)}</td><td className="r num">{money(x.ai_cost_eur)}</td>
        <td className="r"><button className="btn sm" onClick={async () => { await api(`/platform/tenants/${x.id}/suspend`, { body: { suspended: !x.suspended } }); toast(x.suspended ? "Reactivated" : "Suspended"); reload(); }}>{x.suspended ? "Reactivate" : "Suspend"}</button></td></tr>)}</tbody></table></div>
    <Economics /><Health /></>;
}

function Economics() {
  const { data: e } = useApi<any>("/platform/economics"); const [rules, setRules] = useState(false);
  if (!e) return null;
  return <div className="panel mt-16" data-testid="economics"><div className="panel-head"><span className="panel-title">Unit economics · {e.period}</span><button className="btn sm ghost" onClick={() => setRules(!rules)}>Calculation rules</button></div>
    <div className="panel-body"><div className="grid g4 mb-16">{[["MRR", money(e.mrr_eur)], ["ARR", money(e.arr_eur)], ["Measured cost", money(e.costs.measured_eur)], ["Allocated fixed cost", money(e.costs.allocated_fixed_eur)], ["Gross profit", money(e.gross_profit_eur)], ["Gross margin", e.gross_margin_pct != null ? e.gross_margin_pct + "%" : "—"]].map(([l, v]) => <div key={l as string}><div className="stat-label">{l}</div><div style={{ fontWeight: 600 }}>{v as any}</div></div>)}</div>
      {rules && <table className="t mb-16"><tbody>{Object.entries(e.rules).map(([k, v]: any) => <tr key={k}><td className="small" style={{ fontWeight: 600, width: 120 }}>{k}</td><td className="small">{v}</td></tr>)}</tbody></table>}
      <table className="t"><thead><tr><th>Tenant</th><th className="r">Revenue</th><th className="r">Measured infra</th><th className="r">Measured AI</th><th className="r">Allocated</th><th className="r">Gross profit</th><th className="r">Margin</th><th className="r">AI tokens</th><th className="r">Emails</th></tr></thead>
        <tbody>{e.tenants.map((x: any) => <tr key={x.id}><td>{x.name}</td><td className="r num">{money(x.revenue_eur)}</td><td className="r num">{money(x.measured_infra_eur)}</td><td className="r num">{money(x.measured_ai_eur)}</td><td className="r num">{money(x.allocated_fixed_eur)}</td><td className="r num">{money(x.gross_profit_eur)}</td><td className="r num">{x.gross_margin_pct != null ? x.gross_margin_pct + "%" : "—"}</td><td className="r num">{Number(x.ai_tokens_this_month).toLocaleString()}</td><td className="r num">{x.emails_this_month}</td></tr>)}</tbody></table></div></div>;
}
function Health() {
  const { data: h } = useApi<any>("/platform/health");
  if (!h) return null;
  return <div className="grid g2 mt-16"><div className="panel panel-body"><div className="panel-title mb-8">Background jobs</div><div className="small mb-8">{Object.entries(h.jobs_by_status || {}).map(([k, v]: any) => `${k}: ${v}`).join(" · ")}</div>
    {(h.failed_jobs || []).slice(0, 8).map((j: any) => <div key={j.id} className="tiny" style={{ borderBottom: "1px solid var(--line)", padding: "4px 0" }}><strong>{j.kind}</strong> · {j.attempts} attempts<div className="faint">{j.last_error}</div></div>)}</div>
    <div className="panel panel-body"><div className="panel-title mb-8">Email delivery (7 days)</div><div className="small mb-16">{Object.entries(h.email_delivery_7d || {}).map(([k, v]: any) => `${k}: ${v}`).join(" · ") || "No emails"}</div>
      <div className="panel-title mb-8">Integrations</div>{(h.integrations || []).length === 0 ? <div className="small muted">No connectors configured.</div> : h.integrations.map((i: any) => <div key={i.provider} className="small">{i.provider} · {i.status} · {i.failed_syncs} failed syncs</div>)}
      <div className="panel-title mt-16 mb-8">Security events (7 days)</div><div className="small">{Object.entries(h.security_events_7d || {}).map(([k, v]: any) => `${k}: ${v}`).join(" · ") || "None"} · locked accounts: {h.locked_accounts}</div></div></div>;
}
