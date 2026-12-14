import Link from "next/link";
import type { ReactNode } from "react";
import { Shot } from "./Shot";
import { CtaBand, PageHero } from "./Blocks";
import type { ScreenId } from "@/lib/screens";
import { FEATURE_LINKS } from "@/lib/site";

export type Row = { eyebrow?: string; title: string; body: ReactNode; points?: string[]; shot: ScreenId; caption?: string; phone?: boolean };

export function FeaturePage({ path, eyebrow, title, lead, rows, limits, plan }: { path: string; eyebrow: string; title: string; lead: ReactNode; rows: Row[]; limits: ReactNode[]; plan: ReactNode }) {
  return (
    <>
      <PageHero eyebrow={eyebrow} title={title} lead={lead} crumbs={[{ href: "/features/", label: "Features" }]} />
      <section className="section">
        <div className="wrap">
          {rows.map((r, i) => (
            <div key={r.title} className={`split feature-row${i % 2 ? " reverse" : ""}`}>
              <div>
                {r.eyebrow && <span className="eyebrow">{r.eyebrow}</span>}
                <h2>{r.title}</h2>
                <div>{r.body}</div>
                {r.points && <ul className="checks">{r.points.map((p) => <li key={p}>{p}</li>)}</ul>}
              </div>
              <Shot id={r.shot} caption={r.caption} phone={r.phone} />
            </div>
          ))}
        </div>
      </section>
      <section className="section alt" aria-labelledby="limits">
        <div className="wrap grid g2">
          <div>
            <h2 id="limits">Limits worth knowing</h2>
            <ul>{limits.map((l, i) => <li key={i}>{l}</li>)}</ul>
          </div>
          <div>
            <h2>Plans</h2>
            <p>{plan}</p>
            <Link href="/pricing/">Compare plans →</Link>
            <h3 className="mt-40" style={{ fontSize: "1.1rem" }}>More features</h3>
            <ul className="plain-list">{FEATURE_LINKS.filter((f) => f.href !== path).map((f) => <li key={f.href}><Link href={f.href}>{f.label}</Link></li>)}</ul>
          </div>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
