# Wigmore Doc — public marketing website

Static marketing site for Wigmore Doc (Huhbyte AI). Next.js 16.5 (App Router, TypeScript) with
`output: "export"`: `next build` writes a plain static site to `out/` that any static host or CDN
can serve. No server, no cookies, no analytics, no third-party requests.

## Build

```bash
cd website
pnpm install
pnpm build          # runs scripts/sync-pricing.mjs first (prebuild), then next build → out/
pnpm serve          # node scripts/serve.mjs → http://127.0.0.1:4100 (preview the export)
```

`prebuild` copies `../config/pricing.json` (the single source of commercial configuration) into
`lib/generated/pricing.json` and validates its shape; the build fails if it is missing or malformed.
`lib/generated/` is git-ignored, so prices can never drift from the config. To build from a copy of
the folder outside the repo (e.g. `/tmp/wsite` to avoid RAM-disk pressure), point at the file:

```bash
PRICING_CONFIG=/abs/path/to/config/pricing.json pnpm build
```

## Environment variables (inlined at build time)

| Variable | Default | Used for |
|---|---|---|
| `NEXT_PUBLIC_APP_URL` | `http://localhost:3000` | Trial CTA `${APP}/register?plan=growth&trial=1`, sign-in `${APP}/login`, contact form `POST ${APP}/api/v1/public/contact`, status page `GET ${APP}/api/v1/public/status` |
| `NEXT_PUBLIC_SITE_URL` | `http://localhost:4100` | Canonical URLs, Open Graph URLs, `sitemap.xml`, `robots.txt` |
| `NEXT_PUBLIC_CONTACT_EMAIL` | `hello@wigmore-doc.example` | mailto fallback when the contact endpoint is unreachable; privacy page |
| `NEXT_PUBLIC_SECURITY_EMAIL` | `security@wigmore-doc.example` | Vulnerability reporting on /security/ |

While the two email variables are unset, the site shows a visible **“Placeholder — to be configured”**
tag next to the address. Set them before launch.

## Deploy

Upload `out/` to any static host (S3 + CloudFront, Cloudflare Pages, Netlify, nginx). URLs use
trailing slashes (`/pricing/` → `out/pricing/index.html`); configure the host to serve `404.html`
for unknown paths. Recommended response headers at the CDN: `Strict-Transport-Security`,
`X-Content-Type-Options: nosniff`, `Referrer-Policy: strict-origin-when-cross-origin`, and a CSP
allowing `connect-src` to `NEXT_PUBLIC_APP_URL`.

## What the backend must provide

1. `POST /api/v1/public/contact` — body `{"kind":"demo"|"contact","name","email","company","message"}`
   (JSON, `Content-Type: application/json`). Return any 2xx when the message is stored/queued;
   return 4xx/5xx with `{"error":{"message":"…"}}` otherwise (the message is shown to the visitor).
   The site shows success **only** on 2xx and shows an error with a mailto fallback on failure.
2. `GET /api/v1/public/status` — `{"status":"operational"|"degraded"|"down","checked_at":"<ISO 8601>",
   "components":[{"name":"…","status":"operational"|"degraded"|"down","detail":"optional"}]}`.
   Anything unreachable, non-2xx or malformed is shown as **“Status unavailable”**; the site never
   shows a static “operational”.
3. **CORS** on both endpoints for the website origin (the site and app are different origins):
   `Access-Control-Allow-Origin: <site origin>`, `Access-Control-Allow-Methods: GET, POST, OPTIONS`,
   `Access-Control-Allow-Headers: Content-Type, Accept`, and a 204 for the `OPTIONS` preflight that
   the JSON POST triggers. The web app rewrites `/api/*` to the API, so the headers must survive that
   proxy (or point `NEXT_PUBLIC_APP_URL` at a host that serves the API directly).
4. Rate limiting and spam protection on the contact endpoint (it is unauthenticated).
5. The registration page currently ignores `?plan=growth&trial=1`; the app should read them to start
   the Growth trial.

## Where the content comes from

| Content | Source |
|---|---|
| Prices, trial, seat minimum, fair-use policy, pass-through, founding offer | `config/pricing.json` via `lib/pricing.ts` (feature-id labels live in `FEATURE_LABELS`) |
| Feature claims and limits | `HANDOVER.md`, `docs/FEATURE_PARITY_MATRIX.md`, `docs/KNOWN_LIMITATIONS.md`, `docs/MCP.md`, backend source for the migration centre |
| Integration list and wording | `lib/integrations.ts` (17 providers from `docs/INTEGRATIONS_SETUP.md`), all labelled “Built — verification with live accounts in progress” |
| Security & trust page | `docs/SECURITY_REPORT.md`, `docs/KNOWN_LIMITATIONS.md` |
| Competitor prices | `lib/competitors.ts`, only from `docs/research/competitor_pricing_2026-12.md` (vendor pages read 2026-12-12), with source links |
| Screenshots | `public/screens/*.webp`, converted from `evidence/**` (mapping in `lib/screens.ts`) |
| Help centre | `content/help/*.md` (front matter: title, summary, category, order), rendered by `components/Markdown.tsx` |
| Legal pages | `app/privacy`, `app/terms` — drafts with a “Draft — pending qualified legal review” banner |

To update competitor figures, edit `lib/competitors.ts` and `RESEARCH_DATE` in `lib/site.ts` together,
from a new dated research file. To change a screenshot, convert the evidence PNG to WebP into
`public/screens/` and update its size in `lib/screens.ts`.

## Tests

```bash
pnpm build
pnpm e2e                       # Playwright, desktop (1440×900) + mobile (Pixel 7) projects, workers=1
pnpm screens                   # full-page screenshots of every page → verification/
```

The Playwright config starts `node scripts/serve.mjs 4100 out` itself and clears HTTP(S) proxies.
Specs in `e2e/`: every page renders (200, one h1, metadata, canonical, images decode, no horizontal
overflow, no page errors), sitemap/robots, skip link, draft banners, integration labels, forbidden
claims, pricing toggle vs config, fair-use table vs config, trial/sign-in hrefs, contact form error /
non-2xx / success payload, status page unavailable / rendered / malformed, mobile navigation, product
tour, and axe (WCAG 2.1 A/AA) on every page. Results: `VERIFICATION.md`.

## Dependencies

next, react, react-dom (MIT); typescript (Apache-2.0); dev: @playwright/test (Apache-2.0),
@axe-core/playwright (MPL-2.0 — test-only, not shipped). No fonts or images are fetched from third parties.
