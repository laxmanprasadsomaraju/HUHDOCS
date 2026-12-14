import Link from "next/link";
import { Shot } from "@/components/Shot";
import { CtaBand, SectionHead, cap } from "@/components/Blocks";
import { FEATURE_LINKS, TRIAL_URL } from "@/lib/site";
import { meta } from "@/lib/meta";
import { money, pricing } from "@/lib/pricing";

export const metadata = meta("/", "Quote, negotiate, sign and invoice", "Wigmore Doc is quote-to-contract software for Irish and UK SMEs: proposals, CPQ quoting, redlining, e-signature and invoicing on one platform with transparent EUR pricing and no envelope limits, subject to a clearly defined fair-use policy.");

const STEPS = [
  { n: "01", t: "Quote", d: "Build quotes from your product catalogue. Discounts, bundles, taxes, currencies and payment schedules are calculated by a deterministic pricing engine, never typed in by hand." },
  { n: "02", t: "Negotiate", d: "Send a proposal your buyer can adjust within your rules. Redline contract terms in suggesting mode; nothing goes out while changes are pending." },
  { n: "03", t: "Sign", d: "Collect simple electronic signatures in order, in person or on a phone, with a certificate and a hash-chained audit trail." },
  { n: "04", t: "Invoice", d: "Take a deposit through Stripe or PayPal and create a draft invoice in Xero or QuickBooks from the approved quote." },
];

export default function Home() {
  const t = pricing.trial;
  const from = Math.min(...pricing.plans.map((p) => p.annual_per_user_month));
  const fo = pricing.founding_offer;
  return (
    <>
      <section className="hero">
        <div className="wrap">
          <span className="eyebrow">For Irish and UK SMEs</span>
          <h1>Quote, negotiate, sign and invoice — on one platform.</h1>
          <p className="lead">Transparent pricing and no envelope limits, subject to a clearly defined fair-use policy. Built for companies with 1 to 50 people who send priced proposals and need a signature and an invoice at the end.</p>
          <div className="btn-row mt-24">
            <a className="btn primary" href={TRIAL_URL}>Start your {t.days}-day {cap(t.plan)} trial</a>
            <Link className="btn" href="/demo/">Book a demo</Link>
            <Link className="btn link" href="/product/">Take the product tour →</Link>
          </div>
          <ul className="hero-meta" aria-label="Trial terms">
            <li>{t.days}-day {cap(t.plan)} trial</li>
            {!t.card_required && <li>No card required</li>}
            <li>No seat minimum</li>
            <li>Prices in {pricing.currency}, excluding VAT</li>
          </ul>
          <div className="hero-shot"><Shot id="dashboard" priority caption="Real screenshot of the Wigmore Doc home screen, with demo data." /></div>
        </div>
      </section>

      <section className="section alt" aria-labelledby="flow">
        <div className="wrap">
          <SectionHead eyebrow="One path, one record" title="From first quote to paid invoice" id="flow">
            <p>Most small teams stitch together a proposal tool, an e-signature tool and their accounting package. Wigmore Doc keeps the quote, the negotiated terms, the signature and the invoice in one record.</p>
          </SectionHead>
          <ol className="grid g4 plain-list">
            {STEPS.map((s) => (
              <li key={s.n} className="card">
                <div className="card-kicker num">{s.n}</div>
                <h3>{s.t}</h3>
                <p className="muted small">{s.d}</p>
              </li>
            ))}
          </ol>
          <p className="small muted mt-16">Stripe, PayPal, Xero and QuickBooks connectors are built and tested against each provider’s published API; <Link href="/integrations/">verification with live accounts is in progress</Link>.</p>
        </div>
      </section>

      <section className="section" aria-labelledby="highlights">
        <div className="wrap">
          <div className="split feature-row">
            <div>
              <span className="eyebrow">CPQ on the core plan</span>
              <h2 id="highlights">Quoting rules that hold up, at an SME price</h2>
              <p>Bundles, dependencies, discount thresholds and approvals run on the {cap("growth")} plan. Buyers can toggle optional items and change quantities on the proposal; the server recalculates every total and holds anything outside policy for your approval.</p>
              <Link href="/features/cpq/">How quoting works →</Link>
            </div>
            <Shot id="quote-builder" />
          </div>
          <div className="split reverse feature-row">
            <div>
              <span className="eyebrow">Real redlining</span>
              <h2>Negotiate the contract in the document</h2>
              <p>Suggesting mode tracks every insertion and deletion by author. Reviewers accept or reject each change, comments stay anchored to the text, and you can export a redline PDF between any two versions.</p>
              <Link href="/features/collaboration/">Collaboration and redlining →</Link>
            </div>
            <Shot id="track-changes-suggesting" />
          </div>
        </div>
      </section>

      <section className="section alt" aria-labelledby="everything">
        <div className="wrap">
          <SectionHead eyebrow="Features" title="Everything in the quote-to-contract path" id="everything" />
          <div className="grid g3">
            {FEATURE_LINKS.map((f) => (
              <Link key={f.href} href={f.href} className="card link-card">
                <h3>{f.label}</h3>
                <p className="muted small">{f.desc}</p>
                <span className="more">Learn more →</span>
              </Link>
            ))}
          </div>
        </div>
      </section>

      <section className="section" aria-labelledby="pricing-teaser">
        <div className="wrap split">
          <div>
            <span className="eyebrow">Pricing</span>
            <h2 id="pricing-teaser">Per user, in euro, without meters</h2>
            <p>Plans from <strong>{money(from)} per user per month</strong> billed yearly. No envelope caps, no usage credits and no seat minimum; a published <Link href="/pricing/#fair-use">fair-use policy</Link> protects the service.</p>
            {fo.enabled && <p>Founding customers: <strong>{fo.percent_off}% off for {fo.duration_months} months</strong>, for the first {fo.max_organisations} organisations.</p>}
            <div className="btn-row"><Link className="btn" href="/pricing/">See pricing</Link></div>
          </div>
          <div className="table-wrap" tabIndex={0} role="region" aria-label="Table (scrolls sideways on small screens)">
            <table className="t">
              <caption>Per user per month, {pricing.currency}, excluding VAT</caption>
              <thead><tr><th scope="col">Plan</th><th scope="col" className="num">Billed yearly</th><th scope="col" className="num">Billed monthly</th></tr></thead>
              <tbody>
                {pricing.plans.map((p) => (
                  <tr key={p.id}><th scope="row">{p.name}<div className="tiny muted" style={{ fontWeight: 400 }}>{p.for}</div></th><td className="num">{money(p.annual_per_user_month)}</td><td className="num">{money(p.monthly_per_user)}</td></tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section className="section alt" aria-labelledby="plain-facts">
        <div className="wrap">
          <SectionHead eyebrow="Before you buy" title="Plain facts about where we are" id="plain-facts">
            <p>We would rather you hear these from us than discover them later.</p>
          </SectionHead>
          <div className="grid g3">
            <div className="card"><h3>Integrations</h3><p className="small">All 17 provider connectors are built and tested against mocks of each provider’s published API. Verification with live accounts is in progress, provider by provider.</p><Link className="small" href="/integrations/">Integration status →</Link></div>
            <div className="card"><h3>Certifications</h3><p className="small">We hold no SOC 2 or ISO 27001 certification and have not yet had an independent penetration test. Our security page lists the controls that are implemented and tested.</p><Link className="small" href="/security/">Security & trust →</Link></div>
            <div className="card"><h3>Signature level</h3><p className="small">Signatures are simple electronic signatures (SES) with a certificate and tamper-evident audit trail. Qualified electronic signatures (QES) are not offered.</p><Link className="small" href="/features/e-signature/">E-signature →</Link></div>
          </div>
        </div>
      </section>

      <section className="section tight" aria-labelledby="migrate">
        <div className="wrap split">
          <div>
            <span className="eyebrow">Switching</span>
            <h2 id="migrate">Moving from PandaDoc?</h2>
            <p>The migration centre previews every import before it writes anything, maps fields, skips duplicates, resumes failed items and archives your signed PDFs with their SHA-256 hash.</p>
            <Link href="/migrate-from-pandadoc/">How migration works →</Link>
          </div>
          <Shot id="migration-centre" caption="" />
        </div>
      </section>

      <CtaBand />
    </>
  );
}
