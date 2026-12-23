import { test, expect, Page } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf, trackErrors } from "./helpers";

// DocuSign-style PDF field editor + recipient experience, against the live API with a real
// 5-page geometry fixture (A4, Letter landscape, /Rotate 90, /Rotate 270, offset CropBox + 180).
const EV = "../evidence/21-pdf-fields";
const FIXTURE = "e2e/fixtures/geometry.pdf";

async function uploadPdf(page: Page) {
  const csrf = (await page.context().cookies()).find(c => c.name === "wd_csrf")?.value || "";
  const r = await page.request.post("/api/v1/documents/upload", { headers: { "x-csrf-token": csrf }, multipart: { file: { name: "geometry.pdf", mimeType: "application/pdf", buffer: fs.readFileSync(FIXTURE) } } });
  expect(r.status()).toBe(201); return (await r.json()) as { id: string; pages: number };
}
const geom = async (page: Page) => { const t = (await page.getByTestId("field-geom").textContent())!; const m = t.match(/p(\d+) x ([\d.]+) y ([\d.]+) w ([\d.]+) h ([\d.]+)/)!; return { page: +m[1], x: +m[2], y: +m[3], w: +m[4], h: +m[5] }; };

test.describe("PDF field editor", () => {
  test.beforeAll(() => fs.mkdirSync(EV, { recursive: true }));

  test("upload → place, move, resize, align, duplicate, copy/paste, assign, persist → recipients sign on mobile → flattened PDF", async ({ page, browser }) => {
    test.setTimeout(180_000);
    const errs = trackErrors(page); await login(page); const api = await apiOf(page);
    const { id, pages } = await uploadPdf(page); expect(pages).toBe(5);
    const u = Date.now(); const a = `pdf-a-${u}@client.example`, b = `pdf-b-${u}@client.example`;
    expect((await api("POST", `/documents/${id}/recipients`, { signing_mode: "parallel", recipients: [{ name: "Aoife Client", email: a }, { name: "Brian Client", email: b }] })).status).toBe(200);
    await page.goto(`/documents/${id}`);
    await expect(page.getByTestId("pdf-editor")).toBeVisible();
    const p1 = page.getByTestId("pdf-page-1");
    await page.waitForFunction(() => { const c = document.querySelector('[data-testid="pdf-page-1"] canvas') as HTMLCanvasElement | null; return !!c && c.width > 100; });

    // 1. drag a Text field onto the red marker on page 1 (marker centre = 0.40, 0.425)
    const box = (await p1.boundingBox())!;
    await page.getByTestId("tool-text").dragTo(p1, { targetPosition: { x: box.width * 0.40, y: box.height * 0.425 } });
    let g = await geom(page); expect(g.page).toBe(1);
    expect(Math.abs(g.x + g.w / 2 - 0.40)).toBeLessThan(0.006); expect(Math.abs(g.y + g.h / 2 - 0.425)).toBeLessThan(0.006);
    // 2. move by dragging the field: +0.05 of width
    const f1 = page.getByTestId("pdf-field").first(); const fb = (await f1.boundingBox())!;
    await page.mouse.move(fb.x + fb.width / 2, fb.y + fb.height / 2); await page.mouse.down(); await page.mouse.move(fb.x + fb.width / 2 + box.width * 0.05, fb.y + fb.height / 2, { steps: 6 }); await page.mouse.up();
    const g2 = await geom(page); expect(Math.abs(g2.x - g.x - 0.05)).toBeLessThan(0.004); expect(Math.abs(g2.y - g.y)).toBeLessThan(0.003);
    // 3. resize with the handle: +0.10 width
    const h = (await f1.locator(".pdfed-handle").boundingBox())!;
    await page.mouse.move(h.x + 4, h.y + 4); await page.mouse.down(); await page.mouse.move(h.x + 4 + box.width * 0.10, h.y + 4 + box.height * 0.01, { steps: 6 }); await page.mouse.up();
    const g3 = await geom(page); expect(Math.abs(g3.w - g2.w - 0.10)).toBeLessThan(0.004);
    // 4. keyboard nudge (Shift+Right = 10pt)
    await f1.focus(); await page.keyboard.press("Shift+ArrowRight"); const g4 = await geom(page); expect(Math.abs((g4.x - g3.x) * 595.28 - 10)).toBeLessThan(0.6);
    // 5. duplicate (Ctrl+D) and copy/paste onto page 2
    await page.keyboard.press("Control+d"); await expect(page.getByTestId("pdf-field")).toHaveCount(2);
    await page.keyboard.press("Control+c");
    await page.getByRole("button", { name: "Page 2", exact: true }).click(); await expect(page.getByTestId("page-indicator")).toContainText("Page 2");
    await page.keyboard.press("Control+v"); await expect(page.getByTestId("pdf-page-2").getByTestId("pdf-field")).toHaveCount(1);
    // 6. signature for each recipient + checkbox/radio/dropdown via click-to-add on page 1
    await page.getByRole("button", { name: "Page 1", exact: true }).click();
    await page.getByRole("radio", { name: /Aoife Client/ }).click(); await page.getByTestId("tool-signature").click();
    await page.getByRole("radio", { name: /Brian Client/ }).click(); await page.getByTestId("tool-signature").click();
    const brian = page.getByTestId("pdf-field").last(); const bb = (await brian.boundingBox())!;
    await page.mouse.move(bb.x + 20, bb.y + 10); await page.mouse.down(); await page.mouse.move(bb.x + 20, bb.y + 10 + box.height * 0.2, { steps: 5 }); await page.mouse.up();
    await page.getByRole("radio", { name: /Aoife Client/ }).click();
    await page.getByTestId("tool-checkbox").click(); await page.getByTestId("tool-dropdown").click();
    // 7. align: select the two text fields (shift-click) and align left
    const texts = page.locator('[data-testid="pdf-page-1"] [data-kind="text"]');
    // the duplicate overlaps the original, so target each element directly
    await texts.nth(0).dispatchEvent("pointerdown", { pointerId: 1, isPrimary: true, button: 0 }); await page.mouse.up();
    await texts.nth(1).dispatchEvent("pointerdown", { pointerId: 1, isPrimary: true, button: 0, shiftKey: true }); await page.mouse.up();
    await expect(page.locator(".pdfed-field.sel")).toHaveCount(2);
    await page.getByRole("button", { name: "Align left" }).click();
    const xs = await texts.evaluateAll(els => els.map(e => (e as HTMLElement).style.left)); expect(xs[0]).toBe(xs[1]);
    await page.screenshot({ path: `${EV}/editor-fields-placed.png` });
    // 8. save and verify persistence (API + reload)
    await expect(page.getByTestId("fields-save-state")).toHaveText("All changes saved", { timeout: 10_000 });
    const saved = (await api("GET", `/documents/${id}/fields`)).body.items as any[];
    expect(saved.length).toBe(7); expect(saved.filter(f => f.kind === "signature").length).toBe(2);
    const t1 = saved.find(f => f.kind === "text" && f.page === 1)!; expect(Math.abs(t1.x - g4.x)).toBeLessThan(0.0001);
    await page.reload(); await expect(page.getByTestId("pdf-field")).toHaveCount(7);
    // 9. zoom keeps relative placement; thumbnails navigate
    const before = await page.locator('[data-testid="pdf-page-1"] [data-kind="text"]').first().evaluate(e => { const r = e.getBoundingClientRect(), p = e.parentElement!.getBoundingClientRect(); return (r.left - p.left) / p.width; });
    await page.getByRole("button", { name: "Zoom in" }).click(); await page.getByRole("button", { name: "Zoom in" }).click(); await expect(page.getByTestId("zoom")).toHaveText("120%");
    const after = await page.locator('[data-testid="pdf-page-1"] [data-kind="text"]').first().evaluate(e => { const r = e.getBoundingClientRect(), p = e.parentElement!.getBoundingClientRect(); return (r.left - p.left) / p.width; });
    expect(Math.abs(after - before)).toBeLessThan(0.002);
    await page.getByRole("button", { name: "Page 3", exact: true }).click(); await expect(page.getByTestId("page-indicator")).toContainText("Page 3");
    const p3 = (await page.getByTestId("pdf-page-3").boundingBox())!; expect(p3.width).toBeGreaterThan(p3.height); // /Rotate 90 displays landscape

    // 10. send; both recipients sign on a phone-sized viewport
    const sent = (await api("POST", `/documents/${id}/send`, {})).body; expect(sent.status).toBe("sent");
    for (const [i, link] of (sent.links as any[]).entries()) {
      const ctx = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true }); const r = await ctx.newPage();
      await r.goto(new URL(link.url).pathname);
      await expect(r.getByTestId("sign-page-1")).toBeVisible();
      await r.waitForFunction(() => { const c = document.querySelector('[data-testid="sign-page-1"] canvas') as HTMLCanvasElement | null; return !!c && c.width > 100; });
      if (i === 0) {
        await expect(r.getByText(/required fields? left/)).toBeVisible();
        await r.getByTestId("next-field").click();
        for (const inp of await r.locator('[data-testid^="sign-page-"] input:not([type])').all()) await inp.fill("Contoso PO-7781");
        { const cb = r.locator('[data-testid^="sign-page-"] input[type=checkbox]').first(); await cb.focus(); await r.keyboard.press("Space"); await expect(cb).toBeChecked(); } // keyboard operable (and the dropdown overlaps it in this layout)
        await r.locator('[data-testid^="sign-page-"] select').first().selectOption({ index: 1 });
        await r.screenshot({ path: `${EV}/recipient-mobile.png`, fullPage: false });
      }
      await r.getByTestId("sign-signature").first().click();
      await expect(r.getByLabel("Typed signature")).toBeFocused();
      await expect(r.getByText("All required fields complete")).toBeVisible();
      await r.getByRole("checkbox", { name: /electronic records/i }).check();
      await r.getByRole("button", { name: "Sign document" }).click();
      await expect(r.getByText(/Thank you/)).toBeVisible({ timeout: 40_000 });
      await ctx.close();
    }
    await expect.poll(async () => (await api("GET", `/documents/${id}`)).body.status, { timeout: 60_000 }).toBe("completed");
    const v = (await api("GET", `/documents/${id}/verify`)).body; expect(v.valid).toBe(true);
    expect(v.checks.map((c: any) => c.check).join("|")).toContain("field layout");
    const pdf = await page.request.get(`/api/v1/documents/${id}/export.pdf`); expect(pdf.status()).toBe(200);
    const bytes = await pdf.body(); fs.writeFileSync(`${EV}/signed-from-browser.pdf`, bytes);
    expect(bytes.subarray(0, 5).toString()).toBe("%PDF-");
    expect(errs.filter(e => !/ResizeObserver/.test(e))).toEqual([]);
  });

  test("fields are locked after sending and other tenants cannot read the source PDF", async ({ page }) => {
    await login(page); const api = await apiOf(page);
    const { id } = await uploadPdf(page);
    await api("POST", `/documents/${id}/recipients`, { recipients: [{ name: "Lock Test", email: `lock-${Date.now()}@client.example` }] });
    await page.goto(`/documents/${id}`); await expect(page.getByTestId("pdf-editor")).toBeVisible();
    await expect(page.getByTestId("tool-signature")).toBeEnabled(); await page.getByTestId("tool-signature").click(); await page.getByTestId("pdf-page-1").click({ position: { x: 200, y: 200 } }); await expect(page.getByTestId("pdf-field")).toHaveCount(1); await expect(page.getByTestId("fields-save-state")).toHaveText("All changes saved", { timeout: 10_000 });
    expect((await api("POST", `/documents/${id}/send`, {})).status).toBe(200);
    await page.reload(); await expect(page.getByTestId("tool-text")).toBeDisabled();
    expect((await api("PUT", `/documents/${id}/fields`, { fields: [] })).status).toBe(409);
    await login(page, "owner@northwind.dev"); const other = await apiOf(page);
    expect((await other("GET", `/documents/${id}/source.pdf`)).status).toBe(404);
  });
});
