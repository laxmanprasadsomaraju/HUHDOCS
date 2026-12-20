import Link from "next/link";
import { notFound } from "next/navigation";
import { ArrowLeft } from "lucide-react";
import articles from "@/lib/help-articles.json";
import { Markdown } from "@/components/Markdown";

export const dynamicParams = false;
export function generateStaticParams() { return articles.map(a => ({ slug: a.slug })); }

export default async function Article({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = await params; const a = articles.find(x => x.slug === slug);
  if (!a) notFound();
  const more = articles.filter(x => x.category === a.category && x.slug !== a.slug).slice(0, 4);
  return <div className="page" style={{ maxWidth: 780 }}>
    <Link href="/help" className="btn sm ghost mb-8"><ArrowLeft size={14} /> Help centre</Link>
    <div className="tiny muted">{a.category}</div>
    <h1 className="page-title" style={{ margin: "4px 0 6px" }}>{a.title}</h1>
    <p className="muted">{a.summary}</p>
    <article className="help-article"><Markdown source={a.body} /></article>
    {more.length > 0 && <div className="mt-24"><div className="panel-title mb-8">Related</div><ul>{more.map(m => <li key={m.slug}><Link href={`/help/${m.slug}`}>{m.title}</Link></li>)}</ul></div>}
  </div>;
}
