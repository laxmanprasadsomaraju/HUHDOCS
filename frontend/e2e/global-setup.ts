import { chromium, FullConfig } from "@playwright/test";
import fs from "node:fs";
// Log each persona in once and reuse the session: the API rate-limits logins to
// 10 per minute per IP+email (a deliberate brute-force control), so tests must not log in per test.
export const USERS = ["demo@wigmore.dev", "rep@wigmore.dev", "admin@wigmore.dev", "owner@northwind.dev", "manager@wigmore.dev"];
export default async function setup(config: FullConfig) {
  const base = config.projects[0].use.baseURL || "http://localhost:3000";
  fs.mkdirSync("e2e/.auth", { recursive: true });
  const b = await chromium.launch();
  for (const email of USERS) {
    const ctx = await b.newContext({ baseURL: base });
    const r = await ctx.request.post("/api/v1/auth/login", { data: { email, password: "WigmoreDemo2025!" } });
    if (!r.ok()) throw new Error(`login ${email} -> ${r.status()} ${await r.text()}`);
    await ctx.storageState({ path: `e2e/.auth/${email}.json` });
    await ctx.close();
  }
  await b.close();
}
