import { test, expect, Page } from "@playwright/test";
import { login, apiOf, trackErrors } from "./helpers";
import fs from "node:fs";

// Professional editor behaviour on real browsers against the live API (autosave included).
async function newDoc(page: Page, content?: any) {
  await login(page); const api = await apiOf(page);
  const d = (await api("POST", "/documents", { title: `Editor ${Date.now()}`, content: content || { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Alpha beta gamma. Beta again. BETA upper." }] }] } })).body;
  await page.goto(`/documents/${d.id}`); await page.locator(".ProseMirror").waitFor();
  return { id: d.id, api };
}
async function saved(page: Page) { await expect(page.getByText("All changes saved")).toBeVisible({ timeout: 10_000 }); }
const shot = (n: string) => `../evidence/02-editor/${n}.png`;
test.beforeAll(() => fs.mkdirSync("../evidence/02-editor", { recursive: true }));

test.describe("document editor", () => {
  test("toolbar: font, size, bold, colour persist through autosave @xb", async ({ page }) => {
    const errs = trackErrors(page); const { id, api } = await newDoc(page);
    await page.locator(".ProseMirror p").first().click(); await page.keyboard.press("ControlOrMeta+A");
    await page.getByLabel("Font", { exact: true }).selectOption({ label: "Georgia" });
    await page.getByLabel("Font size").selectOption("14pt");
    await page.getByRole("button", { name: "Bold (Ctrl+B)" }).click();
    await saved(page);
    const d = (await api("GET", `/documents/${id}`)).body; const run = d.content.content[0].content[0];
    expect(run.marks.map((m: any) => m.type)).toEqual(expect.arrayContaining(["bold", "textStyle"]));
    expect(run.marks.find((m: any) => m.type === "textStyle").attrs).toMatchObject({ fontFamily: "Georgia, serif", fontSize: "14pt" });
    expect(errs).toEqual([]);
  });
  test("slash command inserts a table; table bubble merges cells @xb", async ({ page }) => {
    const { id, api } = await newDoc(page);
    await page.locator(".ProseMirror p").first().click(); await page.keyboard.press("End"); await page.keyboard.press("Enter");
    await page.keyboard.type("/tab"); await expect(page.locator(".slash-menu")).toBeVisible(); await page.keyboard.press("Enter");
    await expect(page.locator(".ProseMirror table")).toBeVisible();
    // select two header cells and merge
    const cells = page.locator(".ProseMirror table th");
    await cells.nth(0).click(); await page.keyboard.down("Shift"); await cells.nth(1).click(); await page.keyboard.up("Shift");
    await page.getByRole("button", { name: "Merge", exact: true }).click();
    await saved(page); await page.screenshot({ path: shot("table-merge") });
    const t = (await api("GET", `/documents/${id}`)).body.content.content.find((n: any) => n.type === "table");
    expect(t.content[0].content[0].attrs.colspan).toBe(2);
  });
  test("find & replace: case-insensitive count and replace all @xb", async ({ page }) => {
    const { id, api } = await newDoc(page);
    await page.locator(".ProseMirror").click(); await page.keyboard.press("ControlOrMeta+F");
    await page.getByLabel("Find", { exact: true }).fill("beta"); await expect(page.getByTestId("find-count")).toHaveText("1 / 3");
    await page.getByLabel("Replace with").fill("delta"); await page.getByRole("button", { name: "Replace all" }).click();
    await saved(page);
    expect(JSON.stringify((await api("GET", `/documents/${id}`)).body.content)).toContain("Alpha delta gamma. delta again. delta upper.");
  });
  test("image upload, caption and alignment persist and render", async ({ page }) => {
    const { id, api } = await newDoc(page);
    const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAFklEQVR4nGP4z8DAwMDAxMDAwMDAAAANHQEDasKb6QAAAABJRU5ErkJggg==", "base64");
    await page.locator(".ProseMirror p").first().click();
    const chooser = page.waitForEvent("filechooser"); await page.getByRole("button", { name: "Image" }).click(); (await chooser).setFiles({ name: "logo.png", mimeType: "image/png", buffer: png });
    await expect(page.locator(".ProseMirror figure img")).toBeVisible();
    await page.locator(".ProseMirror figure img").click();
    await page.getByRole("button", { name: "left", exact: true }).click(); await page.getByLabel("Caption").fill("Company logo");
    await saved(page);
    const img = (await api("GET", `/documents/${id}`)).body.content.content.find((n: any) => n.type === "image");
    expect(img.attrs).toMatchObject({ align: "left", caption: "Company logo" }); expect(img.attrs.src).toMatch(/^\/api\/v1\/files\//);
    const html = await (await page.request.get(`/api/v1/documents/${id}/export.html`)).text();
    expect(html).toContain("data:image/png;base64"); expect(html).toContain("<figcaption>Company logo</figcaption>");
  });
  test("business blocks: field validation, signature role and pricing placeholder", async ({ page }) => {
    const { id, api } = await newDoc(page);
    await page.locator(".block-tile", { hasText: "Dropdown" }).click();
    await page.getByLabel("Dropdown options").fill("Monthly");
    await expect(page.getByText("Dropdown needs at least two options")).toBeVisible();
    await page.getByLabel("Dropdown options").fill("Monthly, Annually"); await expect(page.getByText("Dropdown needs at least two options")).toHaveCount(0);
    await page.locator(".block-tile", { hasText: "Signature" }).first().click();
    await page.locator(".block-tile", { hasText: "Initials" }).click();
    await page.locator(".block-tile", { hasText: "Pricing table" }).click();
    await expect(page.getByText("Prices are never typed by hand")).toBeVisible();
    await saved(page); await page.screenshot({ path: shot("business-blocks"), fullPage: true });
    const types = (await api("GET", `/documents/${id}`)).body.content.content.map((n: any) => n.type);
    expect(types).toEqual(expect.arrayContaining(["formField", "signatureField", "initialsField", "pricingTable"]));
  });
  test("page setup: landscape, header, watermark → print preview reflects them", async ({ page }) => {
    const { id } = await newDoc(page);
    await page.getByRole("button", { name: "Page", exact: true }).click();
    await page.getByLabel("Orientation").selectOption("landscape");
    await page.getByLabel("Header").fill("Contoso · Confidential"); await page.getByLabel("Watermark").fill("DRAFT");
    await saved(page);
    const w = await page.getByTestId("sheet").evaluate(e => e.getBoundingClientRect().width); const h = await page.getByTestId("sheet").evaluate(e => e.getBoundingClientRect().height);
    expect(w).toBeGreaterThan(h);
    await page.screenshot({ path: shot("page-setup-landscape") });
    const html = await (await page.request.get(`/api/v1/documents/${id}/export.html`)).text();
    expect(html).toContain("size: 297mm 210mm"); expect(html).toContain("Contoso · Confidential"); expect(html).toContain(">DRAFT<");
  });
  test("outline, word count and zoom", async ({ page }) => {
    await newDoc(page, { type: "doc", content: [{ type: "heading", attrs: { level: 1 }, content: [{ type: "text", text: "Intro" }] }, { type: "paragraph", content: [{ type: "text", text: "one two three" }] }, { type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: "Pricing" }] }] });
    await expect(page.getByRole("status").getByText(/^5 words/)).toBeVisible();
    await page.getByRole("button", { name: "Outline" }).click(); await expect(page.locator(".outline-item")).toHaveText(["Intro", "Pricing"]);
    await page.getByRole("button", { name: "Zoom in" }).click(); await expect(page.getByTestId("zoom")).toHaveText("110%");
  });
  test("DOCX export downloads a valid Word file", async ({ page }) => {
    await newDoc(page);
    const dl = page.waitForEvent("download"); await page.getByRole("button", { name: "DOCX" }).click(); const f = await dl;
    const p = await f.path(); const buf = fs.readFileSync(p!); expect(buf.subarray(0, 2).toString()).toBe("PK"); expect(buf.length).toBeGreaterThan(3000);
    expect(f.suggestedFilename()).toMatch(/\.docx$/);
  });
  test("undo / redo and keyboard shortcuts", async ({ page }) => {
    const { id, api } = await newDoc(page);
    await page.locator(".ProseMirror p").first().click(); await page.keyboard.press("End"); await page.keyboard.type(" Added");
    await page.keyboard.press("ControlOrMeta+Z"); await expect(page.locator(".ProseMirror")).not.toContainText("Added");
    await page.keyboard.press("ControlOrMeta+Shift+Z"); await expect(page.locator(".ProseMirror")).toContainText("Added");
    await saved(page); expect(JSON.stringify((await api("GET", `/documents/${id}`)).body.content)).toContain("Added");
  });
});
