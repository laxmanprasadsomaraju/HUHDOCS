"use client";
// First-run checklist. Each step's state comes from real data on the server (/onboarding).
import Link from "next/link";
import { CheckCircle2, Circle, X } from "lucide-react";
import { api } from "@/lib/api";
import { useApi } from "@/components/ui";

const HELP = process.env.NEXT_PUBLIC_HELP_URL || "/help";

export function OnboardingChecklist() {
  const { data, reload } = useApi<any>("/onboarding");
  if (!data || data.dismissed || data.done === data.total) return null;
  const next = data.steps.find((s: any) => !s.done);
  return <div className="panel mb-16" data-testid="onboarding">
    <div className="panel-head">
      <span className="panel-title">Get set up · {data.done} of {data.total}</span>
      <button className="btn ghost icon" aria-label="Hide checklist" onClick={async () => { await api("/onboarding/dismiss", { body: {} }); reload(); }}><X size={14} /></button>
    </div>
    <div className="panel-body">
      <div className="bar mb-16" aria-hidden><span style={{ width: `${Math.round((data.done / data.total) * 100)}%` }} /></div>
      <ol className="onboarding-steps">
        {data.steps.map((s: any) => <li key={s.key} className={s.done ? "done" : s.key === next?.key ? "next" : ""}>
          {s.done ? <CheckCircle2 size={16} aria-label="done" /> : <Circle size={16} aria-label="not done" />}
          {s.done ? <span>{s.title}</span> : <Link href={s.href}>{s.title}</Link>}
          {!s.done && <a className="tiny muted" href={`${HELP}/${s.help}`} target="_blank" rel="noreferrer">How?</a>}
        </li>)}
      </ol>
    </div>
  </div>;
}
