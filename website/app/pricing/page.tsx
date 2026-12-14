import Link from "next/link";
import { PricingTable } from "@/components/PricingTable";
import { CtaBand, PageHero, SectionHead, cap } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { PASS_THROUGH_LABELS, money, pricing } from "@/lib/pricing";
import { TRIAL_URL } from "@/lib/site";

export const metadata = meta("/pricing/", "Pricing", "Wigmore Doc pricing in EUR per user: Starter, Growth and Business plans, monthly or yearly, a 14-day Growth trial with no card, no seat minimum, no envelope caps and a published fair-use policy.");

const fmt = (n: number) => n.toLocaleString("en-IE");

export default function Page() {
  const t = pricing.trial; const fu = pricing.fair_use; const fo = pricing.founding_offer; const pt = pricing.pass_through;
  return (
    <>
      <PageHero eyebrow="Pricing" title="Pricing" lead="Per user, in euro, with no envelope caps, no usage credits and no seat minimum. Sending is covered by a clearly defined fair-use policy.">
        <ul className="hero-meta" aria-label="Trial terms">
          <li>{t.days}-day {cap(t.plan)} trial</li>
          {!t.card_required && <li>No card required</li>}
          <li>No seat minimum</li>
        </ul>
      </PageHero>

      <section className="section" aria-labelledby="plans-title">
        <div className="wrap">
          <h2 id="plans-title" className="sr-only">Plans</h2>
          <PricingTable />
        </div>
      </section>

      {fo.enabled && (
        <section className="section tight alt" aria-labelledby="founding">
          <div className="wrap split">
            <div>
              <span className="eyebrow">Founding customers</span>
              <h2 id="founding">{fo.percent_off}% off for your first {fo.duration_months} months</h2>
              <p>For the first {fo.max_organisations} organisations that become paying customers. For example, {pricing.plans.filter((p) => p.highlight).map((p) => <span key={p.id}>{p.name} billed yearly would be {money(Math.round(p.annual_per_user_month * (100 - fo.percent_off)) / 100)} per user per month during the offer period</span>)}.</p>
            </div>
            <div className="btn-row"><a className="btn primary" href={TRIAL_URL}>Start your trial</a><Link className="btn" href="/demo/">Ask about the offer</Link></div>
          </div>
        </section>
      )}

      <section className="section" aria-labelledby="fair-use-title" id="fair-use">
        <div className="wrap">
          <SectionHead eyebrow="Fair-use policy" title="What “no envelope limits” means" id="fair-use-title">
            <p>We do not cap envelopes or sell usage credits. To protect the service for everyone, these fair-use limits apply. They are per organisation per month and scale with the number of seats you pay for.</p>
          </SectionHead>
          <div className="table-wrap" tabIndex={0} role="region" aria-label="Table (scrolls sideways on small screens)">
            <table className="t" data-testid="fair-use-table">
              <caption>Fair-use limits by plan</caption>
              <thead><tr><th scope="col">Limit</th>{pricing.plans.map((p) => <th key={p.id} scope="col" className="num">{p.name}</th>)}</tr></thead>
              <tbody>
                <tr><th scope="row">Documents sent, per seat per month</th>{pricing.plans.map((p) => <td key={p.id} className="num">{fmt(fu.documents_sent_per_seat_month)}</td>)}</tr>
                <tr><th scope="row">AI requests, per seat per month</th>{pricing.plans.map((p) => { const v = fu.ai_requests_per_seat_month[p.id] ?? 0; return <td key={p.id} className="num">{v === 0 ? "Not included" : fmt(v)}</td>; })}</tr>
                <tr><th scope="row">Storage, per seat</th>{pricing.plans.map((p) => <td key={p.id} className="num">{fmt(fu.storage_gb_per_seat)} GB</td>)}</tr>
                <tr><th scope="row">API requests per minute</th>{pricing.plans.map((p) => <td key={p.id} className="num">{fmt(fu.api_requests_per_minute[p.id] ?? 0)}</td>)}</tr>
              </tbody>
            </table>
          </div>
          <p className="small muted mt-16">Example: an organisation with 5 seats can send up to {fmt(fu.documents_sent_per_seat_month * 5)} documents a month and store up to {fmt(fu.storage_gb_per_seat * 5)} GB. There are no per-document overage fees.</p>
        </div>
      </section>

      <section className="section alt" aria-labelledby="passthrough">
        <div className="wrap grid g2">
          <div>
            <h2 id="passthrough">Pass-through costs</h2>
            <p>A few signer checks cost us money per use with a third-party provider. We charge these at the provider’s cost plus {pt.markup_percent}%, and nothing else is metered.</p>
            <ul>
              {pt.items.map((id) => { const l = PASS_THROUGH_LABELS[id] ?? { label: id }; return <li key={id}><strong>{l.label}</strong>{l.note ? <> — {l.note}</> : null}</li>; })}
            </ul>
            <p className="small muted">The SMS and ID-check connectors are built and awaiting verification with live accounts.</p>
          </div>
          <div>
            <h2>Questions</h2>
            <h3 style={{ fontSize: "1.1rem" }}>Do I need a card to start the trial?</h3>
            <p>{t.card_required ? "Yes." : "No."} The trial runs for {t.days} days on the {cap(t.plan)} plan.</p>
            <h3 style={{ fontSize: "1.1rem" }}>Is there a minimum number of seats?</h3>
            <p>No. You can buy a single seat on any plan.</p>
            <h3 style={{ fontSize: "1.1rem" }}>Are prices shown with VAT?</h3>
            <p>No. Prices are in {pricing.currency} and exclude VAT.</p>
            <h3 style={{ fontSize: "1.1rem" }}>How do you compare with other tools?</h3>
            <p>See our comparisons with <Link href="/compare/pandadoc/">PandaDoc</Link> and with <Link href="/compare/proposify-qwilr-docusign/">Proposify, Qwilr and DocuSign</Link>, built from their published list prices.</p>
          </div>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
