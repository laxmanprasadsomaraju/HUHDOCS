import type { Vendor } from "@/lib/competitors";
import { RESEARCH_DATE } from "@/lib/site";
import { money, pricing } from "@/lib/pricing";

export function SourceNote() {
  return (
    <div className="notice info" role="note">
      <p><strong>About these figures.</strong> Competitor figures are published list prices as shown on each vendor’s own pricing page when we read it on {RESEARCH_DATE} (the copy we read may have been up to a week older). They exclude VAT and tax, are shown in the currency the page used, and are not converted. Vendors change prices and packaging; check the linked page before deciding. Negotiated discounts, add-ons and usage charges are not included unless stated.</p>
    </div>
  );
}

export function VendorTable({ v }: { v: Vendor }) {
  return (
    <div className="stack">
      <div className="table-wrap" tabIndex={0} role="region" aria-label="Table (scrolls sideways on small screens)">
        <table className="t wide">
          <caption>{v.name} — published list prices ({v.currencyNote})</caption>
          <thead><tr><th scope="col">Plan</th><th scope="col" className="num">Billed annually</th><th scope="col" className="num">Billed monthly</th><th scope="col">What the page says</th></tr></thead>
          <tbody>{v.rows.map((r) => <tr key={r.plan}><th scope="row">{r.plan}</th><td className="num">{r.annual}</td><td className="num">{r.monthly}</td><td>{r.notes}</td></tr>)}</tbody>
        </table>
      </div>
      {v.facts.length > 0 && <ul className="small">{v.facts.map((f) => <li key={f}>{f}</li>)}</ul>}
      <p className="source-note">Source{v.sources.length > 1 ? "s" : ""}: {v.sources.map((s, i) => <span key={s.url}>{i > 0 && "; "}<a href={s.url} rel="noopener nofollow">{s.label}</a></span>)} — read {RESEARCH_DATE}.</p>
    </div>
  );
}

export function WigmoreTable() {
  return (
    <div className="table-wrap" tabIndex={0} role="region" aria-label="Table (scrolls sideways on small screens)">
      <table className="t wide">
        <caption>Wigmore Doc — list prices ({pricing.currency}, per user per month, excluding VAT)</caption>
        <thead><tr><th scope="col">Plan</th><th scope="col" className="num">Billed yearly</th><th scope="col" className="num">Billed monthly</th><th scope="col">For</th></tr></thead>
        <tbody>{pricing.plans.map((p) => <tr key={p.id}><th scope="row">{p.name}</th><td className="num">{money(p.annual_per_user_month)}</td><td className="num">{money(p.monthly_per_user)}</td><td>{p.for}</td></tr>)}</tbody>
      </table>
    </div>
  );
}
