// Typed access to config/pricing.json, copied to lib/generated/ by scripts/sync-pricing.mjs.
// Never hard-code a price in a component: read it from here.
import raw from "./generated/pricing.json";

export type PlanId = "starter" | "growth" | "business" | string;
export type Plan = {
  id: PlanId; name: string; annual_per_user_month: number; monthly_per_user: number;
  for: string; features: string[]; highlight?: boolean;
};
export type PricingConfig = {
  currency: string;
  trial: { plan: string; days: number; card_required: boolean };
  seat_minimum: number;
  plans: Plan[];
  fair_use: {
    documents_sent_per_seat_month: number;
    ai_requests_per_seat_month: Record<string, number>;
    storage_gb_per_seat: number;
    api_requests_per_minute: Record<string, number>;
  };
  pass_through: { markup_percent: number; items: string[] };
  founding_offer: { enabled: boolean; percent_off: number; duration_months: number; max_organisations: number };
};

export const pricing = raw as unknown as PricingConfig;

/** Human labels for feature ids used in pricing.json (copy only; no prices). */
export const FEATURE_LABELS: Record<string, string> = {
  proposals_quotes: "Proposals and quotes",
  templates: "Templates and content library",
  pricing_tables: "Pricing tables calculated by the quote engine",
  esign_ses: "Unlimited e-signatures (simple electronic signature), subject to fair use",
  payments: "Payments on acceptance (Stripe, PayPal)",
  storage_export: "Signed-PDF export to Google Drive, OneDrive, SharePoint, Dropbox",
  cpq_rules_approvals: "CPQ rules, bundles and discount approvals",
  track_changes: "Track changes, redlining and anchored comments",
  deal_rooms: "Deal rooms",
  forms: "Web forms",
  workflows: "Workflow automation",
  crm: "CRM: HubSpot, Salesforce, Pipedrive, Zoho CRM",
  accounting: "Xero and QuickBooks draft invoices",
  renewals: "Contract repository and renewal alerts",
  ai_assistant: "Grounded AI assistant with citations",
  mcp: "MCP server for Claude",
  migration: "PandaDoc migration centre",
  sso: "Single sign-on (OIDC and SAML 2.0)",
  security_policy: "Security policy: IP allow-list, enforced MFA, session length",
  audit_export: "Audit trail CSV export",
  api_high_limits: "Higher API rate limits",
  priority_support: "Priority support",
};

export const PASS_THROUGH_LABELS: Record<string, { label: string; note?: string }> = {
  sms_otp: { label: "SMS one-time passcodes for signers" },
  id_verification: { label: "Signer ID verification" },
  qes: { label: "Qualified electronic signatures (QES)", note: "Not offered today. Would be available only after a qualified trust service provider is contracted and integrated." },
};

export const currencySymbol = (c: string) => ({ EUR: "€", GBP: "£", USD: "$" } as Record<string, string>)[c] ?? `${c} `;
export const money = (n: number) => `${currencySymbol(pricing.currency)}${Number.isInteger(n) ? n : n.toFixed(2)}`;

export const planById = (id: string) => pricing.plans.find((p) => p.id === id);
export const trialPlan = () => planById(pricing.trial.plan);
export const featureLabel = (id: string) => FEATURE_LABELS[id] ?? id.replace(/_/g, " ");

/** Features a plan adds over the previous plan in the list. */
export function addedFeatures(index: number): string[] {
  const p = pricing.plans[index];
  if (index === 0) return p.features;
  const prev = new Set(pricing.plans[index - 1].features);
  return p.features.filter((f) => !prev.has(f));
}
