import Link from "next/link";
import { ContactForm } from "@/components/ContactForm";
import { PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { TRIAL_URL } from "@/lib/site";
import { pricing } from "@/lib/pricing";

export const metadata = meta("/demo/", "Book a demo", "Book a walkthrough of Wigmore Doc with your own quoting process: proposals, CPQ, redlining, e-signature and PandaDoc migration.");

export default function Page() {
  return (
    <>
      <PageHero eyebrow="Demo" title="Book a demo" lead="Tell us how you quote today and we will walk you through Wigmore Doc with that process in mind." />
      <section className="section">
        <div className="wrap split" style={{ alignItems: "start" }}>
          <div>
            <h2 style={{ fontSize: "1.4rem" }}>What we can cover</h2>
            <ul className="checks">
              <li>Building a quote with your products, discounts and approval rules</li>
              <li>Negotiating terms with track changes and a redline</li>
              <li>Signing, certificates and the audit trail</li>
              <li>Moving your data from PandaDoc</li>
              <li>Security, SSO and where we are on certifications</li>
            </ul>
            <p className="mt-24">Prefer to explore on your own? <a href={TRIAL_URL}>Start a {pricing.trial.days}-day trial</a> or take the <Link href="/product/">product tour</Link>.</p>
          </div>
          <ContactForm initialKind="demo" />
        </div>
      </section>
    </>
  );
}
