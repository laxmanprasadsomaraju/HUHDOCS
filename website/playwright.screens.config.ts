import { defineConfig, devices } from "@playwright/test";
// Captures full-page screenshots of every page at desktop and mobile into ./verification/.
for (const k of ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"]) delete process.env[k];
process.env.NO_PROXY = "localhost,127.0.0.1";
const BASE = process.env.BASE_URL || "http://localhost:4100";
export default defineConfig({
  testDir: "./e2e",
  testMatch: /screens\.spec\.ts/,
  timeout: 60_000,
  workers: 1,
  use: { baseURL: BASE },
  webServer: process.env.BASE_URL ? undefined : { command: "node scripts/serve.mjs 4100 out", url: `${BASE}/`, reuseExistingServer: true, timeout: 20_000 },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } } },
    { name: "mobile", use: { ...devices["Pixel 7"], deviceScaleFactor: 1 } },
  ],
});
