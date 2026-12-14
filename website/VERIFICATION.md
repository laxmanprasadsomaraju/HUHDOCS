# Website verification — 2026-12-14

Build: `pnpm build` in a copy at `/tmp/wsite` (`PRICING_CONFIG=…/config/pricing.json`), Next.js 16.5.0,
`output: "export"` → 36 static routes generated (21 pages + 11 help articles + sitemap.xml, robots.txt,
404, not-found). TypeScript check passes as part of the build. Served with `node scripts/serve.mjs 4100 out`.

## Pages (32 HTML pages)

| Path | Purpose |
|---|---|
| `/` | Home: positioning, quote→negotiate→sign→invoice, highlights, pricing teaser from config, “plain facts”, migration callout |
| `/product/` | Click-through tour of 14 real screenshots (no video) |
| `/features/` | Features overview |
| `/features/proposals/` · `/e-signature/` · `/cpq/` · `/contracts/` · `/collaboration/` · `/ai-mcp/` | Feature pages, each with real screenshots and a “Limits worth knowing” section |
| `/integrations/` | 17 providers, every one labelled “Built — verification with live accounts in progress” |
| `/pricing/` | Monthly/yearly toggle, plans, 14-day Growth trial, no card, no seat minimum, founding offer, fair-use table, pass-through — all from `config/pricing.json` |
| `/migrate-from-pandadoc/` | Migration centre: preview, mapping, dedupe, resume, history, signed-PDF archive; timing “published after measurement” |
| `/compare/pandadoc/` | Published list prices with source link and read date 2026-12-12; “where PandaDoc is ahead” |
| `/compare/proposify-qwilr-docusign/` | Same for Proposify, Qwilr, DocuSign (IE); 5-seat worked example |
| `/security/` | Trust centre: implemented controls; no SOC 2/ISO 27001, no pen test, SES only; security@ placeholder flagged |
| `/help/` + 11 articles | Getting started, proposal from template, quotes, sending for signature, track changes, signed documents, contracts & renewals, PandaDoc import, Claude via MCP, SSO, connecting integrations |
| `/contact/`, `/demo/` | Form POSTing JSON to `${APP}/api/v1/public/contact`; real success/error states, mailto fallback |
| `/status/` | Client-side fetch of `${APP}/api/v1/public/status`; “Status unavailable” when unreachable |
| `/privacy/`, `/terms/` | Drafts with “Draft — pending qualified legal review” banner; `noindex` |

Also: `sitemap.xml` (all 32 URLs), `robots.txt`, `og.png` (1200×630), `icon.svg`, per-page title,
description, canonical, Open Graph and Twitter tags.

## Automated tests (Playwright 1.65.2, Chromium, `--workers=1`)

Final runs on the last build (run file-by-file because the shared machine was OOM-killing long runs):

| Project | Spec | Result |
|---|---|---|
| desktop 1440×900 | pages.spec.ts (32 page checks + sitemap/robots, skip link, draft banners, 17 integration labels, forbidden claims) | **37 passed** |
| desktop | forms.spec.ts (contact unreachable → error + mailto; 500 → error; demo POST payload + success on 201; status unreachable / rendered / malformed) | **6 passed** |
| desktop | pricing.spec.ts (toggle yearly↔monthly values equal config for all plans; fair-use table from config; trial CTA href + sign-in href) | **3 passed** |
| desktop | mobile.spec.ts (product tour; mobile nav test skipped on desktop by design) | **1 passed, 1 skipped** |
| desktop | a11y.spec.ts (axe on /, /pricing/, /security/ + sweep of the other 29 pages) | **4 passed** |
| mobile (Pixel 7) | pages.spec.ts (32 page checks) | **32 passed** |
| mobile | forms / pricing / mobile nav / a11y | **2 + 1 + 1 + 4 passed** |
| **Total** | | **91 passed, 0 failed, 1 skipped (desktop-only skip of the mobile-nav test)** |

Every page check asserts: HTTP 200, exactly one visible `<h1>` with the expected text, meta description,
`og:title`, canonical URL, header/main/footer landmarks, every image decodes, no horizontal overflow,
no uncaught page errors. The contact and status tests intercept the endpoint with Playwright routing
(abort = network failure; fulfil = mocked 500/201/JSON); no live backend was used.

Failures seen on the way and fixed:
- axe `label-content-name-mismatch` (serious) on the logo link (aria-label differed from its visible text) → removed the aria-label.
- axe `scrollable-region-focusable` (serious, mobile) on wide tables and the code sample → table wrappers and `<pre>` are now focusable regions with labels.
- Image check flaked under heavy machine load (checked before decode finished) → the test now awaits `img.decode()`.
- Two runs were killed by the kernel OOM killer (another build on the shared machine); re-run file by file.

## Accessibility (axe-core 4.x, WCAG 2.0/2.1 A + AA, plus best-practice on the three required pages)

- Desktop: **0 violations of any impact on all 32 pages** (`verification/axe-desktop.json`).
- Mobile: **0 violations of any impact on all 32 pages** (`verification/axe-mobile.json`).
- Manual: skip link (tested), visible focus rings, labelled form controls, `aria-pressed` billing toggle,
  `aria-expanded` menu button with Escape to close (tested), `aria-live` for form/status results,
  `prefers-reduced-motion` respected, brass used only decoratively (text uses a darker brass, #6e5120).

## Lighthouse 13.8.0

Only one run completed: Chrome repeatedly failed to start under the machine’s memory pressure
(other builds were using ~7.3 of 8 GB). `/pricing/`, desktop preset, local static server:

| Performance | Accessibility | Best practices | SEO | FCP | LCP | TBT | CLS |
|---|---|---|---|---|---|---|---|
| 93 | 100 | 100 | 100 | 0.3 s | 0.3 s | 210 ms | 0 |

(`verification/lighthouse-pricing-desktop.json`.) TBT is inflated by the loaded machine; the page
ships no third-party scripts. Home, security and mobile-preset runs were attempted and could not start
Chrome — re-run on a quieter machine: `npx lighthouse http://127.0.0.1:4100/ --preset=desktop`.

## Screenshots

`verification/desktop-<page>.png` (1440 wide, full page) and `verification/mobile-<page>.png`
(Pixel 7, 412 wide, full page) for all 32 pages — 64 files, produced by `pnpm screens`.
Status page captured with the endpoint unreachable (shows “Status unavailable”).

Reviewed by eye: home (desktop + mobile), pricing (desktop + mobile), integrations, CPQ, e-signature,
compare/PandaDoc (desktop + mobile), security (desktop + mobile), product tour, contact, help article,
status, migration. Defects found and fixed: blank lazy screenshots in captures (capture now awaits
decode); a tall blank region in the mobile signing screenshot (cropped to the options + signature
panel); integration status pills wrapping awkwardly (squared badge, denser grid); an empty spacer above
the Starter plan on mobile; wide comparison tables squeezing their notes column on phones (tables keep a
minimum width and scroll sideways inside a focusable region).

Known visual trade-off: on phones the competitor price tables scroll horizontally rather than reflow.

## Claims deliberately avoided

- No “production-ready” anywhere; every integration says “Built — verification with live accounts in progress”.
- No “switch in 10 minutes”; migration timing “will be published after we have measured real migrations”.
- No SOC 2 / ISO 27001 / GDPR / eIDAS certification claims; the trust page states their absence, no pen test, SES only, QES not offered.
- No testimonials, customer logos, review badges, user counts or invented statistics; integration tiles use text monograms, not vendor logos.
- No “Built in Ireland”, “EU hosting” or data-residency claims (single region today).
- No billing/refund/cancellation promises (subscription billing collection is not built; terms are draft).
- Competitor statements limited to the 2026-12-12 pricing research, phrased as published list prices with links; currencies not converted.
- `pricing.json` lists `qes` under pass-through; the site shows it as “Not offered today”.
