import { test, expect } from "@playwright/test";
import { APP_URL } from "./helpers";

const ENDPOINT = `${APP_URL}/api/v1/public/contact`;
async function fill(page: import("@playwright/test").Page) {
  await page.getByLabel("Your name").fill("Aoife Test");
  await page.getByLabel("Work email").fill("aoife@example.ie");
  await page.getByLabel("Company").fill("Example Ltd");
  await page.getByLabel(/message|What would you like to see/).fill("Please show me quoting.");
}

test("contact form shows an error with a mailto fallback when the endpoint is unreachable @mobile", async ({ page }) => {
  await page.route(ENDPOINT, (r) => r.abort("connectionrefused"));
  await page.goto("/contact/");
  await fill(page);
  await page.getByRole("button", { name: "Send message" }).click();
  const st = page.getByTestId("form-status");
  await expect(st.locator('[data-state="error"]')).toBeVisible();
  await expect(st).toContainText("was not sent");
  await expect(st.locator('a[href^="mailto:"]')).toBeVisible();
  await expect(st.locator('[data-state="success"]')).toHaveCount(0);
  await expect(page.getByLabel("Your name")).toHaveValue("Aoife Test");
});

test("contact form shows an error on a non-2xx response", async ({ page }) => {
  await page.route(ENDPOINT, (r) => r.fulfill({ status: 500, contentType: "application/json", body: JSON.stringify({ error: { message: "Server error" } }) }));
  await page.goto("/contact/");
  await fill(page);
  await page.getByRole("button", { name: "Send message" }).click();
  await expect(page.getByTestId("form-status").locator('[data-state="error"]')).toContainText("Server error");
});

test("demo form POSTs the documented JSON and shows success only on 2xx", async ({ page }) => {
  let body: Record<string, unknown> | null = null; let ctype = "";
  await page.route(ENDPOINT, async (r) => { body = r.request().postDataJSON(); ctype = r.request().headers()["content-type"]; await r.fulfill({ status: 201, contentType: "application/json", body: "{}" }); });
  await page.goto("/demo/");
  await expect(page.getByLabel("Book a demo")).toBeChecked();
  await fill(page);
  await page.getByRole("button", { name: "Request a demo" }).click();
  await expect(page.getByTestId("form-status").locator('[data-state="success"]')).toBeVisible();
  expect(ctype).toContain("application/json");
  expect(body).toEqual({ kind: "demo", name: "Aoife Test", email: "aoife@example.ie", company: "Example Ltd", message: "Please show me quoting." });
});

test("status page shows 'Status unavailable' when the endpoint is unreachable @mobile", async ({ page }) => {
  await page.route(`${APP_URL}/api/v1/public/status`, (r) => r.abort("connectionrefused"));
  await page.goto("/status/");
  await expect(page.getByTestId("status-view").locator('[data-state="unavailable"]')).toContainText("Status unavailable");
  await expect(page.locator("body")).not.toContainText(/operational/i);
});

test("status page renders the components the endpoint returns", async ({ page }) => {
  await page.route(`${APP_URL}/api/v1/public/status`, (r) => r.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ status: "degraded", checked_at: "2026-12-14T10:00:00Z", components: [{ name: "API", status: "operational" }, { name: "PDF rendering", status: "degraded", detail: "Slow renders" }, { name: "Email", status: "down" }] }) }));
  await page.goto("/status/");
  const v = page.getByTestId("status-view");
  await expect(v.getByTestId("overall-status")).toHaveText("Some components are degraded");
  await expect(v.locator(".status-list li")).toHaveCount(3);
  await expect(v).toContainText("PDF rendering");
  await expect(v).toContainText("Slow renders");
  await expect(v).toContainText("Down");
});

test("status page treats malformed JSON as unavailable", async ({ page }) => {
  await page.route(`${APP_URL}/api/v1/public/status`, (r) => r.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ ok: true }) }));
  await page.goto("/status/");
  await expect(page.getByTestId("status-view")).toContainText("Status unavailable");
});
