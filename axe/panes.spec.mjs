// Keyboard movement between panes in a browser (ledger #3956, docs/design/workspace.md section 5
// "The accessible equivalent of a tiled layout", decision 11, section 7 proposal 10; shell.js
// section 10), over the demo door's workspace: `DEMO_BASE=<url> npx playwright test -c
// axe/workspace.config.mjs`. scripts/screenshots.sh runs it with the other workspace specs.
//
// The demo's workspace: Contacts (pane-list) beside a tab list of Dashboard (shown) and Table.
//
// 1. The "Panes" list says the keys: "Next pane: Alt+Shift+Arrow Right. Previous pane:
//    Alt+Shift+Arrow Left." (inside the nav landmark, so it is read with the list).
// 2. From <body>, Alt+Shift+Arrow Right focuses Contacts' heading, then Dashboard's, then wraps
//    to Contacts; Alt+Shift+Arrow Left goes back, wrapping too. The hidden tab's pane (Table) is
//    not a stop. Nothing is said in #status, no edit is sent, the address does not change.
// 3. From a "Panes" link (in the workspace, in no pane), Right goes to the first pane after it
//    and Left to the last pane (none is before it); from a tab, the tab is not switched.
// 4. With the Table tab shown, Table is the stop in that tab group.
// 5. A number field (the Layout form's share) keeps the keys: focus does not move.
// 6. A maximized workspace has one stop, its pane.
// 7. Axe over the page with the keys shown and a pane heading focused, in light, dark and more
//    contrast; screenshots of it.
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
if (!base) throw new Error("set DEMO_BASE to the demo door's URL (scripts/screenshots.sh does)");
const WORKSPACE = "urn:iki:ui:workspace:person:urn:person:demo:name:contacts";
const PATH = "/workspace/" + WORKSPACE;
const KEYS = "Next pane: Alt+Shift+Arrow Right. Previous pane: Alt+Shift+Arrow Left.";
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const MODES = [
  { name: "light", media: { colorScheme: "light", contrast: "no-preference", forcedColors: "none" } },
  { name: "dark", media: { colorScheme: "dark", contrast: "no-preference", forcedColors: "none" } },
  { name: "more-contrast", media: { colorScheme: "light", contrast: "more", forcedColors: "none" } },
];
const SHOTS = process.env.PANES_SHOTS_DIR || "../target/screenshots/panes";

async function open(page, path = PATH) {
  await page.setViewportSize({ width: 1000, height: 900 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  const posts = [];
  page.on("request", (r) => {
    if (r.method() === "POST") posts.push(r.url());
  });
  await page.goto(base + path, { waitUntil: "networkidle" });
  await page.locator('nav[aria-label="Panes"] > [data-ui-pane-keys]').waitFor();
  return { errors, posts };
}

// The id of the pane whose heading has focus, or what has focus otherwise.
async function focused(page) {
  return page.evaluate(() => {
    const a = document.activeElement;
    if (a && a.tagName === "H2" && a.parentElement.matches("section.ui-pane")) return a.parentElement.id;
    return a ? a.tagName + (a.id ? "#" + a.id : "") : null;
  });
}

async function status(page) {
  return page.evaluate(() => (document.getElementById("status") || {}).textContent || "");
}

const NEXT = "Alt+Shift+ArrowRight";
const PREV = "Alt+Shift+ArrowLeft";

test("the Panes list says the keys", async ({ page }) => {
  const { errors } = await open(page);
  const nav = page.getByRole("navigation", { name: "Panes" });
  await expect(nav.locator("[data-ui-pane-keys]")).toHaveText(KEYS);
  await expect(nav.locator("[data-ui-pane-keys]")).toBeVisible();
  await expect(nav.locator("[data-ui-pane-keys]")).toHaveCount(1);
  expect(errors).toEqual([]);
});

test("Alt+Shift+Arrow Right and Left move between the shown panes' headings, wrapping, saying nothing", async ({ page }) => {
  const { errors, posts } = await open(page);
  const url = page.url();
  expect(await focused(page)).toBe("BODY");

  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-list");
  await expect(page.locator("#pane-list > h2")).toBeFocused();
  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-dashboard");
  await page.keyboard.press(NEXT); // wraps; Table, in the hidden tab, is not a stop
  expect(await focused(page)).toBe("pane-list");
  await page.keyboard.press(PREV); // wraps back
  expect(await focused(page)).toBe("pane-dashboard");
  await page.keyboard.press(PREV);
  expect(await focused(page)).toBe("pane-list");

  // A focused heading is announced as the pane's heading, inside its named region.
  await expect(page.getByRole("region", { name: "Contacts", exact: true }).getByRole("heading", { name: "Contacts", exact: true, level: 2 })).toBeFocused();
  expect(await status(page), "nothing said in #status").toBe("");
  expect(posts, "nothing sent").toEqual([]);
  expect(page.url(), "the address is unchanged").toBe(url);
  await expect(page.locator("#pane-table")).toBeHidden();
  expect(errors).toEqual([]);
});

test("from the Panes list, the first pane after it or the last; from a tab, the tab stays", async ({ page }) => {
  const { errors } = await open(page);
  const link = page.locator('nav[aria-label="Panes"] a').first();
  await link.focus();
  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-list");
  await link.focus();
  await page.keyboard.press(PREV);
  expect(await focused(page)).toBe("pane-dashboard");

  const tablist = page.getByRole("tablist", { name: "Tabs: Dashboard, Table" });
  const dashboard = tablist.getByRole("tab", { name: "Dashboard" });
  await dashboard.focus();
  await page.keyboard.press(NEXT);
  await expect(dashboard).toHaveAttribute("aria-selected", "true");
  await expect(page.locator("#pane-table")).toBeHidden();
  expect(await focused(page)).toBe("pane-dashboard");
  expect(errors).toEqual([]);
});

test("with the Table tab shown, Table is that tab group's stop", async ({ page }) => {
  const { errors } = await open(page);
  const tablist = page.getByRole("tablist", { name: "Tabs: Dashboard, Table" });
  await tablist.getByRole("tab", { name: "Dashboard" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator("#pane-table")).toBeVisible();
  await page.locator("#pane-list > h2").evaluate((h) => {
    h.setAttribute("tabindex", "-1");
    h.focus();
  });
  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-table");
  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-list");
  expect(errors).toEqual([]);
});

test("a number field keeps the keys", async ({ page }) => {
  const { errors } = await open(page);
  const share = page.locator('main input[type="number"]').first();
  await share.focus();
  await page.keyboard.press(NEXT);
  await expect(share).toBeFocused();
  expect(errors).toEqual([]);
});

test("a maximized workspace has one stop, its pane", async ({ page }) => {
  const { errors } = await open(page, PATH + "?maximize=list");
  await page.locator("body").evaluate(() => document.activeElement && document.activeElement.blur());
  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-list");
  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-list");
  await page.keyboard.press(PREV);
  expect(await focused(page)).toBe("pane-list");
  expect(errors).toEqual([]);
});

test("axe and screenshots with the keys shown and a pane heading focused", async ({ page }) => {
  const { errors } = await open(page);
  await page.keyboard.press(NEXT);
  await page.keyboard.press(NEXT);
  expect(await focused(page)).toBe("pane-dashboard");
  for (const mode of MODES) {
    await page.emulateMedia(mode.media);
    await page.screenshot({ path: `${SHOTS}/next-pane-${mode.name}.png`, fullPage: true });
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    const found = result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    expect(found, `axe, ${mode.name}`).toEqual([]);
  }
  expect(errors).toEqual([]);
});
