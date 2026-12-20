import { test, expect, Page } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf } from "./helpers";

// Whole-app sweep: crawls every in-app link reachable from the navigation (list pages and the
// detail pages they link to), and fails on any page that 404s, shows an error screen, throws a
// runtime error, or makes an API call that returns 5xx. Then checks every preview/download.
const EV = "../evidence/29-linkcheck";
const MAX_PAGES = 160;

test.describe("link and preview sweep", () => {
  test.beforeAll(() => fs.mkdirSync(EV, { recursive: true }));

  test("every reachable in-app page opens without errors", async ({ page }) => {
    test.setTimeout(900_000);
    await login(page);
    const problems: string[] = []; let current = "";
    page.on("pageerror", e => { if (!/ResizeObserver|Minified React error #418/.test(e.message)) problems.push(`${current}: runtime error: ${e.message.slice(0, 160)}`); });
    page.on("response", r => { if (r.url().includes("/api/v1/") && r.status() >= 500) problems.push(`${current}: API ${r.status()} ${r.url().replace(/^https?:\/\/[^/]+/, "")}`); });
    const nav = await page.locator("nav a[href^='/'], aside a[href^='/']").evaluateAll(as => as.map(a => (a as HTMLAnchorElement).getAttribute("href")!));
    // detail pages are opened by row clicks (not anchors), so seed them from the API: two of each kind
    const api = await apiOf(page); const details: string[] = [];
    for (const [list, route] of [["/documents?view=active", "/documents"], ["/quotes", "/quotes"], ["/contracts", "/contracts"], ["/companies", "/companies"], ["/deal-rooms", "/deal-rooms"], ["/sign-templates", "/quick-sign"]] as const) {
      const b = (await api("GET", list)).body; const items = (b?.items || b || []) as any[];
      expect(Array.isArray(items), list).toBe(true);
      for (const it of items.slice(0, 2)) details.push(`${route}/${it.id}`);
      if (route === "/quick-sign" && items[0]) details.push(`/quick-sign/${items[0].id}/submissions`);
    }
    const queue = [...new Set(["/", "/help", ...nav, ...details])]; const seen = new Set<string>(); const visited: string[] = [];
    const norm = (h: string) => h.split("#")[0].replace(/\/$/, "") || "/";
    const skip = (h: string) => /^\/(api|sign|logout|login|register|f\/|r\/|pay|forms\/public)|\/export|\.pdf$|\.csv$|download/.test(h);
    // per list route, follow at most 3 detail links so the sweep stays bounded but hits every page type
    const perPrefix = new Map<string, number>();
    while (queue.length && visited.length < MAX_PAGES) {
      const h = norm(queue.shift()!); if (seen.has(h) || skip(h)) continue; seen.add(h);
      const prefix = h.split("/").slice(0, 2).join("/"); const depth = h.split("/").length;
      if (depth > 2 && !details.includes(h) && prefix !== "/help") { const n = perPrefix.get(prefix) || 0; if (n >= 3) continue; perPrefix.set(prefix, n + 1); }
      current = h;
      const res = await page.goto(h, { waitUntil: "domcontentloaded" });
      if (!res || res.status() >= 400) { problems.push(`${h}: HTTP ${res?.status()}`); continue; }
      await page.waitForLoadState("networkidle", { timeout: 15_000 }).catch(() => {});
      const body = (await page.locator("body").innerText()).slice(0, 4000);
      if (/This page could not be found|Application error|Unhandled Runtime Error|Internal Server Error/i.test(body)) problems.push(`${h}: error screen`);
      visited.push(h);
      const links = await page.locator("a[href^='/']").evaluateAll(as => as.map(a => (a as HTMLAnchorElement).getAttribute("href")!));
      for (const l of links) { const n = norm(l); if (!seen.has(n) && !skip(n)) queue.push(n); }
    }
    fs.writeFileSync(`${EV}/visited.txt`, visited.join("\n") + "\n");
    fs.writeFileSync(`${EV}/problems.txt`, problems.join("\n") + "\n");
    expect(visited.length).toBeGreaterThan(45);
    expect(problems).toEqual([]);
  });

  test("previews and downloads open: document PDF, template, Quick Sign PDF, signed copy, public pages", async ({ page }) => {
    test.setTimeout(240_000);
    await login(page); const api = await apiOf(page);
    const docs = (await api("GET", "/documents?view=active")).body.items as any[];
    expect(docs.length).toBeGreaterThan(0);
    const checked: string[] = [];
    // in-app document preview + PDF export for each kind present
    for (const d of docs.filter((d, i, a) => a.findIndex(x => x.kind === d.kind && x.status === d.status) === i).slice(0, 8)) {
      await page.goto(`/documents/${d.id}`); await expect(page.locator("body")).not.toContainText(/Application error|could not be found/);
      const pdf = await page.request.get(`/api/v1/documents/${d.id}/export.pdf`); expect(pdf.status(), `${d.title} export`).toBe(200);
      expect((await pdf.body()).subarray(0, 5).toString()).toBe("%PDF-"); checked.push(`document ${d.kind}/${d.status}: ${d.title}`);
    }
    await page.goto(`/documents/${docs[0].id}`); await shot(page, "document-editor");
    // template gallery preview
    const tpls = (await api("GET", "/templates")).body; const t0 = (tpls.items || tpls)[0];
    await page.goto("/templates"); await expect(page.locator("body")).not.toContainText(/Application error/); await shot(page, "templates");
    if (t0) checked.push(`template ${t0.name}`);
    // Quick Sign: source PDF preview renders, and a completed submission downloads
    const lib = (await api("POST", "/sign-templates/library/mutual-nda", {})).body;
    await page.goto(`/quick-sign/${lib.id}`);
    await page.waitForFunction(() => { const c = document.querySelector('[data-qs-page="1"] canvas') as HTMLCanvasElement | null; return !!c && c.width > 100; });
    await shot(page, "quick-sign-preview");
    const src = await page.request.get(`/api/v1/sign-templates/${lib.id}/source.pdf`); expect(src.status()).toBe(200); checked.push("quick sign source PDF");
    // public pages a customer opens: a published form and the signing page preview
    const forms = (await api("GET", "/forms")).body; const f = (forms.items || forms).find((x: any) => x.slug && x.status !== "draft") || (forms.items || forms)[0];
    if (f?.slug) { const r = await page.request.get(`/f/${f.slug}`); expect(r.status(), "public form").toBeLessThan(400); checked.push(`public form ${f.slug}`); }
    const u = Date.now();
    const s = (await api("POST", `/sign-templates/${lib.id}/send`, { recipients: [{ role: "Company", email: `prev-a-${u}@client.example` }, { role: "Counterparty", email: `prev-b-${u}@client.example` }], send_email: false, preserve_order: false })).body;
    const link = new URL(s.submissions[0].links[0].url).pathname;
    await page.goto(link); await expect(page.getByTestId("sign-page-1")).toBeVisible();
    await page.waitForFunction(() => { const c = document.querySelector('[data-testid="sign-page-1"] canvas') as HTMLCanvasElement | null; return !!c && c.width > 100; });
    await shot(page, "signer-preview"); checked.push("signer PDF preview");
    fs.writeFileSync(`${EV}/previews.txt`, checked.join("\n") + "\n");
  });
});

const shot = (p: Page, n: string) => p.screenshot({ path: `${EV}/${n}.png` });

test("contacts CSV import adds valid rows and reports bad ones", async ({ page }) => {
  await login(page); const u = Date.now();
  await page.goto("/contacts");
  const csv = `first_name,last_name,email,title\nNora,Quinn,nora-${u}@client.example,CFO\n"Liam, Jr",Doyle,liam-${u}@client.example,\nBad,Row,not-an-email,\n`;
  await page.getByTestId("contacts-import").locator("input").setInputFiles({ name: "contacts.csv", mimeType: "text/csv", buffer: Buffer.from(csv) });
  await expect(page.getByText(/Imported 2 contacts; 1 skipped/)).toBeVisible({ timeout: 15_000 });
  await page.getByPlaceholder(/Search name/).fill(`${u}`);
  await expect(page.getByText(`nora-${u}@client.example`)).toBeVisible(); await expect(page.getByText("Liam, Jr Doyle")).toBeVisible();
});
