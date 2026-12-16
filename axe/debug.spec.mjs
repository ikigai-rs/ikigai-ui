// The kernel debugger's workspace in a browser (ledger #4775), over the demo door, as the door's
// viewer (who lacks urn:cap:kernel:inspect): `DEMO_BASE=<url> npx playwright test -c
// axe/workspace.config.mjs`. scripts/screenshots.sh runs it with the other workspace specs.
//
// 1. Each of the six panes is a region named by its label, with that label as its heading.
// 2. A pane the viewer may not read says, in words, that it is withheld and names the scope;
//    the action pane still answers.
// 3. A name selected in the action pane is announced once in #status, and the panes that follow
//    `name` (explain among them) now say they follow it.
// 4. Axe on the page, before and after the selection, in light, dark and more contrast.
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
if (!base) throw new Error("set DEMO_BASE to the demo door's URL (scripts/screenshots.sh does)");
const PATH = "/workspace/urn:iki:ui:workspace:person:urn:person:demo:name:debug";
const PANES = [
  ["space", "Spaces"],
  ["action", "Actions"],
  ["catalog", "Catalog"],
  ["cache", "Cache"],
  ["explain", "Explain"],
  ["dependent", "Dependents"],
];
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const MODES = [
  { name: "light", media: { colorScheme: "light", contrast: "no-preference", forcedColors: "none" } },
  { name: "dark", media: { colorScheme: "dark", contrast: "no-preference", forcedColors: "none" } },
  { name: "more-contrast", media: { colorScheme: "light", contrast: "more", forcedColors: "none" } },
];

async function axe(page, when) {
  for (const mode of MODES) {
    await page.emulateMedia(mode.media);
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    const found = result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    expect(found, `axe ${when}, ${mode.name}`).toEqual([]);
  }
}

test.setTimeout(180000);

test("the demo's front page links the debugger", async ({ page }) => {
  await page.goto(base);
  const link = page.getByRole("region", { name: "Explore the demo" }).getByRole("link", { name: "Kernel debugger" });
  await expect(link).toHaveAttribute("href", PATH);
});

test("the debugger: six labeled panes, withheld in words, a selection said once, axe clean", async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 900 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  await page.goto(base + PATH, { waitUntil: "networkidle" });

  for (const [key, label] of PANES) {
    const region = page.getByRole("region", { name: label, exact: true });
    await expect(region, `${label} is a region`).toHaveCount(1);
    await expect(region).toHaveAttribute("id", "pane-" + key);
    await expect(region.locator("h2").first(), `${label}'s heading`).toHaveText(label);
  }
  // The viewer lacks inspect: each of the five panes that read under it says so in words and
  // names the scope.
  for (const key of ["space", "catalog", "cache", "explain", "dependent"]) {
    await expect(page.locator("#pane-" + key), `${key} is withheld in words`).toContainText("withheld");
    await expect(page.locator("#pane-" + key), `${key} names the scope`).toContainText("urn:cap:kernel:inspect");
  }
  await expect(page.locator("#pane-action")).not.toContainText("withheld");
  await axe(page, "on the page");

  // Select a name in the action pane.
  const link = page.locator('#pane-action a[data-ui-select="name"]').first();
  const label = (await link.textContent()).replace(/ \(selected\)$/, "").trim();
  const iri = new URL(await link.getAttribute("href"), base).searchParams.get("select.name");
  expect(iri, "the link sets select.name").toBeTruthy();
  await page.evaluate(() => {
    window.__said = [];
    new MutationObserver(() => window.__said.push(document.getElementById("status").textContent)).observe(
      document.getElementById("status"),
      { childList: true, subtree: true, characterData: true },
    );
  });
  await link.click();
  await expect.poll(() => new URL(page.url()).searchParams.get("select.name")).toBe(iri);
  await expect(page.locator("#pane-explain")).toContainText("follows name: " + iri);
  await expect(page.locator("#pane-dependent")).toContainText("follows name: " + iri);
  await expect(page.locator("#status p")).toHaveText(new RegExp(`^${label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} selected\\. .+ now show it\\.$`));
  expect(await page.evaluate(() => window.__said.filter((t) => t).length), "said once").toBe(1);
  await axe(page, "after a selection");
  expect(errors).toEqual([]);
});
