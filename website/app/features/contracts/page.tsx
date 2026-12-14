import { FeaturePage } from "@/components/FeaturePage";
import { meta } from "@/lib/meta";

const PATH = "/features/contracts/";
export const metadata = meta(PATH, "Contract management", "A contract repository with renewal tracking, notice deadlines, obligations, AI-assisted data extraction with human confirmation, deal rooms, forms and workflows.");

export default function Page() {
  return (
    <FeaturePage
      path={PATH}
      eyebrow="Contract management"
      title="Contract management"
      lead="After signature, the contract lives on: renewal dates, notice deadlines and obligations in one repository, with alerts before anything lapses."
      rows={[
        { eyebrow: "Repository", title: "Every contract, with the dates that matter", shot: "contracts",
          body: <p>Track counterparty, status, effective and expiry dates, notice deadlines, value and auto-renewal. A renewal pipeline shows what is coming up.</p>,
          points: ["Renewal and expiry alerts", "Obligations and amendments", "Import existing contracts and extract key data; extracted values show their source excerpt and need human confirmation"] },
        { eyebrow: "Deal rooms", title: "One link for the buyer", shot: "deal-rooms",
          body: <p>Share proposals, contracts, comments, a mutual action plan, signing and payment through one secure buyer portal, with optional passcode and download restrictions.</p> },
        { eyebrow: "Automation", title: "Workflows for the routine steps", shot: "workflow-designer",
          body: <p>Design workflows with triggers, branches, delays, approvals, tasks, emails, CRM updates and webhooks. Test mode, versioning, per-step logs and cancellation are built in.</p> },
        { eyebrow: "Reporting", title: "Reports on your own data", shot: "reports",
          body: <p>KPIs, dashboards shared by role, a report builder with nested filters and calculated fields, and CSV or XLSX export.</p> },
      ]}
      limits={[
        "Watermarks and download restrictions in deal rooms cannot stop screenshots, photos or copying from the screen.",
        "Remote online notarisation is not offered.",
        "Data is stored in a single region at present.",
      ]}
      plan="Deal rooms, forms, workflows and renewals are on Growth and Business. Audit-trail CSV export is on Business."
    />
  );
}
