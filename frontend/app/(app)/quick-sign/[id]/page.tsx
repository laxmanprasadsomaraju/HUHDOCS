"use client";
import { use, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { ArrowLeft, Send, PenLine, ListChecks, Copy, Archive } from "lucide-react";
import { api } from "@/lib/api";
import { useApi, Loading, ErrorBox, useToast } from "@/components/ui";
import { useMe } from "@/components/Shell";
import { Builder, QTemplate } from "@/components/quicksign/Builder";
import { SendDialog } from "@/components/quicksign/SendDialog";

export default function QuickSignTemplate({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params); const router = useRouter(); const toast = useToast(); const me: any = useMe();
  const { data, loading, error, setData } = useApi<QTemplate>(`/sign-templates/${id}`, [id]) as any;
  const [send, setSend] = useState<null | "send" | "self">(null); const [name, setName] = useState<string | null>(null);
  if (loading) return <div className="page"><Loading /></div>;
  if (error || !data) return <div className="page"><ErrorBox msg={error || "Not found"} /></div>;
  const t: QTemplate = data;
  const rename = async (n: string) => { setName(null); n = n.trim(); if (!n || n === t.name) return; try { const r: any = await api(`/sign-templates/${id}`, { method: "PUT", body: { name: n } }); setData?.(r); } catch (e: any) { toast(e.message, true); } };
  const sendable = t.roles.every(r => t.fields.some(f => f.role === r && (f.kind === "signature" || f.kind === "initials")));
  const blocked = () => toast(`Place a signature field for: ${t.roles.filter(r => !t.fields.some(f => f.role === r && (f.kind === "signature" || f.kind === "initials"))).join(", ")}`, true);
  return <div className="qs-shell">
    <header className="qs-top">
      <Link href="/quick-sign" className="btn sm ghost" aria-label="Back to Quick Sign"><ArrowLeft size={15} /></Link>
      {name !== null ? <input autoFocus className="input qs-title-input" defaultValue={t.name} aria-label="Template name" onBlur={e => rename(e.target.value)} onKeyDown={e => e.key === "Enter" && (e.target as HTMLInputElement).blur()} />
        : <h1 className="qs-title" onClick={() => setName(t.name)} title="Click to rename" data-testid="qs-title">{t.name}</h1>}
      <span className="grow" />
      <Link href={`/quick-sign/${id}/submissions`} className="btn sm ghost" data-testid="qs-submissions-link"><ListChecks size={14} /> Submissions{t.submissions ? ` (${t.submissions})` : ""}</Link>
      <button className="btn sm ghost" onClick={async () => { const c: any = await api(`/sign-templates/${id}/clone`, { body: {} }); router.push(`/quick-sign/${c.id}`); }}><Copy size={14} /> Clone</button>
      <button className="btn sm ghost" onClick={async () => { if (!confirm("Archive this template? Its submissions stay.")) return; await api(`/sign-templates/${id}`, { method: "DELETE" }); router.push("/quick-sign"); }}><Archive size={14} /> Archive</button>
      <button className="btn sm" onClick={() => sendable ? setSend("self") : blocked()} data-testid="qs-sign-yourself"><PenLine size={14} /> Sign yourself</button>
      <button className="btn sm primary" onClick={() => sendable ? setSend("send") : blocked()} data-testid="qs-send"><Send size={14} /> Send</button>
    </header>
    <Builder tpl={t} onSaved={r => setData?.((o: any) => ({ ...o, roles: r.roles, fields: r.fields, updated_at: (r as any).updated_at }))} />
    {send && <SendDialog tpl={t} selfSign={send === "self"} me={me?.user} onClose={() => setSend(null)} onSent={() => router.push(`/quick-sign/${id}/submissions`)} />}
  </div>;
}
