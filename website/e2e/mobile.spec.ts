import { test, expect } from "@playwright/test";

test("mobile navigation opens, lists links and closes with Escape @mobile", async ({ page, isMobile }) => {
  test.skip(!isMobile, "mobile only");
  await page.goto("/");
  const btn = page.getByRole("button", { name: "Menu" });
  await expect(btn).toBeVisible();
  await expect(btn).toHaveAttribute("aria-expanded", "false");
  await btn.click();
  await expect(page.getByRole("button", { name: "Close" })).toHaveAttribute("aria-expanded", "true");
  const nav = page.getByRole("navigation", { name: "Mobile" });
  await expect(nav.getByRole("link", { name: "Pricing" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(nav).toBeHidden();
  await btn.click();
  await nav.getByRole("link", { name: "Pricing" }).click();
  await expect(page).toHaveURL(/\/pricing\/$/);
  await expect(page.getByRole("navigation", { name: "Mobile" })).toBeHidden();
});

test("product tour steps through real screenshots", async ({ page }) => {
  await page.goto("/product/");
  const img = page.locator(".tour figure img");
  const first = await img.getAttribute("src");
  await page.getByRole("button", { name: "Next →" }).click();
  await expect(img).not.toHaveAttribute("src", first!);
  await expect(page.getByText(/Step 2 of \d+/)).toBeVisible();
  await page.getByRole("button", { name: "← Previous" }).click();
  await expect(img).toHaveAttribute("src", first!);
});
