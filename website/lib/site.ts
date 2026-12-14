// Site-wide configuration. NEXT_PUBLIC_* values are inlined at build time.
const strip = (u: string) => u.replace(/\/+$/, "");

export const APP_URL = strip(process.env.NEXT_PUBLIC_APP_URL || "http://localhost:3000");
export const SITE_URL = strip(process.env.NEXT_PUBLIC_SITE_URL || "http://localhost:4100");

/** Placeholder addresses until the owner configures real mailboxes (see README). */
export const CONTACT_EMAIL_DEFAULT = "hello@wigmore-doc.example";
export const SECURITY_EMAIL_DEFAULT = "security@wigmore-doc.example";
export const CONTACT_EMAIL = process.env.NEXT_PUBLIC_CONTACT_EMAIL || CONTACT_EMAIL_DEFAULT;
export const SECURITY_EMAIL = process.env.NEXT_PUBLIC_SECURITY_EMAIL || SECURITY_EMAIL_DEFAULT;
export const CONTACT_EMAIL_IS_PLACEHOLDER = CONTACT_EMAIL === CONTACT_EMAIL_DEFAULT;
export const SECURITY_EMAIL_IS_PLACEHOLDER = SECURITY_EMAIL === SECURITY_EMAIL_DEFAULT;

export const TRIAL_URL = `${APP_URL}/register?plan=growth&trial=1`;
export const SIGNIN_URL = `${APP_URL}/login`;
export const CONTACT_ENDPOINT = `${APP_URL}/api/v1/public/contact`;
export const STATUS_ENDPOINT = `${APP_URL}/api/v1/public/status`;

export const PRODUCT = "Wigmore Doc";
export const COMPANY = "Huhbyte AI";
export const POSITIONING =
  "Quote, negotiate, sign and invoice — one platform, transparent pricing, no envelope limits, subject to a clearly defined fair-use policy.";

export const RESEARCH_DATE = "2026-12-12";

export type NavLink = { href: string; label: string; desc?: string };

export const FEATURE_LINKS: NavLink[] = [
  { href: "/features/proposals/", label: "Proposals & editor", desc: "Templates, blocks, pricing tables, PDF" },
  { href: "/features/e-signature/", label: "E-signature", desc: "Simple electronic signatures with audit trail" },
  { href: "/features/cpq/", label: "CPQ & quoting", desc: "Rules, bundles, approvals, guided selling" },
  { href: "/features/contracts/", label: "Contract management", desc: "Repository, renewals, obligations" },
  { href: "/features/collaboration/", label: "Collaboration & redlining", desc: "Track changes, comments, co-editing" },
  { href: "/features/ai-mcp/", label: "AI & MCP", desc: "Grounded answers, Claude via MCP" },
];

export const MAIN_NAV: NavLink[] = [
  { href: "/product/", label: "Product tour" },
  { href: "/features/", label: "Features" },
  { href: "/integrations/", label: "Integrations" },
  { href: "/pricing/", label: "Pricing" },
  { href: "/security/", label: "Security" },
  { href: "/help/", label: "Help" },
];

export const FOOTER_NAV: { title: string; links: NavLink[] }[] = [
  { title: "Product", links: [{ href: "/product/", label: "Product tour" }, { href: "/features/", label: "Features overview" }, ...FEATURE_LINKS.map(({ href, label }) => ({ href, label })), { href: "/integrations/", label: "Integrations" }] },
  { title: "Buying", links: [{ href: "/pricing/", label: "Pricing" }, { href: "/pricing/#fair-use", label: "Fair-use policy" }, { href: "/migrate-from-pandadoc/", label: "Migrate from PandaDoc" }, { href: "/compare/pandadoc/", label: "Compare: PandaDoc" }, { href: "/compare/proposify-qwilr-docusign/", label: "Compare: Proposify, Qwilr, DocuSign" }, { href: "/demo/", label: "Book a demo" }] },
  { title: "Trust & support", links: [{ href: "/security/", label: "Security & trust" }, { href: "/status/", label: "Service status" }, { href: "/help/", label: "Help centre" }, { href: "/contact/", label: "Contact" }, { href: "/privacy/", label: "Privacy (draft)" }, { href: "/terms/", label: "Terms (draft)" }] },
];
