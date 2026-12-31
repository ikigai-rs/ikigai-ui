// The inventory page (ledger #5533) in a browser with script turned off, over the demo door:
// `DEMO_BASE=<url> npx playwright test -c axe/workspace.config.mjs`. scripts/screenshots.sh runs
// it with the workspace specs.
//
// 1. With no script, Tab from the top of the page reaches every entry's disclosure (its
//    <summary>), each named by its text, and the links to the starting template.
// 2. Enter on an entry opens it and shows its contract.
// 3. Axe finds nothing, in light, dark and more contrast (with script, as axe runs as one).
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
if (!base) throw new Error("set DEMO_BASE to the demo door's URL (scripts/screenshots.sh does)");
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const MODES = [
  { name: "light", media: { colorScheme: "light", contrast: "no-preference", forcedColors: "none" } },
  { name: "dark", media: { colorScheme: "dark", contrast: "no-preference", forcedColors: "none" } },
  { name: "more-contrast", media: { colorScheme: "light", contrast: "more", forcedColors: "none" } },
];

test.setTimeout(180000);

test("the inventory page: every entry reached by keyboard with no script, each named", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  const answer = await page.goto(base + "/page/inventory");
  expect(answer.status(), "the page answers").toBe(200);
  await expect(page.locator("h1"), "one main heading").toHaveCount(1);
  const summaries = page.locator("main .ui-inventory summary");
  const count = await summaries.count();
  expect(count, "the kinds at least").toBeGreaterThanOrEqual(16);
  const names = [];
  for (let i = 0; i < count; i += 1) {
    const name = (await summaries.nth(i).innerText()).trim();
    expect(name.length, `entry ${i} has a name`).toBeGreaterThan(0);
    names.push(name);
  }
  // Tab through the page from its start, noting each summary and template link that takes focus.
  const reached = new Set();
  let template = 0;
  for (let i = 0; i < count + 200 && reached.size < count; i += 1) {
    await page.keyboard.press("Tab");
    // Locators only (no page.evaluate): they work with the page's script turned off.
    const summary = page.locator("main .ui-inventory summary:focus");
    if ((await summary.count()) === 1) reached.add((await summary.innerText()).trim());
    if ((await page.locator('main a[href*="config:name:template"]:focus').count()) === 1) template += 1;
  }
  expect([...reached].sort(), "every entry takes focus").toEqual([...new Set(names)].sort());
  expect(template, "both template links take focus").toBe(2);
  // Enter opens the first entry and shows its contract.
  await summaries.first().focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("main .ui-inventory details").first()).toHaveAttribute("open", "");
  await expect(page.locator("main .ui-inventory details pre").first()).toBeVisible();
  await context.close();
});

test("the inventory page: axe clean in light, dark and more contrast", async ({ page }) => {
  await page.goto(base + "/page/inventory", { waitUntil: "networkidle" });
  for (const mode of MODES) {
    await page.emulateMedia(mode.media);
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    const found = result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    expect(found, `axe, ${mode.name}`).toEqual([]);
  }
});
