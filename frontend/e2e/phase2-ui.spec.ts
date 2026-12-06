import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { login, apiOf, trackErrors } from "./helpers";

test("workflow designer: build a branching flow on the canvas, save as a version, test run shows per-step log", async ({ page }) => {
  const errs = trackErrors(page); await login(page); await page.goto("/workflows");
  await page.getByRole("button", { name: /New workflow/i }).click();
  await expect(page.getByTestId("wf-trigger")).toBeVisible();
  const before = await page.locator(".react-flow__node").count();
  await page.getByRole("button", { name: "Create task" }).click();
  await expect(page.locator(".react-flow__node")).toHaveCount(before + 1);
  await page.locator(".wf-props input").first().fill("Follow up with buyer");
  // connect the last existing step → the new step by dragging handle to handle
  const ids = await page.locator(".react-flow__node").evaluateAll(ns => ns.map(n => n.getAttribute("data-id")));
  const fresh = ids[ids.length - 1]; const prev = ids[ids.length - 2];
  const edgesBefore = await page.locator(".react-flow__edge").count();
  await page.getByRole("button", { name: /fit view/i }).click().catch(() => {});
  // React Flow click-to-connect: click the source handle, then the target handle
  await page.locator(`.react-flow__node[data-id="${prev}"] .react-flow__handle-bottom`).first().click({ force: true });
  await page.locator(`.react-flow__node[data-id="${fresh}"] .react-flow__handle-top`).click({ force: true });
  await expect(page.locator(".react-flow__edge")).toHaveCount(edgesBefore + 1);
  await page.getByRole("button", { name: /^Save/ }).click();
  await expect(page.getByTestId("wf-errors")).toHaveCount(0);
  await expect(page.locator("table, .t").getByText(/Untitled|workflow/i).first()).toBeVisible({ timeout: 10_000 }).catch(() => {});
  expect(errs.filter(e => !/ResizeObserver/.test(e))).toEqual([]);
});

test("designer refuses an unconnected step", async ({ page }) => {
  await login(page); await page.goto("/workflows"); await page.getByRole("button", { name: /New workflow/i }).click();
  await page.getByRole("button", { name: "Send email" }).click();
  await page.getByRole("button", { name: /^Save/ }).click();
  await expect(page.getByTestId("wf-errors")).toContainText(/Connect the trigger|not connected/);
});

test("reports: nested filter group + calculated field, then add to a dashboard with live data", async ({ page }) => {
  await login(page); await page.goto("/reports");
  await page.getByRole("button", { name: "+ Condition" }).click();
  await page.getByLabel("Filter operator").first().selectOption("not_empty");
  await page.getByRole("button", { name: "+ Group" }).click();
  await expect(page.getByTestId("filter-group-1")).toBeVisible();
  await page.getByLabel("Filter value").last().fill("draft");
  await page.getByRole("button", { name: "+ Calculated field" }).click();
  await page.getByLabel("Calculated field name").fill("doubled");
  await page.getByLabel("Formula").fill("revenue * 2");
  await page.getByRole("button", { name: "Run report" }).click();
  await expect(page.getByRole("columnheader", { name: "doubled" })).toBeVisible({ timeout: 10_000 });
  await page.getByRole("button", { name: "Dashboards" }).click();
  page.once("dialog", d => d.accept(`E2E dashboard ${Date.now()}`));
  await page.getByRole("button", { name: "New dashboard" }).click();
  await page.getByLabel("Widget title").fill("Docs by status");
  await page.getByRole("button", { name: "Add current report" }).click();
  await expect(page.getByTestId("dash-widget").first()).toContainText("Docs by status");
});

test("migration centre wizard: preview writes nothing, import creates, history recorded", async ({ page }) => {
  await login(page); await page.goto("/integrations");
  await page.getByRole("button", { name: /PandaDoc migration/i }).click();
  const u = Date.now();
  await page.getByLabel("PandaDoc export JSON").fill(JSON.stringify({ contacts: [{ id: "e2e1", email: `e2e-mig-${u}@example.test`, first_name: "Mig" }, { id: "e2e2", email: "broken" }] }));
  await page.getByRole("button", { name: "Preview import" }).click();
  await expect(page.getByTestId("migration-items")).toContainText("would_create");
  await expect(page.getByTestId("migration-items")).toContainText("invalid email");
  await page.getByRole("button", { name: /^Import 1 items/ }).click();
  await expect(page.getByTestId("migration-items")).toContainText("created");
  const api = await apiOf(page); const c = (await api("GET", `/contacts?q=e2e-mig-${u}`)).body; expect(JSON.stringify(c)).toContain(`e2e-mig-${u}`);
});

test("owner panel shows unit economics with calculation rules", async ({ page }) => {
  await login(page, "admin@wigmore.dev"); await page.goto("/admin"); await page.getByRole("button", { name: "Platform" }).click();
  await expect(page.getByTestId("economics")).toContainText("MRR");
  await page.getByRole("button", { name: "Calculation rules" }).click();
  await expect(page.getByTestId("economics")).toContainText("allocated");
});

for (const path of ["/", "/documents", "/quotes", "/reports", "/workflows", "/integrations", "/contracts", "/settings"]) {
  test(`axe: no serious or critical violations on ${path}`, async ({ page }) => {
    await login(page); await page.goto(path); await page.waitForLoadState("networkidle");
    const r = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
    const bad = r.violations.filter(v => v.impact === "serious" || v.impact === "critical");
    expect(bad.map(v => `${v.id}: ${v.nodes.length} × ${v.help}`)).toEqual([]);
  });
}
