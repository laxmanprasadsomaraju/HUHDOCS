import { defineConfig, devices } from "@playwright/test";
// Runs against a live stack: API on :8080 (seeded with `wigmore-api seed`) and web on :3000.
// Projects: chromium (full suite), firefox + webkit (cross-browser), mobile-chrome + mobile-safari (responsive/touch).
// Select with --project=<name>; the cross-browser/mobile projects run the specs tagged @xb.
const base = { baseURL: process.env.BASE_URL || "http://localhost:3000", trace: "retain-on-failure" as const, actionTimeout: 20_000 };
export default defineConfig({
  testDir: "./e2e",
  globalSetup: "./e2e/global-setup.ts",
  timeout: 45_000,
  workers: 2,
  reporter: [["list"], ["json", { outputFile: "e2e-results.json" }]],
  use: { ...base, viewport: { width: 1440, height: 900 } },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"], ...base, viewport: { width: 1440, height: 900 } } },
    { name: "firefox", grep: /@xb/, use: { ...devices["Desktop Firefox"], ...base, viewport: { width: 1440, height: 900 } } },
    { name: "webkit", grep: /@xb/, use: { ...devices["Desktop Safari"], ...base, viewport: { width: 1440, height: 900 } } },
    { name: "mobile-chrome", grep: /@mobile/, use: { ...devices["Pixel 7"], ...base } },
    { name: "mobile-safari", grep: /@mobile/, use: { ...devices["iPhone 14"], ...base } },
  ],
});
