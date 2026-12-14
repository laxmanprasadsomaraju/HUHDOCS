import type { Metadata } from "next";
import { SITE_URL } from "./site";

/** Per-page metadata with canonical URL and Open Graph / Twitter tags. */
export function meta(path: string, title: string, description: string): Metadata {
  const url = `${SITE_URL}${path}`;
  return {
    title,
    description,
    alternates: { canonical: url },
    openGraph: { title: `${title} · Wigmore Doc`, description, url, siteName: "Wigmore Doc", type: "website", locale: "en_IE", images: [{ url: `${SITE_URL}/og.png`, width: 1200, height: 630, alt: "Wigmore Doc — quote, negotiate, sign and invoice" }] },
    twitter: { card: "summary_large_image", title: `${title} · Wigmore Doc`, description, images: [`${SITE_URL}/og.png`] },
  };
}
