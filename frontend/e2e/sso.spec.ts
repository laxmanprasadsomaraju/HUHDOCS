import { test, expect } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf } from "./helpers";

// OIDC SSO end to end in a real browser: admin configures the IdP (the OIDC test provider in
// scripts/mock-providers, RS256-signed ID tokens), then a new user signs in with SSO and is provisioned.
const EV = "../evidence/25-sso";
test("admin configures OIDC; a new employee signs in with SSO and is provisioned", async ({ page, browser }) => {
  fs.mkdirSync(EV, { recursive: true });
  await login(page, "admin@wigmore.dev");
  await page.goto("/settings"); await page.getByRole("button", { name: "Single sign-on" }).click();
  const s = page.getByTestId("sso-settings");
  await s.getByLabel("Issuer URL").fill("https://idp.example.test"); await s.getByLabel("Client ID").fill("wigmore-e2e"); await s.getByLabel("Client secret").fill("e2e-secret");
  const domain = `e2e-${Date.now()}.test`; await s.getByLabel("Email domains").fill(domain);
  await s.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Single sign-on saved")).toBeVisible();
  await page.waitForTimeout(400); await page.screenshot({ path: `${EV}/sso-settings.png`, fullPage: true });
  const ctx = await browser.newContext(); const p = await ctx.newPage();
  await p.goto("/login"); await p.getByLabel("Work email").fill(`new.hire@${domain}`); await p.getByLabel("Password").focus();
  await expect(p.getByTestId("sso-hint")).toBeVisible(); await p.screenshot({ path: `${EV}/login-sso-hint.png` });
  await p.getByRole("button", { name: "Continue with SSO" }).click();
  await p.locator(".sidebar").waitFor({ timeout: 20_000 });
  await expect(p.locator(".sidebar")).toContainText("new.hire");
  await p.screenshot({ path: `${EV}/signed-in-via-sso.png` });
  const api = await apiOf(page);
  const audit = (await api("GET", "/settings/audit-log?action=member.jit")).body; expect(JSON.stringify(audit)).toContain(`new.hire@${domain}`);
  await api("DELETE", "/settings/sso"); await ctx.close();
});
