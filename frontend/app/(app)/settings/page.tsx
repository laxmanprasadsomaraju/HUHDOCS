"use client";
import { useState } from "react";
import { UserPlus, ShieldCheck, Download, Mail } from "lucide-react";
import { api, ago, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Field, useToast, FormModal, Modal } from "@/components/ui";
import { useMe } from "@/components/Shell";

const TABS = [["org", "Organisation"], ["members", "Members & roles"], ["security", "Security"], ["sso", "Single sign-on"], ["billing", "Plan & usage"], ["privacy", "Privacy & data"], ["mailbox", "Mailbox (dev)"]];

export default function Settings() {
  const [tab, setTab] = useState("org");
  return <div className="page"><PageHead title="Settings" />
    <div className="toolbar"><div className="seg">{TABS.map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}</div></div>
    {tab === "org" && <OrgTab />}{tab === "members" && <Members />}{tab === "security" && <Security />}{tab === "sso" && <SsoTab />}{tab === "billing" && <Billing />}{tab === "privacy" && <Privacy />}{tab === "mailbox" && <Mailbox />}
  </div>;
}

function OrgTab() {
  const toast = useToast(); const { data: o } = useApi<any>("/settings/organization"); const [v, setV] = useState<any>(null); const cur = v || o;
  if (!cur) return null; const policy = cur.feature_flags?.quote_policy || {};
  const save = async () => { try { await api("/settings/organization", { method: "PUT", body: { name: cur.name, brand_color: cur.brand_color, brand_logo_url: cur.brand_logo_url || undefined, custom_domain: cur.custom_domain || "", retention_days: +cur.retention_days, feature_flags: { quote_policy: policy, ai_business_context: cur.feature_flags?.ai_business_context || "", ai_external: !!cur.feature_flags?.ai_external } } }); toast("Settings saved"); } catch (e: any) { toast(e.message, true); } };
  const set = (k: string, val: any) => setV({ ...cur, [k]: val }); const setFlag = (k: string, val: any) => setV({ ...cur, feature_flags: { ...cur.feature_flags, [k]: val } });
  return <div className="grid g2">
    <div className="panel panel-body"><div className="panel-title mb-16">Branding</div>
      <Field label="Organisation name"><input className="input" value={cur.name} onChange={e => set("name", e.target.value)} /></Field>
      <Field label="Brand colour"><div className="row"><input type="color" aria-label="Brand colour picker" value={cur.brand_color} onChange={e => set("brand_color", e.target.value)} /><input className="input mono" aria-label="Brand colour hex" value={cur.brand_color} onChange={e => set("brand_color", e.target.value)} /></div></Field>
      <Field label="Logo URL (https)"><input className="input" value={cur.brand_logo_url || ""} onChange={e => set("brand_logo_url", e.target.value)} /></Field>
      <Field label="Custom domain" hint="Point a CNAME to your Wigmore Doc host; TLS is issued by your proxy (see DEPLOYMENT.md)."><input className="input" value={cur.custom_domain || ""} onChange={e => set("custom_domain", e.target.value)} placeholder="docs.yourcompany.eu" /></Field>
      <Field label="Data region"><input className="input" value={cur.data_region} disabled /></Field></div>
    <div className="panel panel-body"><div className="panel-title mb-16">Quote approval policy</div>
      <Field label="Max discount before approval (%)"><input className="input num" value={policy.max_discount_pct ?? "20"} onChange={e => setFlag("quote_policy", { ...policy, max_discount_pct: e.target.value })} /></Field>
      <Field label="Minimum gross margin (%)"><input className="input num" value={policy.min_margin_pct ?? "30"} onChange={e => setFlag("quote_policy", { ...policy, min_margin_pct: e.target.value })} /></Field>
      <Field label="Contract value requiring approval (€)"><input className="input num" value={policy.approval_threshold ?? "100000"} onChange={e => setFlag("quote_policy", { ...policy, approval_threshold: e.target.value })} /></Field>
      <div className="divider" /><div className="panel-title mb-16">AI</div>
      <Field label="Business context for AI" hint="Tenant-specific context; never shared across organisations."><textarea className="textarea" value={cur.feature_flags?.ai_business_context || ""} onChange={e => setFlag("ai_business_context", e.target.value)} /></Field>
      <label className="check small"><input type="checkbox" checked={!!cur.feature_flags?.ai_external} onChange={e => setFlag("ai_external", e.target.checked)} /> Allow sending document content to the configured external AI provider</label>
      <button className="btn primary mt-16" onClick={save}>Save settings</button></div>
  </div>;
}

function Members() {
  const toast = useToast(); const me = useMe(); const { data, reload } = useApi<any[]>("/members"); const { data: invites, reload: ri } = useApi<any[]>("/invitations"); const [modal, setModal] = useState(false);
  return <><div className="row between mb-16"><div className="small muted">Roles: owner · admin · manager (approves) · member (creates & sends) · viewer (read-only). Extra permissions can be granted per person.</div><button className="btn primary" onClick={() => setModal(true)}><UserPlus /> Invite</button></div>
    <div className="table-wrap mb-16"><table className="t"><thead><tr><th>Name</th><th>Email</th><th>Role</th><th>MFA</th><th>Extra permissions</th><th className="r">Joined</th></tr></thead><tbody>{(data || []).map(m => <tr key={m.id}><td style={{ fontWeight: 500 }}>{m.name}</td><td className="muted">{m.email}</td>
      <td><select className="select" style={{ width: 120, height: 26 }} value={m.role} disabled={m.id === me?.user?.id} onChange={async e => { try { await api(`/members/${m.id}`, { method: "PUT", body: { role: e.target.value, permissions: m.permissions } }); toast("Role updated"); reload(); } catch (x: any) { toast(x.message, true); } }}>{["owner", "admin", "manager", "member", "viewer"].map(r => <option key={r}>{r}</option>)}</select></td>
      <td>{m.mfa_enabled ? <span className="badge b-ok">on</span> : <span className="badge">off</span>}</td><td className="small">{m.permissions.join(", ") || "—"}</td><td className="r small muted">{ago(m.created_at)}</td></tr>)}</tbody></table></div>
    {(invites || []).length > 0 && <div className="panel"><div className="panel-head"><span className="panel-title">Invitations</span></div><table className="t"><tbody>{invites!.map(i => <tr key={i.id}><td>{i.email}</td><td><span className="tag">{i.role}</span></td><td className="small muted">{i.accepted_at ? "accepted" : `expires ${ago(i.expires_at)}`}</td></tr>)}</tbody></table></div>}
    {modal && <FormModal title="Invite a teammate" fields={[{ key: "email", label: "Email", type: "email", required: true }, { key: "role", label: "Role", type: "select", options: ["admin", "manager", "member", "viewer"] }]} onClose={() => setModal(false)} onSubmit={async v => { const r: any = await api("/invitations", { body: v }); toast("Invitation sent"); ri(); prompt("Invitation link (also emailed):", r.invite_url); }} />}</>;
}

function Security() {
  const toast = useToast(); const me = useMe(); const { data: sessions, reload } = useApi<any[]>("/auth/sessions"); const [setup, setSetup] = useState<any>(null); const [code, setCode] = useState("");
  return <div className="grid g2">
    <div className="panel panel-body"><div className="panel-title mb-8 row"><ShieldCheck size={14} /> Two-factor authentication</div>
      {me?.user?.mfa_enabled ? <div className="badge b-ok">Enabled</div> : <><p className="small muted">Protect your account with an authenticator app (TOTP).</p><button className="btn primary" onClick={async () => setSetup(await api("/auth/mfa/setup", { body: {} }))}>Set up MFA</button></>}</div>
    <div className="panel"><div className="panel-head"><span className="panel-title">Active sessions</span><button className="btn sm" onClick={async () => { const r: any = await api("/auth/sessions/revoke-others", { body: {} }); toast(`${r.revoked} session(s) signed out`); reload(); }}>Sign out other sessions</button></div>
      <table className="t"><tbody>{(sessions || []).map(s => <tr key={s.id}><td className="small"><div className="ellipsis" style={{ maxWidth: 260 }}>{s.user_agent || "Unknown device"}</div><div className="tiny faint">{s.ip}</div></td><td className="r tiny muted">{fmtDateTime(s.created_at)}</td></tr>)}</tbody></table></div>
    {setup && <Modal title="Set up MFA" onClose={() => setSetup(null)} footer={<button className="btn primary" onClick={async () => { try { await api("/auth/mfa/enable", { body: { code } }); toast("MFA enabled"); location.reload(); } catch (e: any) { toast(e.message, true); } }}>Verify & enable</button>}>
      <p className="small">Add this account to your authenticator app using the secret or link below, then enter the 6-digit code.</p><div className="mono small mb-8" style={{ wordBreak: "break-all" }}>{setup.secret}</div><div className="mono tiny faint mb-16" style={{ wordBreak: "break-all" }}>{setup.otpauth_url}</div>
      <Field label="Code"><input className="input mono" value={code} onChange={e => setCode(e.target.value)} maxLength={6} /></Field></Modal>}
  </div>;
}

function Billing() {
  const toast = useToast(); const { data: u, reload } = useApi<any>("/settings/usage"); const { data: plans } = useApi<any[]>("/settings/plans");
  if (!u) return null; const pct = (a: number, b: number) => Math.min(100, Math.round(a / Math.max(b, 1) * 100));
  return <div className="split"><div className="col gap-16">
    <div className="panel panel-body"><div className="row between"><div><div className="stat-label">Current plan</div><div className="stat-value">{u.plan_name}</div></div><div className="small muted">€{u.monthly_price_eur}/month</div></div>
      {[["Users", u.users, u.max_users], ["Documents this month", u.documents_this_month, u.max_documents_per_month], ["Storage (MB)", Math.round(u.storage_bytes / 1048576), u.max_storage_mb], ["AI credits this month", u.ai_requests_this_month, u.ai_credits_per_month]].map(([l, a, b]) => <div key={l as string} className="mt-16"><div className="row between small"><span>{l}</span><span className="num muted">{a as any} / {b as any}</span></div><div className="bar mt-8"><span style={{ width: `${pct(a as number, b as number)}%` }} /></div></div>)}</div>
    <div className="panel"><div className="panel-head"><span className="panel-title">Metered usage this month</span></div><table className="t"><tbody>{Object.entries(u.metered_this_month || {}).map(([k, v]: any) => <tr key={k}><td className="mono small">{k}</td><td className="r num">{v.quantity.toLocaleString()}</td><td className="r num muted">€{v.cost_eur}</td></tr>)}</tbody></table></div></div>
    <div className="col gap-8">{(plans || []).map(p => <div key={p.id} className="panel panel-body"><div className="row between"><strong>{p.name}</strong><span className="num">€{p.monthly_price_eur}/mo</span></div><div className="tiny muted mt-8">{p.max_users} users · {p.max_documents_per_month} docs/mo · {p.ai_credits_per_month} AI credits</div>
      {p.id !== u.plan ? <button className="btn sm mt-8" onClick={async () => { try { await api("/settings/plan", { body: { plan_id: p.id } }); toast("Plan changed"); reload(); } catch (e: any) { toast(e.message, true); } }}>Switch</button> : <span className="badge b-ok plain mt-8">current</span>}</div>)}
      <div className="tiny muted">Payment collection for subscriptions is not connected in this build; plan changes are recorded and enforced.</div></div></div>;
}

function Privacy() {
  const toast = useToast(); const { data: o } = useApi<any>("/settings/organization"); const { data: chain } = useApi<any>("/settings/audit-log/verify"); const [del, setDel] = useState(false); const [confirm, setConfirm] = useState("");
  return <div className="grid g2">
    <div className="panel panel-body"><div className="panel-title mb-8">Data export (GDPR Art. 20)</div><p className="small muted">Download all organisation data as JSON.</p><button className="btn" onClick={async () => { const d = await api("/settings/gdpr/export"); const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([JSON.stringify(d, null, 2)])); a.download = "wigmore-export.json"; a.click(); }}><Download size={14} /> Export everything</button></div>
    <div className="panel panel-body"><div className="panel-title mb-8">Retention</div><p className="small muted">Unsigned drafts and declined/expired documents are deleted after {o?.retention_days} days; trash after 30 days. Completed documents and audit trails are retained.</p><button className="btn" onClick={async () => { const r: any = await api("/settings/gdpr/retention/run", { body: {} }); toast(`${r.documents_deleted} documents purged`); }}>Run retention now</button></div>
    <div className="panel panel-body"><div className="panel-title mb-8">Audit trail integrity</div>{chain && <div className={`badge ${chain.valid ? "b-ok" : "b-bad"}`}>{chain.valid ? `Hash chain intact · ${chain.events_checked} events` : `Broken at event ${chain.first_invalid_event}`}</div>}</div>
    <div className="panel panel-body" style={{ borderColor: "color-mix(in srgb, var(--bad) 40%, transparent)" }}><div className="panel-title mb-8" style={{ color: "var(--bad)" }}>Delete organisation</div><p className="small muted">Permanently deletes all documents, files and records. This cannot be undone.</p><button className="btn danger" onClick={() => setDel(true)}>Delete organisation…</button></div>
    {del && <Modal title="Delete organisation" onClose={() => setDel(false)} footer={<button className="btn danger" onClick={async () => { try { await api("/settings/organization/delete", { body: { confirm_name: confirm } }); location.href = "/login"; } catch (e: any) { toast(e.message, true); } }}>Delete permanently</button>}><Field label={`Type “${o?.name}” to confirm`}><input className="input" value={confirm} onChange={e => setConfirm(e.target.value)} /></Field></Modal>}
    <div className="tiny muted" style={{ gridColumn: "1/-1" }}>These controls support GDPR obligations; they do not by themselves constitute GDPR, SOC 2, ISO 27001 or eIDAS certification.</div>
  </div>;
}

function Mailbox() {
  const { data } = useApi<any[]>("/dev/mailbox"); const [open, setOpen] = useState<any>(null);
  return <><div className="small muted mb-16 row"><Mail size={14} /> Emails generated by the platform. In production these are delivered via your SMTP provider.</div>
    <div className="table-wrap"><table className="t"><tbody>{(data || []).map(m => <tr key={m.id} className="click" onClick={() => setOpen(m)}><td className="small">{m.to_email}</td><td style={{ fontWeight: 500 }}>{m.subject}</td><td className="r tiny muted">{ago(m.created_at)}</td></tr>)}</tbody></table></div>
    {open && <Modal title={open.subject} onClose={() => setOpen(null)}><div className="small muted mb-8">To: {open.to_email}</div><pre style={{ whiteSpace: "pre-wrap", fontFamily: "var(--font)" }}>{open.body.split(/(https?:\/\/\S+)/).map((p: string, i: number) => p.startsWith("http") ? <a key={i} href={p.replace(/\.$/, "")} target="_blank" style={{ color: "var(--accent)" }}>{p}</a> : p)}</pre></Modal>}</>;
}

function SsoTab() {
  const toast = useToast(); const { data, reload } = useApi<any>("/settings/sso"); const { data: pol, reload: reloadPol } = useApi<any>("/settings/security-policy");
  const c = data?.connection; const [f, setF] = useState<any>(null); const v = f ?? { protocol: c?.protocol || "oidc", issuer: c?.oidc_issuer || "", client_id: c?.oidc_client_id || "", client_secret: "", idp_metadata: "", domains: (c?.domains || []).join(", "), enforced: !!c?.enforced, jit_provisioning: c?.jit_provisioning ?? true, default_role: c?.default_role || "member" };
  const set = (k: string, x: any) => setF({ ...v, [k]: x });
  const [p, setP] = useState<any>(null); const pv = p ?? { require_mfa: !!pol?.require_mfa, session_hours: pol?.session_hours ?? 12, ip_allowlist: (pol?.ip_allowlist || []).join(", ") };
  const save = async () => { try { await api("/settings/sso", { method: "PUT", body: { ...v, domains: v.domains.split(/[\s,]+/).filter(Boolean), client_secret: v.client_secret || undefined, idp_metadata: v.protocol === "saml" ? v.idp_metadata : undefined } }); toast("Single sign-on saved"); setF(null); reload(); } catch (e: any) { toast(e.message, true); } };
  const savePol = async () => { try { await api("/settings/security-policy", { method: "PUT", body: { require_mfa: pv.require_mfa, session_hours: Number(pv.session_hours), ip_allowlist: pv.ip_allowlist.split(/[\s,]+/).filter(Boolean) } }); toast("Security policy saved"); setP(null); reloadPol(); } catch (e: any) { toast(e.message, true); } };
  if (!data) return null;
  const sp = data.service_provider;
  return <div className="grid g2" data-testid="sso-settings">
    <div className="panel"><div className="panel-head"><span className="panel-title">Identity provider</span>{c && <span className="badge b-ok">{c.protocol.toUpperCase()} active{c.last_login_at ? ` · last sign-in ${ago(c.last_login_at)}` : ""}</span>}</div><div className="panel-body">
      <div className="seg mb-16"><button className={v.protocol === "oidc" ? "on" : ""} onClick={() => set("protocol", "oidc")}>OpenID Connect</button><button className={v.protocol === "saml" ? "on" : ""} onClick={() => set("protocol", "saml")}>SAML 2.0</button></div>
      {v.protocol === "oidc" ? <>
        <Field label="Issuer URL" hint="e.g. https://login.microsoftonline.com/<tenant>/v2.0 or https://<org>.okta.com"><input className="input" value={v.issuer} onChange={e => set("issuer", e.target.value)} /></Field>
        <Field label="Client ID"><input className="input mono" value={v.client_id} onChange={e => set("client_id", e.target.value)} /></Field>
        <Field label="Client secret" hint={c?.oidc_secret_set ? "Stored encrypted. Leave blank to keep it." : undefined}><input className="input mono" type="password" value={v.client_secret} onChange={e => set("client_secret", e.target.value)} /></Field>
        <div className="small muted mb-16">Redirect URI to register at your IdP: <span className="mono">{sp.oidc_redirect_uri}</span></div>
      </> : <>
        <Field label="IdP metadata XML" hint="Must include the signing certificate. Unsigned responses are never accepted."><textarea className="textarea mono" rows={6} value={v.idp_metadata} placeholder={c?.saml_metadata_set ? "Metadata stored — paste new metadata to replace it" : "<md:EntityDescriptor …>"} onChange={e => set("idp_metadata", e.target.value)} /></Field>
        <div className="small muted mb-16">Entity ID / metadata: <span className="mono">{sp.entity_id}</span><br />ACS (HTTP-POST): <span className="mono">{sp.acs_url}</span></div>
      </>}
      <Field label="Email domains" hint="Comma separated. Users with these domains are offered SSO."><input className="input" value={v.domains} onChange={e => set("domains", e.target.value)} /></Field>
      <div className="row gap-8 mb-16"><label className="check small"><input type="checkbox" checked={v.jit_provisioning} onChange={e => set("jit_provisioning", e.target.checked)} /> Create accounts on first sign-in as</label>
        <select className="select" style={{ width: 120 }} aria-label="Default role" value={v.default_role} onChange={e => set("default_role", e.target.value)}>{["viewer", "member", "manager", "admin"].map(r => <option key={r}>{r}</option>)}</select></div>
      <label className="check small mb-16"><input type="checkbox" checked={v.enforced} onChange={e => set("enforced", e.target.checked)} /> Require SSO for these domains (owners keep password + MFA as a break-glass)</label>
      <div className="row gap-8"><button className="btn primary" onClick={save}>Save</button>{c && <button className="btn ghost danger" onClick={async () => { if (!confirm("Remove single sign-on? Members will sign in with passwords.")) return; await api("/settings/sso", { method: "DELETE" }); reload(); }}>Remove</button>}</div>
    </div></div>
    <div className="panel"><div className="panel-head"><span className="panel-title">Security policy</span></div><div className="panel-body">
      <label className="check small mb-16"><input type="checkbox" checked={pv.require_mfa} onChange={e => setP({ ...pv, require_mfa: e.target.checked })} /> Require two-factor authentication for password sign-in</label>
      <Field label="Session length (hours)"><input className="input" type="number" min={1} max={24} value={pv.session_hours} onChange={e => setP({ ...pv, session_hours: e.target.value })} /></Field>
      <Field label="IP allow-list (CIDR)" hint="Empty = any network. Must include your current address."><input className="input mono" placeholder="203.0.113.0/24, 2001:db8::/32" value={pv.ip_allowlist} onChange={e => setP({ ...pv, ip_allowlist: e.target.value })} /></Field>
      <button className="btn primary" onClick={savePol}>Save policy</button>
    </div></div>
  </div>;
}
