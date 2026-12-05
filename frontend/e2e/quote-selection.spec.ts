import { test, expect } from "@playwright/test";
import { login, apiOf } from "./helpers";
import fs from "node:fs";

// Recipient adjusts permitted quote options; backend recalculates; policy breach → re-approval
// → signing; accepted terms frozen as a new quote version and bound into the certificate.
test("recipient adjusts optional products and quantities; re-approval gate; frozen terms", async ({ page, browser }) => {
  test.setTimeout(120_000); fs.mkdirSync("../evidence/05-cpq", { recursive: true });
  await login(page); const api = await apiOf(page);
  const q = (await api("POST", "/quotes", { term_months: 24, deposit_pct: "20", items: [
    { sku: "WD-PLAT", quantity: "1" }, { sku: "WD-SEAT", quantity: "10", recipient_adjustable: true },
    { sku: "WD-TRN", quantity: "1", optional: true, selected: false }, { sku: "WD-SUP", quantity: "1", optional: true, selected: true }] })).body;
  expect(q.id).toBeTruthy();
  const sub = (await api("POST", `/quotes/${q.id}/submit`, {})).body; expect(sub.status).toBe("approved");
  const docId = (await api("POST", `/quotes/${q.id}/document`, {})).body.document_id;
  const email = `buyer${Date.now()}@pw.example`;
  expect((await api("POST", `/documents/${docId}/recipients`, { recipients: [{ name: "Bea Buyer", email }] })).status).toBe(200);
  const link = new URL((await api("POST", `/documents/${docId}/send`, {})).body.links[0].url).pathname;
  const sp = await (await browser.newContext({ viewport: { width: 1280, height: 900 } })).newPage(); await sp.goto(link);
  const opts = sp.getByTestId("quote-options"); await expect(opts).toBeVisible();
  const total0 = await sp.getByTestId("quote-total").textContent();
  // add optional training
  await sp.getByLabel("Include Training day").click(); await expect(sp.getByTestId("quote-total")).not.toHaveText(total0!);
  const total1 = await sp.getByTestId("quote-total").textContent();
  // server-side truth: the selection API holds the engine totals
  const sels = (await api("GET", `/documents/${docId}/quote-selections`)).body; const latest = (sels.items || sels)[0];
  expect(latest.status).toBe("accepted"); expect(latest.totals.engine_version).toBe("cpq-1.1.0");
  await sp.screenshot({ path: "../evidence/05-cpq/recipient-options.png" });
  // a fixed-quantity line cannot be changed (API refuses)
  const r = await sp.request.post(`/api/v1/public/sign/${link.split("/").pop()}/quote-selection`, { data: { selections: [{ sku: "WD-PLAT", quantity: "5" }] } }); expect(r.status()).toBe(400);
  // raise seats far beyond the approval threshold → needs approval; signing disabled
  const seats = sp.getByLabel("Quantity for Additional seats (volume)"); await seats.fill("2000"); await seats.press("Enter");
  await expect(sp.getByTestId("quote-approval-needed")).toBeVisible();
  await sp.locator("label.check input[type=checkbox]").last().check();
  await expect(sp.getByRole("button", { name: "Sign document" })).toBeDisabled();
  await sp.screenshot({ path: "../evidence/05-cpq/recipient-needs-approval.png" });
  const pend = ((await api("GET", `/documents/${docId}/quote-selections`)).body.items || (await api("GET", `/documents/${docId}/quote-selections`)).body)[0];
  expect(pend.status).toBe("needs_approval"); expect(pend.reasons.join(" ")).toMatch(/threshold/);
  // the completion API itself refuses while approval is pending (not just the button)
  const blocked = await sp.request.post(`/api/v1/public/sign/${link.split("/").pop()}/complete`, { data: { consent: true, signature: { method: "typed", value: "Bea Buyer" } } }); expect(blocked.status()).toBe(409);
  // manager approves the changed terms
  const mgr = await (await browser.newContext()).newPage(); await login(mgr, "manager@wigmore.dev"); const mapi = await apiOf(mgr);
  expect((await mapi("POST", `/documents/${docId}/quote-selections/${pend.id}/decision`, { decision: "approved" })).status).toBe(200);
  await sp.reload(); await expect(sp.getByTestId("quote-approval-needed")).toHaveCount(0);
  await sp.locator("label.check input[type=checkbox]").last().check();
  await sp.getByRole("button", { name: "Sign document" }).click(); await expect(sp.getByText(/Thank you/)).toBeVisible({ timeout: 30_000 });
  // the signed PDF is rendered inline or, if the renderer is busy, by the durable job queue
  await expect.poll(async () => (await api("GET", `/documents/${docId}`)).body.status, { timeout: 90_000, intervals: [1000] }).toBe("completed");
  // frozen terms: accepted quote version + certificate binding
  const after = ((await api("GET", `/documents/${docId}/quote-selections`)).body.items || (await api("GET", `/documents/${docId}/quote-selections`)).body)[0];
  expect(after.accepted_quote_id).toBeTruthy();
  const acc = (await api("GET", `/quotes/${after.accepted_quote_id}`)).body; expect(acc.status).toBe("accepted"); expect(acc.totals.total).toBe(after.totals.total);
  const pdf = await page.request.get(`/api/v1/documents/${docId}/export.pdf`); expect(pdf.status()).toBe(200);
  const body = await pdf.body(); fs.writeFileSync("../evidence/05-cpq/signed-adjusted-proposal.pdf", body);
  expect(pdf.headers()["x-wigmore-renderer"]).toBe("stored"); // the immutable signed file, not a re-render
  expect(total1).not.toBe(total0);
  const txt = body.toString("latin1"); expect(body.length).toBeGreaterThan(5000);
  const lines = (after.totals.lines as any[]).map(l => l.sku); expect(lines).toEqual(expect.arrayContaining(["WD-TRN", "WD-SEAT"])); // training kept after the seat change
  expect((after.totals.lines as any[]).find(l => l.sku === "WD-SEAT").quantity).toMatch(/^2000/);
});
