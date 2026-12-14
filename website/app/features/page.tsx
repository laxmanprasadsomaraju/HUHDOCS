import Link from "next/link";
import { CtaBand, PageHero, SectionHead } from "@/components/Blocks";
import { Shot } from "@/components/Shot";
import { meta } from "@/lib/meta";
import { FEATURE_LINKS } from "@/lib/site";

export const metadata = meta("/features/", "Features", "An overview of Wigmore Doc: proposals and editor, e-signature, CPQ and quoting, contract management, collaboration and redlining, AI and MCP, integrations and the PandaDoc migration centre.");

const MORE = [
  { t: "Forms", d: "Public web forms with responses exported to CSV." },
  { t: "Deal rooms", d: "A buyer portal with documents, comments, milestones, signing and payment." },
  { t: "Workflows", d: "Visual designer with branches, delays, retries, test mode and per-step logs." },
  { t: "Reports", d: "Dashboards, a report builder with calculated fields, CSV and XLSX export." },
  { t: "Roles and workspaces", d: "Five roles, team workspaces, scoped API keys." },
  { t: "Single sign-on", d: "OIDC and SAML 2.0 with just-in-time accounts, enforced MFA and IP allow-lists." },
  { t: "Webhooks and API", d: "REST API with OpenAPI, HMAC-signed webhooks with retries, idempotency keys." },
  { t: "Exports", d: "Signed PDFs, bulk ZIP with manifest, DOCX, audit and catalogue CSV." },
];

export default function Page() {
  return (
    <>
      <PageHero eyebrow="Features" title="Features" lead="Everything a small team needs between the first quote and the paid invoice, in one product." />
      <section className="section">
        <div className="wrap">
          <div className="grid g3">
            {FEATURE_LINKS.map((f) => (
              <Link key={f.href} href={f.href} className="card link-card"><h2 style={{ fontSize: "1.3rem" }}>{f.label}</h2><p className="muted small">{f.desc}</p><span className="more">Learn more →</span></Link>
            ))}
          </div>
        </div>
      </section>
      <section className="section alt" aria-labelledby="also">
        <div className="wrap">
          <SectionHead eyebrow="Also included" title="Around the core" id="also" />
          <div className="grid g4">{MORE.map((m) => <div key={m.t} className="card"><h3 style={{ fontSize: "1.1rem" }}>{m.t}</h3><p className="small muted">{m.d}</p></div>)}</div>
          <p className="small muted mt-24">Which plan includes what is on the <Link href="/pricing/">pricing page</Link>. Connector status is on the <Link href="/integrations/">integrations page</Link>.</p>
        </div>
      </section>
      <section className="section" aria-labelledby="mobile">
        <div className="wrap split">
          <div>
            <span className="eyebrow">On the go</span>
            <h2 id="mobile">Recipients can review and sign on a phone</h2>
            <p>The recipient view adapts to small screens, including optional items and the signature panel. The app has a mobile navigation drawer and light and dark themes.</p>
          </div>
          <Shot id="recipient-mobile" phone />
        </div>
      </section>
      <CtaBand />
    </>
  );
}
