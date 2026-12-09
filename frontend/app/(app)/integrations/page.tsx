"use client";
import { useEffect, useState } from "react";
import { Plug, Upload } from "lucide-react";
import { api, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Loading, Status, Modal, Field, useToast } from "@/components/ui";

export default function Integrations() {
  const toast = useToast(); const { data, loading, reload } = useApi<any[]>("/integrations"); const [conn, setConn] = useState<any>(null); const [logs, setLogs] = useState<any>(null); const [mig, setMig] = useState(false); const [manage, setManage] = useState<any>(null);
  const cats = Array.from(new Set((data || []).map(d => d.category)));
  useEffect(() => { const q = new URLSearchParams(window.location.search); if (q.get("connected")) toast(`${q.get("connected")} connected`); if (q.get("error")) toast(`Connection failed: ${q.get("error")!.replace(/_/g, " ")}`, true); if (q.get("connected") || q.get("error")) window.history.replaceState(null, "", "/integrations"); }, []);
  const startOAuth = async (i: any) => { try { const r: any = await api(`/integrations/${i.id}/oauth/start`, { body: {} }); window.location.href = r.authorize_url; } catch (e: any) { toast(e.message, true); } };
  return <div className="page">
    <PageHead title="Integrations" sub="OAuth with PKCE, credentials encrypted at rest (AES-256-GCM), every provider call logged. Adapters are contract-tested against recorded provider responses; live verification needs your sandbox account." actions={<button className="btn primary" onClick={() => setMig(true)}><Upload /> PandaDoc migration</button>} />
    {loading ? <Loading /> : cats.map(c => <div key={c} className="mb-16"><div className="nav-section" style={{ paddingLeft: 0 }}>{c}</div><div className="grid g4">{(data || []).filter(d => d.category === c).map(i => <div key={i.id} className="panel panel-body integration-card" data-testid={`integration-${i.id}`}>
      <div className="row between"><div className="row"><div className="brand-mark" style={{ width: 28, height: 28, background: "var(--sunken)", color: "var(--ink)", fontFamily: "var(--font)", fontSize: 13 }}>{i.name[0]}</div><strong>{i.name}</strong></div>{i.connection ? <Status s={i.connection.status} /> : <span className="badge plain">{i.auth === "oauth2" ? "OAuth" : i.auth === "webhook" ? "Webhook" : i.auth === "client_credentials" ? "Client credentials" : "API key"}</span>}</div>
      <div className="tiny muted mt-8" style={{ minHeight: 30 }}>{(i.capabilities || []).map((c: string) => c.replace(/_/g, " ")).join(" · ")}{i.connection?.external_account && <div className="ellipsis">Account: {i.connection.external_account}</div>}{i.connection?.last_sync_at && <div>Last sync {fmtDateTime(i.connection.last_sync_at)}</div>}</div>
      {i.auth === "oauth2" && !i.oauth_app_configured && !i.connection && <div className="tiny warn-text mt-8">OAuth app not configured on this server · <a href={i.setup_docs} target="_blank" rel="noreferrer">setup</a></div>}
      <div className="row mt-16 wrap gap-8">
        {i.auth === "oauth2" && i.id !== "slack" ? <button className="btn sm" disabled={!i.oauth_app_configured} onClick={() => startOAuth(i)}><Plug size={13} /> {i.connection ? "Reconnect" : "Connect"}</button>
          : i.id === "slack" ? <><button className="btn sm" disabled={!i.oauth_app_configured} onClick={() => startOAuth(i)}><Plug size={13} /> {i.connection ? "Reconnect" : "Connect"}</button><button className="btn sm ghost" onClick={() => setConn(i)}>Webhook</button></>
          : <button className="btn sm" onClick={() => setConn(i)}><Plug size={13} /> {i.connection ? "Update" : "Connect"}</button>}
        {i.connection && <><button className="btn sm" onClick={async () => { try { const r: any = await api(`/integrations/${i.id}/test`, { body: {} }); toast(r.message, !r.ok); } catch (e: any) { toast(e.message, true); } reload(); }}>Test</button>
          <button className="btn sm ghost" onClick={() => setManage(i)}>Manage</button>
          <button className="btn sm ghost" onClick={async () => setLogs({ i, rows: await api(`/integrations/${i.id}/logs`) })}>Logs</button></>}</div></div>)}</div></div>)}
    <WebhookEndpoints />
    {conn && <ConnectModal i={conn} onClose={() => setConn(null)} onDone={() => { setConn(null); reload(); }} />}
    {manage && <ManageModal i={manage} onClose={() => { setManage(null); reload(); }} />}
    {logs && <Modal title={`Activity log · ${logs.i.name}`} wide onClose={() => setLogs(null)}><table className="t" data-testid="integration-logs"><thead><tr><th>When</th><th>Operation</th><th>Result</th><th>HTTP</th><th>Tries</th><th>ms</th><th>Records</th><th>Detail</th></tr></thead><tbody>{logs.rows.map((l: any) => <tr key={l.id}><td className="small muted">{fmtDateTime(l.created_at)}</td><td><span className="tag">{l.operation || l.direction}</span></td><td><Status s={l.status === "ok" ? "succeeded" : l.status} /></td><td className="mono small">{l.http_status ?? "—"}</td><td className="small">{l.attempts}</td><td className="small">{l.duration_ms ?? "—"}</td><td className="small">{l.records ?? "—"}</td><td className="small">{l.message}</td></tr>)}</tbody></table>{!logs.rows.length && <div className="muted small">No activity yet.</div>}</Modal>}
    {mig && <MigrationModal onClose={() => setMig(false)} />}
  </div>;
}

const MAP_FIELDS: Record<string, string[]> = { CRM: ["email", "first_name", "last_name", "phone", "title"], HR: ["email", "first_name", "last_name", "phone", "title"], Storage: ["folder"], Messaging: ["channel"], Accounting: ["account_code", "item_ref"] };

function ManageModal({ i, onClose }: { i: any; onClose: () => void }) {
  const toast = useToast(); const [map, setMap] = useState<Record<string, string>>(i.connection?.field_mapping || {}); const [busy, setBusy] = useState<string | null>(null);
  const [docId, setDocId] = useState(""); const [quoteId, setQuoteId] = useState(""); const [text, setText] = useState("Wigmore Doc test notification"); const [channel, setChannel] = useState("");
  const { data: docs } = useApi<any>(i.capabilities.includes("export_file") ? "/documents?status=completed&limit=50" : null);
  const { data: quotes } = useApi<any>(i.capabilities.includes("push_invoice") ? "/quotes?limit=50" : null);
  const run = async (label: string, f: () => Promise<any>) => { setBusy(label); try { const r = await f(); toast(r?.synchronised !== undefined ? `Synchronised ${r.synchronised} contacts` : r?.remote_invoice_id ? `Draft invoice ${r.remote_invoice_id} created` : r?.filename ? `Uploaded ${r.filename}` : r?.queued ? "Sync queued" : "Done"); } catch (e: any) { toast(e.message, true); } finally { setBusy(null); } };
  const fields = MAP_FIELDS[i.category] || [];
  const list = (x: any) => (x?.items || x || []) as any[];
  return <Modal title={`${i.name} · settings`} wide onClose={onClose} footer={<><button className="btn danger ghost" onClick={async () => { if (!confirm(`Disconnect ${i.name}? The grant is revoked at ${i.name} where supported and stored credentials are deleted.`)) return; const r: any = await api(`/integrations/${i.id}`, { method: "DELETE" }); toast(`Disconnected (${String(r.provider_revocation).replace(/_/g, " ")})`); onClose(); }}>Disconnect &amp; revoke</button><span className="grow" /><button className="btn" onClick={onClose}>Close</button></>}>
    <div className="small muted mb-16">Auth: {i.connection?.auth_type} · Scopes: {(i.connection?.scopes || []).join(", ") || "—"} · Connected {fmtDateTime(i.connection?.connected_at)}</div>
    {fields.length > 0 && <><div className="panel-title mb-8">Field mapping</div><div className="grid g3 mb-8">{fields.map(f => <Field key={f} label={f.replace(/_/g, " ")}><input className="input mono" aria-label={`map ${f}`} placeholder="provider field (default)" value={map[f] || ""} onChange={e => setMap({ ...map, [f]: e.target.value })} /></Field>)}</div>
      <button className="btn sm mb-16" onClick={() => run("map", () => api(`/integrations/${i.id}/mapping`, { body: { field_mapping: Object.fromEntries(Object.entries(map).filter(([, v]) => v)) } }))}>Save mapping</button></>}
    <div className="panel-title mb-8">Actions</div>
    {(i.capabilities.includes("pull_contacts") || i.capabilities.includes("pull_employees")) && <div className="row mb-8"><button className="btn primary sm" disabled={!!busy} onClick={() => run("sync", () => api(`/integrations/${i.id}/sync`, { body: { wait: true } }))}>{busy === "sync" ? "Syncing…" : i.category === "HR" ? "Import employees now" : "Import contacts now"}</button><span className="tiny muted">Pages through all records (max 20 pages); existing contacts are updated, never duplicated.</span></div>}
    {i.capabilities.includes("export_file") && <div className="row mb-8"><select className="select" aria-label="Signed document" value={docId} onChange={e => setDocId(e.target.value)}><option value="">Choose a signed document…</option>{list(docs).map((d: any) => <option key={d.id} value={d.id}>{d.title}</option>)}</select><button className="btn sm" disabled={!docId || !!busy} onClick={() => run("export", () => api(`/integrations/${i.id}/export`, { body: { document_id: docId } }))}>Upload signed PDF</button></div>}
    {i.capabilities.includes("push_invoice") && <div className="row mb-8"><select className="select" aria-label="Quote" value={quoteId} onChange={e => setQuoteId(e.target.value)}><option value="">Choose an approved quote…</option>{list(quotes).filter((q: any) => ["approved", "accepted", "sent"].includes(q.status)).map((q: any) => <option key={q.id} value={q.id}>{q.number} · {q.status}</option>)}</select><button className="btn sm" disabled={!quoteId || !!busy} onClick={() => run("invoice", () => api(`/integrations/${i.id}/invoice`, { body: { quote_id: quoteId } }))}>Create draft invoice</button></div>}
    {i.capabilities.includes("notify") && <div className="row mb-8"><input className="input" aria-label="Message" value={text} onChange={e => setText(e.target.value)} />{i.id === "slack" && <input className="input" style={{ maxWidth: 140 }} aria-label="Channel" placeholder="#channel" value={channel} onChange={e => setChannel(e.target.value)} />}<button className="btn sm" disabled={!!busy} onClick={() => run("notify", () => api(`/integrations/${i.id}/notify`, { body: { text, channel: channel || undefined } }))}>Send</button></div>}
    {i.capabilities.includes("create_payment") && i.id === "paypal" && <div className="tiny muted">PayPal orders are created from a pending payment (Payments → Collect with PayPal).</div>}
  </Modal>;
}

function ConnectModal({ i, onClose, onDone }: { i: any; onClose: () => void; onDone: () => void }) {
  const [key, setKey] = useState(""); const [secret, setSecret] = useState(""); const [hook, setHook] = useState(""); const [sub, setSub] = useState(""); const [err, setErr] = useState<string | null>(null);
  const body = i.auth === "client_credentials" ? { client_id: key, client_secret: secret } : i.auth === "webhook" || i.id === "slack" ? { webhook_url: hook } : { api_key: key, config: sub ? { subdomain: sub } : {} };
  return <Modal title={`Connect ${i.name}`} onClose={onClose} footer={<><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" onClick={async () => { try { await api(`/integrations/${i.id}/connect`, { body }); onDone(); } catch (e: any) { setErr(e.message); } }}>Save</button></>}>
    {err && <div className="error-box mb-16">{err}</div>}
    {(i.auth === "webhook" || i.id === "slack") && <Field label="Incoming webhook URL" hint={i.id === "teams" ? "Teams → channel → Workflows → 'Post to a channel when a webhook request is received'" : undefined}><input className="input" value={hook} onChange={e => setHook(e.target.value)} placeholder={i.id === "teams" ? "https://…webhook.office.com/… or …logic.azure.com/…" : i.id === "slack" ? "https://hooks.slack.com/services/…" : "https://hooks.zapier.com/…"} /></Field>}
    {i.auth === "api_key" && <Field label={i.id === "stripe" ? "Secret key (use a test key: sk_test_…)" : "API key"} hint="Use sandbox or test accounts for evaluation."><input className="input mono" type="password" value={key} onChange={e => setKey(e.target.value)} /></Field>}
    {i.id === "bamboohr" && <Field label="Company subdomain" hint="The part before .bamboohr.com"><input className="input" value={sub} onChange={e => setSub(e.target.value)} /></Field>}
    {i.auth === "client_credentials" && <><Field label="Client ID"><input className="input mono" value={key} onChange={e => setKey(e.target.value)} /></Field><Field label="Secret"><input className="input mono" type="password" value={secret} onChange={e => setSecret(e.target.value)} /></Field></>}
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
