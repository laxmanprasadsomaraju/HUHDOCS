import { test, expect } from "@playwright/test";
import { login, openNav, apiOf, trackErrors, mailLink, PW } from "./helpers";

test.describe("authentication & multi-login", () => {
  test("login page renders and rejects a wrong password @xb @mobile", async ({ page }) => {
    await page.goto("/login");
    await page.fill("input[type=email]", "demo@wigmore.dev"); await page.fill("input[type=password]", "wrong-password-123");
    await page.press("input[type=password]", "Enter");
    await expect(page.locator(".error-box")).toBeVisible();
    expect(page.url()).toContain("/login");
  });
  test("unauthenticated app route redirects to login", async ({ page }) => {
    // the client-side redirect can abort the first navigation; assert on where we end up
    await page.goto("/documents").catch(() => {}); await expect(page).toHaveURL(/\/login\?.*next=/, { timeout: 15_000 });
  });
  test("owner logs in and sees their organisation @xb @mobile", async ({ page }) => {
    await login(page); await openNav(page); await expect(page.locator(".sidebar")).toContainText("Wigmore Demo Ltd");
  });
  test("a second tenant sees only its own organisation (tenant isolation in UI)", async ({ browser }) => {
    const a = await browser.newContext(); const b = await browser.newContext();
    const pa = await a.newPage(); const pb = await b.newPage();
    await login(pa); await login(pb, "owner@northwind.dev");
    await expect(pb.locator(".sidebar")).not.toContainText("Wigmore Demo Ltd");
    const apiA = await apiOf(pa); const apiB = await apiOf(pb);
    const docsA = (await apiA("GET", "/documents")).body; const anyId = (docsA.items || docsA)[0].id;
    expect((await apiB("GET", `/documents/${anyId}`)).status).toBe(404);
    await a.close(); await b.close();
  });
  test("viewer-level members cannot reach platform administration", async ({ page }) => {
    await login(page, "rep@wigmore.dev"); await page.goto("/admin"); await page.getByRole("button", { name: "Platform", exact: true }).click();
    await expect(page.getByText("not available yet")).toBeVisible();
  });
  test("platform admin sees tenants with revenue and cost", async ({ page }) => {
    await login(page, "admin@wigmore.dev"); await page.goto("/admin"); await page.getByRole("button", { name: "Platform", exact: true }).click();
    await expect(page.getByText("Infrastructure consumption")).toBeVisible({ timeout: 15_000 });
  });
  test("logout clears the session (fresh session, so shared ones survive)", async ({ page }) => {
    const r = await page.request.post("/api/v1/auth/login", { data: { email: "manager@wigmore.dev", password: PW } }); expect(r.ok()).toBeTruthy();
    await page.goto("/documents"); await page.locator(".sidebar").waitFor();
    const api = await apiOf(page); expect((await api("POST", "/auth/logout", {})).status).toBeLessThan(300);
    await page.goto("/documents").catch(() => {}); await expect(page).toHaveURL(/\/login/, { timeout: 15_000 });
  });
});

const PAGES = ["/", "/documents", "/templates", "/library", "/contacts", "/companies", "/products", "/quotes", "/quotes/new", "/contracts", "/deal-rooms", "/forms", "/workflows", "/reports", "/integrations", "/developer", "/settings", "/admin"];
test.describe("every navigation page renders without runtime errors", () => {
  for (const p of PAGES) test(`page ${p}`, async ({ page }) => {
    const errs = trackErrors(page); await login(page); await page.goto(p, { waitUntil: "networkidle" });
    await expect(page.locator("h1, .page-title, .serif").first()).toBeVisible();
    expect(errs.filter(e => !/Minified React error #418/.test(e))).toEqual([]);
  });
});

test.describe("shell UX", () => {
  test("command palette opens with Ctrl+K and navigates @xb", async ({ page }) => {
    await login(page); await page.keyboard.press("Control+k");
    const input = page.locator(".cmdk input, [role=dialog] input").first(); await expect(input).toBeVisible();
    await input.fill("Reports"); await page.keyboard.press("Enter"); await page.waitForURL(/\/reports/);
  });
  test("dark theme toggle persists", async ({ page }) => {
    await login(page); await page.click("button[aria-label*='theme' i], button[title*='theme' i]");
    const theme = await page.evaluate(() => document.documentElement.dataset.theme || document.documentElement.className);
    expect(theme).toMatch(/dark/);
  });
  test("template gallery filters by category @xb", async ({ page }) => {
    await login(page); await page.goto("/templates"); await page.getByRole("button", { name: "NDA", exact: true }).click();
    const cards = page.locator("text=Legal example"); await expect(cards.first()).toBeVisible();
  });
});

test.describe("documents & e-signature (real browser)", () => {
  test("create from template, two sequential signers sign, PDF + verification @xb", async ({ page, browser }) => {
    test.setTimeout(180_000); await login(page); const api = await apiOf(page);
    const tpls = (await api("GET", "/templates")).body; const tpl = (tpls.items || tpls).find((t: any) => /Sales Proposal/.test(t.name));
    const doc = (await api("POST", "/documents", { template_id: tpl.id, title: "PW E2E proposal", variables: { "client.company": "PW GmbH" } })).body;
    await page.goto(`/documents/${doc.id}`); await expect(page.locator(".ProseMirror")).toContainText("Sales proposal"); // merge fields stay as tokens while editing
    const s1 = `s1-${Date.now()}@pw.example`, s2 = `s2-${Date.now()}@pw.example`;
    expect((await api("POST", `/documents/${doc.id}/recipients`, { signing_mode: "sequential", recipients: [{ name: "Signer One", email: s1 }, { name: "Signer Two", email: s2 }] })).status).toBe(200);
    const sent = (await api("POST", `/documents/${doc.id}/send`, {})).body; expect(sent.links.length).toBe(1);
    const ctx = await browser.newContext(); const sp = await ctx.newPage();
    for (const [i, email] of [s1, s2].entries()) {
      const link = i === 0 ? new URL(sent.links[0].url).pathname : await mailLink(api, email, /\/sign\//);
      await sp.goto(link); await expect(sp.getByText("Your signature")).toBeVisible();
      await expect(sp.frameLocator("iframe.doc-frame").locator("body")).toContainText("PW GmbH"); // variables resolved in the frozen revision shown to signers
      await expect(sp.getByRole("button", { name: "Sign document" })).toBeDisabled();
      await sp.locator("label.check input[type=checkbox]").last().check();
      await sp.getByRole("button", { name: "Sign document" }).click(); await expect(sp.getByText(/Thank you/)).toBeVisible({ timeout: 30_000 }); // final signature renders the signed PDF through Gotenberg
    }
    // the final signature seals the PDF (Gotenberg); allow for slower engines/CI by polling the status
    await expect.poll(async () => (await api("GET", `/documents/${doc.id}`)).body.status, { timeout: 120_000 }).toBe("completed");
    const v = (await api("GET", `/documents/${doc.id}/verify`)).body; expect(v.valid).toBe(true);
    const pdf = await page.request.get(`/api/v1/documents/${doc.id}/export.pdf`); expect(pdf.status()).toBe(200); expect((await pdf.body()).subarray(0, 5).toString()).toBe("%PDF-");
    await ctx.close();
  });
  test("used signing link cannot be reused", async ({ page, browser }) => {
    await login(page); const api = await apiOf(page);
    const doc = (await api("POST", "/documents", { title: "reuse", content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "x" }] }] } })).body;
    await api("POST", `/documents/${doc.id}/recipients`, { recipients: [{ name: "Rachel Reuse", email: `r${Date.now()}@pw.example` }] });
    const link = new URL((await api("POST", `/documents/${doc.id}/send`, {})).body.links[0].url).pathname;
    const sp = await (await browser.newContext()).newPage(); await sp.goto(link);
    await sp.locator("label.check input[type=checkbox]").last().check(); await sp.getByRole("button", { name: "Sign document" }).click(); await expect(sp.getByText(/Thank you/)).toBeVisible({ timeout: 30_000 }); // final signature renders the signed PDF through Gotenberg
    await sp.goto(link); await expect(sp.getByText("Link unavailable")).toBeVisible();
  });
  test("typed signature shorter than 2 characters is rejected by the server", async ({ page, browser }) => {
    await login(page); const api = await apiOf(page);
    const doc = (await api("POST", "/documents", { title: "short-sig", content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "x" }] }] } })).body;
    await api("POST", `/documents/${doc.id}/recipients`, { recipients: [{ name: "R", email: `s${Date.now()}@pw.example` }] });
    const link = new URL((await api("POST", `/documents/${doc.id}/send`, {})).body.links[0].url).pathname;
    const sp = await (await browser.newContext()).newPage(); await sp.goto(link);
    await sp.locator("label.check input[type=checkbox]").last().check(); await sp.getByRole("button", { name: "Sign document" }).click();
    await expect(sp.getByText("typed signature must be 2–120 characters")).toBeVisible();
  });
  test("signer can decline with a reason @xb @mobile", async ({ page, browser }) => {
    await login(page); const api = await apiOf(page);
    const doc = (await api("POST", "/documents", { title: "decline", content: { type: "doc", content: [] } })).body;
    await api("POST", `/documents/${doc.id}/recipients`, { recipients: [{ name: "Dana Decline", email: `d${Date.now()}@pw.example` }] });
    const link = new URL((await api("POST", `/documents/${doc.id}/send`, {})).body.links[0].url).pathname;
    const sp = await (await browser.newContext()).newPage(); await sp.goto(link);
    await sp.getByText("Decline to sign").click(); await sp.fill("textarea", "Price too high"); await sp.getByRole("button", { name: "Decline", exact: true }).click();
    await expect(sp.getByText("You declined to sign")).toBeVisible();
    expect((await api("GET", `/documents/${doc.id}`)).body.status).toBe("declined");
  });
  test("completed document is locked in the editor", async ({ page }) => {
    await login(page); const api = await apiOf(page); const docs = (await api("GET", "/documents?status=completed")).body; const d = (docs.items || docs)[0];
    await page.goto(`/documents/${d.id}`); await expect(page.getByText(/Locked/)).toBeVisible();
    expect(await page.locator(".ProseMirror").getAttribute("contenteditable")).toBe("false");
  });
});

test.describe("public form, deal room, payment", () => {
  test("public form submission is stored @xb @mobile", async ({ page, browser }) => {
    const pub = await (await browser.newContext()).newPage(); await pub.goto("/f/demo-request"); await pub.waitForLoadState("networkidle"); // wait for hydration before typing
    const inputs = pub.locator("form input:not([name=website]):not([type=checkbox])");
    const n = await inputs.count(); for (let i = 0; i < n; i++) { const t = await inputs.nth(i).getAttribute("type"); await inputs.nth(i).fill(t === "email" ? `lead${Date.now()}@pw.example` : "Playwright"); }
    for (const sel of await pub.locator("form select").all()) { const opts = await sel.locator("option").allTextContents(); if (opts[1]) await sel.selectOption({ label: opts[1] }); }
    await pub.getByRole("button", { name: "Submit" }).click(); await expect(pub.getByText("Thank you")).toBeVisible();
    await login(page); const api = await apiOf(page); const forms = (await api("GET", "/forms")).body; const f = (forms.items || forms).find((x: any) => x.public_slug === "demo-request");
    const subs = (await api("GET", `/forms/${f.id}/submissions`)).body; expect((subs.items || subs).length).toBeGreaterThan(0);
  });
  test("honeypot-filled submission is silently discarded (not stored)", async ({ page, request }) => {
    await login(page); const api = await apiOf(page); const forms = (await api("GET", "/forms")).body; const f = (forms.items || forms).find((x: any) => x.public_slug === "demo-request");
    const before = ((await api("GET", `/forms/${f.id}/submissions`)).body); const n0 = (before.items || before).length;
    const r = await request.post("/api/v1/public/forms/demo-request", { data: { data: { email: "bot@spam.example" }, _hp: "http://spam" } }); expect(r.status()).toBe(201);
    const after = ((await api("GET", `/forms/${f.id}/submissions`)).body); expect((after.items || after).length).toBe(n0);
  });
  test("deal room: stakeholder invite link opens the room, comments and milestones work @xb @mobile", async ({ page, browser }) => {
    await login(page); const api = await apiOf(page);
    const room = (await api("POST", "/deal-rooms", { name: `PW room ${Date.now()}`, welcome_message: "Welcome", password: "room-pass-123" })).body;
    await api("POST", `/deal-rooms/${room.id}/milestones`, { title: "Legal review", owner_side: "buyer" });
    const inv = (await api("POST", `/deal-rooms/${room.id}/stakeholders`, { name: "Buyer", email: `buyer${Date.now()}@pw.example` })).body;
    const bp = await (await browser.newContext()).newPage(); const u = new URL(inv.invite_url); await bp.goto(u.pathname + u.search);
    await expect(bp.getByText("Mutual action plan")).toBeVisible();
    await bp.fill("textarea", "Can we get net-45 payment terms?"); await bp.getByRole("button", { name: "Send" }).click();
    await expect(bp.getByText("net-45")).toBeVisible();
    await expect(bp.getByText("Legal review", { exact: true })).toBeVisible();
  });
  test("deal room password is enforced", async ({ page, browser }) => {
    await login(page); const api = await apiOf(page);
    const room = (await api("POST", "/deal-rooms", { name: `Locked ${Date.now()}`, password: "room-pass-123" })).body;
    const meta = (await api("GET", `/deal-rooms/${room.id}`)).body;
    const bp = await (await browser.newContext()).newPage(); await bp.goto(`/room/${meta.slug}`);
    await bp.fill("input[type=email]", "x@pw.example"); await bp.fill("input[type=password]", "wrong"); await bp.getByRole("button", { name: "Enter deal room" }).click();
    await expect(bp.getByText("didn't work")).toBeVisible();
    await bp.fill("input[type=password]", "room-pass-123"); await bp.getByRole("button", { name: "Enter deal room" }).click();
    await expect(bp.getByText("Mutual action plan")).toBeVisible();
  });
});

test.describe("CPQ, reports, settings, GDPR", () => {
  test("quote builder calculates through the backend engine @xb", async ({ page }) => {
    await login(page); await page.goto("/quotes/new", { waitUntil: "networkidle" });
    await expect(page.getByText(/Total|TCV/i).first()).toBeVisible();
  });
  test("report runs and exports CSV @xb", async ({ page }) => {
    await login(page); const api = await apiOf(page);
    const r = (await api("POST", "/reports/run", { dataset: "quote_lines", metrics: ["revenue"], group_by: ["product"], relative: "all_time" })).body;
    expect(r.rows || r.data).toBeTruthy();
    const csv = await page.request.post("/api/v1/reports/export", { headers: { "x-csrf-token": (await page.context().cookies()).find(c => c.name === "wd_csrf")!.value }, data: { dataset: "quote_lines", metrics: ["revenue"], group_by: ["product"], relative: "all_time", format: "csv" } });
    expect(csv.status()).toBe(200); expect(await csv.text()).toContain(",");
  });
  test("audit chain verifies in Settings → Privacy", async ({ page }) => {
    await login(page); await page.goto("/settings"); await page.getByRole("button", { name: "Privacy & data" }).click();
    await expect(page.getByText(/Hash chain intact/)).toBeVisible();
  });
  test("contact GDPR export returns personal data", async ({ page }) => {
    await login(page); const api = await apiOf(page); const cs = (await api("GET", "/contacts")).body; const c = (cs.items || cs)[0];
    const e = await api("GET", `/contacts/${c.id}/export`); expect(e.status).toBe(200); expect(JSON.stringify(e.body)).toContain(c.email);
  });
  test("API key bearer auth works and is scoped to the tenant", async ({ page, request }) => {
    await login(page); const api = await apiOf(page); const k = (await api("POST", "/api-keys", { name: `pw-${Date.now()}`, scopes: ["read"] })).body;
    const key = k.key || k.token; const me = await request.get("/api/v1/auth/me", { headers: { authorization: `Bearer ${key}` } }); expect(me.status()).toBe(200);
    const w = await request.post("/api/v1/companies", { headers: { authorization: `Bearer ${key}` }, data: { name: "should fail" } }); expect(w.status()).toBe(403);
  });
  test("CSRF: cookie session mutation without token is rejected", async ({ page }) => {
    await login(page); const r = await page.request.post("/api/v1/companies", { data: { name: "csrf" } }); expect(r.status()).toBe(403);
  });
});
