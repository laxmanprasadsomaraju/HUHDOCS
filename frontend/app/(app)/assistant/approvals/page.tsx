"use client";
// Approvals requested by AI agents (MCP human-approval mode). Only a signed-in person can decide;
// each approval covers one exact action and expires after 15 minutes.
import { useState } from "react";
import { Bot, Check, X } from "lucide-react";
import { api, ago, fmtDateTime } from "@/lib/api";
import { useApi, PageHead, Empty, Loading, useToast, Status } from "@/components/ui";

export default function AgentApprovals() {
  const toast = useToast();
  const [filter, setFilter] = useState<"pending" | "">("pending");
  const { data, loading, reload } = useApi<any[]>(`/agent-approvals${filter ? `?status=${filter}` : ""}`, [filter]);
  const highlight = typeof window !== "undefined" ? new URLSearchParams(window.location.search).get("id") : null;
  const decide = async (id: string, decision: "approved" | "rejected") => { try { await api(`/agent-approvals/${id}/decision`, { body: { decision } }); toast(decision === "approved" ? "Approved — the agent can now run this exact action once" : "Rejected"); reload(); } catch (e: any) { toast(e.message, true); } };
  return <div className="page">
    <PageHead title="Agent approvals" sub="Actions an AI agent wants to take on your behalf. Nothing happens until you approve, and an approval covers only the exact action shown." />
    <div className="toolbar"><div className="seg"><button className={filter === "pending" ? "on" : ""} onClick={() => setFilter("pending")}>Pending</button><button className={filter === "" ? "on" : ""} onClick={() => setFilter("")}>All</button></div></div>
    {loading ? <Loading /> : !data?.length ? <div className="panel"><Empty icon={<Bot />} title="No requests" body="When an agent connected through MCP needs approval, it appears here." /></div> :
      <div className="col gap-12">{data.map(r => <div key={r.id} className="panel panel-body" style={r.id === highlight ? { borderColor: "var(--accent)" } : undefined} data-testid="agent-approval">
        <div className="row between wrap gap-8"><div className="row gap-8"><Bot size={16} /><strong className="mono">{r.tool}</strong><Status s={r.status} /></div><span className="tiny muted">requested {ago(r.created_at)} · expires {fmtDateTime(r.expires_at)}</span></div>
        <pre className="mt-8 small" style={{ whiteSpace: "pre-wrap", background: "var(--sunken)", padding: 12, borderRadius: 6 }}>{r.summary}</pre>
        {r.status === "pending" && <div className="row gap-8 mt-8"><button className="btn primary sm" onClick={() => decide(r.id, "approved")}><Check size={14} /> Approve this action</button><button className="btn sm" onClick={() => decide(r.id, "rejected")}><X size={14} /> Reject</button></div>}
      </div>)}</div>}
  </div>;
}
