// The preferences page in a browser (ledger #5203, rework 3 point 5; shell.js section 3,
// `data-ui-keep`), over the demo door: `DEMO_BASE=<url> npx playwright test -c
// axe/workspace.config.mjs`. scripts/screenshots.sh runs it with the workspace specs.
//
// 1. Motion is changed by keyboard (arrow keys on the select, Tab to "Save preferences",
//    Enter). #status then holds the Sink's sentence exactly once, focus is on the same control
//    (the Save button of the re-rendered form), and the form is a new element that shows the
//    stored value (its option carries `selected` from the server).
// 2. Saving with Motion back at "No preference" clears it: the same three checks, the form
//    now showing "No preference".
// 3. Axe over the page after the change, light and dark.
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
if (!base) throw new Error("set DEMO_BASE to the demo door's URL (scripts/screenshots.sh does)");
const SAID = "Your preferences are saved.";
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];

async function open(page) {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  await page.goto(base + "/page/preferences", { waitUntil: "networkidle" });
  await page.locator("form[data-ui-form]").waitFor();
  return errors;
}

// Choose `value` on the Motion select by keyboard alone, then Tab to Save and press Enter.
// Answers the form element as it was before the save.
async function saveMotion(page, value) {
  const motion = page.getByLabel("Motion", { exact: true });
  await motion.focus();
  await page.keyboard.press("Home");
  const order = ["", "auto", "reduce", "full"];
  for (let i = 0; i < order.indexOf(value); i += 1) await page.keyboard.press("ArrowDown");
  await expect(motion).toHaveValue(value);
  const save = page.getByRole("button", { name: "Save preferences" });
  for (let i = 0; i < 20; i += 1) {
    if (await save.evaluate((b) => b === document.activeElement)) break;
    await page.keyboard.press("Tab");
  }
  await expect(save).toBeFocused();
  const before = await page.locator("form[data-ui-form]").elementHandle();
  await page.evaluate(() => { document.getElementById("status").textContent = ""; });
  await page.keyboard.press("Enter");
  return before;
}

async function checkSaved(page, before, value) {
  const status = page.locator("#status");
  await expect(status).toHaveText(SAID);
  expect((await status.textContent()).split(SAID).length - 1).toBe(1);
  // The form was swapped for its re-rendered self.
  await expect.poll(() => before.evaluate((f) => document.contains(f))).toBe(false);
  const form = page.locator("form[data-ui-form]");
  await expect(form).toHaveCount(1);
  // Focus is on the same control in the new form.
  await expect(page.getByRole("button", { name: "Save preferences" })).toBeFocused();
  // The form shows the stored value, as the server rendered it.
  const motion = page.getByLabel("Motion", { exact: true });
  await expect(motion).toHaveValue(value);
  const selected = await motion.evaluate((s) =>
    Array.from(s.options).filter((o) => o.hasAttribute("selected")).map((o) => o.value));
  expect(selected).toEqual([value]);
}

test("a change by keyboard is said once, keeps focus and shows the stored value", async ({ page }) => {
  const errors = await open(page);
  let before = await saveMotion(page, "reduce");
  await checkSaved(page, before, "reduce");
  // A fresh load agrees: the value is stored.
  await open(page);
  await expect(page.getByLabel("Motion", { exact: true })).toHaveValue("reduce");

  before = await saveMotion(page, "");
  await checkSaved(page, before, "");
  await expect(page.getByLabel("Motion", { exact: true }).locator("option:checked")).toHaveText("No preference");
  expect(errors).toEqual([]);
});

test("axe passes on the preferences page after a change, light and dark", async ({ page }) => {
  await open(page);
  const before = await saveMotion(page, "reduce");
  await checkSaved(page, before, "reduce");
  for (const colorScheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme });
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    expect(result.violations.map((v) => v.id)).toEqual([]);
  }
  await saveMotion(page, "");
  await expect(page.locator("#status")).toHaveText(SAID);
});
