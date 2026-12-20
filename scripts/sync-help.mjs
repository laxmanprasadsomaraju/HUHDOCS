// Bundles the help centre articles (website/content/help/*.md, the single source) into
// frontend/lib/help-articles.json for the in-app Help pages. Run after editing an article:
//   node scripts/sync-help.mjs
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dir = join(root, "website", "content", "help");
const out = readdirSync(dir).filter(f => f.endsWith(".md")).sort().map(f => {
  const src = readFileSync(join(dir, f), "utf8"); const m = src.match(/^---\n([\s\S]*?)\n---\n?([\s\S]*)$/); const fm = {};
  if (m) for (const line of m[1].split("\n")) { const i = line.indexOf(":"); if (i > 0) fm[line.slice(0, i).trim()] = line.slice(i + 1).trim().replace(/^"|"$/g, ""); }
  return { slug: f.replace(/\.md$/, ""), title: fm.title ?? f, summary: fm.summary ?? "", category: fm.category ?? "General", order: Number(fm.order ?? 99), body: m ? m[2] : src };
}).sort((a, b) => a.order - b.order || a.title.localeCompare(b.title));
writeFileSync(join(root, "frontend", "lib", "help-articles.json"), JSON.stringify(out, null, 1) + "\n");
console.log(`help-articles.json: ${out.length} articles`);
