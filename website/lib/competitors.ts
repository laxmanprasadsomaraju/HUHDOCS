// Competitor list prices — ONLY from docs/research/competitor_pricing_2026-12.md.
// Every figure is a published list price as read on the vendor page on RESEARCH_DATE,
// excluding VAT/tax, in the currency the page showed. Do not add figures without a source.
export type PriceRow = { plan: string; annual: string; monthly: string; notes: string };
export type Vendor = { id: string; name: string; currencyNote: string; sources: { label: string; url: string }[]; rows: PriceRow[]; facts: string[] };

export const PANDADOC: Vendor = {
  id: "pandadoc",
  name: "PandaDoc",
  currencyNote: "USD, per seat per month",
  sources: [{ label: "pandadoc.com/pricing", url: "https://www.pandadoc.com/pricing/" }],
  rows: [
    { plan: "Free", annual: "$0", monthly: "$0", notes: "5 documents per month (shared); up to 5 templates" },
    { plan: "Starter", annual: "$19", monthly: "$35", notes: "Unlimited uploads and e-signatures; up to 5 templates; API documents need Usage Credits" },
    { plan: "Business", annual: "$49", monthly: "$65", notes: "Custom quotes, pricing tables, product catalogue, deal rooms, approvals, CRM integrations (Salesforce is a paid add-on). API, bulk send, forms and Zapier/Make consume Usage Credits; overage up to $5 per document if no rate is on the order form" },
    { plan: "Enterprise", annual: "Quote", monthly: "—", notes: "CPQ (add-on), workflow automation, smart content, SSO" },
  ],
  facts: [
    "Annual billing saves “up to 46%” according to the pricing page.",
    "MCP (Claude/ChatGPT) listed in beta on all plans.",
    "14-day trial.",
    "QES and ID verification listed as annual-only.",
  ],
};

export const PROPOSIFY: Vendor = {
  id: "proposify",
  name: "Proposify",
  currencyNote: "USD, per user per month",
  sources: [{ label: "proposify.com/pricing", url: "https://www.proposify.com/pricing" }],
  rows: [
    { plan: "Build", annual: "$39", monthly: "$49", notes: "Unlimited documents and signatures; 1 collaborator; product catalogue and interactive quoting; no API" },
    { plan: "Grow", annual: "$65", monthly: "Not shown", notes: "Approval workflows (price/discount conditions), custom fields, API; 3 collaborators" },
    { plan: "Scale", annual: "Platform fee $12,800/yr incl. 10 users", monthly: "—", notes: "Extra users $780/yr; SSO; multi-workspace; premium integrations (Salesforce)" },
  ],
  facts: [
    "The page also shows a legacy send-limit table (10 / 30 / 75 sends a month) that conflicts with “unlimited documents” on Build; which applies is unclear.",
    "14-day trial, no card. MCP server on Build.",
  ],
};

export const QWILR: Vendor = {
  id: "qwilr",
  name: "Qwilr",
  currencyNote: "USD, per user per month",
  sources: [{ label: "qwilr.com/pricing", url: "https://qwilr.com/pricing/" }],
  rows: [
    { plan: "Starter", annual: "$35", monthly: "$49", notes: "1 user; 40 free automated documents a year on annual billing; pay-as-you-go $2.50 per automated document" },
    { plan: "Growth", annual: "$55", monthly: "Annual only", notes: "Minimum 5 users; 200 free automated documents" },
    { plan: "Scale", annual: "$75", monthly: "Annual only", notes: "Minimum 10 users; 600 free automated documents; Salesforce" },
  ],
  facts: ["Billed in USD (AUD for ANZ); no EUR or GBP prices shown.", "14-day Starter trial, no card. MCP on all plans."],
};

export const DOCUSIGN: Vendor = {
  id: "docusign",
  name: "DocuSign eSignature (Ireland)",
  currencyNote: "EUR, per user per month, billed annually",
  sources: [
    { label: "ecom.docusign.com/plans-and-pricing/esignature (served for Ireland)", url: "https://ecom.docusign.com/plans-and-pricing/esignature" },
    { label: "docusign.com/blog/docusign-plans-and-pricing (US overage prices)", url: "https://www.docusign.com/blog/docusign-plans-and-pricing" },
  ],
  rows: [
    { plan: "Personal", annual: "€9", monthly: "Not shown", notes: "5 envelopes a month, 1 user" },
    { plan: "Standard", annual: "€23", monthly: "Not shown", notes: "100 envelopes per user per year (monthly plans: 10 per user per month)" },
    { plan: "Business Pro", annual: "€38", monthly: "Not shown", notes: "100 envelopes per user per year; bulk send, web forms, payments" },
    { plan: "Enhanced", annual: "Quote", monthly: "—", notes: "Custom limits; SSO; Salesforce" },
  ],
  facts: [
    "QES add-on: €10 per recipient. SMS/WhatsApp delivery from €0.35; ID verification from €2.35 per attempt.",
    "US envelope overage published as $3.00–$6.50 pre-bought or $3.60–$7.80 pay-as-you-go per envelope.",
  ],
};

/** Illustrative annual list cost for 5 seats, from the research's own table (§3.1). */
export const FIVE_SEAT_EXAMPLES = [
  { vendor: "PandaDoc Business", cost: "$2,940", note: "plus usage credits for API, bulk send, forms, Zapier" },
  { vendor: "Proposify Grow", cost: "$3,900", note: "approvals and API" },
  { vendor: "Qwilr Growth", cost: "$3,300", note: "minimum 5 users" },
  { vendor: "DocuSign Business Pro (IE)", cost: "€2,280", note: "e-signature only, 100 envelopes per user per year" },
];
