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
  // Wizard: 1. provide export → 2. preview (dry run, nothing written) → 3. import → history; failed items can be resumed.
  const [json, setJson] = useState(""); const [map, setMap] = useState(""); const [run, setRun] = useState<any>(null); const [detail, setDetail] = useState<any>(null); const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  const { data: hist, reload } = useApi<any>("/migration/runs");
  const go = async (f: () => Promise<any>) => { setBusy(true); setErr(null); try { const r = await f(); setRun(r); setDetail(await api(`/migration/runs/${r.id}`)); reload(); } catch (e: any) { setErr(e.message); } finally { setBusy(false); } };
  const preview = () => go(() => api("/migration/runs", { body: { data: JSON.parse(json || "{}"), mapping: map ? JSON.parse(map) : {}, dry_run: true } }));
  const execute = () => go(() => api(`/migration/runs/${run.id}/resume`, { body: { dry_run: false } }));
  const rows = (detail?.items || []) as any[];
  return <Modal title="PandaDoc migration centre" wide onClose={onClose} footer={<><span className="small muted grow">Step {run ? (run.dry_run ? 2 : 3) : 1} of 3 · previews write nothing</span><button className="btn" onClick={onClose}>Close</button>
    {!run && <button className="btn primary" disabled={busy || !json} onClick={preview}>Preview import</button>}
    {run?.dry_run && <button className="btn primary" disabled={busy} onClick={execute}>Import {rows.filter(r => r.status === "would_create").length} items</button>}
    {run && !run.dry_run && run.status === "partial" && <button className="btn" disabled={busy} onClick={execute}>Retry failed items</button>}</>}>
    {err && <div className="error-box mb-16">{err}</div>}
    {!run && <><Field label="PandaDoc export (JSON)" hint="Shape of PandaDoc API v1 list responses: {contacts, products, templates, documents}. Completed documents may include pdf_base64 to archive the signed PDF unchanged."><textarea className="textarea mono" rows={9} value={json} onChange={e => setJson(e.target.value)} aria-label="PandaDoc export JSON" /></Field>
      <Field label="Field mapping (optional)" hint='Override source fields, e.g. {"contacts": {"phone": "custom.mobile"}}'><input className="input mono" value={map} onChange={e => setMap(e.target.value)} /></Field></>}
    {run && <><div className="row gap-8 mb-8"><strong>{run.dry_run ? "Preview" : "Import"} · {run.status}</strong>{Object.entries(run.summary || {}).map(([e, v]: any) => <span key={e} className="badge plain">{e}: {Object.entries(v).map(([k, n]) => `${k} ${n}`).join(", ")}</span>)}</div>
      <table className="t" data-testid="migration-items"><thead><tr><th>Entity</th><th>Source id</th><th>Result</th><th>Message</th></tr></thead><tbody>{rows.slice(0, 200).map(r => <tr key={r.id}><td>{r.entity}</td><td className="mono tiny">{r.source_id || "—"}</td><td><span className={`badge ${["invalid", "failed"].includes(r.status) ? "bad" : ""}`}>{r.status}</span></td><td className="small">{r.message}</td></tr>)}</tbody></table>
      <div className="notice mt-8 small"><strong>Not migratable:</strong> {(run.limitations || []).join(" ")}</div></>}
    <div className="panel-title mt-16 mb-8">History</div>
    {((hist?.items || hist || []) as any[]).slice(0, 8).map((h: any) => <div key={h.id} className="small row between" style={{ borderBottom: "1px solid var(--line)", padding: "4px 0" }}><span>{new Date(h.created_at).toLocaleString()} · {h.created_by}</span><span>{h.dry_run ? "preview" : h.status}</span></div>)}
  </Modal>;
}
