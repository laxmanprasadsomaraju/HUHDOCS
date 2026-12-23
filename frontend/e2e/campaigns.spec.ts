import { test, expect, Page } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf, trackErrors } from "./helpers";

// Branded email campaigns end to end in the browser, delivered through real SMTP to Mailpit:
// - brand kit (address, colour, logo upload, live preview)
// - campaign from a ready design: drag-and-drop builder, document block, audience by tag
// - test send, send now, headers and attachment checked in Mailpit
// - click tracking, unsubscribe, report, schedule and cancel
const EV = "../evidence/30-email-campaigns";
const MAILPIT = process.env.MAILPIT_URL || "http://localhost:8025";
const shot = (p: Page, n: string) => p.screenshot({ path: `${EV}/${n}.png`, fullPage: false });
const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAADAAAAAQCAYAAABQrvyxAAAAOElEQVR4nO3PMQ0AAAjAMBxgDFMoBxEcC8mO/V1k9XwuaIADNMABGuAADXCABjhAAxygAQ7QgGsLBACRTEqBzVgAAAAASUVORK5CYII=", "base64");

async function mail(req: any, to: string, subject: RegExp, tries = 40) {
  for (let i = 0; i < tries; i++) {
    const s = await (await req.get(`${MAILPIT}/api/v1/search?query=${encodeURIComponent("to:" + to)}`)).json();
    const m = (s.messages || []).find((x: any) => subject.test(x.Subject));
    if (m) return { full: await (await req.get(`${MAILPIT}/api/v1/message/${m.ID}`)).json(), headers: await (await req.get(`${MAILPIT}/api/v1/message/${m.ID}/headers`)).json() };
    await new Promise(r => setTimeout(r, 500));
  }
  throw new Error(`no mail to ${to} matching ${subject}`);
}

test.describe("email campaigns", () => {
  test.beforeAll(() => fs.mkdirSync(EV, { recursive: true }));

  test("brand kit → design → audience → test → send → track → unsubscribe → report → schedule", async ({ page, request }) => {
    test.setTimeout(300_000);
    const errors = trackErrors(page);
    await login(page); const api = await apiOf(page); const u = Date.now().toString(36);

    // 1) Brand kit
    await page.goto("/brand");
    await page.getByTestId("kit-address").fill("Wigmore Demo Ltd, 1 Harbour Road\nLimerick V94, Ireland");
    const primary = page.getByTestId("kit-primary_color"); await primary.fill("#0f4c81");
    await expect(page.getByTestId("kit-save")).toHaveText("Saved", { timeout: 10_000 });
    await page.getByTestId("kit-logo-file").setInputFiles({ name: "logo.png", mimeType: "image/png", buffer: PNG });
    await expect(page.getByText("Logo uploaded")).toBeVisible();
    await expect(page.frameLocator('[data-testid="kit-preview"]').getByText("Your brand, every email")).toBeVisible();
    await shot(page, "01-brand-kit");

    // 2) Audience: two opted-in contacts with a fresh tag, one without consent
    const tag = `e2e-${u}`;
    for (const [n, consent] of [["nora", true], ["liam", true], ["omar", false]] as const) {
      const r = await api("POST", "/contacts", { first_name: n[0].toUpperCase() + n.slice(1), last_name: "Quinn", email: `${n}-${u}@client.example`, tags: [tag], marketing_consent: consent });
      expect(r.status).toBe(201);
    }
    const docs = (await api("GET", "/documents?view=active")).body.items as any[];
    const doc = docs.find(d => d.kind !== "pdf") || docs[0];

    // 3) New campaign from a ready design
    await page.goto("/campaigns"); await page.getByTestId("new-campaign").click();
    await page.getByTestId("tpl-proposal-follow-up").click();
    await page.waitForURL(/\/campaigns\/[0-9a-f-]{36}$/);
    const id = page.url().split("/").pop()!;
    const frame = page.frameLocator('[data-testid="eb-preview"]');
    await expect(frame.getByText("Your proposal is ready")).toBeVisible({ timeout: 15_000 });

    // drag a Button block from the palette to the top of the outline, then edit it
    await page.getByTestId("eb-pal-button").dragTo(page.getByTestId("eb-drop-0"));
    await expect(page.getByTestId("eb-row-0")).toContainText("Button");
    await page.getByTestId("eb-button-label").fill("See our pricing");
    await page.getByTestId("eb-button-url").fill("https://acme.example/pricing");
    await expect(frame.getByText("See our pricing")).toBeVisible();
    // drag it back down below the heading (reorder)
    await page.getByTestId("eb-row-0").dragTo(page.getByTestId("eb-drop-2"));
    await expect(page.getByTestId("eb-row-1")).toContainText("See our pricing");
    // pick the document for the document block by clicking it in the preview
    await frame.getByText("Review the proposal").click();
    await page.getByTestId("eb-doc-select").selectOption(doc.id);
    await expect(frame.getByText(doc.title).first()).toBeVisible();
    // edit the heading text
    await frame.getByText("Your proposal is ready").click();
    await page.getByTestId("eb-heading-text").fill("Hi {{first_name}}, your proposal is ready");
    await expect(frame.getByText("Hi Alex, your proposal is ready")).toBeVisible();
    await expect(page.getByTestId("save-state")).toHaveText("Saved", { timeout: 10_000 });
    await shot(page, "02-builder-desktop");
    await page.getByTestId("eb-mobile").click(); await shot(page, "03-builder-phone");

    // 4) Audience by tag
    await page.getByTestId("tab-audience").click();
    await page.getByTestId("audience-tags").getByText(tag).click();
    await expect(page.getByTestId("eligible-count")).toHaveText("2");
    await shot(page, "04-audience");

    // 5) Settings: attach the document as PDF, tag the campaign
    await page.getByTestId("tab-settings").click();
    await page.getByTestId("attach-docs").check();
    await page.getByTestId("campaign-tags").fill("proposals, e2e"); await page.getByTestId("campaign-tags").blur();
    await expect(page.getByTestId("save-state")).toHaveText("Saved", { timeout: 10_000 });

    // 6) Review, test, send now
    await page.getByTestId("tab-send").click();
    await expect(page.getByTestId("ready")).toContainText("2 people");
    await page.getByTestId("test-email").fill(`qa-${u}@acme.example`); await page.getByTestId("send-test").click();
    await expect(page.getByText("Test sent")).toBeVisible();
    await shot(page, "05-review-send");
    page.once("dialog", d => d.accept());
    await page.getByTestId("send-now").click();
    await expect(page.getByTestId("tab-report")).toBeVisible();
    await expect.poll(async () => (await api("GET", `/email-campaigns/${id}`)).body.status, { timeout: 60_000 }).toBe("sent");
    await expect.poll(async () => (await api("GET", `/email-campaigns/${id}`)).body.stats.sent, { timeout: 60_000 }).toBe(2);

    // 7) What arrived in the inbox (real SMTP → Mailpit)
    const test_ = await mail(request, `qa-${u}@acme.example`, /^\[Test\]/);
    expect(test_.full.HTML).not.toContain("/public/t/o/");
    const m = await mail(request, `nora-${u}@client.example`, /Your proposal from/);
    expect(m.full.HTML).toContain("Hi Nora, your proposal is ready");
    expect(m.full.HTML).toContain("#0f4c81");
    expect(m.full.HTML).toContain("Limerick V94");
    expect(m.headers["List-Unsubscribe"]?.[0]).toMatch(/^<http.*\/api\/v1\/public\/unsubscribe\//);
    expect(m.headers["List-Unsubscribe-Post"]?.[0]).toBe("List-Unsubscribe=One-Click");
    expect((m.full.Attachments || []).map((a: any) => a.ContentType)).toContain("application/pdf");
    expect(m.full.Text).toContain("Unsubscribe:");
    const omar = await (await request.get(`${MAILPIT}/api/v1/search?query=${encodeURIComponent(`to:omar-${u}@client.example`)}`)).json();
    expect(omar.messages_count ?? omar.total ?? 0).toBe(0); // no consent → not emailed

    // 8) recipient clicks the pricing link (tracked redirect) and opens the document
    const html: string = m.full.HTML;
    const click = html.match(/href="(http[^"]*\/public\/t\/c\/[^"]+)"/)![1].replace(/&amp;/g, "&");
    const r = await request.get(click, { maxRedirects: 0 }); expect(r.status()).toBe(303); expect(r.headers()["location"]).toBe("https://acme.example/pricing");
    const docLink = html.match(/href="(http[^"]*\/public\/campaign-doc\/[^"]+)"/)![1];
    const pdf = await request.get(docLink); expect(pdf.status()).toBe(200); expect((await pdf.body()).subarray(0, 5).toString()).toBe("%PDF-");

    // 9) unsubscribe page (GET shows a button, POST unsubscribes)
    const unsub = html.match(/href="(http[^"]*\/public\/unsubscribe\/[^"]+)"/)![1];
    const p2 = await page.context().newPage();
    await p2.goto(new URL(unsub).pathname); await expect(p2.getByRole("button", { name: "Unsubscribe" })).toBeVisible();
    await p2.screenshot({ path: `${EV}/06-unsubscribe.png` });
    await p2.getByRole("button", { name: "Unsubscribe" }).click(); await expect(p2.getByText("You're unsubscribed")).toBeVisible(); await p2.close();

    // 10) report
    await page.reload(); await page.getByTestId("tab-report").click();
    await expect(page.getByTestId("rep-sent")).toHaveText("2");
    await expect(page.getByTestId("rep-click")).toHaveText("50%");
    await expect(page.getByTestId("rep-unsub")).toHaveText("1");
    await expect(page.getByTestId("recipients")).toContainText(`omar-${u}@client.example`);
    await shot(page, "07-report");
    const csv = await page.request.get(`/api/v1/email-campaigns/${id}/recipients.csv`); expect(csv.status()).toBe(200);
    expect((await csv.text()).split("\n").filter(Boolean).length).toBe(4);

    // 11) duplicate → schedule tomorrow 09:30 Dublin → cancel back to draft
    await page.getByRole("button", { name: "Duplicate" }).click();
    await page.waitForURL(u2 => !u2.pathname.endsWith(id) && /\/campaigns\/[0-9a-f-]{36}$/.test(u2.pathname));
    await page.getByTestId("tab-send").click();
    const t = new Date(Date.now() + 86_400_000); const day = t.toISOString().slice(0, 10);
    await page.getByTestId("schedule-at").fill(`${day}T09:30`);
    await page.getByLabel("Time zone").selectOption("Europe/Dublin");
    await page.getByTestId("schedule").click();
    await expect(page.getByTestId("scheduled-for")).toContainText("Europe/Dublin");
    await shot(page, "08-scheduled");
    await page.getByTestId("unschedule").click();
    await expect(page.getByTestId("send-now")).toBeVisible();
    expect(errors).toEqual([]);
  });

  test("campaign list and builder work on a phone @mobile", async ({ page }) => {
    await login(page); const api = await apiOf(page);
    const c = (await api("POST", "/email-campaigns", { library_slug: "newsletter", name: "Phone check" })).body;
    await page.goto(`/campaigns/${c.id}`);
    await expect(page.frameLocator('[data-testid="eb-preview"]').getByText("This month at")).toBeVisible({ timeout: 15_000 });
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
    expect(overflow).toBeLessThanOrEqual(2);
    await page.goto("/campaigns"); await expect(page.getByTestId("campaign-row").first()).toBeVisible();
  });
});
