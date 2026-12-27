// The ui-config chooser in a browser (ledger #5204), over a demo door with switching on
// (`--config-switch shipped`): `DEMO_BASE=<url> npx playwright test -c axe/layout.config.mjs`.
// scripts/screenshots.sh starts that second door and runs it.
//
// 1. The header carries a link to the preferences screen beside the theme chooser, by name.
// 2. The layout is chosen on the preferences screen's ONE form by keyboard alone (arrow keys on
//    the "Layout" select, Tab to "Save preferences", Enter). #status then holds the Sink's
//    sentence exactly once, focus is on the same control (Save, in the re-rendered form), and
//    the select shows the stored value.
// 3. The entry page follows the choice, and axe passes on it, light and dark.
// 4. Choosing "No preference" goes back to the host's default.
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
if (!base) throw new Error("set DEMO_BASE to a demo door with switching on (scripts/screenshots.sh does)");
const SAID = "Your preferences are saved.";
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const ORDER = ["", "default", "compact", "simplified", "focus"];

function watch(page) {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  return errors;
}

async function chooseLayout(page, value) {
  await page.goto(base + "/page/preferences", { waitUntil: "networkidle" });
  await page.locator("form[data-ui-form]").waitFor();
  const layout = page.getByLabel("Layout", { exact: true });
  await layout.focus();
  await page.keyboard.press("Home");
  for (let i = 0; i < ORDER.indexOf(value); i += 1) await page.keyboard.press("ArrowDown");
  await expect(layout).toHaveValue(value);
  const save = page.getByRole("button", { name: "Save preferences" });
  for (let i = 0; i < 20; i += 1) {
    if (await save.evaluate((b) => b === document.activeElement)) break;
    await page.keyboard.press("Tab");
  }
  await expect(save).toBeFocused();
  const before = await page.locator("form[data-ui-form]").elementHandle();
  await page.evaluate(() => { document.getElementById("status").textContent = ""; });
  await page.keyboard.press("Enter");
  const status = page.locator("#status");
  await expect(status).toHaveText(SAID);
  expect((await status.textContent()).split(SAID).length - 1).toBe(1);
  await expect.poll(() => before.evaluate((f) => document.contains(f))).toBe(false);
  await expect(page.getByRole("button", { name: "Save preferences" })).toBeFocused();
  await expect(page.getByLabel("Layout", { exact: true })).toHaveValue(value);
}

test("the header links to the layout choice by name", async ({ page }) => {
  const errors = watch(page);
  await page.goto(base + "/", { waitUntil: "networkidle" });
  const link = page.locator("header").getByRole("link", { name: "Layout and preferences" });
  await expect(link).toHaveCount(1);
  await link.click();
  await expect(page).toHaveURL(/\/page\/preferences$/);
  await expect(page.getByLabel("Layout", { exact: true })).toHaveCount(1);
  expect(errors).toEqual([]);
});

test("choosing a layout by keyboard is said once, keeps focus, and the entry page follows", async ({ page }) => {
  const errors = watch(page);
  await chooseLayout(page, "focus");
  await page.goto(base + "/", { waitUntil: "networkidle" });
  await expect(page.locator("main section[aria-label='Write to us']")).toHaveCount(1);
  for (const colorScheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme });
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    expect(result.violations.map((v) => v.id)).toEqual([]);
  }
  await chooseLayout(page, "simplified");
  await page.goto(base + "/", { waitUntil: "networkidle" });
  await expect(page.locator("main")).toContainText("Step 1 of 2");
  await chooseLayout(page, "");
  await page.goto(base + "/", { waitUntil: "networkidle" });
  await expect(page.locator("main")).not.toContainText("Step 1 of 2");
  expect(errors).toEqual([]);
});
