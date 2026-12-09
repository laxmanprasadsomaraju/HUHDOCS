import { test, expect, Page } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf } from "./helpers";

// Suggesting mode, per-change accept/reject across two live collaborators, range-anchored comments,
// version comparison (redline) and negotiation history — real browsers against the live stack.
const EV = "../evidence/22-track-changes";
// document text without remote-caret labels (decorations rendered inside the editor DOM)
const docText = (l: any) => l.evaluate((el: HTMLElement) => { const c = el.cloneNode(true) as HTMLElement; c.querySelectorAll("[class*=collaboration-carets], [class*=collaboration-cursor]").forEach(x => x.remove()); return c.textContent || ""; });
const para = (t: string) => ({ type: "paragraph", content: [{ type: "text", text: t }] });

async function newDoc(page: Page) {
  const api = await apiOf(page);
  const d = (await api("POST", "/documents", { title: `Negotiation ${Date.now()}`, content: { type: "doc", content: [para("The monthly fee is 100 EUR."), para("Liability is unlimited.")] } })).body;
  return { id: d.id as string, api };
}

test.describe("track changes", () => {
  test.beforeAll(() => fs.mkdirSync(EV, { recursive: true }));

  test("owner suggests, manager sees it live and accepts/rejects individual changes; comment anchored to text; redline", async ({ browser }) => {
    test.setTimeout(120_000);
    const ca = await browser.newContext(); const owner = await ca.newPage(); await login(owner);
    const { id, api } = await newDoc(owner);
    // seat the manager in the org document (same tenant)
    const cm = await browser.newContext(); const mgr = await cm.newPage(); await login(mgr, "manager@wigmore.dev");
    await owner.goto(`/documents/${id}`); await mgr.goto(`/documents/${id}`);
    await expect(owner.getByTestId("collab-status")).toContainText("2 online", { timeout: 25_000 });
    // 1. owner switches to Suggesting and edits: replaces "100" with "120", deletes "unlimited"
    await owner.getByRole("button", { name: "Editing" }).click(); await expect(owner.getByRole("button", { name: "Suggesting" })).toBeVisible();
    const pm = owner.locator(".ProseMirror");
    await pm.getByText("The monthly fee is 100 EUR.").click();
    await owner.keyboard.press("End"); for (let i = 0; i < 5; i++) await owner.keyboard.press("ArrowLeft"); // before " EUR."
    for (let i = 0; i < 3; i++) await owner.keyboard.press("Backspace");
    await owner.keyboard.type("120");
    await expect(pm.locator("del.tc-del")).toHaveText("100"); await expect(pm.locator("ins.tc-ins")).toHaveText("120");
    await pm.getByText("Liability is").click(); await owner.keyboard.press("End"); await owner.keyboard.press("ArrowLeft");
    for (let i = 0; i < 9; i++) await owner.keyboard.press("Backspace");
    await owner.keyboard.type("capped at 12 months of fees");
    await expect(pm).toContainText("unlimited"); // deleted text stays visible, struck through
    await owner.screenshot({ path: `${EV}/owner-suggesting.png` });
    // 2. manager sees the suggestions live and resolves them individually
    const mpm = mgr.locator(".ProseMirror");
    await expect(mpm.locator("ins.tc-ins").first()).toBeVisible({ timeout: 15_000 });
    await mgr.getByRole("button", { name: "Changes" }).click();
    const panel = mgr.getByTestId("changes-panel");
    await expect(panel.getByTestId("change")).toHaveCount(4);
    await expect(panel).toContainText("Aoife");
    // accept the fee change (both halves), reject the liability rewrite (both halves)
    const accept = async (text: string) => panel.getByTestId("change").filter({ hasText: text }).getByRole("button", { name: /^Accept change/ }).click();
    const reject = async (text: string) => panel.getByTestId("change").filter({ hasText: text }).getByRole("button", { name: /^Reject change/ }).click();
    await accept("120"); await accept("100");
    await reject("capped at 12 months of fees"); await reject("unlimited");
    await expect(panel.getByTestId("change")).toHaveCount(0);
    await expect.poll(() => docText(mpm)).toBe("The monthly fee is 120 EUR.Liability is unlimited.");
    await expect.poll(() => docText(pm), { timeout: 10_000 }).toBe("The monthly fee is 120 EUR.Liability is unlimited."); // owner converges
    await mgr.screenshot({ path: `${EV}/manager-resolved.png` });
    // 3. anchored comment from the selection bubble
    await owner.getByRole("button", { name: "Suggesting" }).click(); // back to editing
    await pm.getByText("Liability is unlimited.").click(); await owner.keyboard.press("End"); await owner.keyboard.press("Shift+Home");
    await owner.locator(".bubble").getByRole("button", { name: "Comment" }).click();
    await expect(owner.getByTestId("comment-anchor")).toContainText("Liability is unlimited.");
    const cp = owner.getByTestId("comments-panel"); await cp.getByRole("textbox", { name: "Comment" }).fill("Should we cap this at 12 months?"); await cp.getByRole("button", { name: "Comment", exact: true }).click();
    await expect(owner.getByTestId("comment").first()).toContainText("“Liability is unlimited.”");
    await expect(pm.locator(".cm-anchor")).toHaveText("Liability is unlimited.");
    // 4. history: checkpoint, redline modal and PDF, negotiation timeline
    await owner.keyboard.press("Control+s"); await expect(owner.getByText(/Version \d+ saved/)).toBeVisible();
    await owner.getByRole("button", { name: "History" }).click();
    await owner.getByRole("button", { name: "Compare" }).last().click(); // oldest version (v1) vs current
    const red = owner.getByTestId("redline"); await expect(red.locator("del.tc-del").first()).toHaveText("100"); await expect(red.locator("ins.tc-ins").first()).toHaveText("120");
    await owner.screenshot({ path: `${EV}/redline.png` });
    const pdf = await owner.request.get(`/api/v1/documents/${id}/redline.pdf?from=1`); expect(pdf.status()).toBe(200); fs.writeFileSync(`${EV}/redline.pdf`, await pdf.body());
    await owner.keyboard.press("Escape");
    const neg = (await api("GET", `/documents/${id}/negotiation`)).body.events.map((e: any) => e.action);
    expect(neg.filter((a: string) => a === "negotiation.accepted").length).toBe(2); expect(neg.filter((a: string) => a === "negotiation.rejected").length).toBe(2);
    await ca.close(); await cm.close();
  });

  test("sending is refused while suggestions are pending", async ({ page }) => {
    await login(page); const { id, api } = await newDoc(page);
    await page.goto(`/documents/${id}`); await page.getByRole("button", { name: "Editing" }).click();
    await page.locator(".ProseMirror").getByText("Liability is unlimited.").click(); await page.keyboard.press("End"); await page.keyboard.type(" Except for fraud.");
    await expect(page.locator(".ProseMirror ins.tc-ins")).toHaveText(" Except for fraud.");
    await expect.poll(async () => JSON.stringify((await api("GET", `/documents/${id}`)).body.content), { timeout: 15_000 }).toContain("insertion");
    await api("POST", `/documents/${id}/recipients`, { recipients: [{ name: "X", email: `x-${Date.now()}@client.example` }] });
    const r = await api("POST", `/documents/${id}/send`, {}); expect(r.status).toBe(409); expect(JSON.stringify(r.body)).toContain("suggested change");
  });
});
