"use client";
import { useState, useEffect } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { api } from "@/lib/api";
import { AuthFrame } from "../frame";

export default function Register() {
  const router = useRouter();
  const [trial, setTrial] = useState<{ days: number; name: string; card: boolean } | null>(null);
  useEffect(() => { api("/public/pricing").then((p: any) => setTrial({ days: p.trial.days, name: p.plans.find((x: any) => x.id === p.trial.plan)?.name ?? p.trial.plan, card: p.trial.card_required })).catch(() => {}); }, []);
  const [f, setF] = useState({ name: "", email: "", organization: "", password: "", data_region: "eu-west", accept_terms: false });
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  const set = (k: string, v: any) => setF({ ...f, [k]: v });
  const submit = async (e: React.FormEvent) => { e.preventDefault(); setBusy(true); setErr(null); try { const q = new URLSearchParams(window.location.search); await api("/auth/register", { body: { ...f, source: q.get("source") || (q.get("trial") ? "website" : undefined) } }); router.push("/"); } catch (x: any) { setErr(x.message); } finally { setBusy(false); } };
  return <AuthFrame><form className="auth-card" onSubmit={submit}>
    <h2 className="serif" style={{ fontSize: 28, marginBottom: 6 }}>Start your free trial</h2>
    <p className="muted" style={{ marginTop: 0, marginBottom: 20 }}>{trial ? `${trial.days} days of ${trial.name}, ${trial.card ? "card required" : "no card required"}, no seat minimum. ` : ""}You'll be the owner. Invite your team afterwards.</p>
    {err && <div className="error-box mb-16">{err}</div>}
    <div className="field"><label className="label">Your name</label><input className="input" value={f.name} onChange={e => set("name", e.target.value)} required /></div>
    <div className="field"><label className="label">Work email</label><input className="input" type="email" value={f.email} onChange={e => set("email", e.target.value)} required /></div>
    <div className="field"><label className="label">Organisation</label><input className="input" value={f.organization} onChange={e => set("organization", e.target.value)} required /></div>
    <div className="field"><label className="label">Password</label><input className="input" type="password" value={f.password} onChange={e => set("password", e.target.value)} required minLength={10} /><div className="hint">At least 10 characters. A passphrase works well.</div></div>
    <div className="field"><label className="label">Data region</label><select className="select" value={f.data_region} onChange={e => set("data_region", e.target.value)}><option value="eu-west">EU (Ireland)</option><option value="eu-central">EU (Frankfurt)</option><option value="uk-south">UK (London)</option><option value="us-east">US (Virginia)</option></select><div className="hint">Where your documents and personal data are stored.</div></div>
    <label className="check small mb-16"><input type="checkbox" checked={f.accept_terms} onChange={e => set("accept_terms", e.target.checked)} /> I agree to the Terms of Service and the Privacy Notice.</label>
    <button className="btn primary" style={{ width: "100%", height: 36, justifyContent: "center" }} disabled={busy || !f.accept_terms}>{busy ? "Creating…" : "Create organisation"}</button>
    <p className="small muted mt-16">Already have an account? <Link href="/login" style={{ color: "var(--accent)", fontWeight: 500 }}>Sign in</Link></p>
  </form></AuthFrame>;
}
