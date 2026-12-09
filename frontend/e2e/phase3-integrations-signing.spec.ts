import { test, expect } from "@playwright/test";
import fs from "node:fs";
import { login, apiOf } from "./helpers";

// Phase 3: integration OAuth (against the provider contract mock on :4545 that the sandbox
// start script wires in — NOT a live provider), CRM import with logs, delegation and in-person
// signing, SMS verification, template roles. Screenshots go to evidence/23-integrations and 24-signing-extras.
const EVI = "../evidence/23-integrations"; const EVS = "../evidence/24-signing-extras";
test.beforeAll(() => { fs.mkdirSync(EVI, { recursive: true }); fs.mkdirSync(EVS, { recursive: true }); });

test("connect HubSpot through OAuth, import contacts, view the activity log, disconnect with revocation", async ({ page }) => {
  test.setTimeout(90_000);
  await login(page, "admin@wigmore.dev");
  const api = await apiOf(page); await api("DELETE", "/integrations/hubspot");
  await page.goto("/integrations");
  const card = page.getByTestId("integration-hubspot");
  await expect(card).toContainText("pull contacts");
  await page.screenshot({ path: `${EVI}/catalogue.png`, fullPage: true });
  await card.getByRole("button", { name: "Connect" }).click();
  await page.waitForURL(/\/integrations\?connected=hubspot|\/integrations$/);
  await expect(page.getByText("hubspot connected")).toBeVisible();
  await expect(card).toContainText("connected");
  await card.getByRole("button", { name: "Manage" }).click();
  await page.getByRole("button", { name: "Import contacts now" }).click();
  await expect(page.getByText(/Synchronised 3 contacts/)).toBeVisible();
  await page.waitForTimeout(500); await page.screenshot({ path: `${EVI}/hubspot-manage.png` });
  await page.getByRole("button", { name: "Close", exact: true }).and(page.locator(".btn:not(.icon)")).click();
  await card.getByRole("button", { name: "Logs" }).click();
  const logs = page.getByTestId("integration-logs");
  await expect(logs).toContainText("pull.contacts"); await expect(logs).toContainText("oauth.token");
  await page.waitForTimeout(500); await page.screenshot({ path: `${EVI}/hubspot-logs.png` });
  await page.keyboard.press("Escape");
  const contacts = (await api("GET", "/contacts?q=northwind.ie")).body; expect(JSON.stringify(contacts)).toContain("aoife@northwind.ie");
  page.once("dialog", d => d.accept());
  await card.getByRole("button", { name: "Manage" }).click(); await page.getByRole("button", { name: /Disconnect/ }).click();
  await expect(page.getByText(/Disconnected \(revoked\)/)).toBeVisible();
});

test("signer delegates to a colleague; sender hosts an in-person signature; SMS code verification", async ({ page, browser }) => {
  test.setTimeout(120_000);
  await login(page); const api = await apiOf(page);
  const tag = Date.now();
  const d = (await api("POST", "/documents", { title: `Delegation demo ${tag}`, content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Services agreement." }] }] } })).body;
  const r = await api("POST", `/documents/${d.id}/recipients`, { signing_mode: "parallel", recipients: [
    { name: "Orla Original", email: `orla-${tag}@client.dev` }, { name: "Walk-in Signer", email: `walkin-${tag}@client.dev` },
    { name: "Sam Sms", email: `sam-${tag}@client.dev`, auth_method: "sms_otp", phone: "+353871234567" }] }); expect(r.status).toBe(200);
  const s = await api("POST", `/documents/${d.id}/send`, {}); expect(s.status).toBe(200);
  const link = (e: string) => new URL(s.body.links.find((l: any) => l.email === e).url).pathname;
  // 1. delegation on the public signing page
  const ctx = await browser.newContext(); const signer = await ctx.newPage();
  await signer.goto(link(`orla-${tag}@client.dev`));
  await signer.getByRole("button", { name: "Someone else should sign this" }).click();
  await signer.getByLabel("Delegate name").fill("Dara Delegate"); await signer.getByLabel("Delegate email").fill(`dara-${tag}@client.dev`); await signer.getByLabel("Delegation reason").fill("I'm on leave");
  await signer.screenshot({ path: `${EVS}/delegate-form.png` });
  await signer.getByRole("button", { name: "Delegate", exact: true }).click();
  await expect(signer.getByText("Sent to your colleague")).toBeVisible();
  // 2. SMS verification
  await signer.goto(link(`sam-${tag}@client.dev`));
  await signer.getByRole("button", { name: "Text me a code" }).click();
  await expect(signer.locator(".notice[role=status]")).toContainText("+35•••67");
  const reqs = await (await page.request.get("http://127.0.0.1:4545/__requests")).json();
  const body = reqs.reverse().find((x: any) => x.host === "api.twilio.com").body_text as string;
  const code = new URLSearchParams(body).get("Body")!.match(/\d{6}/)![0];
  await signer.getByLabel("6-digit code").fill(code); await signer.getByRole("button", { name: "Continue" }).click();
  await expect(signer.getByRole("button", { name: "Sign document" })).toBeVisible();
  await signer.screenshot({ path: `${EVS}/sms-verified.png` });
  // 3. in-person: sender's document page
  await page.goto(`/documents/${d.id}`);
  await page.getByRole("button", { name: /Signers|Recipients/ }).first().click().catch(() => {});
  await expect(page.getByText("Dara Delegate")).toBeVisible();
  await page.screenshot({ path: `${EVS}/recipients-after-delegation.png` });
  const rec = (await api("GET", `/documents/${d.id}`)).body.recipients.find((x: any) => x.name === "Walk-in Signer");
  const ip = await api("POST", `/documents/${d.id}/recipients/${rec.id}/in-person`, {}); expect(ip.status).toBe(200);
  const host = await ctx.newPage(); await host.goto(new URL(ip.body.url).pathname + "?in_person=1");
  await host.getByRole("checkbox").last().check(); await host.getByRole("button", { name: "Sign document" }).click();
  await expect(host.getByText(/you've signed/)).toBeVisible();
  const cert = (await api("GET", `/documents/${d.id}/certificate`)).body;
  const ev = cert.audit_trail.find((e: any) => e.action === "recipient.signed" && e.details?.in_person);
  expect(ev.details.in_person.host_email).toBe("demo@wigmore.dev");
  expect(cert.audit_trail.some((e: any) => e.action === "recipient.delegated")).toBeTruthy();
  await ctx.close();
});

test("template roles and inherited settings @xb", async ({ page }) => {
  await login(page); const api = await apiOf(page);
  const name = `Roles template ${Date.now()}`;
  const t = (await api("POST", "/templates", { name, category: "Agreement", content: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Agreement body" }] }] } })).body;
  await page.goto("/templates");
  await page.getByPlaceholder("Search templates").fill(name); await page.getByText(name, { exact: true }).click();
  await page.getByRole("button", { name: "Roles & settings" }).click();
  const ts = page.getByTestId("template-settings");
  await ts.getByRole("button", { name: "Add role" }).click(); await ts.getByLabel("Role name").fill("Client");
  await ts.getByLabel("Remind every (days)").fill("2");
  await ts.getByRole("button", { name: "Save settings" }).click();
  await expect.poll(async () => (await api("GET", `/templates/${t.id}/settings`)).body.roles?.length, { timeout: 15_000 }).toBe(1);
  await page.screenshot({ path: `${EVS}/template-settings.png` });
  const st = (await api("GET", `/templates/${t.id}/settings`)).body; expect(st.roles[0].role).toBe("Client"); expect(st.settings.reminder_days).toBe(2);
  const d = (await api("POST", "/documents", { template_id: t.id })).body;
  expect((await api("GET", `/documents/${d.id}`)).body.reminder_days).toBe(2);
});
