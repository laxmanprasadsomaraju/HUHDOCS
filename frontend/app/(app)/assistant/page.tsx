"use client";
import { useState } from "react";
import { Download } from "lucide-react";
import { PageHead } from "@/components/ui";
import { AskPanel } from "@/components/ai/AskPanel";

export default function Assistant() {
  const [q, setQ] = useState("");
  return <div className="page" style={{ maxWidth: 900 }}>
    <PageHead title="AI assistant" sub="Answers come only from your organisation's documents and always show their sources. Prices come from the quote engine, never from AI." />
    <div className="panel panel-body mb-16"><AskPanel /></div>
    <div className="panel panel-body"><div className="panel-title mb-8">AI search export</div>
      <div className="row gap-8"><input className="input" aria-label="Search query" placeholder="e.g. termination for convenience" value={q} onChange={e => setQ(e.target.value)} />
        <a className={`btn ${q.trim() ? "" : "disabled"}`} aria-disabled={!q.trim()} href={q.trim() ? `/api/v1/ai/search/export.csv?q=${encodeURIComponent(q)}` : undefined}><Download size={14} /> Export matching passages (CSV)</a></div>
      <div className="tiny muted mt-8">Ranked passages with document id, title and offset — ready for review in a spreadsheet.</div></div>
  </div>;
}
