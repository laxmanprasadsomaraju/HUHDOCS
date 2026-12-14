import Link from "next/link";
import { ContactForm } from "@/components/ContactForm";
import { PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { SIGNIN_URL } from "@/lib/site";

export const metadata = meta("/contact/", "Contact us", "Contact the Wigmore Doc team with a question or to book a demo.");

export default function Page() {
  return (
    <>
      <PageHero eyebrow="Contact" title="Contact us" lead="Questions about the product, pricing, migration or security? Send us a message and we will reply by email." />
      <section className="section">
        <div className="wrap split" style={{ alignItems: "start" }}>
          <div>
            <h2 style={{ fontSize: "1.4rem" }}>Other routes</h2>
            <ul className="plain-list">
              <li className="mt-8"><Link href="/help/">Help centre</Link> — how-to guides.</li>
              <li className="mt-8"><Link href="/status/">Service status</Link> — current system status.</li>
              <li className="mt-8"><Link href="/security/">Security</Link> — how to report a vulnerability.</li>
              <li className="mt-8"><a href={SIGNIN_URL}>Sign in</a> to your account.</li>
            </ul>
          </div>
          <ContactForm initialKind="contact" />
        </div>
      </section>
    </>
  );
}
