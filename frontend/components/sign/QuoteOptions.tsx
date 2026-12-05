"use client";
// Recipient-side quote adjustment. Every change is sent to the backend, which recalculates
// with the CPQ engine; this component never computes a price itself.
import { useEffect, useState } from "react";
import { api, money } from "@/lib/api";

export function QuoteOptions({ token, onChange }: { token: string; onChange?: (status: string) => void }) {
  const [q, setQ] = useState<any>(null); const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  const load = () => api(`/public/sign/${token}/quote`).then(setQ).catch(() => setQ(false));
  useEffect(() => { load(); }, [token]);
  useEffect(() => { if (q?.selection) onChange?.(q.selection.status); }, [q?.selection?.status]);
  if (!q || !q.interactive) return null;
  const cur = q.currency; const t = q.totals;
  const change = async (sel: any) => { setBusy(true); setErr(null); try { const r: any = await api(`/public/sign/${token}/quote-selection`, { body: { selections: [sel] } }); onChange?.(r.status); await load(); } catch (e: any) { setErr(e.message); } finally { setBusy(false); } };
  const st = q.selection?.status;
  return <div className="panel panel-body" aria-busy={busy} data-testid="quote-options">
    <div className="panel-title mb-8">Your options</div>
    <table className="mini-table"><tbody>{q.lines.map((l: any) => <tr key={l.sku}>
      <td>{l.optional ? <label className="check small"><input type="checkbox" disabled={!q.can_edit || busy} checked={l.selected} onChange={e => change({ sku: l.sku, selected: e.target.checked })} aria-label={`Include ${l.name}`} /> {l.name}</label> : <span className="small">{l.name}</span>}
        {!l.optional && <span className="tiny faint"> · required</span>}</td>
      <td style={{ width: 90 }}>{l.adjustable && l.selected ? <input className="input xs" type="number" min={l.min_qty ?? 0} max={l.max_qty ?? undefined} step={1} defaultValue={Number(l.quantity)} aria-label={`Quantity for ${l.name}`} disabled={busy}
        onBlur={e => { const v = e.target.value; if (v && Number(v) !== Number(l.quantity)) change({ sku: l.sku, quantity: v }); }} onKeyDown={e => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); }} /> : <span className="small muted">× {Number(l.quantity)}</span>}</td>
    </tr>)}</tbody></table>
    <div className="divider" />
    <div className="row between small"><span>Monthly recurring</span><strong>{money(t.mrr, cur)}</strong></div>
    <div className="row between small"><span>One-time</span><strong>{money(t.one_time_revenue, cur)}</strong></div>
    <div className="row between small"><span>Tax</span><span>{money(t.tax_total, cur)}</span></div>
    <div className="row between"><span>Total ({q.term_months} months)</span><strong data-testid="quote-total">{money(t.total, cur)}</strong></div>
    {t.payment_schedule?.[0] && <div className="tiny muted mt-8">Due on signature: {money(t.payment_schedule[0].amount, cur)} ({t.payment_schedule[0].label})</div>}
    <div className="tiny faint mt-8">Prices are recalculated by {cur === "EUR" ? "the seller's" : "the"} quote engine ({t.engine_version}).</div>
    {st === "needs_approval" && <div className="notice mt-8" data-testid="quote-approval-needed">Your changes need the seller's approval before you can sign. You'll be able to sign as soon as they approve.</div>}
    {st === "rejected" && <div className="error-box mt-8">The seller did not approve these changes. Revert them to sign the original offer.</div>}
    {err && <div className="error-box mt-8">{err}</div>}
  </div>;
}
