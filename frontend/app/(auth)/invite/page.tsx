"use client";
import { Suspense, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { api } from "@/lib/api";
import { AuthFrame } from "../frame";

function Invite() {
  const sp = useSearchParams(); const router = useRouter();
  const [name, setName] = useState(""); const [password, setPassword] = useState(""); const [err, setErr] = useState<string | null>(null);
  const submit = async (e: React.FormEvent) => { e.preventDefault(); try { await api("/invitations/accept", { body: { token: sp.get("token"), name, password } }); router.push("/"); } catch (x: any) { setErr(x.message); } };
  return <AuthFrame><form className="auth-card" onSubmit={submit}><h2 className="serif" style={{ fontSize: 28 }}>Join your team</h2><p className="muted">Set your name and password. If you already have an account, enter your existing password.</p>
    {err && <div className="error-box mb-16">{err}</div>}
    <div className="field"><label className="label">Name</label><input className="input" value={name} onChange={e => setName(e.target.value)} /></div>
    <div className="field"><label className="label">Password</label><input className="input" type="password" value={password} onChange={e => setPassword(e.target.value)} required /></div>
    <button className="btn primary" style={{ width: "100%", justifyContent: "center" }}>Accept invitation</button></form></AuthFrame>;
}
export default function Page() { return <Suspense><Invite /></Suspense>; }
