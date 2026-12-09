import { Page, expect, APIRequestContext, BrowserContext } from "@playwright/test";
export const PW = "WigmoreDemo2025!";
import fs from "node:fs";
// Restores the session created once per persona in global-setup (see rate-limit note there).
export async function login(page: Page, email = "demo@wigmore.dev") {
  const st = JSON.parse(fs.readFileSync(`e2e/.auth/${email}.json`, "utf8"));
  await page.context().addCookies(st.cookies);
  await page.goto("/");
  await page.locator(".topbar").waitFor({ timeout: 15_000 }); // sidebar is a drawer on mobile
}
export async function apiOf(page: Page) {
  const csrf = (await page.context().cookies()).find(c => c.name === "wd_csrf")?.value || "";
  return async (method: string, path: string, data?: any) => {
    const r = await page.request.fetch(`/api/v1${path}`, { method, headers: { "x-csrf-token": csrf, "content-type": "application/json" }, data });
    const t = await r.text(); let j: any; try { j = JSON.parse(t); } catch { j = t; }
    return { status: r.status(), body: j };
  };
}
export function trackErrors(page: Page) { const errs: string[] = []; page.on("pageerror", e => errs.push(e.message)); return errs; }
export async function mailLink(api: Awaited<ReturnType<typeof apiOf>>, to: string, re: RegExp) {
  const mb = (await api("GET", "/dev/mailbox")).body as any[];
  const m = mb.find(x => x.to_email === to && re.test(x.body)); if (!m) throw new Error(`no mail to ${to}`);
  return new URL(m.body.match(/https?:\/\/\S+/)![0].replace(/\.$/, "")).pathname + new URL(m.body.match(/https?:\/\/\S+/)![0].replace(/\.$/, "")).search;
}

/** On small screens the navigation is a drawer behind the menu button. */
export async function openNav(page: Page) { const b = page.getByRole("button", { name: "Open menu" }); if (await b.isVisible()) await b.click(); }
