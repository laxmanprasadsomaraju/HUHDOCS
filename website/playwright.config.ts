import { defineConfig, devices } from "@playwright/test";
// Serves the static export (./out) on :4100 and tests it.
// Run: pnpm build && pnpm e2e   (proxies are cleared so localhost is reached directly)
for (const k of ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"]) delete process.env[k];
process.env.NO_PROXY = "localhost,127.0.0.1";
const BASE = process.env.BASE_URL || "http://localhost:4100";
export default defineConfig({
  testDir: "./e2e",
  timeout: 30_000,
  workers: 1,
  reporter: [["list"], ["json", { outputFile: "e2e-results.json" }]],
  use: { baseURL: BASE, trace: "off" },
  webServer: process.env.BASE_URL ? undefined : { command: "node scripts/serve.mjs 4100 out", url: `${BASE}/`, reuseExistingServer: true, timeout: 20_000 },
  projects: [
    { name: "desktop", testIgnore: /screens\.spec/, use: { ...devices["Desktop Chrome"], viewport: { width: 1440, height: 900 } } },
    { name: "mobile", testIgnore: /screens\.spec/, grep: /@mobile/, use: { ...devices["Pixel 7"] } },
  ],
});
