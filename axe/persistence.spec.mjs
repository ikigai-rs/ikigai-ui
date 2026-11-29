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
// 5. "Revert to version {m}" from the toolbar, by keyboard: before any change it goes back one
//    version (as with no script); once a change is saved, m is the version the page opened at.
//    One revert, the layout back, focus kept on the button, which still says version m.
// 6. Someone else's (Alice's) workspace: its page says so before anything is changed
//    ([data-ui-shared]); the first change makes the viewer's own copy FIRST (nothing is ever
//    sent to Alice's edit Sink), the address becomes the copy's, #status and a note under the
//    heading say whose it was once, and Alice's atom is never written; a second change says
//    only its own sentence. Axe there in light, dark and more contrast.
// 7. A viewer who cannot write (the session answers writeSeconds 0): the splitter is
//    aria-disabled and moves neither by key nor by drag, a pane's heading drags nothing, the
//    Collapse toggle and the "Pane" menu do nothing, one note under the heading says why, and
//    no edit is POSTed. Maximize and the tabs still work. Axe there too.
// 8. Alice's workspace, a second resize queued while the copy the first one makes is still in
//    flight: both edits go to the COPY's edit Sink (the Layout form read when each edit's turn
//    comes, never the one captured when it was queued), Alice's is never posted to.
// 9. Alice's workspace on a page that offers no copy: a change is refused, said once, and
//    nothing is POSTed (the owner's edit Sink is never called).
// 10. A page composed with the write-off note (a viewer who may write neither the workspace
//    nor a copy of it): its structural controls are disabled from the start, pointing at that
//    note, and nothing is POSTed.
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
const SHARED_NOTE = "This workspace is shared with you, not yours to change. Your first change makes your own copy and is saved there; this one stays as it is.";
const NO_COPY = "this workspace is not yours, and this page offers no copy of it to save the change in";
const WRITE_OFF_NOTE = "This session cannot change this workspace or save a copy of it: it does not hold the write. Sign in with write access to make changes; you can still read.";
const WRITE_NEVER = "This session cannot write: its sign-in only reads. Sign in with write access to make changes.";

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
  // m is the version in force when the page was opened; before a change, Revert goes back one.
  const m = (await latest(request)).version;
  await expect(page.getByRole("button", { name: `Revert to version ${m - 1}`, exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Save as a new workspace", exact: true })).toBeVisible();
  await page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "true", { timeout: 30000 });
  // Once a change is saved: the version the page was opened at.
  const name = `Revert to version ${m}`;
  const revertButton = page.getByRole("button", { name, exact: true });
  await expect(revertButton).toHaveCount(1);
  await expect(page.locator('form input[name="to-version"]')).toHaveValue(String(m));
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
  // Said before anything is changed, and no Revert of Alice's history.
  await expect(page.locator("main p[data-ui-shared]")).toHaveText(SHARED_NOTE);
  await expect(page.locator('form input[name="to-version"]')).toHaveCount(0);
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
  // The copy FIRST: nothing was sent to Alice's edit Sink.
  expect(edits).toEqual(["copy", "edit"]);
  await expect(page.locator("main p[data-ui-shared]")).toHaveCount(0);
  await axe(page, "a shared workspace's copy");
  // The second change is the copy's own, and says only its sentence.
  await page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "false", { timeout: 30000 });
  await expect.poll(() => status(page), { timeout: 10000 }).toEqual(["Expanded Contacts."]);
  expect(edits).toEqual(["copy", "edit", "edit"]);
  expect((await latest(request, SHARED)).version).toBe(alice.version);
  expect(errors).toEqual([]);
});

test("someone else's workspace: a resize queued while the copy is in flight goes to the copy, never to theirs", async ({ page, request }) => {
  const posted = [];
  page.on("request", (r) => {
    if (r.method() === "POST") posted.push(decodeURIComponent(r.url()));
  });
  // The copy held until the second resize is queued behind it.
  let release;
  const held = new Promise((resolve) => (release = resolve));
  let copying = false;
  await page.route((url) => decodeURIComponent(url.pathname).endsWith(SHARED + ":copy"), async (route) => {
    copying = true;
    await held;
    await route.continue();
  });
  const { errors, edits } = await open(page, "/workspace/" + SHARED);
  const alice = await latest(request, SHARED);
  const sep = splitter(page);
  await expect(sep).toHaveAttribute("aria-valuenow", "400");
  await sep.focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => copying, { timeout: 10000 }).toBe(true);
  // The second resize, on the page as it was, queued (a second after its key) behind the copy.
  await page.keyboard.press("ArrowRight");
  await expect(sep).toHaveAttribute("aria-valuenow", "420");
  await page.waitForTimeout(1500);
  expect(edits).toEqual(["copy"]);
  release();
  await page.waitForURL(/name:alice-s-contacts-copy(-\d+)?$/, { timeout: 30000 });
  const copy = decodeURIComponent(new URL(page.url()).pathname).replace(/^\/workspace\//, "");
  await expect.poll(() => edits, { timeout: 30000 }).toEqual(["copy", "edit", "edit"]);
  // Each edit to the copy's edit Sink; nothing to Alice's.
  const sent = posted.filter((u) => /:edit$/.test(u));
  expect(sent.length).toBe(2);
  for (const u of sent) expect(u.endsWith(copy + ":edit"), u).toBe(true);
  expect(posted.some((u) => u.endsWith(SHARED + ":edit"))).toBe(false);
  // The copy: version 1 the copy, 2 the first resize, 3 the second; shown as saved.
  await expect.poll(async () => (await latest(request, copy)).version, { timeout: 10000 }).toBe(3);
  expect((await latest(request, copy)).atom.layout.children[0].share).toBe(420);
  await expect(splitter(page)).toHaveAttribute("aria-valuenow", "420");
  await expect(page.locator("main p[data-ui-not-saved]")).toHaveCount(0);
  const after = await latest(request, SHARED);
  expect(after.version).toBe(alice.version);
  expect(after.atom).toEqual(alice.atom);
  expect(errors).toEqual([]);
});

test("someone else's workspace with no copy offered: a change is refused, said once, never posted", async ({ page, request }) => {
  await page.route((url) => decodeURIComponent(url.pathname) === "/workspace/" + SHARED, async (route) => {
    const response = await route.fetch();
    // The page as a host that offers no copy Sink would compose it: no "Save as" form.
    const body = (await response.text()).replace(/<form[^>]*action="[^"]*%3Acopy"[\s\S]*?<\/form>/, "");
    await route.fulfill({ response, body });
  });
  const { errors, edits } = await open(page, "/workspace/" + SHARED);
  const alice = await latest(request, SHARED);
  await expect(page.locator("main p[data-ui-shared]")).toHaveText(SHARED_NOTE);
  await expect(page.locator('main form input[name="label"]')).toHaveCount(0);
  await page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]").click();
  await expect.poll(() => status(page), { timeout: 10000 }).toEqual([`The layout was not changed: ${NO_COPY}.`]);
  await expect(page.locator("main p[data-ui-not-saved]")).toHaveText("Not saved");
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "false");
  // A resize: put back, said, not sent.
  const sep = splitter(page);
  await sep.focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => status(page), { timeout: 10000 }).toEqual([`The layout was not saved: ${NO_COPY}.`]);
  await expect(sep).toHaveAttribute("aria-valuenow", "400");
  await page.waitForTimeout(500);
  expect(edits, "nothing posted").toEqual([]);
  expect(page.url()).toContain(encodeURIComponent(SHARED).replace(/%3A/gi, ":"));
  expect((await latest(request, SHARED)).version).toBe(alice.version);
  expect(errors).toEqual([]);
});

test("a page composed with the write-off note: the controls disabled from the start, nothing sent", async ({ page, request }) => {
  await page.route((url) => url.pathname === PATH, async (route) => {
    const response = await route.fetch();
    // As the workspace screen composes it for a viewer with neither the write nor the copy.
    const body = (await response.text()).replace(
      /(<section class="ui-group"[^>]*><h1>[^<]*<\/h1>)/,
      `$1<p class="ui-note" data-ui-write-note id="ui-write-note-0">${WRITE_OFF_NOTE}</p>`,
    );
    await route.fulfill({ response, body });
  });
  const before = await latest(request);
  const { errors, edits } = await open(page);
  const sep = splitter(page);
  await expect(sep).toHaveAttribute("aria-disabled", "true", { timeout: 10000 });
  const note = page.locator("main p[data-ui-write-note]");
  await expect(note).toHaveCount(1);
  await expect(note).toHaveText(WRITE_OFF_NOTE);
  expect((await sep.getAttribute("aria-describedby")) || "").toContain("ui-write-note-0");
  await sep.focus();
  await page.keyboard.press("ArrowRight");
  await expect(sep).toHaveAttribute("aria-valuenow", "400");
  const toggle = page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]");
  await expect(toggle).toHaveAttribute("aria-disabled", "true");
  await toggle.focus();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(1500);
  expect(edits, "no edit sent").toEqual([]);
  expect((await latest(request)).version, "nothing written").toBe(before.version);
  await axe(page, "a workspace composed with the write-off note");
  expect(errors).toEqual([]);
});

test("a viewer who cannot write: the drag and the splitter are disabled, and nothing is sent", async ({ page, request }) => {
  await page.route((url) => url.pathname === PATH, async (route) => {
    const response = await route.fetch();
    const body = (await response.text()).replace("</head>", '<meta name="ikigai-ui-session" content="/_session">\n</head>');
    await route.fulfill({ response, body });
  });
  await page.route("**/_session", (route) =>
    route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify({ writeSeconds: 0, restore: [] }) }),
  );
  const before = await latest(request);
  const { errors, edits } = await open(page);
  const sep = splitter(page);
  await expect(sep).toHaveAttribute("aria-disabled", "true", { timeout: 10000 });
  // One note, under the heading, that the disabled controls point at.
  const note = page.locator("main p[data-ui-write-note]");
  await expect(note).toHaveText(WRITE_NEVER);
  await expect(note).toHaveCount(1);
  const noteId = await note.getAttribute("id");
  expect((await sep.getAttribute("aria-describedby")) || "").toContain(noteId);
  const now = await sep.getAttribute("aria-valuenow");
  // The keys do nothing.
  await sep.focus();
  await expect(sep).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("End");
  await expect(sep).toHaveAttribute("aria-valuenow", now);
  // Nor does a drag of the splitter.
  const box = await sep.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 120, box.y + box.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect(sep).toHaveAttribute("aria-valuenow", now);
  // Nor a pane's heading dragged onto another pane.
  const from = await page.locator("#pane-list > h2").boundingBox();
  const to = await page.locator("main section.ui-pane:not(#pane-list)").first().boundingBox();
  await page.mouse.move(from.x + 10, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width - 10, to.y + to.height / 2, { steps: 8 });
  await expect(page.locator(".ui-drop:not([hidden])")).toHaveCount(0);
  await page.mouse.up();
  // The Collapse toggle and the "Pane" menu are disabled (still focusable), and do nothing when
  // activated. By keyboard: Playwright's click() waits for an aria-disabled control to enable.
  const toggle = page.locator("#pane-list > form.ui-pane-toggle > button[aria-expanded]");
  await expect(toggle).toHaveAttribute("aria-disabled", "true");
  await toggle.focus();
  await expect(toggle).toBeFocused();
  await page.keyboard.press("Enter");
  const menu = page.locator("#pane-list details[data-ui-pane-menu]");
  const summary = menu.locator("summary");
  await expect(summary).toHaveAttribute("aria-disabled", "true");
  await summary.focus();
  await page.keyboard.press("Enter");
  await expect(menu).not.toHaveAttribute("open", "");
  // Maximize is a view, not a write: still offered.
  await expect(page.locator("#pane-list > form.ui-pane-toggle > button[aria-pressed]")).not.toHaveAttribute("aria-disabled", "true");
  await page.waitForTimeout(1500);
  expect(edits, "no edit sent").toEqual([]);
  expect((await latest(request)).version, "nothing written").toBe(before.version);
  await expect(page.locator("#pane-list")).toHaveAttribute("data-ui-collapsed", "false");
  await axe(page, "a workspace whose viewer cannot write");
  expect(errors).toEqual([]);
});
