import { test, expect } from "@playwright/test";
import { APP_URL, PRICING, fmtMoney } from "./helpers";

test("pricing toggle switches yearly/monthly values from config @mobile", async ({ page }) => {
  await page.goto("/pricing/");
  const yearly = page.getByTestId("billing-yearly"); const monthly = page.getByTestId("billing-monthly");
  await expect(yearly).toHaveAttribute("aria-pressed", "true");
  for (const p of PRICING.plans) await expect(page.getByTestId(`price-${p.id}`)).toHaveText(fmtMoney(p.annual_per_user_month));
  await monthly.click();
  await expect(monthly).toHaveAttribute("aria-pressed", "true");
  await expect(yearly).toHaveAttribute("aria-pressed", "false");
  for (const p of PRICING.plans) await expect(page.getByTestId(`price-${p.id}`)).toHaveText(fmtMoney(p.monthly_per_user));
  await yearly.click();
  for (const p of PRICING.plans) await expect(page.getByTestId(`price-${p.id}`)).toHaveText(fmtMoney(p.annual_per_user_month));
});

test("fair-use table is generated from config", async ({ page }) => {
  await page.goto("/pricing/");
  const t = page.getByTestId("fair-use-table");
  await expect(t).toContainText(PRICING.fair_use.documents_sent_per_seat_month.toLocaleString("en-IE"));
  await expect(t).toContainText(`${PRICING.fair_use.storage_gb_per_seat} GB`);
  for (const p of PRICING.plans) await expect(t).toContainText(PRICING.fair_use.api_requests_per_minute[p.id].toLocaleString("en-IE"));
  await expect(page.locator("#fair-use")).toBeVisible();
});

test("trial CTA links to the app's registration page with the growth trial", async ({ page }) => {
  const expected = `${APP_URL}/register?plan=growth&trial=1`;
  await page.goto("/pricing/");
  await expect(page.getByTestId("trial-cta")).toHaveAttribute("href", expected);
  await page.goto("/");
  const trialLinks = page.locator(`a[href="${expected}"]`);
  expect(await trialLinks.count()).toBeGreaterThanOrEqual(2);
  await expect(page.locator(`header a[href="${APP_URL}/login"]`).first()).toHaveText("Sign in");
  await expect(page.getByText(`${PRICING.trial.days}-day`).first()).toBeVisible();
});
