"use client";
import { use, useEffect, useMemo, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import Link from "next/link";
import { ArrowLeft, Send, Clock, Copy, Save, Download, CheckCircle2, AlertTriangle, X } from "lucide-react";
import { api, fmtDate } from "@/lib/api";
import { useApi, Loading, Status, useToast, Field, Modal } from "@/components/ui";
import { Builder } from "@/components/campaigns/Builder";
import { Design, lint } from "@/lib/email-blocks";
import { COMMON_TZ, browserTz, zonedToUtcIso } from "@/lib/tz";

const TABS = [["design", "Design"], ["audience", "Audience"], ["settings", "Settings"], ["send", "Review & send"], ["report", "Report"]] as const;

export default function CampaignPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const router = useRouter(); const toast = useToast();
  const [c, setC] = useState<any>(null); const [tab, setTab] = useState<string>("design"); const [saving, setSaving] = useState<"" | "saving" | "saved" | "error">("");
  const dirty = useRef<Record<string, any>>({}); const timer = useRef<any>(null);
  const load = async () => { const v = await api(`/email-campaigns/${id}`); setC(v); return v; };
  useEffect(() => { load().then(v => { if (v.status !== "draft") setTab(v.status === "scheduled" ? "send" : "report"); }).catch(e => toast(e.message, true)); }, [id]); // eslint-disable-line react-hooks/exhaustive-deps
  // poll while sending
  useEffect(() => { if (c?.status !== "sending") return; const t = setInterval(load, 2000); return () => clearInterval(t); }, [c?.status]); // eslint-disable-line react-hooks/exhaustive-deps
  const { data: docs } = useApi<any>("/documents?view=active&limit=200");
  const documents = (docs?.items || []).map((d: any) => ({ id: d.id, title: d.title }));
  const editable = c?.status === "draft";

  const flush = async () => {
    clearTimeout(timer.current); const body = dirty.current; if (!Object.keys(body).length) return; dirty.current = {};
    setSaving("saving");
    try { const v = await api(`/email-campaigns/${id}`, { method: "PUT", body }); setC((cur: any) => ({ ...cur, status: v.status, updated_at: v.updated_at, stats: v.stats, audience: dirty.current.audience ? cur.audience : v.audience })); setSaving("saved"); }
    catch (e: any) { setSaving("error"); toast(e.message, true); }
  };
  const update = (patch: Record<string, any>) => { if (!editable) return; setC((cur: any) => ({ ...cur, ...patch })); dirty.current = { ...dirty.current, ...patch }; clearTimeout(timer.current); timer.current = setTimeout(flush, 700); };
  useEffect(() => () => { clearTimeout(timer.current); }, []);

  if (!c) return <div className="page"><Loading /></div>;
  return <div className="page wide">
    <div className="row between mb-8" style={{ flexWrap: "wrap", gap: 8 }}>
      <div className="row" style={{ gap: 10, minWidth: 0 }}>
        <Link href="/campaigns" className="btn sm ghost icon" aria-label="Back to campaigns"><ArrowLeft size={14} /></Link>
        <input className="input title-input" aria-label="Campaign name" data-testid="campaign-name" value={c.name} disabled={!editable} onChange={e => update({ name: e.target.value })} />
        <Status s={c.status} />
        <span className="tiny faint" data-testid="save-state">{saving === "saving" ? "Saving…" : saving === "saved" ? "Saved" : saving === "error" ? "Not saved" : ""}</span>
      </div>
      <div className="row" style={{ gap: 6 }}>
        <button className="btn sm" onClick={async () => { await flush(); const d = await api(`/email-campaigns/${id}/duplicate`, { body: {} }); router.push(`/campaigns/${d.id}`); }}><Copy size={13} /> Duplicate</button>
        {editable && <button className="btn sm primary" data-testid="goto-send" onClick={async () => { await flush(); setTab("send"); }}><Send size={13} /> Review & send</button>}
      </div>
    </div>
    <div className="toolbar"><div className="seg" role="tablist">{TABS.filter(([k]) => k !== "report" || c.status !== "draft").map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} data-testid={`tab-${k}`} className={tab === k ? "on" : ""} onClick={async () => { await flush(); setTab(k); }}>{l}</button>)}</div>
      {!editable && c.status !== "sending" && <span className="tiny muted">This campaign is {c.status}. Duplicate it to make changes.</span>}</div>

    {tab === "design" && <>
      <div className="row mb-8" style={{ gap: 8, flexWrap: "wrap" }}>
        <input className="input" style={{ flex: "2 1 320px" }} aria-label="Subject" data-testid="campaign-subject" placeholder="Subject line — try {{first_name}}" value={c.subject} disabled={!editable} onChange={e => update({ subject: e.target.value })} />
        <input className="input" style={{ flex: "1 1 240px" }} aria-label="Preview text" placeholder="Preview text shown after the subject" value={c.preheader} disabled={!editable} onChange={e => update({ preheader: e.target.value })} />
      </div>
      <Builder design={c.design as Design} onChange={design => update({ design })} theme={c.theme} brandKitId={c.brand_kit_id} subject={c.subject} preheader={c.preheader} documents={documents} readOnly={!editable} />
    </>}
    {tab === "audience" && <Audience c={c} update={update} editable={editable} />}
    {tab === "settings" && <Settings c={c} update={update} editable={editable} flush={flush} />}
    {tab === "send" && <SendTab c={c} reload={load} flush={flush} editable={editable} />}
    {tab === "report" && <Report c={c} />}
  </div>;
}

function Audience({ c, update, editable }: { c: any; update: (p: any) => void; editable: boolean }) {
  const a = c.audience || {}; const set = (p: any) => update({ audience: { ...a, ...p } });
  const { data: tags } = useApi<any[]>("/email-tags");
  const { data: companies } = useApi<any>("/companies?limit=500");
  const [pv, setPv] = useState<any>(null);
  const key = JSON.stringify(a);
  useEffect(() => { const t = setTimeout(() => api("/email-campaigns/audience/preview", { body: { audience: a } }).then(setPv).catch(() => setPv(null)), 250); return () => clearTimeout(t); }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  const toggle = (list: string[] = [], v: string) => list.includes(v) ? list.filter(x => x !== v) : [...list, v];
  return <div className="grid-2" style={{ alignItems: "start" }}>
    <fieldset disabled={!editable} className="panel panel-body col" style={{ border: undefined }}>
      <div className="panel-title">Who gets this email</div>
      <Field label="Contacts with these tags" hint={(tags || []).length ? "Tag contacts on the Contacts page or in a CSV import (tags column)." : "No tags yet: add tags to contacts first, or choose companies or everyone below."}>
        <div className="row" style={{ flexWrap: "wrap", gap: 6 }} data-testid="audience-tags">{(tags || []).map(t => <button type="button" key={t.tag} className={`chip${(a.tags || []).includes(t.tag) ? " on" : ""}`} onClick={() => set({ tags: toggle(a.tags, t.tag) })}>{t.tag} <span className="n">{t.contacts}</span></button>)}</div>
      </Field>
      {(a.tags || []).length > 1 && <Field label="Match"><div className="seg"><button type="button" className={a.match !== "all" ? "on" : ""} onClick={() => set({ match: "any" })}>Any tag</button><button type="button" className={a.match === "all" ? "on" : ""} onClick={() => set({ match: "all" })}>All tags</button></div></Field>}
      <Field label="People at these companies">
        <select className="select" multiple size={5} aria-label="Companies" value={a.company_ids || []} onChange={e => set({ company_ids: Array.from(e.target.selectedOptions).map(o => o.value) })}>
          {(companies?.items || []).map((co: any) => <option key={co.id} value={co.id}>{co.name}</option>)}</select></Field>
      <label className="check"><input type="checkbox" checked={!!a.all_contacts} onChange={e => set({ all_contacts: e.target.checked })} /> All contacts</label>
      <div className="panel-title mt-16">Consent</div>
      <label className="check"><input type="radio" name="consent" checked={a.consent !== "all"} onChange={() => set({ consent: "marketing", lawful_basis_confirmed: false })} /> Only people who opted in to marketing (recommended)</label>
      <label className="check"><input type="radio" name="consent" checked={a.consent === "all"} onChange={() => set({ consent: "all" })} /> Everyone matched: service messages to existing customers</label>
      {a.consent === "all" && <label className="check notice small"><input type="checkbox" data-testid="lawful-basis" checked={!!a.lawful_basis_confirmed} onChange={e => set({ lawful_basis_confirmed: e.target.checked })} /> I confirm we have a lawful basis to email these people (for example an existing customer relationship) and the email is not marketing to people who never opted in.</label>}
      <div className="tiny muted">People who unsubscribed are always left out, and every email has a one-click unsubscribe link.</div>
    </fieldset>
    <div className="panel panel-body">
      <div className="panel-title mb-8">Audience preview</div>
      {!pv ? <div className="muted small">Choose tags, companies or everyone.</div> : <>
        <div className="row" style={{ gap: 18, flexWrap: "wrap" }} data-testid="audience-counts">
          <div><div className="stat-n" data-testid="eligible-count">{pv.eligible}</div><div className="tiny muted">will receive it</div></div>
          <div><div className="stat-n faint">{pv.matched}</div><div className="tiny muted">matched</div></div>
          <div><div className="stat-n faint">{pv.skipped.no_marketing_consent}</div><div className="tiny muted">no marketing consent</div></div>
          <div><div className="stat-n faint">{pv.skipped.unsubscribed}</div><div className="tiny muted">unsubscribed</div></div>
        </div>
        {pv.sample.length > 0 && <table className="t mt-16"><thead><tr><th>Name</th><th>Email</th><th>Tags</th></tr></thead><tbody>{pv.sample.map((r: any) => <tr key={r.id}><td>{r.name}</td><td className="muted">{r.email}</td><td className="tiny">{(r.tags || []).join(", ")}</td></tr>)}</tbody></table>}
        {pv.eligible > pv.sample.length && <div className="tiny muted mt-8">and {pv.eligible - pv.sample.length} more</div>}
      </>}
    </div>
  </div>;
}

function Settings({ c, update, editable, flush }: { c: any; update: (p: any) => void; editable: boolean; flush: () => Promise<void> }) {
  const toast = useToast();
  const { data: kits } = useApi<any[]>("/brand-kits"); const { data: th } = useApi<any>("/email-themes");
  const [tags, setTags] = useState((c.tags || []).join(", ")); const [tplName, setTplName] = useState<string | null>(null);
  return <div className="grid-2" style={{ alignItems: "start" }}>
    <fieldset disabled={!editable} className="panel panel-body col">
      <div className="panel-title">Sender</div>
      <Field label="From name"><input className="input" value={c.from_name} onChange={e => update({ from_name: e.target.value })} /></Field>
      <Field label="Reply-to email" hint="Replies go here. The from address is your workspace's sending address."><input className="input" type="email" value={c.reply_to || ""} onChange={e => update({ reply_to: e.target.value })} /></Field>
      <Field label="Brand kit"><select className="select" value={c.brand_kit_id || ""} onChange={e => update({ brand_kit_id: e.target.value })}>{(kits || []).map(k => <option key={k.id} value={k.id}>{k.name}{k.is_default ? " (default)" : ""}</option>)}</select></Field>
      <Field label="Campaign tags" hint="Comma separated. Used to find and report on campaigns."><input className="input" data-testid="campaign-tags" value={tags} onChange={e => setTags(e.target.value)} onBlur={() => update({ tags: tags.split(",").map((t: string) => t.trim()).filter(Boolean) })} /></Field>
      <div className="panel-title mt-16">Documents & tracking</div>
      <label className="check"><input type="checkbox" data-testid="attach-docs" checked={c.attach_documents} onChange={e => update({ attach_documents: e.target.checked })} /> Also attach the documents as PDFs (max 15 MB in total)</label>
      <label className="check"><input type="checkbox" checked={c.track_opens} onChange={e => update({ track_opens: e.target.checked })} /> Track opens</label>
      <label className="check"><input type="checkbox" checked={c.track_clicks} onChange={e => update({ track_clicks: e.target.checked })} /> Track link clicks</label>
    </fieldset>
    <div className="panel panel-body">
      <div className="panel-title mb-8">Theme</div>
      <div className="theme-grid">{(th?.themes || []).map((t: any) => <button type="button" key={t.id} disabled={!editable} data-testid={`theme-${t.id}`} className={`theme-card${c.theme === t.id ? " on" : ""}`} onClick={() => update({ theme: t.id })}><strong>{t.name}</strong><span className="tiny muted">{t.description}</span></button>)}</div>
      <div className="row mt-16" style={{ gap: 8 }}>
        <button className="btn sm" onClick={() => setTplName(c.name)}><Save size={13} /> Save design as template</button>
      </div>
    </div>
    {tplName !== null && <Modal title="Save as template" onClose={() => setTplName(null)} footer={<button className="btn primary" onClick={async () => { await flush(); try { await api("/email-templates", { body: { name: tplName, subject: c.subject, preheader: c.preheader, theme: c.theme, design: c.design } }); toast("Template saved"); setTplName(null); } catch (e: any) { toast(e.message, true); } }}>Save</button>}>
      <Field label="Template name"><input className="input" autoFocus value={tplName} onChange={e => setTplName(e.target.value)} /></Field></Modal>}
  </div>;
}

function SendTab({ c, reload, flush, editable }: { c: any; reload: () => Promise<any>; flush: () => Promise<void>; editable: boolean }) {
  const toast = useToast(); const [busy, setBusy] = useState(false);
  const [test, setTest] = useState(""); const [when, setWhen] = useState(""); const [tz, setTz] = useState(browserTz());
  const [pv, setPv] = useState<any>(null); const { data: kit } = useApi<any>(c.brand_kit_id ? `/brand-kits/${c.brand_kit_id}` : null, [c.brand_kit_id]);
  useEffect(() => { api("/email-campaigns/audience/preview", { body: { audience: c.audience } }).then(setPv).catch(() => {}); }, [c.audience]);
  const issues = useMemo(() => {
    const out = lint(c.design);
    if (!c.subject?.trim()) out.unshift("Add a subject line (Design tab).");
    if (kit && (kit.company_address || "").trim().length < 8) out.push("Add your postal address to the brand kit; marketing emails must include it.");
    if (pv && pv.eligible === 0) out.push("Nobody in the audience can receive this yet (Audience tab).");
    if (c.audience?.consent === "all" && !c.audience?.lawful_basis_confirmed) out.push("Confirm the lawful basis for emailing people who have not opted in (Audience tab).");
    return out;
  }, [c, kit, pv]);
  const act = async (fn: () => Promise<any>, ok: string) => { setBusy(true); try { await flush(); await fn(); toast(ok); await reload(); } catch (e: any) { toast(e.message, true); } finally { setBusy(false); } };
  const s = c.stats || {};
  return <div className="grid-2" style={{ alignItems: "start" }}>
    <div className="panel panel-body col">
      <div className="panel-title">Checklist</div>
      {issues.length === 0 ? <div className="row ok-text" data-testid="ready"><CheckCircle2 size={16} /> Ready to send to {pv?.eligible ?? "…"} {pv?.eligible === 1 ? "person" : "people"}.</div> :
        <ul className="col" style={{ margin: 0, paddingLeft: 0, listStyle: "none" }} data-testid="issues">{issues.map(i => <li key={i} className="row small" style={{ gap: 6, alignItems: "flex-start" }}><AlertTriangle size={14} className="warn-text" /> {i}</li>)}</ul>}
      <div className="small muted">Subject: <strong>{c.subject || "—"}</strong></div>
      <div className="panel-title mt-16">Send a test</div>
      <div className="row" style={{ gap: 6 }}><input className="input" data-testid="test-email" placeholder="you@company.com, colleague@company.com" value={test} onChange={e => setTest(e.target.value)} />
        <button className="btn" disabled={busy || !test.trim()} data-testid="send-test" onClick={() => act(() => api(`/email-campaigns/${c.id}/test`, { body: { emails: test.split(/[,\s]+/).filter(Boolean) } }), "Test sent")}>Send test</button></div>
    </div>
    <div className="panel panel-body col">
      {c.status === "draft" && <>
        <div className="panel-title">Send</div>
        <button className="btn primary" disabled={busy || issues.length > 0 || !editable} data-testid="send-now" onClick={() => { if (confirm(`Send “${c.subject}” to ${pv?.eligible} ${pv?.eligible === 1 ? "person" : "people"} now?`)) act(() => api(`/email-campaigns/${c.id}/send`, { body: {} }), "Sending started"); }}><Send size={14} /> Send now</button>
        <div className="panel-title mt-16">Or schedule</div>
        <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
          <input className="input" type="datetime-local" aria-label="Send at" data-testid="schedule-at" value={when} onChange={e => setWhen(e.target.value)} />
          <select className="select" aria-label="Time zone" value={tz} onChange={e => setTz(e.target.value)}>{[...new Set([tz, ...COMMON_TZ])].map(z => <option key={z}>{z}</option>)}</select>
          <button className="btn" disabled={busy || !when || issues.length > 0} data-testid="schedule" onClick={() => act(() => api(`/email-campaigns/${c.id}/schedule`, { body: { send_at: zonedToUtcIso(when, tz), timezone: tz } }), "Scheduled")}><Clock size={14} /> Schedule</button>
        </div>
      </>}
      {c.status === "scheduled" && <>
        <div className="panel-title">Scheduled</div>
        <div data-testid="scheduled-for">Sends {new Date(c.scheduled_at).toLocaleString("en-IE", { dateStyle: "full", timeStyle: "short", timeZone: c.schedule_tz || undefined })} ({c.schedule_tz || "local time"})</div>
        <div className="row" style={{ gap: 6 }}><button className="btn" disabled={busy} data-testid="unschedule" onClick={() => act(() => api(`/email-campaigns/${c.id}/cancel`, { body: {} }), "Back to draft")}><X size={14} /> Cancel schedule</button>
          <button className="btn primary" disabled={busy} onClick={() => act(() => api(`/email-campaigns/${c.id}/send`, { body: {} }), "Sending started")}><Send size={14} /> Send now instead</button></div>
      </>}
      {c.status === "sending" && <>
        <div className="panel-title">Sending…</div>
        <div className="bar"><span style={{ width: `${s.total ? Math.round(((s.sent + s.failed + s.skipped) * 100) / s.total) : 5}%` }} /></div>
        <div className="small muted">{s.sent} delivered of {(s.total || 0) - (s.skipped || 0)}</div>
        <button className="btn" disabled={busy} onClick={() => { if (confirm("Stop sending to the people not reached yet?")) act(() => api(`/email-campaigns/${c.id}/cancel`, { body: {} }), "Stopped"); }}><X size={14} /> Stop</button>
      </>}
      {(c.status === "sent" || c.status === "cancelled") && <div data-testid="sent-summary">{c.status === "sent" ? `Sent ${fmtDate(c.sent_at)} to ${s.sent} ${s.sent === 1 ? "person" : "people"}.` : "This campaign was cancelled."}</div>}
    </div>
  </div>;
}

function Report({ c }: { c: any }) {
  const { data: r } = useApi<any>(`/email-campaigns/${c.id}/report`, [c.status, c.stats?.sent]);
  const [filter, setFilter] = useState(""); const { data: rec } = useApi<any>(`/email-campaigns/${c.id}/recipients?status=${filter}`, [filter, c.stats?.sent]);
  if (!r) return <Loading />;
  const s = r.campaign.stats;
  const card = (label: string, v: any, sub?: string, tid?: string) => <div className="panel panel-body"><div className="tiny muted">{label}</div><div className="stat-n" data-testid={tid}>{v}</div>{sub && <div className="tiny faint">{sub}</div>}</div>;
  return <div className="col">
    <div className="stat-grid">
      {card("Delivered", s.sent, `${s.failed} failed · ${s.skipped} skipped`, "rep-sent")}
      {card("Opened", `${r.open_rate}%`, `${s.opened} people`, "rep-open")}
      {card("Clicked", `${r.click_rate}%`, `${s.clicked} people`, "rep-click")}
      {card("Unsubscribed", s.unsubscribed, `${r.unsubscribe_rate}%`, "rep-unsub")}
    </div>
    <div className="tiny faint">{r.note}</div>
    <div className="grid-2" style={{ alignItems: "start" }}>
      <div className="panel"><div className="panel-head"><span className="panel-title">Top links</span></div>
        {r.top_links.length === 0 ? <div className="panel-body muted small">No clicks yet.</div> : <table className="t"><thead><tr><th>Link</th><th className="r">Clicks</th><th className="r">People</th></tr></thead><tbody>{r.top_links.map((l: any) => <tr key={l.url}><td className="small" style={{ wordBreak: "break-all" }}>{l.url}</td><td className="r">{l.clicks}</td><td className="r">{l.people}</td></tr>)}</tbody></table>}</div>
      <div className="panel"><div className="panel-head row between"><span className="panel-title">Recipients</span>
        <div className="row" style={{ gap: 6 }}><select className="select sm" aria-label="Filter recipients" value={filter} onChange={e => setFilter(e.target.value)}>{[["", "All"], ["sent", "Delivered"], ["opened", "Opened"], ["clicked", "Clicked"], ["skipped", "Skipped"], ["failed", "Failed"]].map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>
          <a className="btn sm" href={`/api/v1/email-campaigns/${c.id}/recipients.csv`} download><Download size={13} /> CSV</a></div></div>
        <div className="table-wrap" style={{ border: 0 }}><table className="t"><thead><tr><th>Email</th><th>Status</th><th className="r">Opens</th><th className="r">Clicks</th></tr></thead>
          <tbody data-testid="recipients">{(rec?.items || []).map((x: any) => <tr key={x.id}><td><div>{x.email}</div>{x.skip_reason && <div className="tiny muted">{x.skip_reason.replace(/_/g, " ")}</div>}{x.unsubscribed_at && <div className="tiny warn-text">unsubscribed</div>}</td><td><Status s={x.status} /></td><td className="r">{x.open_count}</td><td className="r">{x.click_count}</td></tr>)}</tbody></table></div></div>
    </div>
  </div>;
}
