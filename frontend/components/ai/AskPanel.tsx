"use client";
import { useState } from "react";
import { Sparkles, Quote } from "lucide-react";
import { api } from "@/lib/api";

/** Grounded Q&A: every answer shows the passages it cites; ungrounded model output is never shown as an answer. */
export function AskPanel({ documentId, compact }: { documentId?: string; compact?: boolean }) {
  const [q, setQ] = useState(""); const [res, setRes] = useState<any>(null); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const ask = async () => { if (!q.trim()) return; setBusy(true); setErr(null); try { setRes(await api("/ai/ask", { body: { question: q, document_id: documentId } })); } catch (e: any) { setErr(e.message); } finally { setBusy(false); } };
  const render = (text: string) => text.split(/(\[S\d+\])/).map((part, i) => /^\[S\d+\]$/.test(part) ? <a key={i} href={`#cite-${part.slice(1, -1)}`} className="cite-chip">{part.slice(1, -1)}</a> : <span key={i}>{part}</span>);
  return <div data-testid="ask-panel">
    {!compact && <div className="panel-title mb-8 row"><Sparkles size={14} /> Ask {documentId ? "this document" : "your documents"}</div>}
    <div className="row gap-8 mb-8"><input className="input" aria-label="Question" placeholder={documentId ? "e.g. What is the liability cap?" : "e.g. Which contracts are governed by Irish law?"} value={q} onChange={e => setQ(e.target.value)} onKeyDown={e => e.key === "Enter" && ask()} /><button className="btn primary sm" disabled={busy || !q.trim()} onClick={ask}>{busy ? "Thinking…" : "Ask"}</button></div>
    {err && <div className="error-box">{err}</div>}
    {res && <div className="ask-result">
      <div className="ask-answer" data-testid="ask-answer">{render(res.answer)}</div>
      <div className="tiny muted mt-8">{res.grounded ? "Answer written by the model and checked: every sentence cites a passage below." : res.closest ? "No verified answer — the closest passage is shown for you to check." : "Not found in your documents."} · {res.provider === "local" ? "on-server retrieval" : res.provider.replace("self_hosted:", "self-hosted model ")}{res.data_sent_externally ? " · sent to external AI provider" : " · nothing left your servers"}</div>
      {res.model_answer_rejected && <div className="notice tiny mt-8">The model's answer was discarded because it was not supported by the sources ({res.model_answer_rejected.reason}).</div>}
      {res.closest && <div id={`cite-${res.closest.id}`} className="cite-card" data-testid="ask-closest"><div className="tiny muted row gap-4"><Quote size={11} /> Closest passage (not a verified answer) · <a href={`/documents/${res.closest.document_id}`}>{res.closest.title}</a></div><div className="small">{res.closest.text}</div></div>}
      {(res.citations || []).map((c: any) => <div key={c.id} id={`cite-${c.id}`} className="cite-card"><div className="tiny muted row gap-4"><Quote size={11} /> {c.id} · <a href={`/documents/${c.document_id}`}>{c.title}</a></div><div className="small">{c.text}</div></div>)}
    </div>}
  </div>;
}
