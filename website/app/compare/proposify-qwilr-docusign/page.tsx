import Link from "next/link";
import { CtaBand, PageHero, SectionHead } from "@/components/Blocks";
import { SourceNote, VendorTable, WigmoreTable } from "@/components/Compare";
import { meta } from "@/lib/meta";
import { DOCUSIGN, FIVE_SEAT_EXAMPLES, PROPOSIFY, QWILR } from "@/lib/competitors";
import { money, planById } from "@/lib/pricing";
import { RESEARCH_DATE } from "@/lib/site";

export const metadata = meta("/compare/proposify-qwilr-docusign/", "Wigmore Doc, Proposify, Qwilr and DocuSign", `Published list prices for Proposify, Qwilr and DocuSign eSignature (read ${RESEARCH_DATE}) next to Wigmore Doc's pricing, with seat minimums, send limits and envelope caps.`);

export default function Page() {
  const growth = planById("growth");
  const fiveSeat = growth ? growth.annual_per_user_month * 12 * 5 : 0;
  return (
    <>
      <PageHero eyebrow="Compare" title="Wigmore Doc, Proposify, Qwilr and DocuSign" lead="Three popular alternatives, compared on their published list prices and the limits that come with them." crumbs={[{ href: "/pricing/", label: "Pricing" }]} />
      <section className="section">
        <div className="wrap stack">
          <SourceNote />
          <h2 className="mt-40">Wigmore Doc</h2>
          <WigmoreTable />
          <p className="small muted">No seat minimum; no envelope caps or credits, subject to the <Link href="/pricing/#fair-use">fair-use policy</Link>.</p>
          <h2 className="mt-40">Proposify</h2>
          <VendorTable v={PROPOSIFY} />
          <h2 className="mt-40">Qwilr</h2>
          <VendorTable v={QWILR} />
          <h2 className="mt-40">DocuSign eSignature</h2>
          <VendorTable v={DOCUSIGN} />
        </div>
      </section>
      <section className="section alt" aria-labelledby="five">
        <div className="wrap">
          <SectionHead eyebrow="Worked example" title="Five seats for a year, at list price" id="five">
            <p>Annual billing, before add-ons, usage charges or VAT. Currencies are as published and are not converted.</p>
          </SectionHead>
          <div className="table-wrap" tabIndex={0} role="region" aria-label="Table (scrolls sideways on small screens)">
            <table className="t wide">
              <thead><tr><th scope="col">Plan</th><th scope="col" className="num">5 seats, 1 year</th><th scope="col">Notes</th></tr></thead>
              <tbody>
                {growth && <tr><th scope="row">Wigmore Doc {growth.name}</th><td className="num">{money(fiveSeat)}</td><td>CPQ, approvals, redlining, CRM and accounting connectors</td></tr>}
                {FIVE_SEAT_EXAMPLES.filter((e) => !e.vendor.startsWith("PandaDoc")).map((e) => <tr key={e.vendor}><th scope="row">{e.vendor}</th><td className="num">{e.cost}</td><td>{e.note}</td></tr>)}
              </tbody>
            </table>
          </div>
          <p className="source-note mt-16">Competitor totals are list price × 5 seats × 12 months from the sources above, read {RESEARCH_DATE}.</p>
        </div>
      </section>
      <section className="section" aria-labelledby="where">
        <div className="wrap grid g2">
          <div>
            <h2 id="where">What the limits mean in practice</h2>
            <ul>
              <li><strong>Seat minimums:</strong> Qwilr Growth requires 5 users and Scale 10. Wigmore Doc has no seat minimum.</li>
              <li><strong>Envelopes:</strong> DocuSign Standard and Business Pro include 100 envelopes per user per year, with published overage prices. Wigmore Doc has no envelope caps, subject to fair use.</li>
              <li><strong>Automated documents:</strong> Qwilr charges $2.50 per automated document beyond the included allowance.</li>
              <li><strong>API and approvals:</strong> Proposify includes the API and approval workflows from Grow.</li>
            </ul>
          </div>
          <div>
            <h2>Where they are ahead</h2>
            <ul>
              <li>DocuSign offers QES as an add-on (€10 per recipient on the Irish page). Wigmore Doc offers simple electronic signatures only.</li>
              <li>All three are established vendors. Wigmore Doc is new, has no SOC 2 or ISO 27001 certification and has not yet had an independent penetration test.</li>
              <li>Our integrations are built but still being verified with live accounts.</li>
            </ul>
            <p>See also <Link href="/compare/pandadoc/">Wigmore Doc and PandaDoc</Link>.</p>
          </div>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
