import Link from "next/link";
import type { ReactNode } from "react";
import { TRIAL_URL } from "@/lib/site";
import { pricing } from "@/lib/pricing";

export function PageHero({ eyebrow, title, lead, crumbs, children }: { eyebrow?: string; title: string; lead?: ReactNode; crumbs?: { href: string; label: string }[]; children?: ReactNode }) {
  return (
    <section className="page-hero">
      <div className="wrap">
        {crumbs && (
          <nav aria-label="Breadcrumb" className="crumbs">
            {crumbs.map((c, i) => <span key={c.href}><Link href={c.href}>{c.label}</Link>{i < crumbs.length - 1 ? " / " : " / "}</span>)}
            <span aria-current="page">{title}</span>
          </nav>
        )}
        {eyebrow && <span className="eyebrow">{eyebrow}</span>}
        <h1>{title}</h1>
        {lead && <p className="lead">{lead}</p>}
        {children}
      </div>
    </section>
  );
}

export function CtaBand({ title = "Try Wigmore Doc with your own quotes", text }: { title?: string; text?: string }) {
  const t = pricing.trial;
  return (
    <section className="cta-band" aria-labelledby="cta-title">
      <div className="wrap">
        <h2 id="cta-title">{title}</h2>
        <p className="lead" style={{ color: "#d5e2da" }}>{text ?? `Start a ${t.days}-day trial of the ${cap(t.plan)} plan. ${t.card_required ? "" : "No card required. "}No seat minimum.`}</p>
        <div className="btn-row mt-24">
          <a className="btn primary" href={TRIAL_URL}>Start your {t.days}-day trial</a>
          <Link className="btn" href="/demo/">Book a demo</Link>
        </div>
      </div>
    </section>
  );
}

export const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function SectionHead({ eyebrow, title, children, id }: { eyebrow?: string; title: string; children?: ReactNode; id?: string }) {
  return (
    <div className="section-head">
      {eyebrow && <span className="eyebrow">{eyebrow}</span>}
      <h2 id={id}>{title}</h2>
      {children}
    </div>
  );
}
