import Link from "next/link";
import { CtaBand, PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { CATEGORY_ORDER, INTEGRATIONS, INTEGRATION_STATUS } from "@/lib/integrations";

export const metadata = meta("/integrations/", "Integrations", "Wigmore Doc connectors for HubSpot, Salesforce, Pipedrive, Zoho CRM, Xero, QuickBooks, Google Drive, OneDrive, SharePoint, Dropbox, Slack, Microsoft Teams, Stripe, PayPal, Twilio, Stripe Identity and BambooHR, with honest verification status.");

const initials = (n: string) => n.split(/\s+/).map((w) => w[0]).join("").slice(0, 2).toUpperCase();

export default function Page() {
  const groups = CATEGORY_ORDER.map((c) => ({ c, items: INTEGRATIONS.filter((i) => i.category === c) })).filter((g) => g.items.length);
  return (
    <>
      <PageHero eyebrow="Integrations" title="Integrations" lead={`${INTEGRATIONS.length} provider connectors, labelled with their real status.`}>
        <div className="notice info mt-24" role="note">
          <p><strong>What “{INTEGRATION_STATUS}” means.</strong> Each connector is built (OAuth with PKCE where the provider supports it, encrypted credentials, retries, logs and field mapping) and is tested against a mock built from the provider’s published API reference. We are now verifying each one with live provider accounts. Until a connector is verified live, please treat it as not yet proven in your environment.</p>
        </div>
      </PageHero>
      <section className="section" aria-labelledby="providers">
        <div className="wrap">
          <h2 id="providers" className="sr-only">Providers</h2>
          {groups.map((g, gi) => (
            <div key={g.c} className={gi ? "mt-40" : undefined}>
              <h3 id={`cat-${gi}`} className="eyebrow" style={{ fontFamily: "var(--font)" }}>{g.c}</h3>
              <ul className="grid g3 plain-list" aria-labelledby={`cat-${gi}`}>
                {g.items.map((i) => (
                  <li key={i.name} className="card int-card">
                    <span className="monogram" aria-hidden="true">{initials(i.name)}</span>
                    <div>
                      <h4>{i.name}</h4>
                      <p>{i.does}</p>
                      <span className="badge b-warn status-badge">{INTEGRATION_STATUS}</span>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </div>
      </section>
      <section className="section tight alt" aria-labelledby="platform">
        <div className="wrap grid g2">
          <div>
            <h2 id="platform" style={{ fontSize: "1.5rem" }}>Build your own</h2>
            <ul>
              <li>REST API with an OpenAPI description and scoped API keys.</li>
              <li>Outbound webhooks signed with HMAC-SHA256, with retries; use them with Zapier or Make.</li>
              <li>An MCP server for Claude and other MCP clients — see <Link href="/features/ai-mcp/">AI & MCP</Link>.</li>
            </ul>
            <p className="small muted">The API, webhooks and MCP server are covered by our automated test suites.</p>
          </div>
          <div>
            <h2 style={{ fontSize: "1.5rem" }}>Moving from PandaDoc</h2>
            <p>The PandaDoc migration centre imports contacts, products, templates and documents, including signed PDFs. <Link href="/migrate-from-pandadoc/">How it works</Link>.</p>
            <p className="small muted">Live PandaDoc API import has been tested with fixture exports; verification with a live PandaDoc account is in progress.</p>
          </div>
        </div>
      </section>
      <CtaBand title="Want a connector verified first?" text="Tell us which providers matter most to you when you book a demo." />
    </>
  );
}
