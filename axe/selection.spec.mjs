// Boosted selection in a browser (ledger #3955, docs/design/workspace.md section 3 and section
// 7 proposals 8 and 9), over the demo door's selection workspace: `DEMO_BASE=<url> npx
// playwright test -c axe/workspace.config.mjs`. scripts/screenshots.sh runs it with the other
// workspace specs. The workspace is a fixed atom: the contact list ("Parts", emitting `part`
// and following it, so it marks the part selected), the part it selects ("Part", following
// `part`) and the field table ("Fields", following only `graph`).
//
// 1. A selection link activated by keyboard (Enter) and by a single pointer click: every pane
//    that follows `part` is swapped, the Parts pane the link is in too (decided 2026-11-29, so the
//    page matches a GET with no script), and the Fields pane keeps its very element. The address
//    is pushed with select.part= changed; focus is on the same link (the same role and IRI) in
//    the Parts pane's new section, which marks it "(selected)"; and #status says one polite
//    sentence: "email selected. Parts and Part now show it." (the label without "(selected)").
//    Nothing else is announced: no other live region, and #status is never written twice. Back
//    and Forward move the following panes through the selections and say nothing.
// 2. With no script, the same link is a GET of the whole workspace with the new selection.
// 3. Axe over the workspace after a boosted selection, in light, dark and more contrast.
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
if (!base) throw new Error("set DEMO_BASE to the demo door's URL (scripts/screenshots.sh does)");
const WORKSPACE = "urn:iki:ui:workspace:person:urn:person:demo:name:selection";
const PATH = "/workspace/" + WORKSPACE;
const EMAIL = "urn:iki:ui:example:graph:contact:email";
const TOPIC = "urn:iki:ui:example:graph:contact:topic";
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const MODES = [
  { name: "light", media: { colorScheme: "light", contrast: "no-preference", forcedColors: "none" } },
  { name: "dark", media: { colorScheme: "dark", contrast: "no-preference", forcedColors: "none" } },
  { name: "more-contrast", media: { colorScheme: "light", contrast: "more", forcedColors: "none" } },
];

async function open(page) {
  await page.setViewportSize({ width: 1200, height: 900 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  await page.goto(base + PATH, { waitUntil: "networkidle" });
  // Every pane's element tagged, so a swap is seen as a new element; and every write to
  // #status, or to any other live region, recorded.
  await page.evaluate(() => {
    document.querySelectorAll("section.ui-pane[id^='pane-']").forEach((s) => {
      s.dataset.testOriginal = "yes";
    });
    window.__said = [];
    window.__samePage = true;
    const watch = new MutationObserver(() => {
      const area = document.getElementById("status");
      window.__said.push(area ? area.textContent : "");
    });
    watch.observe(document.getElementById("status"), { childList: true, subtree: true, characterData: true });
  });
  return { errors };
}

async function originals(page) {
  return page.evaluate(() =>
    [...document.querySelectorAll("section.ui-pane[id^='pane-']")].map((s) => [s.id, s.dataset.testOriginal === "yes"]),
  );
}

// A selection link by its label, marked "(selected)" or not.
function link(page, label) {
  return page.locator(`#pane-parts a[data-ui-select="part"]`, { hasText: new RegExp(`^${label}( \\(selected\\))?$`) });
}

// The element that has focus: a selection link's role, the IRI it sets, its text and its pane.
async function focused(page) {
  return page.evaluate(() => {
    const a = document.activeElement;
    const pane = a && a.closest("section.ui-pane[id^='pane-']");
    return {
      role: a && a.getAttribute("data-ui-select"),
      iri: a && a.href ? new URL(a.href).searchParams.get("select.part") : null,
      text: a && a.textContent.trim(),
      pane: pane && pane.id,
    };
  });
}

const SWAPPED = [
  ["pane-parts", false],
  ["pane-part", false],
  ["pane-fields", true],
];

test.setTimeout(180000);

test("a selection link swaps every following pane, pushes the address, keeps focus on the link and says one sentence", async ({ page }) => {
  const { errors } = await open(page);
  await expect(page.locator("#pane-part")).toContainText("follows part: urn:iki:ui:example:graph:contact:name");
  await expect(link(page, "name")).toHaveText("name (selected)");

  // By keyboard.
  const email = link(page, "email");
  await email.focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => new URL(page.url()).searchParams.get("select.part")).toBe(EMAIL);
  await expect(page.locator("#pane-part")).toContainText("follows part: " + EMAIL);
  await expect(page.locator("#status p")).toHaveText("email selected. Parts and Part now show it.");
  expect(await originals(page), "the Parts pane follows part, so it is swapped too").toEqual(SWAPPED);
  expect(await focused(page), "focus is on the activated link, in the new Parts section").toEqual({
    role: "part",
    iri: EMAIL,
    text: "email (selected)",
    pane: "pane-parts",
  });
  await expect(email).toBeFocused();
  await expect(link(page, "name"), "the old part is no longer marked").toHaveText("name");
  expect(await page.evaluate(() => window.__samePage === true), "no page load: the panes were swapped").toBe(true);
  // One sentence: #status written once (cleared and filled in one step), and no other live
  // region on the page.
  expect(await page.evaluate(() => window.__said.filter((t) => t).length)).toBe(1);
  expect(await page.locator("[aria-live], [role=status], [role=alert], [role=log]").count()).toBe(1);
  // The Panes list says what Part shows now; the Fields pane's Maximize keeps the new part.
  await expect(page.locator('nav[aria-label="Panes"]')).toContainText("Part: follows part: " + EMAIL);
  await expect(page.locator('#pane-fields form.ui-pane-toggle input[name="select.part"]')).toHaveValue(EMAIL);

  // By a single pointer click, from the same pane.
  await page.evaluate(() => {
    document.querySelectorAll("section.ui-pane[id^='pane-']").forEach((s) => {
      s.dataset.testOriginal = "yes";
    });
    window.__said = [];
  });
  const topic = link(page, "topic");
  await topic.click();
  await expect(page.locator("#pane-part")).toContainText("follows part: " + TOPIC);
  await expect(page.locator("#status p")).toHaveText("topic selected. Parts and Part now show it.");
  expect(await originals(page)).toEqual(SWAPPED);
  expect(await focused(page), "focus is on the clicked link, in the new Parts section").toEqual({
    role: "part",
    iri: TOPIC,
    text: "topic (selected)",
    pane: "pane-parts",
  });
  expect(await page.evaluate(() => window.__said.filter((t) => t).length)).toBe(1);
  expect(new URL(page.url()).searchParams.get("select.part")).toBe(TOPIC);
  expect(await page.evaluate(() => window.__samePage === true)).toBe(true);

  // Back: the following panes move back to email and nothing is said. Focus was on the topic
  // link, whose pane is swapped again: it stays on the topic link, in the new section.
  await page.evaluate(() => {
    document.querySelectorAll("section.ui-pane[id^='pane-']").forEach((s) => {
      s.dataset.testOriginal = "yes";
    });
    window.__said = [];
  });
  await page.goBack();
  await expect(page.locator("#pane-part")).toContainText("follows part: " + EMAIL);
  await expect(link(page, "email")).toHaveText("email (selected)");
  expect(await focused(page), "Back keeps focus on the link that had it").toEqual({
    role: "part",
    iri: TOPIC,
    text: "topic",
    pane: "pane-parts",
  });
  expect(new URL(page.url()).searchParams.get("select.part")).toBe(EMAIL);
  await page.goForward();
  await expect(page.locator("#pane-part")).toContainText("follows part: " + TOPIC);
  expect(await page.evaluate(() => window.__said.filter((t) => t).length), "Back and Forward say nothing").toBe(0);
  expect(await originals(page)).toEqual(SWAPPED);
  await expect(link(page, "topic")).toHaveText("topic (selected)");
  expect(await page.evaluate(() => window.__samePage === true)).toBe(true);

  for (const mode of MODES) {
    await page.emulateMedia(mode.media);
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    const found = result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    expect(found, `axe after a boosted selection, ${mode.name}`).toEqual([]);
  }
  expect(errors).toEqual([]);
});

test.describe("with no script", () => {
  test.use({ javaScriptEnabled: false });
  test("a selection link is a GET of the whole workspace with the new selection", async ({ page }) => {
    await page.goto(base + PATH, { waitUntil: "load" });
    await Promise.all([page.waitForURL(/select\.part=/), link(page, "email").click()]);
    await expect(page.locator("#pane-part")).toContainText("follows part: " + EMAIL);
    await expect(page.locator("#pane-fields")).toContainText("follows graph: urn:iki:ui:example:graph:contact");
    await expect(link(page, "email")).toHaveText("email (selected)");
    expect(new URL(page.url()).hash).toBe("#pane-parts");
  });
});
