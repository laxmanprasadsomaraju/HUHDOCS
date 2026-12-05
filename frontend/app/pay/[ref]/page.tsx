"use client";
import { use, useEffect, useState } from "react";
import { CheckCircle2, CreditCard } from "lucide-react";
import { api, money } from "@/lib/api";

export default function Pay({ params }: { params: Promise<{ ref: string }> }) {
  const { ref } = use(params); const [p, setP] = useState<any>(null); const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  const load = () => api(`/public/payments/${ref}`).then(setP).catch(e => setErr(e.message)); useEffect(() => { load(); }, [ref]);
  if (!p) return <div className="public"><div className="public-wrap">{err && <div className="error-box">{err}</div>}</div></div>;
  return <div className="public"><div className="public-wrap" style={{ maxWidth: 440, paddingTop: 70 }}>
    <div className="brand-mark mb-16" style={{ background: p.brand_color }}>{p.organization[0]}</div>
    <div className="panel panel-body"><div className="small muted">Payment to {p.organization}{p.reference && ` · ${p.reference}`}</div><div className="stat-value" style={{ fontSize: 32 }}>{money(p.amount, p.currency)}</div>
      {p.status === "succeeded" ? <div className="row mt-16" style={{ color: "var(--ok)" }}><CheckCircle2 size={18} /> <strong>Paid. Thank you!</strong></div> : <>
        {p.provider === "sandbox" && <div className="notice mt-16">Sandbox mode — no real money moves. Use the buttons to simulate the card result.</div>}
        {err && <div className="error-box mt-16">{err}</div>}
        <div className="row mt-16"><button className="btn primary" disabled={busy} onClick={async () => { setBusy(true); try { await api(`/public/payments/${ref}/sandbox-complete`, { body: { outcome: "success" } }); await load(); } catch (e: any) { setErr(e.message); } finally { setBusy(false); } }}><CreditCard size={14} /> Pay {money(p.amount, p.currency)}</button>
          {p.provider === "sandbox" && <button className="btn" onClick={async () => { await api(`/public/payments/${ref}/sandbox-complete`, { body: { outcome: "fail" } }); setErr("Card declined (simulated). You can try again."); load(); }}>Simulate decline</button>}</div></>}</div></div></div>;
}
