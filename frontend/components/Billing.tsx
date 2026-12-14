"use client";
// Subscription & billing settings. Prices and plan contents come from the server
// (/public/pricing, which reads config/pricing.json); nothing is hard-coded here.
import { useState } from "react";
import { CreditCard, ExternalLink, AlertTriangle } from "lucide-react";
import { api, fmtDate, money } from "@/lib/api";
import { useApi, useToast, Field, Spinner, ErrorBox } from "@/components/ui";

const FEATURE_LABELS: Record<string, string> = {
  proposals_quotes: "Proposals & quotes", templates: "Templates", pricing_tables: "Pricing tables", esign_ses: "E-signature (simple electronic signature)",
  payments: "Collect payments", storage_export: "Storage & export", cpq_rules_approvals: "CPQ rules & approvals", track_changes: "Track changes & redlining",
  deal_rooms: "Deal rooms", forms: "Forms", workflows: "Workflows", crm: "CRM integrations", accounting: "Accounting integrations", renewals: "Renewals",
  ai_assistant: "AI assistant (fair use)", mcp: "MCP / agent access", migration: "Migration centre", sso: "SSO (SAML/OIDC)", security_policy: "Security policies",
  audit_export: "Audit export", api_high_limits: "Higher API limits", priority_support: "Priority support",
};

export function BillingPanel() {
  const toast = useToast();
  const { data: b, error, reload } = useApi<any>("/billing");
  const { data: pricing } = useApi<any>("/public/pricing");
  const [interval, setInterval] = useState<"annual" | "monthly">("annual");
  const [seats, setSeats] = useState<number | null>(null);
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  if (error) return <ErrorBox msg={error} />;
  if (!b || !pricing) return null;
  const e = b.entitlements; const provider = b.provider;
  const seatCount = seats ?? Math.max(e.seats.used, 1);
  const go = async (key: string, fn: () => Promise<any>) => { setBusy(key); try { await fn(); } catch (err: any) { toast(err.message, true); } finally { setBusy(null); } };
  const checkout = (plan: string) => go(plan, async () => { const r = await api("/billing/checkout", { body: { plan, interval, seats: seatCount, discount_code: code || undefined } }); window.location.href = r.url; });
  const portal = () => go("portal", async () => { const r = await api("/billing/portal", { body: {} }); window.location.href = r.url; });
  const change = (plan: string) => go(plan, async () => { await api("/billing/change", { body: { plan, interval, seats: seatCount } }); toast("Subscription updated — the change is prorated on your next invoice"); reload(); });
  const cancel = () => go("cancel", async () => { if (!confirm("Cancel at the end of the current billing period? Your data stays available read-only afterwards.")) return; await api("/billing/cancel", { body: {} }); toast("Cancellation scheduled"); reload(); });
  const reactivate = () => go("react", async () => { await api("/billing/reactivate", { body: {} }); toast("Subscription reactivated"); reload(); });
  const paid = e.has_payment_method;
  const pct = (a: number, l: number) => l > 0 ? Math.min(100, Math.round((a / l) * 100)) : 0;
  const fu = e.fair_use;

  return <div className="col gap-16" data-testid="billing-panel">
    {e.access.mode === "read_only" && <div className="error-box row gap-8"><AlertTriangle size={16} /><span><strong>Your workspace is read-only.</strong> {e.access.reason === "trial_ended" ? "Your trial has ended." : e.access.reason === "payment_failed" ? "We couldn't collect your last payment." : "Your subscription has ended."} Your documents are safe — you can view and export everything. Choose a plan to continue sending.</span></div>}
    {e.access.mode === "grace" && <div className="panel panel-body row gap-8" style={{ borderColor: "var(--warn, #b7791f)" }}><AlertTriangle size={16} /><span>Your last payment failed. Update your card before <strong>{fmtDate(e.access.until)}</strong> to avoid read-only mode. <button className="btn sm" onClick={portal} disabled={!provider.configured}>Update payment method</button></span></div>}

    <div className="panel panel-body">
      <div className="row between wrap gap-8">
        <div><div className="stat-label">Current plan</div><div className="stat-value" data-testid="current-plan">{e.plan_name}</div>
          <div className="small muted mt-4">{e.status === "trialing" ? <>Free trial · <strong>{e.trial_days_left} day{e.trial_days_left === 1 ? "" : "s"} left</strong> · no card required</> : e.status === "internal" ? "Internal plan (not billed)" : <>{e.status.replace(/_/g, " ")} · billed {e.interval}{e.current_period_end ? ` · ${e.cancel_at_period_end ? "ends" : "renews"} ${fmtDate(e.current_period_end)}` : ""}</>}</div></div>
        <div className="row gap-8">
          {paid && <button className="btn" onClick={portal} disabled={busy !== null || !provider.configured}><CreditCard size={14} /> Payment & invoices {busy === "portal" ? <Spinner /> : <ExternalLink size={12} />}</button>}
          {paid && !e.cancel_at_period_end && e.status !== "canceled" && <button className="btn ghost" onClick={cancel} disabled={busy !== null}>Cancel subscription</button>}
          {paid && e.cancel_at_period_end && <button className="btn primary" onClick={reactivate} disabled={busy !== null}>Reactivate</button>}
        </div>
      </div>
      <div className="billing-grid mt-16">
        <Meter label="Seats" used={e.seats.used} limit={e.status === "trialing" || e.status === "internal" ? 0 : e.seats.purchased} note={e.status === "trialing" ? "Unlimited during trial" : undefined} pct={pct} />
        <Meter label="Documents sent this month" used={fu.usage.documents_sent_this_month} limit={fu.limits.documents_sent_per_month} pct={pct} />
        <Meter label="AI requests this month" used={fu.usage.ai_requests_this_month} limit={fu.limits.ai_requests_per_month} pct={pct} />
      </div>
      <div className="tiny muted mt-8">No envelope caps. Fair-use limits scale with seats and exist only to protect the service — see the fair-use policy.</div>
    </div>

    <div className="panel panel-body">
      <div className="row between wrap gap-8">
        <div className="seg" role="group" aria-label="Billing interval">
          <button className={interval === "annual" ? "on" : ""} aria-pressed={interval === "annual"} onClick={() => setInterval("annual")}>Yearly</button>
          <button className={interval === "monthly" ? "on" : ""} aria-pressed={interval === "monthly"} onClick={() => setInterval("monthly")}>Monthly</button>
        </div>
        <div className="row gap-8">
          <Field label="Seats"><input className="input" type="number" min={Math.max(e.seats.used, pricing.seat_minimum)} value={seatCount} onChange={ev => setSeats(Math.max(1, parseInt(ev.target.value || "1")))} style={{ width: 80 }} /></Field>
          {!paid && <Field label="Discount code"><input className="input mono" value={code} onChange={ev => setCode(ev.target.value.toUpperCase())} placeholder={pricing.founding_offer.enabled ? "FOUNDING" : ""} style={{ width: 120 }} /></Field>}
        </div>
      </div>
      <div className="billing-grid mt-16">
        {pricing.plans.map((p: any) => {
          const unit = interval === "annual" ? p.annual_per_user_month : p.monthly_per_user;
          const current = e.plan === p.id && paid;
          return <div key={p.id} className="panel panel-body" style={p.highlight ? { borderColor: "var(--accent)" } : undefined} data-testid={`plan-${p.id}`}>
            <div className="row between"><strong>{p.name}</strong>{current && <span className="badge b-ok plain">current</span>}</div>
            <div className="mt-8"><span className="stat-value num">{money(unit, pricing.currency)}</span> <span className="tiny muted">per user / month{interval === "annual" ? ", billed yearly" : ""}, excl. VAT</span></div>
            <div className="tiny muted mt-4">{p.for}</div>
            <ul className="tiny mt-8" style={{ paddingLeft: 16 }}>{p.features.filter((f: string) => !["storage_export"].includes(f)).slice(-6).map((f: string) => <li key={f}>{FEATURE_LABELS[f] ?? f}</li>)}</ul>
            {!provider.configured ? <div className="tiny muted mt-8">Online subscription checkout is not enabled on this server yet.</div>
              : paid ? (!current && <button className="btn sm mt-8" onClick={() => change(p.id)} disabled={busy !== null}>{busy === p.id ? <Spinner /> : `Switch to ${p.name}`}</button>)
              : <button className="btn primary sm mt-8" onClick={() => checkout(p.id)} disabled={busy !== null} data-testid={`choose-${p.id}`}>{busy === p.id ? <Spinner /> : `Choose ${p.name}`}</button>}
          </div>;
        })}
      </div>
      <div className="tiny muted mt-8">Card details are entered on the payment provider's secure page and never stored by Wigmore Doc. VAT is calculated at checkout based on your location; add your VAT number there for reverse charge.{provider.configured && provider.test_mode ? " Test mode: no real charges." : ""}</div>
    </div>

    <div className="panel"><div className="panel-head"><span className="panel-title">Invoices</span></div>
      {b.invoices.length === 0 ? <div className="panel-body small muted">No invoices yet.</div> :
        <table className="t"><thead><tr><th>Date</th><th>Number</th><th>Status</th><th className="num">Total</th><th></th></tr></thead><tbody>
          {b.invoices.map((i: any) => <tr key={i.id}><td>{fmtDate(i.created_at)}</td><td className="mono">{i.number ?? "—"}</td><td><span className="badge">{i.status}</span></td><td className="num">{money(i.amount_due_cents / 100, i.currency.toUpperCase())}</td>
            <td>{i.hosted_invoice_url && <a className="btn sm ghost" href={i.hosted_invoice_url} target="_blank" rel="noreferrer">View</a>}</td></tr>)}
        </tbody></table>}
    </div>
  </div>;
}

function Meter({ label, used, limit, note, pct }: { label: string; used: number; limit: number; note?: string; pct: (a: number, l: number) => number }) {
  return <div><div className="stat-label">{label}</div><div className="num"><strong>{used}</strong>{limit > 0 ? <span className="muted"> / {limit}</span> : null}</div>
    {limit > 0 && <div className="bar mt-4" aria-hidden><span style={{ width: `${pct(used, limit)}%` }} /></div>}
    {note && <div className="tiny muted">{note}</div>}</div>;
}

/** Slim banner for the app shell: trial countdown and read-only state. */
export function BillingBanner() {
  const { data: b } = useApi<any>("/billing");
  if (!b) return null;
  const e = b.entitlements;
  if (e.access.mode === "read_only") return <div className="billing-banner warn" role="status">Your workspace is read-only — your documents are safe. <a href="/settings?tab=billing">Choose a plan</a></div>;
  if (e.status === "trialing" && !e.has_payment_method && e.trial_days_left != null && e.trial_days_left <= 7) return <div className="billing-banner" role="status">{e.trial_days_left} day{e.trial_days_left === 1 ? "" : "s"} left in your {e.plan_name} trial. <a href="/settings?tab=billing">Choose a plan</a></div>;
  return null;
}
