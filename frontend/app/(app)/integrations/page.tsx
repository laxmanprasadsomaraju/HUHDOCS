"use client";
import { useState } from "react";
import { Plug, Upload } from "lucide-react";
import { api, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Loading, Status, Modal, Field, useToast } from "@/components/ui";

export default function Integrations() {
  const toast = useToast(); const { data, loading, reload } = useApi<any[]>("/integrations"); const [conn, setConn] = useState<any>(null); const [logs, setLogs] = useState<any>(null); const [mig, setMig] = useState(false);
  const cats = Array.from(new Set((data || []).map(d => d.category)));
  return <div className="page">
    <PageHead title="Integrations" sub="Credentials are encrypted at rest (AES-256-GCM). Availability is shown honestly: ‘planned’ connectors store credentials but don't sync yet." actions={<button className="btn primary" onClick={() => setMig(true)}><Upload /> PandaDoc migration</button>} />
    {loading ? <Loading /> : cats.map(c => <div key={c} className="mb-16"><div className="nav-section" style={{ paddingLeft: 0 }}>{c}</div><div className="grid g4">{(data || []).filter(d => d.category === c).map(i => <div key={i.id} className="panel panel-body">
      <div className="row between"><div className="row"><div className="brand-mark" style={{ width: 28, height: 28, background: "var(--sunken)", color: "var(--ink)", fontFamily: "var(--font)", fontSize: 13 }}>{i.name[0]}</div><strong>{i.name}</strong></div><Status s={i.availability} /></div>
      <div className="small muted mt-8" style={{ minHeight: 18 }}>{i.connection ? <>Status: <Status s={i.connection.status} /></> : "Not connected"}</div>
      <div className="row mt-16"><button className="btn sm" onClick={() => setConn(i)}><Plug size={13} /> {i.connection ? "Reconnect" : "Connect"}</button>{i.connection && <><button className="btn sm" onClick={async () => { const r: any = await api(`/integrations/${i.id}/test`, { body: {} }); toast(r.message, !r.ok); reload(); }}>Test</button><button className="btn sm ghost" onClick={async () => setLogs({ i, rows: await api(`/integrations/${i.id}/logs`) })}>Logs</button></>}</div></div>)}</div></div>)}
    <WebhookEndpoints />
    {conn && <ConnectModal i={conn} onClose={() => setConn(null)} onDone={() => { setConn(null); reload(); }} />}
    {logs && <Modal title={`Sync log · ${logs.i.name}`} wide onClose={() => setLogs(null)}><table className="t"><tbody>{logs.rows.map((l: any) => <tr key={l.id}><td className="small muted">{fmtDateTime(l.created_at)}</td><td><span className="tag">{l.direction}</span></td><td><Status s={l.status === "ok" ? "succeeded" : l.status} /></td><td className="small">{l.message}</td></tr>)}</tbody></table></Modal>}
    {mig && <MigrationModal onClose={() => setMig(false)} />}
  </div>;
}

function ConnectModal({ i, onClose, onDone }: { i: any; onClose: () => void; onDone: () => void }) {
  const [key, setKey] = useState(""); const [hook, setHook] = useState(""); const [err, setErr] = useState<string | null>(null);
  return <Modal title={`Connect ${i.name}`} onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" onClick={async () => { try { await api(`/integrations/${i.id}/connect`, { body: { api_key: key, config: hook ? { webhook_url: hook } : {} } }); onDone(); } catch (e: any) { setErr(e.message); } }}>Save credentials</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}{i.availability === "planned" && <div className="notice mb-16">This connector is planned. Credentials are stored encrypted, but no data sync runs yet.</div>}
    <Field label={i.id === "hubspot" ? "Private app access token" : i.id === "stripe" ? "Secret key (use a test key: sk_test_…)" : "API key / token"} hint="Use sandbox or test accounts for evaluation."><input className="input mono" type="password" value={key} onChange={e => setKey(e.target.value)} /></Field>
    {i.id === "slack" && <Field label="Incoming webhook URL"><input className="input" value={hook} onChange={e => setHook(e.target.value)} placeholder="https://hooks.slack.com/services/…" /></Field>}
  </Modal>;
}

function WebhookEndpoints() {
  const toast = useToast(); const { data, reload } = useApi<any[]>("/webhook-endpoints"); const [url, setUrl] = useState("");
  return <div className="panel mt-24"><div className="panel-head"><span className="panel-title">Outgoing webhooks (Zapier, Make, your systems)</span></div><div className="panel-body">
    <div className="row mb-16"><input className="input" placeholder="https://hooks.zapier.com/…" value={url} onChange={e => setUrl(e.target.value)} /><button className="btn primary" onClick={async () => { try { const r: any = await api("/webhook-endpoints", { body: { url } }); prompt("Signing secret (shown once):", r.secret); setUrl(""); reload(); } catch (e: any) { toast(e.message, true); } }}>Add endpoint</button></div>
    {(data || []).map(h => <div key={h.id} className="row small mb-8"><span className="mono grow ellipsis">{h.url}</span><span className="tag">{h.events.join(", ")}</span><button className="btn sm ghost danger" onClick={async () => { await api(`/webhook-endpoints/${h.id}`, { method: "DELETE" }); reload(); }}>Remove</button></div>)}
    <div className="tiny muted">Each delivery carries <span className="mono">x-wigmore-signature: t=…,v1=HMAC-SHA256(secret, t.body)</span>. Failed deliveries retry with exponential backoff.</div></div></div>;
}

function MigrationModal({ onClose }: { onClose: () => void }) {
  const [json, setJson] = useState(""); const [key, setKey] = useState(""); const [res, setRes] = useState<any>(null); const [err, setErr] = useState<string | null>(null);
  return <Modal title="Migrate from PandaDoc" wide onClose={onClose} footer={<><button className="btn" onClick={onClose}>Close</button><button className="btn primary" onClick={async () => { try { setErr(null); setRes(await api("/migration/pandadoc", { body: key ? { api_key: key } : JSON.parse(json || "{}") })); } catch (e: any) { setErr(e.message); } }}>Import</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}
    <Field label="PandaDoc API key (live import)" hint="Uses PandaDoc's public API v1: contacts, templates and product catalogue."><input className="input mono" type="password" value={key} onChange={e => setKey(e.target.value)} /></Field>
    <Field label="…or paste an export (JSON with contacts[], product_catalog[], templates[])"><textarea className="textarea mono" rows={8} value={json} onChange={e => setJson(e.target.value)} /></Field>
    {res && <div className="panel panel-body small"><div>Contacts: {res.contacts.imported} imported, {res.contacts.skipped} skipped</div><div>Products: {res.products.imported} imported, {res.products.skipped} skipped</div><div>Templates: {res.templates.imported} imported</div><div className="divider" /><strong>Limitations</strong><ul>{res.limitations.map((l: string) => <li key={l}>{l}</li>)}</ul></div>}
  </Modal>;
}
