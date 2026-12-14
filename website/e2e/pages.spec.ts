import { test, expect } from "@playwright/test";
import { ALL_PATHS, ROUTES } from "./helpers";

test.describe("every page renders", () => {
  for (const path of ALL_PATHS) {
    test(`${path} → 200, one h1, metadata, images load @mobile`, async ({ page }) => {
      test.setTimeout(60_000);
      const errors: string[] = [];
      page.on("pageerror", (e) => errors.push(e.message));
      const res = await page.goto(path);
      expect(res?.status(), "HTTP status").toBe(200);
      const h1 = page.locator("h1");
      await expect(h1).toHaveCount(1);
      await expect(h1).toBeVisible();
      const expected = ROUTES.find((r) => r.path === path)?.h1;
      if (expected) await expect(h1).toContainText(expected);
      await expect(page.locator('meta[name="description"]')).toHaveAttribute("content", /.{40,}/);
      await expect(page.locator('meta[property="og:title"]')).toHaveAttribute("content", /Wigmore Doc/);
      await expect(page.locator('link[rel="canonical"]')).toHaveAttribute("href", new RegExp(`${path.replace(/[/]/g, "\\/")}$`));
      await expect(page.locator("main#main")).toHaveCount(1);
      await expect(page.locator("header")).toHaveCount(1);
      await expect(page.locator("footer")).toHaveCount(1);
      // all images (scroll so lazy ones load) must decode
      await page.evaluate(async () => {
        const imgs = Array.from(document.images);
        for (const img of imgs) img.loading = "eager";
        await Promise.all(imgs.map((i) => i.decode().catch(() => undefined)));
      });
      const broken = await page.evaluate(() => Array.from(document.images).filter((i) => !(i.complete && i.naturalWidth > 0)).map((i) => i.src));
      expect(broken, "broken images").toEqual([]);
      // no horizontal overflow
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(overflow, "horizontal overflow (px)").toBeLessThanOrEqual(0);
      expect(errors, "page errors").toEqual([]);
    });
  }
});

test("sitemap.xml lists every page and robots.txt points to it", async ({ request }) => {
  const sm = await (await request.get("/sitemap.xml")).text();
  for (const p of ALL_PATHS) expect(sm).toContain(`${p}</loc>`);
  const robots = await (await request.get("/robots.txt")).text();
  expect(robots).toMatch(/Sitemap: .*\/sitemap\.xml/);
});

test("skip link moves focus to main content", async ({ page }) => {
  await page.goto("/");
  await page.keyboard.press("Tab");
  const skip = page.getByRole("link", { name: "Skip to content" });
  await expect(skip).toBeFocused();
  await skip.press("Enter");
  await expect(page).toHaveURL(/#main$/);
});

test("legal pages show the draft banner", async ({ page }) => {
  for (const p of ["/privacy/", "/terms/"]) {
    await page.goto(p);
    await expect(page.getByTestId("draft-banner")).toContainText("Draft — pending qualified legal review");
  }
});

test("integrations: all 17 providers labelled honestly, never 'production-ready'", async ({ page }) => {
  await page.goto("/integrations/");
  await expect(page.locator(".int-card")).toHaveCount(17);
  await expect(page.locator(".int-card .badge", { hasText: "Built — verification with live accounts in progress" })).toHaveCount(17);
  const body = (await page.locator("body").innerText()).toLowerCase();
  expect(body).not.toContain("production-ready");
  expect(body).not.toContain("production ready");
});

test("no forbidden claims anywhere", async ({ page }) => {
  test.setTimeout(120_000);
  const forbidden = [/10 minutes/i, /soc 2 certified/i, /iso 27001 certified/i, /all systems operational/i, /production[- ]ready/i, /testimonial/i, /trusted by/i];
  for (const p of ALL_PATHS) {
    await page.goto(p);
    const text = await page.locator("body").innerText();
    for (const re of forbidden) expect(text, `${p} contains ${re}`).not.toMatch(re);
  }
});
