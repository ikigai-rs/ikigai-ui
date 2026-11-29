// Run over the live demo door so links, the current path and CSP are real.
import { expect, test } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
const navOf = (page) => page.getByRole("banner").getByRole("navigation", { name: "Site" });

test("site list exposes the current page and opens Workspace and Lenses by keyboard", async ({ page }) => {
  await page.goto(base);
  const nav = navOf(page);
  const list = nav.getByRole("list");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("link", { name: "Skip to content" })).toBeFocused();
  for (const title of ["Gallery", "Elements", "Lenses", "Contact", "Support", "Workspace"]) {
    await page.keyboard.press("Tab");
    await expect(list.getByRole("link", { name: title, exact: true })).toBeFocused();
  }

  const current = nav.locator('a[aria-current="page"]');
  await expect(current).toHaveText("Gallery");

  for (const title of ["Workspace", "Lenses", "Elements", "Contact", "Support", "Gallery"]) {
    const link = nav.getByRole("link", { name: title, exact: true });
    const href = await link.getAttribute("href");
    await link.press("Enter");
    await expect(page).toHaveURL(base + href);
    await expect(current).toHaveText(title);
  }

  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 320, height: 800 });
  await expect(list.getByRole("link", { name: "Workspace" })).toBeInViewport();
  expect(await nav.evaluate((el) => el.getBoundingClientRect().right)).toBeLessThanOrEqual(320);
});

test("gallery links and lens links also work without JavaScript", async ({ browser }) => {
  const page = await browser.newPage({ javaScriptEnabled: false });
  await page.goto(base);
  const explore = page.getByRole("region", { name: "Explore the demo" });
  const workspace = explore.getByRole("link", { name: "Workspace" });
  const href = await workspace.getAttribute("href");
  await workspace.click();
  await expect(page).toHaveURL(base + href);

  await page.goto(base);
  await explore.getByRole("link", { name: "Lenses" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Lenses" })).toBeVisible();
  const lens = page.getByRole("main").getByRole("link", { name: "contact-table" });
  const lensHref = await lens.getAttribute("href");
  await lens.click();
  await expect(page).toHaveURL(base + lensHref);
  await page.close();
});

const tags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
for (const [mode, media] of [
  ["light", { colorScheme: "light" }],
  ["dark", { colorScheme: "dark" }],
  ["more contrast", { colorScheme: "light", contrast: "more" }],
]) {
  test(`axe checks the updated live demo in ${mode}`, async ({ page }) => {
    await page.emulateMedia(media);
    await page.goto(base);
    const gallery = await new AxeBuilder({ page }).withTags(tags).analyze();
    expect(gallery.violations).toEqual([]);

    await navOf(page).getByRole("link", { name: "Lenses" }).click();
    const lenses = await new AxeBuilder({ page }).withTags(tags).analyze();
    expect(lenses.violations).toEqual([]);
  });
}
