import { test, expect } from "@playwright/test";
import { login, apiOf } from "./helpers";
import fs from "node:fs";

// Two independent browser contexts (separate cookies/sessions) edit the same document live.
test.describe("real-time collaboration", () => {
  test.beforeAll(() => fs.mkdirSync("../evidence/08-collaboration", { recursive: true }));
  test("two users see each other's edits and presence; lock propagates", async ({ browser }) => {
    test.setTimeout(90_000);
    const ca = await browser.newContext(); const cb = await browser.newContext();
    const a = await ca.newPage(); const b = await cb.newPage();
    await login(a); await login(b, "manager@wigmore.dev");
    const api = await apiOf(a);
    const d = (await api("POST", "/documents", { title: `Collab ${Date.now()}`, content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Shared draft." }] }] } })).body;
    await a.goto(`/documents/${d.id}`); await b.goto(`/documents/${d.id}`);
    await expect(a.getByTestId("collab-status")).toContainText("2 online", { timeout: 20_000 });
    await expect(b.getByTestId("collab-status")).toContainText("2 online", { timeout: 20_000 });
    await a.locator(".ProseMirror p").first().click(); await a.keyboard.press("End"); await a.keyboard.type(" Alice wrote this.");
    await expect(b.locator(".ProseMirror")).toContainText("Alice wrote this.", { timeout: 10_000 });
    await b.locator(".ProseMirror p").first().click(); await b.keyboard.press("End"); await b.keyboard.type(" Manager agrees.");
    await expect(a.locator(".ProseMirror")).toContainText("Manager agrees.", { timeout: 10_000 });
    await expect(a.locator(".collaboration-carets__label")).toBeVisible();
    await a.screenshot({ path: "../evidence/08-collaboration/alice-view.png" }); await b.screenshot({ path: "../evidence/08-collaboration/manager-view.png" });
    // persisted through the collaboration server → API
    await expect.poll(async () => JSON.stringify((await api("GET", `/documents/${d.id}`)).body.content), { timeout: 15_000 }).toMatch(/Shared draft\. Alice wrote this\. Manager agrees\./);
    // approval request locks the document for everyone connected
    expect((await api("POST", `/documents/${d.id}/request-approval`, {})).status).toBe(200);
    await expect(b.getByTestId("collab-status")).toContainText(/Read only/, { timeout: 15_000 });
    await expect(b.locator(".ProseMirror")).toHaveAttribute("contenteditable", "false");
    await b.screenshot({ path: "../evidence/08-collaboration/locked-after-approval-request.png" });
    await ca.close(); await cb.close();
  });
  test("collaboration ticket cannot be obtained for another tenant's document", async ({ page, browser }) => {
    await login(page); const api = await apiOf(page);
    const d = (await api("POST", "/documents", { title: "tenant-check" })).body;
    const other = await (await browser.newContext()).newPage(); await login(other, "owner@northwind.dev"); const apiB = await apiOf(other);
    expect((await apiB("POST", `/documents/${d.id}/collab-ticket`, {})).status).toBe(404);
  });
});
