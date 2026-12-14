import type { MetadataRoute } from "next";
import { ROUTES } from "@/lib/routes";
import { allArticles } from "@/lib/help";
import { SITE_URL } from "@/lib/site";

export const dynamic = "force-static";

export default function sitemap(): MetadataRoute.Sitemap {
  const paths = [...ROUTES.map((r) => r.path), ...allArticles().map((a) => `/help/${a.slug}/`)];
  return paths.map((p) => ({ url: `${SITE_URL}${p}`, changeFrequency: "monthly", priority: p === "/" ? 1 : p.startsWith("/help/") ? 0.5 : 0.8 }));
}
