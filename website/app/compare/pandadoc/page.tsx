import Link from "next/link";
import { CtaBand, PageHero, SectionHead } from "@/components/Blocks";
import { SourceNote, VendorTable, WigmoreTable } from "@/components/Compare";
import { meta } from "@/lib/meta";
import { PANDADOC } from "@/lib/competitors";
import { money, planById, pricing } from "@/lib/pricing";
import { RESEARCH_DATE } from "@/lib/site";

export const metadata = meta("/compare/pandadoc/", "Wigmore Doc and PandaDoc", `How Wigmore Doc compares with PandaDoc on published list prices (read ${RESEARCH_DATE}), usage limits, quoting, redlining, SSO and migration — including where PandaDoc is ahead.`);

export default function Page() {
  const growth = planById("growth"); const business = planById("business");
  return (
    <>
      <PageHero eyebrow="Compare" title="Wigmore Doc and PandaDoc" lead="PandaDoc is the best-known proposal tool. Here is how the two compare on published prices and packaging — including where PandaDoc is ahead." crumbs={[{ href: "/pricing/", label: "Pricing" }]} />
      <section className="section">
        <div className="wrap stack">
          <SourceNote />
          <h2 className="mt-40">PandaDoc’s published prices</h2>
          <VendorTable v={PANDADOC} />
          <h2 className="mt-40">Wigmore Doc’s prices</h2>
          <WigmoreTable />
          <p className="small muted">Wigmore Doc: no envelope caps or usage credits, subject to the <Link href="/pricing/#fair-use">fair-use policy</Link>; no seat minimum; {pricing.trial.days}-day trial without a card.</p>
        </div>
      </section>
      <section className="section alt" aria-labelledby="packaging">
        <div className="wrap">
          <SectionHead eyebrow="Packaging" title="Where the differences are" id="packaging" />
          <div className="table-wrap" tabIndex={0} role="region" aria-label="Table (scrolls sideways on small screens)">
            <table className="t wide">
              <thead><tr><th scope="col">Topic</th><th scope="col">PandaDoc (per its pricing page)</th><th scope="col">Wigmore Doc</th></tr></thead>
              <tbody>
                <tr><th scope="row">Quotes and CPQ</th><td>Custom quotes on Business; CPQ is an Enterprise add-on</td><td>CPQ rules, bundles and approvals on Growth ({growth && money(growth.annual_per_user_month)} billed yearly)</td></tr>
                <tr><th scope="row">Usage limits</th><td>API, bulk send, forms and Zapier/Make consume Usage Credits; overage up to $5 per document</td><td>No envelope caps or credits; published fair-use limits</td></tr>
                <tr><th scope="row">SSO</th><td>Enterprise</td><td>Business ({business && money(business.annual_per_user_month)} billed yearly), OIDC and SAML 2.0</td></tr>
                <tr><th scope="row">Salesforce</th><td>Paid add-on</td><td>Included with the CRM connectors on Growth and Business (verification with live accounts in progress)</td></tr>
                <tr><th scope="row">Billing currency</th><td>USD on the page we read</td><td>{pricing.currency}</td></tr>
                <tr><th scope="row">Migration</th><td>—</td><td>Built-in <Link href="/migrate-from-pandadoc/">PandaDoc migration centre</Link></td></tr>
              </tbody>
            </table>
          </div>
        </div>
      </section>
      <section className="section" aria-labelledby="ahead">
        <div className="wrap grid g2">
          <div>
            <h2 id="ahead">Where PandaDoc is ahead</h2>
            <ul>
              <li>A free plan (5 documents a month). Wigmore Doc has a trial, not a free plan.</li>
              <li>QES and ID verification are listed on PandaDoc’s pricing page (annual plans). Wigmore Doc offers simple electronic signatures only.</li>
              <li>An established vendor with a long track record. Wigmore Doc is new, holds no SOC 2 or ISO 27001 certification and has not yet had an independent penetration test.</li>
              <li>Our integrations are built but still being verified with live accounts.</li>
            </ul>
          </div>
          <div>
            <h2>Before you switch</h2>
            <p>Check your PandaDoc renewal date and notice period, export your data, and try the <Link href="/migrate-from-pandadoc/">migration preview</Link> during your trial — it writes nothing until you import.</p>
            <p>Read our <Link href="/security/">security and trust page</Link> for what is and is not in place today.</p>
          </div>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
