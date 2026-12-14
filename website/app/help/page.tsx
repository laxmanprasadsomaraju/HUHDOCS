import Link from "next/link";
import { CtaBand, PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { allArticles } from "@/lib/help";

export const metadata = meta("/help/", "Help centre", "Short how-to guides for Wigmore Doc: getting started, proposals, quotes, signing, track changes, contracts, PandaDoc migration, Claude via MCP, SSO and integrations.");

export default function Page() {
  const articles = allArticles();
  const cats = Array.from(new Set(articles.map((a) => a.category)));
  return (
    <>
      <PageHero eyebrow="Support" title="Help centre" lead={<>Short guides to the things people do most in Wigmore Doc. Can’t find what you need? <Link href="/contact/">Contact us</Link>.</>} />
      <section className="section">
        <div className="wrap">
          <ul className="grid g3 plain-list">
            {articles.map((a) => (
              <li key={a.slug}>
                <Link href={`/help/${a.slug}/`} className="card link-card" style={{ height: "100%" }}>
                  <div className="card-kicker">{a.category}</div>
                  <h2 style={{ fontSize: "1.2rem" }}>{a.title}</h2>
                  <p className="small muted">{a.summary}</p>
                </Link>
              </li>
            ))}
          </ul>
          <p className="small muted mt-24">{articles.length} articles in {cats.length} topics.</p>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
