// Autosave, revert and save as in a browser (ledger #3954, docs/design/workspace.md section 5A
// "Persistence", section 7 proposal 7), over the demo door's workspaces and their Sinks:
// `DEMO_BASE=<url> npx playwright test -c axe/workspace.config.mjs`. scripts/screenshots.sh runs
// it with the other workspace specs.
//
// 1. A keyboard resize is debounced: three arrow presses save ONE edit, a second after the last.
// 2. A keyboard resize still waiting when the page is left is sent on the way out (keepalive):
//    the store has the new share although the page navigated away before its second.
// 3. Two windows: the second, still at version 1, is refused as a conflict, shows the latest
//    layout, and #status says once "This workspace changed in another window. Showing the
//    latest; your last change was not saved."; the store wrote one version.
// 4. A save that fails puts the splitter back to the last saved shares, says why once in
//    #status, and the workspace's heading is followed by "Not saved".
// 5. "Revert to version {m}" from the toolbar, by keyboard (m the version the page opened at):
//    one revert, the layout back, focus kept on the button, which still says version m.
// 6. Someone else's (Alice's) workspace: the first change makes the viewer's own copy, the
//    address becomes the copy's, #status and a note under the heading say whose it was once,
//    and Alice's atom is never written; a second change says only its own sentence. Axe there
//    in light, dark and more contrast.
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";

const base = process.env.DEMO_BASE;
if (!base) throw new Error("set DEMO_BASE to the demo door's URL (scripts/screenshots.sh does)");
const WORKSPACE = "urn:iki:ui:workspace:person:urn:person:demo:name:contacts";
const SHARED = "urn:iki:ui:workspace:person:urn:person:alice:name:contacts";
const PATH = "/workspace/" + WORKSPACE;
const enc = (iri) => "/resolution/iri/" + encodeURIComponent(iri);
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const MODES = [
  { name: "light", media: { colorScheme: "light", contrast: "no-preference", forcedColors: "none" } },
  { name: "dark", media: { colorScheme: "dark", contrast: "no-preference", forcedColors: "none" } },
  { name: "more-contrast", media: { colorScheme: "light", contrast: "more", forcedColors: "none" } },
];
const CHANGED = "This workspace changed in another window. Showing the latest; your last change was not saved.";

async function revert(request) {
  const r = await request.post(base + enc(WORKSPACE + ":revert"), { form: { "to-version": "1" } });
  expect(r.ok(), await r.text()).toBe(true);
}

// The latest version, as the store answers it: its atom and its number.
async function latest(request, iri = WORKSPACE) {
  const r = await request.get(base + enc(iri), { headers: { accept: "application/json" } });
  expect(r.ok()).toBe(true);
  const type = r.headers()["content-type"] || "";
  const m = /version=(\d+)/.exec(type);
  return { atom: await r.json(), version: m ? parseInt(m[1], 10) : null };
}

async function open(page, path = PATH) {
  await page.setViewportSize({ width: 1000, height: 900 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const edits = [];
  page.on("request", (r) => {
    const url = decodeURIComponent(r.url());
    if (r.method() === "POST" && /:(edit|revert|copy)$/.test(url)) edits.push(url.replace(/^.*:/, ""));
  });
  await page.goto(base + path, { waitUntil: "networkidle" });
  await page.locator("#pane-list > h2[data-ui-handle]").waitFor();
  return { errors, edits };
}

async function status(page) {
  return page.evaluate(() => [...document.querySelectorAll("#status p")].map((p) => p.textContent));
}

function splitter(page) {
  return page.locator("main .ui-split > [data-ui-splitter][data-ui-splitter-ready]").first();
}

async function axe(page, what) {
  for (const mode of MODES) {
    await page.emulateMedia(mode.media);
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    const found = result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    expect(found, `axe ${what}, ${mode.name}`).toEqual([]);
  }
  await page.emulateMedia(MODES[0].media);
}

test.setTimeout(180000);
test.beforeEach(async ({ request }) => revert(request));
test.afterAll(async ({ request }) => revert(request));

test("a keyboard resize is debounced: three keys, one save, a second after the last", async ({ page, request }) => {
  const { errors, edits } = await open(page);
  const before = await latest(request);
  const sep = splitter(page);
  await sep.focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect(sep).toHaveAttribute("aria-valuenow", "430");
  expect(edits.length, "nothing saved while the keys come").toBe(0);
  await expect.poll(() => edits.length, { timeout: 10000 }).toBe(1);
  await expect.poll(async () => (await latest(request)).version, { timeout: 10000 }).toBe(before.version + 1);
  expect((await latest(request)).atom.layout.children[0].share).toBe(430);
  // A keyboard resize says nothing in #status (the separator's value is read as it changes).
  expect(await status(page)).toEqual([]);
  await page.waitForTimeout(1500);
  expect(edits.length, "still one").toBe(1);
  expect(errors).toEqual([]);
});

test("a resize still waiting when the page is left is sent on the way out", async ({ page, request }) => {
  const { errors } = await open(page);
  const sep = splitter(page);
  await sep.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(sep).toHaveAttribute("aria-valuenow", "390");
  // Left well before its second is up.
  await page.goto(base + "/", { waitUntil: "load" });
  await expect.poll(async () => (await latest(request)).atom.layout.children[0].share, { timeout: 10000 }).toBe(390);
  expect(errors).toEqual([]);
});

test("two windows: the second is refused, shown the latest, and told once", async ({ browser, request }) => {
  const context = await browser.newContext();
  const one = await context.newPage();
  const two = await context.newPage();
  const a = await open(one);
  const b = await open(two);
  const start = (await latest(request)).version;
  // The first window collapses Contacts: version start+1.
  await one.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await expect(one.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "true", { timeout: 30000 });
  // The second, still at the version it opened, closes Dashboard (the tab shown) from its menu.
  await two.locator("#pane-dashboard details[data-ui-pane-menu] > summary").click();
  const close = two.locator("#pane-dashboard details[data-ui-pane-menu] form", { has: two.locator('input[name="op"][value="close"]') });
  await close.locator("button").click();
  await expect.poll(() => status(two), { timeout: 30000 }).toEqual([CHANGED]);
  // It shows the latest: Contacts collapsed, as the first window saved it, and Dashboard still there.
  await expect(two.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "true");
  await expect(two.locator("#pane-dashboard")).toHaveCount(1);
  expect((await latest(request)).version, "one version written").toBe(start + 1);
  expect(a.edits.length + b.edits.length).toBe(2);
  // Its next change is made against the latest, and saved.
  await two.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await expect(two.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "false", { timeout: 30000 });
  expect((await latest(request)).version).toBe(start + 2);
  expect(a.errors.concat(b.errors)).toEqual([]);
  await context.close();
});

test("a save that fails puts the layout back and says Not saved", async ({ page, request }) => {
  const { errors } = await open(page);
  const before = await latest(request);
  await page.route(/%3Aedit$|:edit$/, (route) => route.fulfill({ status: 503, contentType: "text/plain", body: "the store is away" }));
  const sep = splitter(page);
  await sep.focus();
  await page.keyboard.press("ArrowRight");
  await expect(sep).toHaveAttribute("aria-valuenow", "410");
  await expect.poll(() => status(page), { timeout: 10000 }).toEqual(["The layout was not saved: the store is away."]);
  await expect(sep).toHaveAttribute("aria-valuenow", "400");
  await expect(page.locator('main p[data-ui-not-saved]')).toHaveText("Not saved");
  expect((await latest(request)).version, "nothing written").toBe(before.version);
  // The next save that succeeds takes "Not saved" away.
  await page.unroute(/%3Aedit$|:edit$/);
  await page.keyboard.press("ArrowRight");
  await expect.poll(async () => (await latest(request)).version, { timeout: 10000 }).toBe(before.version + 1);
  await expect(page.locator('main p[data-ui-not-saved]')).toHaveCount(0);
  expect(errors).toEqual([]);
});

test("Revert to version {m} from the toolbar, by keyboard: the layout back, focus kept", async ({ page, request }) => {
  const { errors, edits } = await open(page);
  // m is the version in force when the page was opened.
  const m = (await latest(request)).version;
  const name = `Revert to version ${m}`;
  const revertButton = page.getByRole("button", { name, exact: true });
  await expect(revertButton).toBeVisible();
  await expect(page.getByRole("button", { name: "Save as a new workspace", exact: true })).toBeVisible();
  await page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "true", { timeout: 30000 });
  // Still the version the page was opened at.
  await expect(revertButton).toHaveCount(1);
  await revertButton.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "false", { timeout: 30000 });
  const v = (await latest(request)).version;
  await expect.poll(() => status(page), { timeout: 10000 }).toEqual([`Reverted to version ${m}, saved as version ${v}.`]);
  await expect(page.getByRole("button", { name, exact: true })).toBeFocused();
  expect(edits).toEqual(["edit", "revert"]);
  expect(errors).toEqual([]);
});

test("someone else's workspace: the first change makes your own copy, said once; theirs is never written", async ({ page, request }) => {
  const { errors, edits } = await open(page, "/workspace/" + SHARED);
  const alice = await latest(request, SHARED);
  await page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await page.waitForURL(/name:alice-s-contacts-copy(-\d+)?$/, { timeout: 30000 });
  const copy = decodeURIComponent(new URL(page.url()).pathname).replace(/^\/workspace\//, "");
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "true", { timeout: 30000 });
  const sentence = /^This is Alice's workspace\. Your change is saved in your own copy, “Alice's contacts \(copy\)”\. Alice's is unchanged\.$/;
  await expect.poll(() => status(page), { timeout: 10000 }).toEqual([expect.stringMatching(sentence)]);
  await expect(page.locator("main p[data-ui-copied]")).toHaveText(sentence);
  // Alice's: the same version, unchanged.
  const after = await latest(request, SHARED);
  expect(after.version).toBe(alice.version);
  expect(after.atom).toEqual(alice.atom);
  // The copy: version 2, its first version the copy and its second the change.
  const mine = await latest(request, copy);
  expect(mine.version).toBe(2);
  expect(mine.atom.layout.children[0].collapsed).toBe(true);
  expect(edits).toEqual(["edit", "copy", "edit"]);
  await axe(page, "a shared workspace's copy");
  // The second change is the copy's own, and says only its sentence.
  await page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "false", { timeout: 30000 });
  await expect.poll(() => status(page), { timeout: 10000 }).toEqual(["Expanded Contacts."]);
  expect(edits).toEqual(["edit", "copy", "edit", "edit"]);
  expect((await latest(request, SHARED)).version).toBe(alice.version);
  expect(errors).toEqual([]);
});
