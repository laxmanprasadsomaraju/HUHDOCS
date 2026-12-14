import Link from "next/link";
import { Tour, type TourStep } from "@/components/Tour";
import { CtaBand, PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";

export const metadata = meta("/product/", "Product tour", "A click-through tour of real Wigmore Doc screenshots: from dashboard and editor to quoting, negotiation, signing, contracts and integrations.");

const STEPS: TourStep[] = [
  { id: "dashboard", title: "Start from home", text: "Drafts, documents awaiting signature, approvals waiting and contracts up for renewal, with 30 days of activity." },
  { id: "templates", title: "Pick a template", text: "Start from a template with recipient roles and default signing settings already set." },
  { id: "editor", title: "Write the proposal", text: "Blocks, a cover page, merge fields and live co-editing. The pricing table comes from the quote engine." },
  { id: "quote-builder", title: "Build the quote", text: "The engine calculates discounts, tax, margin and the payment schedule, and flags when a quote needs approval." },
  { id: "track-changes-suggesting", title: "Negotiate terms", text: "Suggesting mode tracks every change by author. Sending is blocked until suggestions are resolved." },
  { id: "redline", title: "Compare versions", text: "Diff any two versions and export a redline PDF; negotiation history stays with the document." },
  { id: "recipient-options", title: "The buyer chooses", text: "Optional items and quantities on the proposal; the server recalculates totals as the buyer changes them." },
  { id: "recipient-needs-approval", title: "Approval when it matters", text: "Changes outside your policy are held for the seller’s approval before the buyer can sign." },
  { id: "signing-page", title: "Sign", text: "Type, draw or upload a signature, consent to electronic records, with the document hash shown." },
  { id: "contracts", title: "Manage the contract", text: "Repository with renewal dates, notice deadlines, obligations and value." },
  { id: "deal-rooms", title: "Share a deal room", text: "Proposal, contract, comments and a mutual action plan behind one link." },
  { id: "workflow-designer", title: "Automate the routine", text: "Triggers, branches, approvals, tasks, emails, CRM updates and webhooks." },
  { id: "integrations", title: "Connect your tools", text: "CRM, storage, messaging, accounting and payment connectors. All are built; verification with live accounts is in progress." },
  { id: "developer-mcp", title: "Bring in Claude", text: "Scoped API keys, webhooks and an MCP server so Claude can work inside your permissions." },
];

export default function Page() {
  return (
    <>
      <PageHero eyebrow="Product tour" title="Product tour" lead={<>Fourteen real screenshots from the running product, in the order a deal moves. Demo data only. Prefer to see it live? <Link href="/demo/">Book a demo</Link>.</>} />
      <section className="section">
        <div className="wrap"><Tour steps={STEPS} /></div>
      </section>
      <CtaBand />
    </>
  );
}
