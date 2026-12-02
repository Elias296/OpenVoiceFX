import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests/browser",
  fullyParallel: true,
  retries: process.env.CI ? 1 : 0,
  workers: 3,
  reporter: "list",
  use: { baseURL: "http://localhost:1420", viewport: { width: 1440, height: 900 }, trace: "retain-on-failure" },
  webServer: {
    command: "npm run dev", url: "http://localhost:1420", reuseExistingServer: !process.env.CI,
    stdout: "ignore", timeout: 60_000,
  },
});
