"use client";
import { useState } from "react";
import { KeyRound, Bot, BookOpen } from "lucide-react";
import { api, ago } from "@/lib/api";
import { useApi, PageHead, Field, useToast } from "@/components/ui";

export default function Developer() {
  const toast = useToast(); const { data: keys, reload } = useApi<any[]>("/api-keys"); const [name, setName] = useState("Claude MCP"); const [scope, setScope] = useState("write"); const [newKey, setNewKey] = useState<string | null>(null);
  const origin = typeof window !== "undefined" ? window.location.origin : "http://localhost:3000";
  const cfg = JSON.stringify({ mcpServers: { "wigmore-doc": { command: "node", args: ["/path/to/wigmore-doc/mcp-server/dist/index.js"], env: { WIGMORE_API_URL: origin.replace(":3000", ":8080"), WIGMORE_API_KEY: newKey || "wd_live_…" } } } }, null, 2);
  return <div className="page">
    <PageHead title="Developer Centre" sub="REST API, API keys, signed webhooks and an MCP server so AI agents like Claude can work in Wigmore Doc." />
    <div className="grid g2">
      <div className="panel"><div className="panel-head"><span className="panel-title row"><KeyRound size={14} /> API keys</span></div><div className="panel-body">
        <div className="row mb-16"><input className="input" value={name} onChange={e => setName(e.target.value)} /><select className="select" style={{ width: 130 }} value={scope} onChange={e => setScope(e.target.value)}><option value="write">Read & write</option><option value="read">Read only</option></select>
          <button className="btn primary" onClick={async () => { const r: any = await api("/api-keys", { body: { name, scopes: scope === "read" ? ["read"] : ["read", "write"] } }); setNewKey(r.key); reload(); }}>Create</button></div>
        {newKey && <div className="notice mb-16"><strong>Copy your key now — it won't be shown again.</strong><div className="mono small mt-8" style={{ wordBreak: "break-all" }}>{newKey}</div></div>}
        <table className="t"><tbody>{(keys || []).map(k => <tr key={k.id} style={{ opacity: k.revoked_at ? .45 : 1 }}><td><div style={{ fontWeight: 500 }}>{k.name}</div><div className="mono tiny faint">{k.prefix}…</div></td><td><span className="tag">{k.scopes.join(", ")}</span></td><td className="tiny muted">used {ago(k.last_used_at)}</td><td className="r">{!k.revoked_at && <button className="btn sm ghost danger" onClick={async () => { await api(`/api-keys/${k.id}`, { method: "DELETE" }); toast("Key revoked"); reload(); }}>Revoke</button>}</td></tr>)}</tbody></table>
        <div className="tiny muted mt-16">Keys act as you, within your role. Use <span className="mono">Authorization: Bearer wd_live_…</span>.</div></div></div>
      <div className="panel"><div className="panel-head"><span className="panel-title row"><Bot size={14} /> Use Wigmore Doc from Claude (MCP)</span></div><div className="panel-body">
        <p className="small" style={{ marginTop: 0 }}>The bundled MCP server exposes tools to search and create documents, fill templates, price quotes with the CPQ engine, send for signature, import contracts and run reports. Sending and approving still require the permissions of the key's owner.</p>
        <ol className="small" style={{ paddingLeft: 18 }}><li>Create a key above.</li><li>Build the server: <span className="mono">cd mcp-server && npm install && npm run build</span></li><li>Add this to Claude Desktop's <span className="mono">claude_desktop_config.json</span>:</li></ol>
        <pre className="mono" style={{ background: "var(--sunken)", padding: 12, borderRadius: 6, overflow: "auto", fontSize: 11.5 }}>{cfg}</pre></div></div>
      <div className="panel" style={{ gridColumn: "1 / -1" }}><div className="panel-head"><span className="panel-title row"><BookOpen size={14} /> API reference</span><a className="btn sm" href={origin.replace(":3000", ":8080") + "/openapi.yaml"} target="_blank">OpenAPI spec</a></div><div className="panel-body small">
        <div className="grid g3">{[["Documents", "GET/POST /api/v1/documents · PUT /documents/{id} · POST /documents/{id}/send"], ["Quotes", "POST /api/v1/quotes/calculate · POST /quotes · POST /quotes/{id}/submit"], ["Contracts", "POST /api/v1/contracts/import · GET /contracts/renewals"], ["Signing (public)", "GET /api/v1/public/sign/{token} · POST …/complete"], ["Reports", "GET /api/v1/reports/kpis · POST /reports/run · /reports/export"], ["Webhooks", "POST /api/v1/webhook-endpoints · inbound /hooks/{org}/{secret}"]].map(([t, d]) => <div key={t}><strong>{t}</strong><div className="mono tiny muted mt-8">{d}</div></div>)}</div></div></div>
    </div>
  </div>;
}
