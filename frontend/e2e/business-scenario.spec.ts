import { test, expect, APIRequestContext } from "@playwright/test";
import { login, apiOf } from "./helpers";
import fs from "node:fs";

// Mandatory end-to-end customer journey (Phase 2 brief §20). Runs against the live stack:
// API + PostgreSQL + Gotenberg + collaboration server + Mailpit (real SMTP capture).
const MAILPIT = process.env.MAILPIT_URL || "http://localhost:8025";
const EV = "../evidence/20-end-to-end"; const step: { n: number; name: string; detail: string }[] = [];
const T0 = Date.now();
const log = (n: number, name: string, detail: any) => { step.push({ n, name, detail: typeof detail === "string" ? detail : JSON.stringify(detail) }); console.log(`step ${n} ${name} +${((Date.now() - T0) / 1000).toFixed(1)}s`); };
const list = (b: any) => (Array.isArray(b) ? b : b.items) as any[];

async function mailpitLink(req: APIRequestContext, to: string, re: RegExp) {
  for (let i = 0; i < 60; i++) {
    const s = await (await req.get(`${MAILPIT}/api/v1/search?query=${encodeURIComponent("to:" + to)}`)).json();
    for (const m of s.messages || []) { const full = await (await req.get(`${MAILPIT}/api/v1/message/${m.ID}`)).json(); const u = (full.Text as string).match(/https?:\/\/\S+/g)?.find(x => re.test(x)); if (u) return { url: new URL(u.replace(/\.$/, "")), subject: m.Subject, id: m.ID }; }
    await new Promise(r => setTimeout(r, 500));
  }
  throw new Error(`no email to ${to} in Mailpit`);
}

test("complete customer journey: quote → collaboration → approval → email → selection → signature → payment → contract → reports → audit", async ({ browser, request }) => {
  test.setTimeout(300_000); fs.mkdirSync(EV, { recursive: true });
  const ca = await browser.newContext(); const owner = await ca.newPage(); await login(owner); const api = await apiOf(owner);
  const cm = await browser.newContext(); const mgr = await cm.newPage(); await login(mgr, "manager@wigmore.dev"); const mapi = await apiOf(mgr);
  const u = Date.now();
  // 1. customer company + contact
  const company = (await api("POST", "/companies", { name: `Northbridge Logistics ${u}`, country: "IE", industry: "Logistics" })).body;
  const buyer = `procurement${u}@northbridge.example`;
  const contact = (await api("POST", "/contacts", { first_name: "Niamh", last_name: "Doyle", email: buyer, company_id: company.id })).body;
  expect(company.id && contact.id).toBeTruthy(); log(1, "Company and contact", { company: company.id, contact: contact.id });
  // 2-4. products, multi-year quote, pricing/discount/tax/deposit by the engine
  const q = (await api("POST", "/quotes", { company_id: company.id, contact_id: contact.id, term_months: 36, annual_uplift_pct: "5", deposit_pct: "25", quote_discount: { percent: "5" },
    items: [{ sku: "WD-PLAT", quantity: "1" }, { sku: "WD-SEAT", quantity: "40", recipient_adjustable: true }, { sku: "WD-ONB", quantity: "1" }, { sku: "WD-TRN", quantity: "2", optional: true, selected: false }, { sku: "WD-SUP", quantity: "1", optional: true, selected: true }] })).body;
  const t = q.totals; expect(t.engine_version).toBe("cpq-1.1.0"); expect(Number(t.tcv)).toBeGreaterThan(0); expect(Number(t.tax_total)).toBeGreaterThan(0);
  log(2, "Products selected", t.lines.map((l: any) => `${l.sku}×${l.quantity}`).join(", ")); log(3, "Multi-year quotation", { number: q.number, term_months: 36, uplift: "5%" });
  log(4, "Engine pricing", { subtotal: t.subtotal, discount: t.discount_total, tax: t.tax_total, total: t.total, tcv: t.tcv, first_payment: t.payment_schedule?.[0] });
  const sub = (await api("POST", `/quotes/${q.id}/submit`, {})).body;
  if (sub.status !== "approved") { expect((await mapi("POST", `/quotes/${q.id}/decision`, { decision: "approved", comment: "Within margin" })).status).toBe(200); }
  // 5. branded proposal from the reusable quote template + approved content block
  const docId = (await api("POST", `/quotes/${q.id}/document`, {})).body.document_id;
  const clause = list((await api("GET", "/content-blocks")).body).find((b: any) => b.approved);
  const d0 = (await api("GET", `/documents/${docId}`)).body;
  const content = structuredClone(d0.content); if (clause) content.content.splice(3, 0, ...clause.content.content);
  await api("PUT", `/documents/${docId}`, { content, page_settings: { size: "A4", header_text: "Wigmore Demo Ltd · Proposal for Northbridge", footer_text: "Page {page} of {pages}" }, variables: { "client.company": company.name }, base_revision: d0.revision });
  log(5, "Branded proposal", { document: docId, library_clause: clause?.name || "none" });
  // 6. two users collaborate live
  await owner.goto(`/documents/${docId}`); await mgr.goto(`/documents/${docId}`);
  await expect(owner.getByTestId("collab-status")).toContainText("2 online", { timeout: 25_000 });
  await owner.locator(".ProseMirror p").first().click(); await owner.keyboard.press("End"); await owner.keyboard.type(" Prepared with our logistics specialists.");
  await expect(mgr.locator(".ProseMirror")).toContainText("Prepared with our logistics specialists.", { timeout: 10_000 });
  await mgr.locator(".ProseMirror p").last().click(); await mgr.keyboard.press("End"); await mgr.keyboard.type(" Pricing reviewed by sales management.");
  await expect(owner.locator(".ProseMirror")).toContainText("Pricing reviewed by sales management.", { timeout: 10_000 });
  await expect.poll(async () => JSON.stringify((await api("GET", `/documents/${docId}`)).body.content), { timeout: 20_000 }).toContain("Pricing reviewed by sales management.");
  await owner.screenshot({ path: `${EV}/06-collaboration.png` }); log(6, "Two-user collaboration", "both edits converged and persisted via the collaboration server");
  await owner.goto("/"); await mgr.goto("/");
  // 7. approval
  expect((await api("POST", `/documents/${docId}/recipients`, { signing_mode: "sequential", recipients: [{ name: "Niamh Doyle", email: buyer, role: "signer" }] })).status).toBe(200);
  expect((await api("POST", `/documents/${docId}/request-approval`, {})).status).toBe(200);
  expect((await mapi("POST", `/documents/${docId}/approval-decision`, { decision: "approved" })).status).toBe(200);
  log(7, "Manager approval", "approved by manager@wigmore.dev");
  // 8. send through Mailpit (real SMTP)
  const sent = (await api("POST", `/documents/${docId}/send`, { message: "Please review and sign." })).body; expect(sent.document_hash).toHaveLength(64);
  const mail = await mailpitLink(request, buyer, /\/sign\//); log(8, "Email via Mailpit", { subject: mail.subject, mailpit_id: mail.id });
  // 9-11. recipient opens (mobile), selects options, recalculation + re-approval if needed
  const rc = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true }); const r = await rc.newPage();
  await r.goto(mail.url.pathname); await expect(r.getByTestId("quote-options")).toBeVisible(); log(9, "Recipient opened (mobile viewport)", "signing page");
  const before = await r.getByTestId("quote-total").textContent();
  await r.getByLabel("Include Training day").click(); await expect(r.getByTestId("quote-total")).not.toHaveText(before!);
  const seats = r.getByLabel("Quantity for Additional seats (volume)"); await seats.fill("60"); await seats.press("Enter");
  await expect.poll(async () => (list((await api("GET", `/documents/${docId}/quote-selections`)).body)[0]?.selections?.[0]?.sku), { timeout: 10_000 }).toBe("WD-SEAT");
  log(10, "Optional products selected", "training added, seats 40 → 60");
  const sel = list((await api("GET", `/documents/${docId}/quote-selections`)).body)[0];
  if (sel.status === "needs_approval") { expect((await mapi("POST", `/documents/${docId}/quote-selections/${sel.id}/decision`, { decision: "approved" })).status).toBe(200); await r.reload(); }
  log(11, "Recalculation / re-approval", { status: sel.status, total: sel.totals.total, reasons: sel.reasons });
  await r.screenshot({ path: `${EV}/10-recipient-options-mobile.png`, fullPage: true });
  // 12. signature
  const typed = r.getByPlaceholder(/full name|type your name/i);
  if (await typed.count()) await typed.first().fill("Niamh Doyle", { timeout: 10_000 }); // the typed name is prefilled from the recipient record otherwise
  await r.getByRole("checkbox", { name: /electronic records/i }).check({ force: true, timeout: 15_000 });
  await r.getByRole("button", { name: "Sign document" }).click(); await expect(r.getByText(/Thank you/)).toBeVisible({ timeout: 40_000 }); log(12, "Signed", "consent recorded");
  // 13-15. signed PDF, certificate, integrity
  await expect.poll(async () => (await api("GET", `/documents/${docId}`)).body.status, { timeout: 90_000, intervals: [1000] }).toBe("completed");
  const pdf = await owner.request.get(`/api/v1/documents/${docId}/export.pdf`); expect(pdf.headers()["x-wigmore-renderer"]).toBe("stored");
  const pdfBody = await pdf.body(); fs.writeFileSync(`${EV}/13-signed-proposal.pdf`, pdfBody); log(13, "Final signed PDF", { bytes: pdfBody.length });
  const cert = (await api("GET", `/documents/${docId}/certificate`)).body; expect(cert.recipients.length).toBe(1); log(14, "Completion certificate", { signed_revision: cert.document.frozen_revision, hash: cert.document.document_hash });
  const ver = (await api("GET", `/documents/${docId}/verify`)).body; expect(ver.valid).toBe(true); log(15, "Integrity verified", (ver.checks || []).map((c: any) => `${c.check}:${c.ok}`).join("; "));
  // 16. sandbox payment (explicitly simulated — no real money), idempotent checkout
  const csrf = (await ca.cookies()).find(c => c.name === "wd_csrf")?.value || "";
  const pay = await (await owner.request.post("/api/v1/payments/checkout", { headers: { "x-csrf-token": csrf, "idempotency-key": `pay-${u}` }, data: { document_id: docId } })).json();
  const again = await (await owner.request.post("/api/v1/payments/checkout", { headers: { "x-csrf-token": csrf, "idempotency-key": `pay-${u}` }, data: { document_id: docId } })).json();
  expect(again.id).toBe(pay.id);
  expect(pay.provider).toBe("sandbox"); const ref = pay.provider_ref;
  expect((await request.post(`/api/v1/public/payments/${ref}/sandbox-complete`, { data: {} })).status()).toBeLessThan(300);
  const p = list((await api("GET", "/payments")).body).find((x: any) => x.provider_ref === ref); expect(p.status).toBe("succeeded");
  log(16, "Sandbox payment (SIMULATED)", { amount: p.amount, currency: p.currency, retry_returned_same_payment: again.id === pay.id });
  // 17-18. contract + renewal reminder
  const accepted = list((await api("GET", `/documents/${docId}/quote-selections`)).body)[0];
  const k = (await api("POST", "/contracts", { title: `Northbridge platform agreement ${u}`, counterparty_company_id: company.id, value: accepted.totals.tcv, currency: "EUR", effective_date: "2027-01-01", expiration_date: "2029-12-31", auto_renew: true, renewal_term_months: 12, notice_period_days: 90, document_id: docId })).body;
  expect(k.id).toBeTruthy();
  const rem = await api("POST", `/contracts/${k.id}/reminders`, { remind_at: "2029-09-01T09:00:00Z", message: "Renewal notice window opens (90 days)" }); expect(rem.status).toBe(201);
  log(17, "Contract record", k.id); log(18, "Renewal reminder", "2029-09-01T09:00:00Z");
  // 19. reports
  const rep = (await api("POST", "/reports/run", { dataset: "contracts", metrics: ["count"], group_by: ["status"], relative: "all_time" })).body; expect(rep.rows.length).toBeGreaterThan(0);
  const prep = (await api("POST", "/reports/run", { dataset: "payments", metrics: ["succeeded_amount"], group_by: ["status"], relative: "all_time" })).body;
  expect(Number(prep.rows.find((x: any) => x.status === "succeeded")?.succeeded_amount || 0)).toBeGreaterThanOrEqual(Number(p.amount));
  const drep = (await api("POST", "/reports/run", { dataset: "documents", metrics: ["count", "completed"], group_by: ["status"], relative: "all_time" })).body; expect(Number(drep.rows.find((x: any) => x.status === "completed").completed)).toBeGreaterThan(0);
  log(19, "Reports", { contracts_rows: rep.rows.length, payments_succeeded: prep.rows.find((x: any) => x.status === "succeeded")?.succeeded_amount });
  // 20. audit trail
  const names = list((await api("GET", `/documents/${docId}/activity`)).body).map((x: any) => x.action);
  for (const a of ["recipient.viewed", "quote.selection_changed", "recipient.signed", "quote.terms_frozen"]) expect(names).toContain(a);
  const chain = (await api("GET", "/settings/audit-log/verify")).body; expect(chain.valid).toBeTruthy();
  log(20, "Audit trail", `${names.length} events on the document; organisation chain verified`);
  fs.writeFileSync(`${EV}/business-scenario-steps.json`, JSON.stringify({ at: new Date().toISOString(), document_id: docId, quote: q.number, steps: step }, null, 2));
  await ca.close(); await cm.close(); await rc.close();
});
