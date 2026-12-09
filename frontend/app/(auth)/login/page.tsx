"use client";
import { Suspense, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { api } from "@/lib/api";
import { AuthFrame } from "../frame";

function Login() {
  const router = useRouter(); const sp = useSearchParams();
  const [email, setEmail] = useState(""); const [password, setPassword] = useState(""); const [code, setCode] = useState(""); const [mfa, setMfa] = useState(false); const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  const [sso, setSso] = useState<any>(null);
  const ssoErr = sp.get("sso_error");
  const checkSso = async () => { if (!email.includes("@")) return; try { const r: any = await api("/auth/sso/discover", { body: { email } }); setSso(r.sso ? r : null); } catch { setSso(null); } };
  const goSso = () => { window.location.href = `${sso.start_url}&return_to=${encodeURIComponent(sp.get("next") || "/")}`; };
  const submit = async (e: React.FormEvent) => { e.preventDefault(); setBusy(true); setErr(null);
    try {
      if (mfa) { await api("/auth/mfa/verify", { body: { code } }); router.push(sp.get("next") || "/"); return; }
      const r: any = await api("/auth/login", { body: { email, password } });
      if (r.mfa_required) setMfa(true); else router.push(sp.get("next") || "/");
    } catch (x: any) { setErr(x.status === 401 ? "Email or password is incorrect." : x.message?.includes("SSO_REQUIRED") ? "Your organisation requires single sign-on. Use “Continue with SSO”." : x.message); if (x.message?.includes("SSO_REQUIRED")) checkSso(); } finally { setBusy(false); } };
  return <AuthFrame><form className="auth-card" onSubmit={submit}>
    <h2 className="serif" style={{ fontSize: 28, marginBottom: 6 }}>{mfa ? "Two-step verification" : "Welcome back"}</h2>
    <p className="muted" style={{ marginTop: 0, marginBottom: 22 }}>{mfa ? "Enter the 6-digit code from your authenticator app." : "Sign in to your Wigmore Doc workspace."}</p>
    {ssoErr && <div className="error-box mb-16" role="alert">Single sign-on failed ({ssoErr.replace(/_/g, " ")}). Try again or contact your administrator.</div>}
    {err && <div className="error-box mb-16">{err}</div>}
    {!mfa ? <>
      <div className="field"><label className="label" htmlFor="email">Work email</label><input id="email" className="input" type="email" autoComplete="email" value={email} onChange={e => { setEmail(e.target.value); setSso(null); }} onBlur={checkSso} required /></div>
      {sso && <div className="notice mb-16 row between" data-testid="sso-hint"><span className="small">{sso.enforced ? "Your organisation signs in with SSO." : "Your organisation supports SSO."}</span><button type="button" className="btn sm primary" onClick={goSso}>Continue with SSO</button></div>}
      <div className="field"><label className="label" htmlFor="pw">Password</label><input id="pw" className="input" type="password" autoComplete="current-password" value={password} onChange={e => setPassword(e.target.value)} required /></div>
    </> : <div className="field"><label className="label" htmlFor="code">Authentication code</label><input id="code" className="input mono" inputMode="numeric" maxLength={6} value={code} onChange={e => setCode(e.target.value)} autoFocus /></div>}
    <button className="btn primary" style={{ width: "100%", height: 36, justifyContent: "center" }} disabled={busy}>{busy ? "Signing in…" : mfa ? "Verify" : "Sign in"}</button>
    <p className="small muted mt-16">New to Wigmore Doc? <Link href="/register" style={{ color: "var(--accent)", fontWeight: 500 }}>Create an organisation</Link></p>
    <p className="tiny faint mt-24">Demo: demo@wigmore.dev · WigmoreDemo2025!</p>
  </form></AuthFrame>;
}
export default function Page() { return <Suspense><Login /></Suspense>; }
