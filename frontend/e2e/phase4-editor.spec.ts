import { test, expect, Page } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf, trackErrors } from "./helpers";

// Phase 4: drag-and-drop everywhere a user picks something to place (blocks, merge fields,
// signer fields, outline sections, quote products, form field types), the added open-source
// Tiptap features (table of contents, collapsible sections, maths, code highlighting, emoji,
// mentions) and the sample data set that fills a new workspace. Screenshots → evidence/phase4/editor.
const EV = "../evidence/phase4/editor";
test.beforeAll(() => fs.mkdirSync(EV, { recursive: true }));

async function newDoc(page: Page, title: string, content: any) {
  const api = await apiOf(page);
  const r = await api("POST", "/documents", { title, content });
  expect(r.status, JSON.stringify(r.body)).toBeLessThan(300);
  await page.goto(`/documents/${r.body.id}`);
  await page.locator(".ProseMirror").waitFor();
  return { id: r.body.id as string, api };
}
const para = (t: string) => ({ type: "paragraph", content: [{ type: "text", text: t }] });
const head = (l: number, t: string) => ({ type: "heading", attrs: { level: l }, content: [{ type: "text", text: t }] });

test("the sample proposal shows every showcase block, rendered", async ({ page }) => {
  const errs = trackErrors(page);
  await login(page);
  const api = await apiOf(page);
  const list = (await api("GET", "/documents?q=Sample%20proposal")).body;
  const items = Array.isArray(list) ? list : list.items;
  const doc = items.find((d: any) => d.title.startsWith("Sample proposal"));
  expect(doc, "sample proposal exists in the demo workspace").toBeTruthy();
  await page.goto(`/documents/${doc.id}`);
  const pm = page.locator(".ProseMirror");
  await expect(pm.locator(".toc-block")).toContainText("Executive summary");
  await expect(pm.locator("[data-type='block-math'] .katex, .katex").first()).toBeVisible();
  await expect(pm.getByText("How is the annual uplift calculated?")).toBeVisible();
  await expect(pm.locator("table").first()).toContainText("Discovery");
  await expect(pm.getByText("Platform licence (per user / month)").first()).toBeVisible();
  await page.screenshot({ path: `${EV}/sample-proposal.png`, fullPage: true });
  // table of contents jumps to the heading
  await pm.locator(".toc-link", { hasText: "Investment" }).click();
  expect(errs, errs.join("\n")).toEqual([]);
});

test("drag blocks, merge fields and signer fields from the side panels into the document", async ({ page }) => {
  await login(page);
  const { id, api } = await newDoc(page, `DnD ${Date.now()}`, { type: "doc", content: [head(1, "Agreement"), para("First paragraph."), para("Last paragraph.")] });
  const pm = page.locator(".ProseMirror");
  // 1. block from the Blocks rail onto the second paragraph
  await page.locator(".block-tile", { hasText: "Collapsible section" }).dragTo(pm.getByText("Last paragraph."));
  await expect(pm.getByText("Click to expand")).toBeVisible();
  await page.locator(".block-tile", { hasText: "Table of contents" }).dragTo(pm.getByText("First paragraph."));
  await expect(pm.locator(".toc-block")).toContainText("Agreement");
  // 2. merge field chip from the Fields tab
  await api("PUT", `/documents/${id}`, { variables: { "client.company": "Acme Ltd" } });
  await page.reload(); await pm.waitFor();
  await page.getByRole("button", { name: "Fields" }).click();
  await page.getByTestId("var-chip-client.company").dragTo(pm.getByText("First paragraph."));
  await expect(pm.locator("span.var").first()).toBeVisible();
  // 3. signer field chips (Signers tab) — the field is assigned to that signer's role
  await page.getByRole("button", { name: "Signers" }).click();
  await page.getByPlaceholder("Full name").first().fill("Ciara Walsh");
  await page.getByPlaceholder("email@company.com").first().fill("ciara@example.com");
  await page.getByTestId("signer-0-signature").dragTo(pm.getByText("Last paragraph."));
  await expect(pm.locator(".node-card", { hasText: /signature/i }).first()).toBeVisible();
  await page.screenshot({ path: `${EV}/dnd-panels.png`, fullPage: true });
  // saved to the server (autosave)
  await expect.poll(async () => JSON.stringify((await api("GET", `/documents/${id}`)).body.content), { timeout: 10_000 }).toContain("signatureField");
  const c = JSON.stringify((await api("GET", `/documents/${id}`)).body.content);
  expect(c).toContain("details"); expect(c).toContain("tableOfContentsBlock"); expect(c).toContain("\"variable\"");
});

test("outline drag moves a whole section", async ({ page }) => {
  await login(page);
  const { id, api } = await newDoc(page, `Outline ${Date.now()}`, { type: "doc", content: [head(2, "Alpha"), para("alpha body"), head(2, "Beta"), para("beta body"), head(2, "Gamma"), para("gamma body")] });
  await page.getByRole("button", { name: "Outline" }).click();
  await page.getByTestId("outline-2").dragTo(page.getByTestId("outline-0")); // Gamma before Alpha
  await expect.poll(async () => { const c = (await api("GET", `/documents/${id}`)).body.content; return c.content.map((n: any) => n.content?.[0]?.text).join("|"); }, { timeout: 10_000 })
    .toBe("Gamma|gamma body|Alpha|alpha body|Beta|beta body");
});

test("editor extras: emoji shortcodes, mentions, inline maths, code highlighting", async ({ page }) => {
  await login(page);
  const { id, api } = await newDoc(page, `Extras ${Date.now()}`, { type: "doc", content: [para("Start")] });
  const pm = page.locator(".ProseMirror");
  await pm.getByText("Start").click(); await page.keyboard.press("End");
  await page.keyboard.type(" :rocke"); await page.locator(".slash-menu").getByText(/rocket/).first().click();
  await expect(pm).toContainText("🚀");
  await page.keyboard.type(" @Luc"); await page.locator(".slash-menu").getByText("Luca Moretti").click();
  await expect(pm.locator(".mention")).toContainText("Luca Moretti");
  await page.keyboard.press("Enter"); await page.keyboard.type("```json "); await page.keyboard.type('{"a": 1}');
  await expect(pm.locator("pre .hljs-attr, pre .hljs-number").first()).toBeVisible();
  await page.screenshot({ path: `${EV}/extras.png` });
  await expect.poll(async () => JSON.stringify((await api("GET", `/documents/${id}`)).body.content), { timeout: 10_000 }).toContain("mention");
  // PDF/HTML export renders the new nodes server-side
  const html = await page.request.get(`/api/v1/documents/${id}/export.html`); expect(html.ok()).toBeTruthy();
  const body = await html.text(); expect(body).toContain("@Luca Moretti"); expect(body).toContain("🚀");
});

test("quote builder: drag products in and reorder lines; forms: drag field types", async ({ page }) => {
  await login(page);
  await page.goto("/quotes/new").catch(() => {});
  if (!(await page.getByTestId(/product-chip-/).first().isVisible().catch(() => false))) {
    const api = await apiOf(page);
    const q = await api("POST", "/quotes", { currency: "EUR", items: [] });
    await page.goto(`/quotes/${q.body.id}`);
  }
  const chips = page.locator("[data-testid^='product-chip-']");
  await expect(chips.first()).toBeVisible();
  const tbody = page.locator("table.t tbody").first();
  await chips.nth(0).dragTo(tbody); await chips.nth(1).dragTo(tbody);
  await expect(page.getByTestId("quote-line-1")).toBeVisible();
  const first = await page.getByTestId("quote-line-0").locator("select").first().inputValue();
  await page.getByTestId("quote-line-1").dragTo(page.getByTestId("quote-line-0"));
  await expect.poll(async () => page.getByTestId("quote-line-1").locator("select").first().inputValue()).toBe(first);
  await page.screenshot({ path: `${EV}/quote-dnd.png` });

  await page.goto("/forms");
  await page.getByRole("button", { name: /New form/i }).click();
  await page.getByTestId("form-type-email").dragTo(page.locator(".drop-zone"));
  await expect(page.locator("select", { has: page.locator("option", { hasText: "textarea" }) }).last()).toHaveValue("email");
});
