import Link from "next/link";
import { notFound } from "next/navigation";
import type { Metadata } from "next";
import { Markdown } from "@/components/Markdown";
import { PageHero } from "@/components/Blocks";
import { meta } from "@/lib/meta";
import { allArticles, getArticle } from "@/lib/help";

export const dynamicParams = false;
export function generateStaticParams() { return allArticles().map((a) => ({ slug: a.slug })); }

export async function generateMetadata({ params }: { params: Promise<{ slug: string }> }): Promise<Metadata> {
  const { slug } = await params; const a = getArticle(slug);
  return a ? meta(`/help/${a.slug}/`, a.title, a.summary) : {};
}

export default async function Page({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params; const a = getArticle(slug);
  if (!a) notFound();
  const others = allArticles().filter((x) => x.slug !== a.slug).slice(0, 5);
  return (
    <>
      <PageHero eyebrow={a.category} title={a.title} lead={a.summary} crumbs={[{ href: "/help/", label: "Help centre" }]} />
      <section className="section tight">
        <div className="wrap" style={{ display: "grid", gap: 48, gridTemplateColumns: "minmax(0, 1fr)" }}>
          <article className="prose"><Markdown source={a.body} /></article>
          <aside aria-labelledby="more-help" className="card" style={{ maxWidth: 720 }}>
            <h2 id="more-help" style={{ fontSize: "1.1rem" }}>More guides</h2>
            <ul className="plain-list mb-0">{others.map((o) => <li key={o.slug}><Link href={`/help/${o.slug}/`}>{o.title}</Link></li>)}</ul>
          </aside>
        </div>
      </section>
    </>
  );
}
