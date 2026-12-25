import { defineConfig } from "@playwright/test";

/** Runs the interface in a plain browser with a stand-in for the Rust side (e2e/tauri-mock.ts). */
export default defineConfig({
  testDir: "./e2e",
  timeout: 30000,
  workers: 1,
  reporter: "list",
  use: {
    baseURL: "http://localhost:5173",
    viewport: { width: 1400, height: 900 },
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  webServer: {
    command: "bun run dev --port 5173",
    port: 5173,
    timeout: 30000,
    reuseExistingServer: true,
  },
});
