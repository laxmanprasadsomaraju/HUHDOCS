import Link from "next/link";
import { DraftBanner } from "@/components/DraftBanner";
import { PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { COMPANY, CONTACT_EMAIL, CONTACT_EMAIL_IS_PLACEHOLDER } from "@/lib/site";

export const metadata = { ...meta("/privacy/", "Privacy notice (draft)", "Draft privacy notice for the Wigmore Doc website and service, pending qualified legal review."), robots: { index: false, follow: true } };

export default function Page() {
  return (
    <>
      <DraftBanner />
      <PageHero eyebrow="Legal" title="Privacy notice" lead="Draft. How we handle personal data on this website and in the Wigmore Doc service." />
      <section className="section tight">
        <div className="wrap prose">
          <h2>Who we are</h2>
          <p>Wigmore Doc is provided by {COMPANY}. Our registered company details and data-protection contact will be added here after legal review.</p>
          <h2>This website</h2>
          <ul>
            <li><strong>Contact and demo requests.</strong> When you use the <Link href="/contact/">contact form</Link> we receive your name, email, company (optional) and message, and use them only to reply to you.</li>
            <li><strong>Cookies.</strong> This website does not set cookies and does not use analytics or advertising trackers.</li>
            <li><strong>Status page.</strong> The status page asks our service for its current status from your browser; no personal data is sent.</li>
          </ul>
          <h2>The Wigmore Doc service</h2>
          <p>When your organisation uses Wigmore Doc, it decides what documents and personal data to store, and we process that data on its behalf. A data processing agreement is being prepared. The service includes features that support GDPR processes, such as data export, erasure and retention settings.</p>
          <h2>Your rights</h2>
          <p>Under the GDPR you have rights to access, correct, erase, restrict and port your personal data, and to object to processing. You can also complain to a supervisory authority, such as the Data Protection Commission in Ireland.</p>
          <h2>Contact</h2>
          <p>Email <a href={`mailto:${CONTACT_EMAIL}`}>{CONTACT_EMAIL}</a>{CONTACT_EMAIL_IS_PLACEHOLDER && <span className="placeholder-tag">Placeholder — to be configured</span>} or use the <Link href="/contact/">contact form</Link>.</p>
          <h2>Still to be completed after legal review</h2>
          <ul>
            <li>Legal bases for each purpose, retention periods and sub-processors.</li>
            <li>International transfers and hosting location.</li>
            <li>Controller identity and data-protection contact.</li>
          </ul>
        </div>
      </section>
    </>
  );
}
