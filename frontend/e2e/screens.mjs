// Captures evidence screenshots of the main screens from the running app (node e2e/screens.mjs).
import { chromium } from "@playwright/test";
import fs from "node:fs";
const B = process.env.BASE_URL || "http://localhost:3000"; const EV = process.env.EV || new URL("../../evidence/", import.meta.url).pathname;
const shots = [["01-dashboard", "/"], ["02-editor", "/documents"], ["04-templates", "/templates"], ["05-cpq", "/quotes"], ["06-products", "/products"], ["07-contacts", "/contacts"], ["09-forms", "/forms"], ["10-deal-rooms", "/deal-rooms"], ["11-contracts", "/contracts"], ["12-reports", "/reports"], ["13-workflows", "/workflows"], ["15-integrations", "/integrations"], ["16-settings", "/settings"], ["17-library", "/library"], ["18-developer", "/developer"]];
const b = await chromium.launch(); const ctx = await b.newContext({ baseURL: B, viewport: { width: 1440, height: 900 } }); const p = await ctx.newPage();
const login = async e => { await p.goto("/login"); await p.getByLabel(/email/i).fill(e); await p.getByLabel(/password/i).fill("WigmoreDemo2025!"); await p.getByRole("button", { name: /sign in/i }).click(); await p.waitForURL(u => !u.pathname.startsWith("/login")); };
await login("demo@wigmore.dev");
for (const [dir, path] of shots) { fs.mkdirSync(EV + dir, { recursive: true }); await p.goto(path); await p.waitForLoadState("networkidle"); await p.waitForTimeout(400); await p.screenshot({ path: `${EV}${dir}/${path === "/" ? "home" : path.slice(1)}.png` }); console.log("shot", dir); }
await p.goto("/reports"); await p.getByRole("button", { name: "Dashboards" }).click().catch(() => {}); await p.waitForTimeout(800); await p.screenshot({ path: `${EV}12-reports/dashboards.png` });
await p.goto("/workflows"); await p.getByRole("button", { name: /New workflow/i }).click(); await p.waitForTimeout(1000); await p.screenshot({ path: `${EV}13-workflows/designer.png` });
await p.goto("/integrations"); await p.getByRole("button", { name: /PandaDoc migration/i }).click(); await p.waitForTimeout(500); fs.mkdirSync(EV + "19-migration", { recursive: true }); await p.screenshot({ path: `${EV}19-migration/migration-centre.png` });
const docs = await (await p.request.get("/api/v1/documents?limit=5")).json(); const d = (docs.items || docs)[0]; if (d) { await p.goto(`/documents/${d.id}`); await p.waitForTimeout(1500); await p.screenshot({ path: `${EV}02-editor/editor.png` }); }
await ctx.clearCookies(); await login("admin@wigmore.dev"); await p.goto("/admin"); await p.getByRole("button", { name: "Platform" }).click(); await p.waitForTimeout(1200); fs.mkdirSync(EV + "18-admin", { recursive: true }); await p.screenshot({ path: `${EV}18-admin/platform-economics.png`, fullPage: true });
await b.close();
