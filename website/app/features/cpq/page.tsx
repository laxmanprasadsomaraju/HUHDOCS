import { FeaturePage } from "@/components/FeaturePage";
import { meta } from "@/lib/meta";

const PATH = "/features/cpq/";
export const metadata = meta(PATH, "CPQ & quoting", "Configure-price-quote for SMEs: product catalogue, bundles, dependencies, discounts, taxes, currencies, approval thresholds, guided selling and buyer-selectable options, all calculated by a deterministic engine.");

export default function Page() {
  return (
    <FeaturePage
      path={PATH}
      eyebrow="CPQ & quoting"
      title="CPQ & quoting"
      lead="A deterministic pricing engine behind every quote, so totals, discounts, taxes and payment schedules are right every time — and anything outside policy waits for approval."
      rows={[
        { eyebrow: "Quote builder", title: "Every number comes from the engine", shot: "quote-builder",
          body: <p>Pick products from your catalogue and price books; the engine applies discounts, taxes (inclusive or exclusive), currencies, recurring and one-time charges, annual uplift, deposits and instalments, then shows margin and the payment schedule.</p>,
          points: ["Bundles, dependencies and discount thresholds", "Quote versions with status and approvals", "Guided selling: a questionnaire that maps answers to catalogue products", "The pricing engine is checked against a 130-scenario golden dataset"] },
        { eyebrow: "Buyer options", title: "Let the buyer choose, within your rules", shot: "recipient-options",
          body: <p>Mark lines as optional or let buyers change quantities. The server recalculates the quote as they go; AI never sets a price.</p> },
        { eyebrow: "Approvals", title: "Out-of-policy changes wait for you", shot: "recipient-needs-approval",
          body: <p>If a buyer’s selection breaks a policy, signing is blocked until the seller approves. Accepted terms are frozen and their hash is bound to the signature certificate.</p> },
        { eyebrow: "Pipeline", title: "See value and margin across quotes", shot: "quotes-list",
          body: <p>Monthly recurring revenue, total contract value and margin for every quote, with filters by status. Export the catalogue as CSV.</p> },
      ]}
      limits={[
        "Card payments on acceptance use Stripe; Stripe and PayPal connectors are awaiting verification with live accounts.",
        "Xero and QuickBooks draft invoices are built and awaiting verification with live accounts.",
        "Display formatting in the browser is for reading only; authoritative amounts are the decimal values from the engine.",
      ]}
      plan="Quotes and pricing tables are on every plan. CPQ rules, bundles and approvals are on Growth and Business."
    />
  );
}
