// The ui-config chooser's browser checks (layout.spec.mjs, ledger #5204), over a demo door with
// switching on: `DEMO_BASE=<url> npx playwright test -c axe/layout.config.mjs`.
// scripts/screenshots.sh starts that door and runs it. One worker, Chromium only, no retries.
import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  testMatch: /layout\.spec\.mjs$/,
  workers: 1,
  retries: 0,
  forbidOnly: true,
  reporter: [["list"]],
  updateSnapshots: "none",
  use: { browserName: "chromium" },
});
