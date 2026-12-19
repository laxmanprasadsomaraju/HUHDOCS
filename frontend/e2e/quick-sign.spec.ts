import { test, expect, Page, Browser } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf, trackErrors, mailLink } from "./helpers";

// Quick Sign — the DocuSeal-style four-step flow, driven through the UI end to end:
// upload → name parties → autodetect / draw / drag / right-click → send → each party signs →
// download. Plus the three ready templates, CSV bulk send and "Sign yourself".
const EV = "../evidence/28-quick-sign";
const FIXTURE = "e2e/fixtures/design-services-agreement.pdf";
const shot = (p: Page, n: string) => p.screenshot({ path: `${EV}/${n}.png` });
const canvasReady = (p: Page, sel: string) => p.waitForFunction(s => { const c = document.querySelector(`${s} canvas`) as HTMLCanvasElement | null; return !!c && c.width > 100; }, sel);

async function signAt(browser: Browser, path: string, fill: (r: Page) => Promise<void>, opts: { mobile?: boolean; shotName?: string } = {}) {
  const ctx = await browser.newContext(opts.mobile ? { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, acceptDownloads: true } : { acceptDownloads: true });
  const r = await ctx.newPage(); const errs = trackErrors(r);
  await r.goto(path); await expect(r.getByTestId("sign-page-1")).toBeVisible(); await canvasReady(r, '[data-testid="sign-page-1"]');
  await fill(r);
  await r.getByTestId("sign-signature").first().click();
  await expect(r.getByText("All required fields complete")).toBeVisible();
  if (opts.shotName) await shot(r, opts.shotName);
  await r.getByRole("checkbox", { name: /electronic records/i }).check();
  await r.getByRole("button", { name: "Sign document" }).click();
  await expect(r.getByText(/Thank you/)).toBeVisible({ timeout: 45_000 });
  expect(errs.filter(e => !/ResizeObserver/.test(e))).toEqual([]);
  return { ctx, r };
}
async function linksFromDialog(page: Page) {
  const res = await page.waitForResponse(r => /\/sign-templates\/[^/]+\/(send|bulk-send)$/.test(r.url()) && r.request().method() === "POST");
  expect(res.status(), await res.text()).toBe(201); return (await res.json()) as any;
}

test.describe("Quick Sign", () => {
  test.beforeAll(() => fs.mkdirSync(EV, { recursive: true }));

  test("upload → parties → autodetect, draw, drag, right-click → send → both sign → download", async ({ page, browser }) => {
    test.setTimeout(240_000);
    const errs = trackErrors(page); await login(page);
    await page.goto("/quick-sign"); await expect(page.getByRole("heading", { name: "Quick Sign" })).toBeVisible();
    await expect(page.getByTestId("qs-library").getByText("Mutual Non-Disclosure Agreement")).toBeVisible();
    await shot(page, "01-home");
    // 1. upload
    await page.getByTestId("qs-upload").setInputFiles(FIXTURE);
    await page.waitForURL(/\/quick-sign\/[0-9a-f-]{36}$/); const id = page.url().split("/").pop()!;
    await expect(page.getByTestId("qs-title")).toHaveText("design-services-agreement");
    await canvasReady(page, '[data-qs-page="1"]');
    // 2. parties: rename the first, add and rename a second
    await page.getByTestId("party-rename").click(); await page.getByLabel("Party name").fill("Client"); await page.getByLabel("Party name").press("Enter");
    await expect(page.getByTestId("party-switch")).toContainText("Client");
    await page.getByTestId("party-add").click(); await expect(page.getByTestId("party-switch")).toContainText("Second party");
    await page.getByTestId("party-rename").click(); await page.getByLabel("Party name").fill("Studio"); await page.getByLabel("Party name").press("Enter");
    // 3. autodetect: two "Full name" and two "Signature" lines under CLIENT / STUDIO headings
    await page.getByTestId("autodetect").click();
    await expect(page.getByTestId("qs-field")).toHaveCount(4);
    expect(await page.locator('[data-testid="qs-field"][data-role="Client"][data-kind="signature"]').count()).toBe(1);
    expect(await page.locator('[data-testid="qs-field"][data-role="Studio"][data-kind="signature"]').count()).toBe(1);
    expect(await page.locator('[data-testid="qs-field"][data-kind="name"]').count()).toBe(2);
    // 4. draw a Date field for the Studio (click the type, drag on the page)
    await page.getByTestId("qs-tool-date").click();
    const p1 = page.getByTestId("qs-page-1"); const b = (await p1.boundingBox())!;
    await page.mouse.move(b.x + b.width * 0.55, b.y + b.height * 0.47); await page.mouse.down();
    await page.mouse.move(b.x + b.width * 0.72, b.y + b.height * 0.495, { steps: 8 }); await page.mouse.up();
    await expect(page.getByTestId("qs-field")).toHaveCount(5);
    await expect(page.locator('[data-testid="qs-field"][data-kind="date"]')).toHaveAttribute("data-role", "Studio");
    // 5. drag a Number field from the palette for the Client
    await page.getByTestId("party-switch").click(); await page.getByRole("menuitem", { name: "Client" }).click();
    await page.getByTestId("qs-tool-number").dragTo(p1, { targetPosition: { x: b.width * 0.25, y: b.height * 0.55 } });
    await expect(page.locator('[data-testid="qs-field"][data-kind="number"]')).toHaveAttribute("data-role", "Client");
    await page.getByTestId("qs-prop-label").fill("Budget (EUR)");
    // 6. right-click: duplicate a field, then delete the copy
    await page.locator('[data-testid="qs-field"][data-kind="number"]').click({ button: "right" });
    await page.getByRole("menuitem", { name: /Duplicate/ }).click(); await expect(page.getByTestId("qs-field")).toHaveCount(7);
    await shot(page, "02-builder");
    await page.locator('[data-testid="qs-field"].sel').click({ button: "right" }); await page.getByRole("menuitem", { name: /Delete/ }).click();
    await expect(page.getByTestId("qs-field")).toHaveCount(6);
    await page.locator('[data-testid="qs-page-1"]').click({ button: "right", position: { x: 30, y: 30 } });
    await expect(page.getByRole("menuitem", { name: /Autodetect fields/ })).toBeVisible(); await page.keyboard.press("Escape");
    await expect(page.getByText("All changes saved")).toBeVisible({ timeout: 10_000 });
    // persisted
    await page.reload(); await canvasReady(page, '[data-qs-page="1"]'); await expect(page.getByTestId("qs-field")).toHaveCount(6);
    // 7. send: emails per party, links only (Send email unticked), order preserved
    const u = Date.now(); const client = `qs-client-${u}@client.example`, studio = `qs-studio-${u}@client.example`;
    await page.getByTestId("qs-send").click();
    await page.getByTestId("email-Client").fill(client); await page.getByTestId("email-Studio").fill(studio);
    await page.getByTestId("send-email-toggle").uncheck(); await shot(page, "03-send-dialog");
    const resP = linksFromDialog(page); await page.getByTestId("send-submit").click(); const sent = await resP;
    await expect(page.getByTestId("send-links")).toContainText(client);
    const doc = sent.submissions[0].document_id; const clientLink = new URL(sent.submissions[0].links[0].url).pathname;
    await page.getByTestId("send-done").click(); await page.waitForURL(`**/quick-sign/${id}/submissions`);
    await expect(page.getByTestId("submission-recipient").first()).toContainText("SENT");
    await expect(page.getByTestId("submission-recipient").nth(1)).toContainText("AWAITING");
    await shot(page, "04-submissions-sent");
    // 8. Client signs (mobile), guided step by step
    const c1 = await signAt(browser, clientLink, async r => {
      await expect(r.getByText(/Step \d+ of \d+:/)).toBeVisible(); await expect(r.getByText("1 required field left")).toBeVisible();
      await r.getByTestId("next-field").click();
      await r.getByLabel(/Budget \(EUR\)/).fill("18400");
    }, { mobile: true, shotName: "05-client-signing-mobile" }); await c1.ctx.close();
    // 9. the Studio's turn: Copy link on the submissions page issues their link
    await page.reload(); await expect(page.getByTestId("submission-recipient").nth(1)).toContainText("SENT");
    const linkRes = page.waitForResponse(r => r.url().includes(`/documents/${doc}/recipients/`) && r.url().endsWith("/link"));
    await page.getByTestId("copy-link").first().click(); const studioLink = new URL((await (await linkRes).json()).url).pathname;
    const c2 = await signAt(browser, studioLink, async () => {});
    // 10. completion: download the signed PDF and email a copy
    const dl = c2.r.waitForEvent("download"); await c2.r.getByTestId("download-signed").click(); const file = await dl;
    const bytes = fs.readFileSync((await file.path())!); expect(bytes.subarray(0, 5).toString()).toBe("%PDF-"); fs.writeFileSync(`${EV}/signed-design-services.pdf`, bytes);
    await c2.r.getByTestId("email-copy").click(); await expect(c2.r.getByTestId("email-copy")).toContainText(`Sent to ${studio}`);
    await shot(c2.r, "06-completed"); await c2.ctx.close();
    await page.reload(); await expect(page.getByTestId("submission-recipient").nth(1)).toContainText("SIGNED");
    await expect(page.getByTestId("submission")).toContainText("Download");
    expect(errs.filter(e => !/ResizeObserver/.test(e))).toEqual([]);
  });

  test("three ready templates: install and sign each with every field type", async ({ page, browser }) => {
    test.setTimeout(300_000);
    await login(page); const api = await apiOf(page);
    for (const slug of ["mutual-nda", "services-agreement", "media-release"]) {
      await page.goto("/quick-sign"); await page.getByTestId(`use-${slug}`).click();
      await page.waitForURL(/\/quick-sign\/[0-9a-f-]{36}$/); await canvasReady(page, '[data-qs-page="1"]');
      const tpl = (await api("GET", `/sign-templates/${page.url().split("/").pop()}`)).body;
      await expect(page.getByTestId("qs-field")).toHaveCount(tpl.fields.length);
      if (slug === "services-agreement") await shot(page, "07-template-services");
      const u = Date.now(); const [r1, r2] = tpl.roles; const e1 = `${slug}-1-${u}@client.example`, e2 = `${slug}-2-${u}@client.example`;
      await page.getByTestId("qs-send").click(); await page.getByTestId("send-tab-detailed").click();
      await page.getByRole("textbox", { name: `${r1} name`, exact: true }).fill("Aoife Byrne"); await page.getByTestId(`email-${r1}`).fill(e1);
      await page.getByRole("textbox", { name: `${r2} name`, exact: true }).fill("Brian Walsh"); await page.getByTestId(`email-${r2}`).fill(e2);
      const resP = linksFromDialog(page); await page.getByTestId("send-submit").click(); const sent = await resP;
      expect(sent.submissions[0].delivery).toBe("email");
      // the first party's link arrives by email
      const first = await mailLink(api, e1, /\/sign\//); expect(first).toBe(new URL(sent.submissions[0].links[0].url).pathname);
      const fillFor = (who: string) => async (r: Page) => {
        for (const inp of await r.locator('[data-testid^="sign-page-"] input[type=text]:not([inputmode]), [data-testid^="sign-page-"] input:not([type])').all()) await inp.fill(`${who} value`);
        for (const inp of await r.locator('[data-testid^="sign-page-"] input[inputmode=decimal]').all()) await inp.fill("650");
        for (const inp of await r.locator('[data-testid^="sign-page-"] input[type=tel]').all()) await inp.fill("+353 1 234 5678");
        for (const cb of await r.locator('[data-testid^="sign-page-"] input[type=checkbox]').all()) await cb.check();
        if (await r.getByTestId("multi-toggle").count()) { await r.getByTestId("multi-toggle").click(); await r.getByLabel("Website").check(); await r.getByLabel("Print").check(); await r.getByRole("button", { name: "Done" }).click(); await expect(r.getByTestId("multi-toggle")).toHaveText("Website, Print"); }
        if (await r.getByTestId("upload-file").count()) await r.getByTestId("upload-file").setInputFiles(FIXTURE);
        if (await r.getByTestId("upload-stamp").count()) await r.getByTestId("upload-stamp").setInputFiles({ name: "stamp.png", mimeType: "image/png", buffer: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==", "base64") });
      };
      const a = await signAt(browser, first, fillFor("Aoife"), { shotName: slug === "media-release" ? "08-media-release-participant" : undefined }); await a.ctx.close();
      const second = await mailLink(api, e2, /\/sign\//);
      const b = await signAt(browser, second, fillFor("Brian"));
      await expect(b.r.getByTestId("download-signed")).toBeVisible();
      const pdf = await b.r.request.get(await b.r.getByTestId("download-signed").getAttribute("href") as string); expect(pdf.status()).toBe(200);
      fs.writeFileSync(`${EV}/signed-${slug}.pdf`, await pdf.body()); await b.ctx.close();
      await expect.poll(async () => (await api("GET", `/documents/${sent.submissions[0].document_id}`)).body.status).toBe("completed");
    }
  });

  test("upload list (CSV) sends many, export works, and Sign yourself goes straight to signing", async ({ page }) => {
    test.setTimeout(180_000);
    await login(page); const api = await apiOf(page);
    const tpl = (await api("POST", "/sign-templates/library/mutual-nda", {})).body;
    await page.goto(`/quick-sign/${tpl.id}`); await canvasReady(page, '[data-qs-page="1"]');
    const u = Date.now(); const rows = [1, 2, 3, 4].map(i => `co${i}-${u}@client.example,Company ${i},cp${i}-${u}@client.example,Counterparty ${i}`);
    await page.getByTestId("qs-send").click(); await page.getByTestId("send-tab-list").click();
    await page.getByTestId("csv-text").fill(["Company email,Company name,Counterparty email,Counterparty name", ...rows].join("\n"));
    await expect(page.getByText("4 row(s)")).toBeVisible(); await shot(page, "09-upload-list");
    const resP = linksFromDialog(page); await page.getByTestId("send-submit").click(); const sent = await resP;
    expect(sent.count).toBe(4);
    await page.getByTestId("send-done").click(); await expect(page.getByTestId("submission")).toHaveCount(4);
    const csv = await page.request.get(`/api/v1/sign-templates/${tpl.id}/submissions.csv`); expect((await csv.text()).trim().split("\n").length).toBe(9);
    // Sign yourself: the signed-in user is the first party and lands on the signing page
    await page.goto(`/quick-sign/${tpl.id}`); await page.getByTestId("qs-sign-yourself").click();
    await expect(page.getByLabel("Company email")).toHaveValue("demo@wigmore.dev");
    await page.getByTestId("email-Counterparty").fill(`self-cp-${u}@client.example`);
    await page.getByTestId("send-submit").click();
    await page.waitForURL(/\/sign\//); await expect(page.getByTestId("sign-page-1")).toBeVisible();
    await expect(page.getByText(/Signing as/)).toBeVisible(); await expect(page.getByText("demo@wigmore.dev")).toBeVisible();
  });
});
