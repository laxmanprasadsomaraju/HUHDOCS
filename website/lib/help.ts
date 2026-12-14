import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const DIR = join(process.cwd(), "content", "help");

export type Article = { slug: string; title: string; summary: string; category: string; order: number; body: string };

function parse(slug: string, src: string): Article {
  const m = src.match(/^---\n([\s\S]*?)\n---\n?([\s\S]*)$/);
  const fm: Record<string, string> = {};
  if (m) for (const line of m[1].split("\n")) { const i = line.indexOf(":"); if (i > 0) fm[line.slice(0, i).trim()] = line.slice(i + 1).trim().replace(/^"|"$/g, ""); }
  return { slug, title: fm.title ?? slug, summary: fm.summary ?? "", category: fm.category ?? "General", order: Number(fm.order ?? 99), body: m ? m[2] : src };
}

export function allArticles(): Article[] {
  return readdirSync(DIR).filter((f) => f.endsWith(".md")).map((f) => parse(f.replace(/\.md$/, ""), readFileSync(join(DIR, f), "utf8"))).sort((a, b) => a.order - b.order);
}
export function getArticle(slug: string): Article | undefined { return allArticles().find((a) => a.slug === slug); }
