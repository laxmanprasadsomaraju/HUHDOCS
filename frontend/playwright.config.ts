import { defineConfig } from "@playwright/test";
// Runs against a live stack: API on :8080 (seeded with `wigmore-api seed`) and web on :3000.
export default defineConfig({
  testDir: "./e2e",
  globalSetup: "./e2e/global-setup.ts",
  timeout: 45_000,
  workers: 2,
  reporter: [["list"], ["json", { outputFile: "e2e-results.json" }]],
  use: { baseURL: process.env.BASE_URL || "http://localhost:3000", viewport: { width: 1440, height: 900 }, trace: "retain-on-failure", actionTimeout: 20_000 },
});
