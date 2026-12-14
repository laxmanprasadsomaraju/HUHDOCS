import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { writeFileSync, mkdirSync } from "node:fs";
import { ALL_PATHS } from "./helpers";

const REQUIRED = ["/", "/pricing/", "/security/"];
const findings: Record<string, { id: string; impact: string | null | undefined; nodes: number }[]> = {};

for (const path of REQUIRED) {
  test(`axe: no serious/critical violations on ${path} @mobile`, async ({ page }, info) => {
    await page.goto(path);
    const r = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "best-practice"]).analyze();
    const bad = r.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
    findings[`${info.project.name} ${path}`] = r.violations.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length }));
    expect(bad.map((v) => `${v.id} (${v.impact}): ${v.nodes.map((n) => n.target.join(" ")).slice(0, 3).join(", ")}`)).toEqual([]);
  });
}

test("axe sweep of every other page (report, serious/critical fail) @mobile", async ({ page }, info) => {
  test.setTimeout(180_000);
  const failures: string[] = [];
  for (const path of ALL_PATHS.filter((p) => !REQUIRED.includes(p))) {
    await page.goto(path);
    const r = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"]).analyze();
    findings[`${info.project.name} ${path}`] = r.violations.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length }));
    for (const v of r.violations) if (v.impact === "serious" || v.impact === "critical") failures.push(`${path}: ${v.id} (${v.impact}) ${v.nodes.map((n) => n.target.join(" ")).slice(0, 2).join(", ")}`);
  }
  expect(failures).toEqual([]);
});

test.afterAll(async ({}, info) => {
  mkdirSync("test-results", { recursive: true });
  writeFileSync(`test-results/axe-${info.project.name}.json`, JSON.stringify(findings, null, 2));
});
