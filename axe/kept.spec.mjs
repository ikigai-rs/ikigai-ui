// A form's 412, kept (ledger #5655; shell.js rule 2b, src/conflict.rs), in Chromium. Place it at
// axe/kept.spec.mjs: `AXE_SITE=<site-dir> npx playwright test -c <config> kept.spec.mjs`, over the
// site `cargo run --example axe_site -- <site-dir>` writes. /kept.html holds a form that
// `conflict::kept` built and the html face drew; the POST to its action is answered here, with the
// same page's form carrying what was typed and a newer version, so no Rust host is needed.
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";
import { serve } from "./serve.mjs";

const dir = process.env.AXE_SITE;
if (!dir) throw new Error("set AXE_SITE to the directory examples/axe_site.rs wrote");
const KEPT = "This was changed by someone else after you opened it. Your values are kept. What is stored now is shown under each field that differs. Use mine saves your values over it; Start again shows what is stored now.";
const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
let site;
test.beforeAll(async () => { site = await serve(dir); });
test.afterAll(async () => { await site.close(); });

const escape = (t) => t.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
const name = (page) => page.getByLabel("Name", { exact: true });
const useMine = (page) => page.getByRole("button", { name: "Use mine" });
const said = (page) => page.locator("#status p");

// Opens /kept.html. Each POST is recorded and answered by `answer(kept, n)`: a 412's body, or null
// for a save. `kept` is the form holding the name that was sent and the version `"v{n + 2}"`.
async function open(page, answer) {
  const posts = [];
  const html = await (await fetch(site.base + "/kept.html")).text();
  const form = /<form id="ui-n"[\s\S]*?<\/form>/.exec(html)[0];
  await page.route("**/settings", async (route) => {
    const sent = Object.fromEntries(new URLSearchParams(route.request().postData() || ""));
    posts.push(sent);
    const kept = form.replace('value="Mine"', `value="${escape(sent.name)}"`).replace("&quot;v2&quot;", `&quot;v${posts.length + 2}&quot;`);
    const body = answer(kept, posts.length, html);
    await route.fulfill(body === null
      ? { status: 200, contentType: "text/html", body: '<p id="saved">Saved.</p>' }
      : { status: 412, contentType: "text/html", body });
  });
  await page.goto(site.base + "/kept.html", { waitUntil: "load" });
  await page.evaluate(() => {
    const p = document.createElement("p");
    p.id = "beside";
    p.textContent = "beside";
    document.getElementById("main").append(p);
  });
  return posts;
}
async function send(page, typed) {
  await name(page).fill(typed);
  await name(page).press("Enter");
}

test("a kept 412 keeps what was typed, says it once and focuses the first field", async ({ page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await open(page, (kept) => kept);
  const before = await page.locator("#ui-n").elementHandle();
  await send(page, "Typed");
  await expect.poll(() => before.evaluate((f) => document.contains(f))).toBe(false);
  await expect(page.locator("form.ui-form")).toHaveCount(1);
  await expect(name(page)).toHaveValue("Typed");
  await expect(name(page)).toBeFocused();
  await expect(name(page)).toHaveAccessibleDescription(/^Stored now: Theirs\./);
  await expect(said(page)).toHaveCount(1);
  await expect(said(page)).toHaveText(KEPT);
  await expect(said(page)).not.toHaveAttribute("role", "alert");
  expect(errors).toEqual([]);
});

test("Tab reaches Use mine, and Enter posts with the version stored now; a second 412 keeps again", async ({ page }) => {
  const posts = await open(page, (kept, n) => (n < 3 ? kept : null));
  await send(page, "First");
  await expect(page.locator('[name="if-match"]')).toHaveValue('"v3"');
  await name(page).fill("Second");
  for (let i = 0; i < 10 && !(await useMine(page).evaluate((b) => b === document.activeElement)); i += 1) await page.keyboard.press("Tab");
  await expect(useMine(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator('[name="if-match"]')).toHaveValue('"v4"');
  await expect(name(page)).toHaveValue("Second");
  await expect(name(page)).toBeFocused();
  await expect(said(page)).toHaveCount(1);
  await useMine(page).press("Enter");
  await expect(page.locator("#saved")).toBeVisible();
  expect(posts.map((p) => [p.name, p["if-match"]])).toEqual([["First", '"v2"'], ["Second", '"v3"'], ["Second", '"v4"']]);
});

test("a whole page answer swaps only the form", async ({ page }) => {
  await open(page, (kept, n, html) => html.replace(/<form id="ui-n"[\s\S]*?<\/form>/, () => kept));
  await send(page, "Typed");
  await expect(said(page)).toHaveText(KEPT);
  await expect(name(page)).toHaveValue("Typed");
  for (const one of ["main", "header", "h1"]) await expect(page.locator(one)).toHaveCount(1);
});

for (const [what, answer] of [
  ["text", () => "Someone changed it. <b>x</b>"],
  ["a form of another id", (kept) => kept.replace('id="ui-n"', 'id="other"')],
  ["a form that is not a ui form", (kept) => kept.replace(" data-ui-form", "")],
]) {
  test(`a 412 with ${what} is a refusal, as text`, async ({ page }) => {
    await open(page, answer);
    const before = await page.locator("#ui-n").elementHandle();
    await send(page, "Typed");
    await expect(said(page)).toHaveCount(1);
    await expect(page.locator("#ui-n + .ui-note")).toBeVisible();
    expect(await before.evaluate((f) => document.contains(f))).toBe(true);
    await expect(name(page)).toHaveValue("Typed");
  });
}

// What is outside the one form changes nothing. On a775e1d the last three of these FAIL (report
// r5655, finding 2); they pass once rule 2b hands htmx the one form instead of the whole answer.
for (const [what, answer] of [
  ["markup", (kept) => `<p id="injected">x</p>${kept}<p id="injected">y</p>`],
  ["a script", (kept) => `<script src="/injected.js"></script>${kept.replace("</form>", "<script>window.injected = 1</script></form>")}`],
  ["an out-of-band swap", (kept) => `${kept}<p id="beside" hx-swap-oob="true">changed</p>`],
  ["a title", (kept) => `<title>changed</title>${kept}`],
  ["a second form of the same id", (kept) => kept + kept],
]) {
  test(`${what} beside the kept form changes nothing`, async ({ page }) => {
    await open(page, answer);
    const title = await page.title();
    await send(page, "Typed");
    await expect(said(page)).toHaveText(KEPT);
    await expect(page.locator("#injected")).toHaveCount(0);
    await expect(page.locator("form.ui-form script")).toHaveCount(0);
    expect(await page.evaluate(() => window.injected)).toBeUndefined();
    await expect(page.locator("#beside")).toHaveText("beside");
    await expect(page).toHaveTitle(title);
    await expect(page.locator("form.ui-form")).toHaveCount(1);
  });
}

test("axe passes after the swap, light, dark and more contrast", async ({ page }) => {
  await open(page, (kept) => kept);
  await send(page, "Typed");
  await expect(said(page)).toHaveText(KEPT);
  for (const media of [{ colorScheme: "light" }, { colorScheme: "dark" }, { colorScheme: "light", contrast: "more" }]) {
    await page.emulateMedia(media);
    const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
    expect(result.violations.map((v) => v.id)).toEqual([]);
  }
});
