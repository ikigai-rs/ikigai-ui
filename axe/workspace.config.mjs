// The workspace page's browser checks (workspace.spec.mjs, ledger #3967, rearrange.spec.mjs,
// ledger #3952, structure.spec.mjs, ledger #3953, panes.spec.mjs, ledger #3956, and
// selection.spec.mjs, ledger #3955, fetch-hook.spec.mjs, ledger #4771, and debug.spec.mjs,
// ledger #4775, preferences.spec.mjs, ledger #5203, view.spec.mjs, ledger #5404, and inventory.spec.mjs, ledger #5533, and passkey.spec.mjs, ledger #5654, which serves its own page) as a Playwright test run over the demo
// door:
// `DEMO_BASE=<url> npx playwright test -c axe/workspace.config.mjs`.
// scripts/screenshots.sh starts the door and runs it. One worker, Chromium only, no retries: a
// check that passes on a second try is not a pass.
import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  testMatch: /(workspace|rearrange|structure|persistence|demo-nav|panes|selection|fetch-hook|debug|preferences|view|inventory|passkey)\.spec\.mjs$/,
  workers: 1,
  retries: 0,
  forbidOnly: true,
  reporter: [["list"]],
  updateSnapshots: "none",
  use: { browserName: "chromium" },
});
