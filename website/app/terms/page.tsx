import Link from "next/link";
import { DraftBanner } from "@/components/DraftBanner";
import { PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { COMPANY } from "@/lib/site";
import { pricing } from "@/lib/pricing";

export const metadata = { ...meta("/terms/", "Terms of service (draft)", "Draft terms of service for Wigmore Doc, pending qualified legal review."), robots: { index: false, follow: true } };

export default function Page() {
  return (
    <>
      <DraftBanner />
      <PageHero eyebrow="Legal" title="Terms of service" lead="Draft. An outline of the terms that will govern use of Wigmore Doc." />
      <section className="section tight">
        <div className="wrap prose">
          <h2>1. The service</h2>
          <p>{COMPANY} provides Wigmore Doc, software for creating proposals and quotes, negotiating documents, collecting simple electronic signatures and managing contracts.</p>
          <h2>2. Trial</h2>
          <p>New organisations can try the {pricing.plans.find((p) => p.id === pricing.trial.plan)?.name ?? pricing.trial.plan} plan for {pricing.trial.days} days{pricing.trial.card_required ? "" : " without providing a card"}.</p>
          <h2>3. Plans and fees</h2>
          <p>Fees are per user, in {pricing.currency}, excluding VAT, as shown on the <Link href="/pricing/">pricing page</Link>. Use is subject to the <Link href="/pricing/#fair-use">fair-use policy</Link>.</p>
          <h2>4. Electronic signatures</h2>
          <p>Signatures collected with Wigmore Doc are simple electronic signatures (SES). You are responsible for deciding whether an SES is appropriate for each document. Qualified electronic signatures are not offered.</p>
          <h2>5. Your content</h2>
          <p>Your organisation owns the content it stores in Wigmore Doc. Templates and sample clauses we provide are examples and are not legal advice.</p>
          <h2>6. Still to be completed after legal review</h2>
          <ul>
            <li>Billing, renewal, cancellation and refund terms.</li>
            <li>Acceptable use, suspension and termination.</li>
            <li>Warranties, liability and indemnities.</li>
            <li>Data processing agreement, governing law and jurisdiction.</li>
          </ul>
        </div>
      </section>
    </>
  );
}
