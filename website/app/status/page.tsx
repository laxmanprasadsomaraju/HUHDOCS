import Link from "next/link";
import { PageHero } from "@/components/Blocks";
import { StatusView } from "@/components/StatusView";
import { meta } from "@/lib/meta";

export const metadata = meta("/status/", "Service status", "Live status of Wigmore Doc components, read from the service itself.");

export default function Page() {
  return (
    <>
      <PageHero eyebrow="Status" title="Service status" lead="Read live from the Wigmore Doc service when you open this page, and refreshed every minute." />
      <section className="section">
        <div className="wrap narrow">
          <StatusView />
          <p className="small muted mt-40">Having trouble that isn’t shown here? <Link href="/contact/">Contact us</Link>.</p>
        </div>
      </section>
    </>
  );
}
