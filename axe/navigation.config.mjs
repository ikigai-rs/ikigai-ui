// The page navigation's browser checks (navigation.spec.mjs, ledger #5313), over three demo
// doors with switching on, one opened in each form:
// `NAV_BOARD=<url> NAV_RAIL=<url> NAV_PLACE=<url> npx playwright test -c axe/navigation.config.mjs`.
// scripts/screenshots.sh starts those doors and runs it. One worker, Chromium only, no retries.
import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  testMatch: /navigation\.spec\.mjs$/,
  workers: 1,
  retries: 0,
  forbidOnly: true,
  reporter: [["list"]],
  updateSnapshots: "none",
  use: { browserName: "chromium" },
});
