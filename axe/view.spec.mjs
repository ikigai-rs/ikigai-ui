// A resource's own view as a page (ledger #5404), over the demo door, where
// `ikigai_ui::view::href` links: `DEMO_BASE=<url> npx playwright test -c axe/workspace.config.mjs`.
// scripts/screenshots.sh runs it with the other workspace specs.
//
// For one resource of each kind the demo's visitor reaches (readable, written to, needs an
// argument, nothing answers, missing resource):
// 1. The page answers in the shell, its <title> the view's label.
// 2. It has exactly one main heading (h1).
// 3. It says, in words, what it could not show.
// 4. Axe finds nothing, in light, dark and more contrast.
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
const missing = "urn:iki:ui:html:screen:elements:model:n.999";
const CASES = [
  { kind: "missing resource", iri: missing, status: 404, says: `The resource ${missing} was not found, so there is nothing to show.` },
  { kind: "readable", iri: "urn:iki:ui:kind", says: null },
  { kind: "written to", iri: "urn:iki:uidemo:contact", says: null, form: true },
  { kind: "needs an argument", iri: "urn:sparql:select", says: "cannot be shown without its" },
  { kind: "nothing answers", iri: "urn:iki:uidemo:nothing-here", says: "Nothing on this host answers to this name" },
];

test.setTimeout(180000);

for (const c of CASES) {
  test(`a view page, ${c.kind}: one h1, a title, axe clean`, async ({ page }) => {
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    const answer = await page.goto(base + "/ui/view/resource/" + c.iri, { waitUntil: "networkidle" });
    expect(answer.status(), "the page answers").toBe(c.status ?? 200);
    await expect(page.locator("main#main")).toHaveCount(1);
    await expect(page.locator("h1"), "one main heading").toHaveCount(1);
    const h1 = (await page.locator("h1").textContent()).trim();
    expect(h1.length).toBeGreaterThan(0);
    expect(await page.title(), "titled by the view's label").toBe(h1);
    if (c.says) await expect(page.locator("main")).toContainText(c.says);
    if (c.status === 404) {
      const nav = page.getByRole("banner").getByRole("navigation", { name: "Site" });
      await expect(page.getByRole("status")).toHaveCount(1);
      await expect(nav.getByRole("link", { name: "Gallery" })).toBeVisible();
      await page.keyboard.press("Tab");
      await expect(page.getByRole("link", { name: "Skip to content" })).toBeFocused();
      await page.keyboard.press("Enter");
      await expect(page.getByRole("main")).toBeFocused();
    }
    if (c.form) await expect(page.locator("main form").first()).toBeVisible();
    for (const mode of MODES) {
      await page.emulateMedia(mode.media);
      const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
      const found = result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
      expect(found, `axe, ${mode.name}`).toEqual([]);
    }
    expect(errors).toEqual([]);
  });
}
