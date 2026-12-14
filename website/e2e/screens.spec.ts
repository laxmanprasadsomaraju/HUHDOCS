import { test } from "@playwright/test";
import { mkdirSync } from "node:fs";
import { ALL_PATHS } from "./helpers";

// Not part of the pass/fail suite: captures evidence screenshots for VERIFICATION.md.
const name = (p: string) => (p === "/" ? "home" : p.replace(/^\/|\/$/g, "").replace(/\//g, "__"));
for (const path of ALL_PATHS) {
  test(`capture ${path}`, async ({ page }, info) => {
    await page.route("**/api/v1/public/status", (r) => r.abort("connectionrefused"));
    await page.goto(path);
    await page.evaluate(async () => {
      const imgs = Array.from(document.images);
      for (const img of imgs) img.loading = "eager";
      await Promise.all(imgs.map((i) => i.decode().catch(() => undefined)));
    });
    await page.waitForTimeout(150);
    mkdirSync("verification", { recursive: true });
    await page.screenshot({ path: `verification/${info.project.name}-${name(path)}.png`, fullPage: true });
  });
}
