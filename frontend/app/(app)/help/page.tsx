import Link from "next/link";
import articles from "@/lib/help-articles.json";

// In-app help centre. Articles come from website/content/help (single source), bundled by scripts/sync-help.mjs.
export default function Help() {
  const cats = [...new Set(articles.map(a => a.category))];
  return <div className="page" style={{ maxWidth: 900 }}>
    <div className="page-head"><div><h1 className="page-title">Help centre</h1><div className="page-sub">{articles.length} guides for every part of Wigmore Doc</div></div></div>
    {cats.map(c => <section key={c} className="mb-16"><h2 className="panel-title mb-8">{c}</h2>
      <div className="qs-cards">{articles.filter(a => a.category === c).map(a => <Link key={a.slug} href={`/help/${a.slug}`} className="qs-card" style={{ textDecoration: "none", color: "inherit" }} data-testid="help-article">
        <strong>{a.title}</strong><div className="small muted mt-4">{a.summary}</div></Link>)}</div></section>)}
  </div>;
}
