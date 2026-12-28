// The page navigation in a browser (ledger #5313), for each of the three forms the demo ships as
// ui-configs (`board`, `rail`, `place`), each over its own demo door opened in it with
// `--config-switch shipped --config {form}` (scripts/screenshots.sh starts them):
//
// 1. At 320, 768, 1024, 1152 (72em, where the rail's column begins) and 1280 CSS px wide, with text at 100% and at 200%, the navigation never
//    overflows; the lenses and support pages never scroll sideways (the support page's tables
//    scroll inside their own boxes, ledger #5396); the contact page does not but at 320 px and
//    200% text, where it scrolls no further than without the navigation (NAV_PLAIN, switching
//    off; ACCESSIBILITY.md).
// 2. Keyboard order matches reading order: Tab walks the navigation's controls in document order,
//    after the header's and before the page's.
// 3. axe (WCAG 2.2 AA tags) finds nothing, light and dark, at 320 and 1280.
// 4. With scripts off, every page in the navigation is reachable by following its links.
// 5. Every target in it is at least 24 by 24 CSS px, and nothing in it is a live region.
// 7. rail: sent closed, at 320 px its summary says the counts; at 1280 px every entry is
//    visible and reachable by Tab, scripts on and off.
// 8. rail, column shown: the page's background fills the window below a short page, and axe finds
//    nothing in the whole support page (a region that scrolls must be reachable by keyboard).
// 6. Screenshots at 320 and 1280, light and dark, to target/screenshots/navigation/ (uploaded with
//    the `screenshots` artifact; never compared).
import { test, expect } from "@playwright/test";
import { AxeBuilder } from "@axe-core/playwright";
import { mkdir } from "node:fs/promises";

const TAGS = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
const FORMS = { board: process.env.NAV_BOARD, rail: process.env.NAV_RAIL, place: process.env.NAV_PLACE };
for (const [form, base] of Object.entries(FORMS)) {
  if (!base) throw new Error(`set NAV_${form.toUpperCase()} to a demo door opened in ${form} (scripts/screenshots.sh does)`);
}
const PAGES = ["/page/gallery", "/page/contact", "/page/lenses", "/page/support"];
const ALL = [
  "/page/gallery", "/page/elements", "/page/lenses", "/page/contact", "/page/support",
  "/workspace/urn:iki:ui:workspace:person:urn:person:demo:name:contacts",
];
// The same demo with switching off: its hand-written header, no navigation.
const PLAIN = process.env.NAV_PLAIN;
if (!PLAIN) throw new Error("set NAV_PLAIN to a demo door with switching off (scripts/screenshots.sh does)");
const SHOTS = process.env.NAV_SHOTS || "../target/screenshots/navigation";

async function sideways(page) {
  return page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
}

for (const [form, base] of Object.entries(FORMS)) {
  test.describe(form, () => {
    test(`${form}: no sideways scroll at 320, 768, 1024, 1152, 1280 px, text 100% and 200%`, async ({ page, browser }) => {
      const plain = await browser.newContext();
      for (const width of [320, 768, 1024, 1152, 1280]) {
        await page.setViewportSize({ width, height: 900 });
        for (const path of PAGES) {
          for (const scale of ["100%", "200%"]) {
            await page.goto(base + path, { waitUntil: "networkidle" });
            await page.evaluate((s) => { document.documentElement.style.fontSize = s; }, scale);
            const nav = page.locator('nav[aria-label="Pages"]');
            await expect(nav).toHaveCount(1);
            const navBox = await nav.boundingBox();
            expect(navBox.x + navBox.width, `${form} ${path} ${width}px ${scale}: the navigation fits`).toBeLessThanOrEqual(width + 1);
            // The navigation itself never makes the page scroll sideways; a page whose own
            // content is wider is that page's, not the navigation's.
            const over = await nav.evaluate((n) => n.scrollWidth - n.clientWidth);
            expect(over, `${form} ${path} ${width}px ${scale}: nothing in the navigation overflows`).toBeLessThanOrEqual(1);
            // The page as a whole. Lenses and support: no sideways scroll at every width and
            // size (the support page's tables scroll inside their own boxes, ledger #5396).
            // Contact: none in every case but 320 px at 200% text, the contact form's own older
            // defect, where the page may scroll only as far as the same page does without the
            // navigation (the plain door, switching off, the hand-written header).
            // ACCESSIBILITY.md lists it. The gallery's own wide examples are the gallery's.
            if (path === "/page/gallery") continue;
            const by = await sideways(page);
            const where = `${form} ${path} ${width}px ${scale}`;
            const knownContact = path === "/page/contact" && width === 320 && scale === "200%";
            if (knownContact) {
              const plainPage = await plain.newPage();
              await plainPage.setViewportSize({ width, height: 900 });
              await plainPage.goto(PLAIN + path, { waitUntil: "networkidle" });
              await plainPage.evaluate((s) => { document.documentElement.style.fontSize = s; }, scale);
              const without = await sideways(plainPage);
              await plainPage.close();
              console.log(`page-sideways ${where}: ${by}px with the navigation, ${without}px without`);
              expect(by, `${where}: no wider than without the navigation (${without}px)`).toBeLessThanOrEqual(without + 1);
              if (without <= 1) expect(by, `${where}: no sideways scroll`).toBeLessThanOrEqual(1);
            } else {
              expect(by, `${where}: no sideways scroll`).toBeLessThanOrEqual(1);
            }
          }
        }
      }
      await plain.close();
    });

    test(`${form}: keyboard order matches reading order`, async ({ page }) => {
      await page.setViewportSize({ width: 1280, height: 900 });
      await page.goto(base + "/page/contact", { waitUntil: "networkidle" });
      const expected = await page.evaluate(() => {
        const sel = 'a[href], button, input, select, summary';
        const all = [...document.querySelectorAll(sel)].filter((e) => e.getClientRects().length > 0);
        const nav = document.querySelector('nav[aria-label="Pages"]');
        return all.filter((e) => nav.contains(e)).map((e) => e.outerHTML.slice(0, 80));
      });
      const seen = [];
      let left = false;
      for (let i = 0; i < 60 && !left; i += 1) {
        await page.keyboard.press("Tab");
        const here = await page.evaluate(() => {
          const a = document.activeElement;
          const nav = document.querySelector('nav[aria-label="Pages"]');
          return { inNav: nav.contains(a), inMain: !!a.closest("main"), html: a.outerHTML.slice(0, 80) };
        });
        if (here.inNav) seen.push(here.html);
        if (here.inMain) left = true;
        if (here.inMain) expect(seen.length, `${form}: the navigation comes before the page`).toBeGreaterThan(0);
      }
      expect(seen).toEqual(expected);
    });

    test(`${form}: axe finds nothing, light and dark, at 320 and 1280`, async ({ page }) => {
      for (const width of [320, 1280]) {
        await page.setViewportSize({ width, height: 900 });
        for (const path of ["/page/gallery", "/page/contact"]) {
          await page.goto(base + path, { waitUntil: "networkidle" });
          for (const colorScheme of ["light", "dark"]) {
            await page.emulateMedia({ colorScheme });
            const result = await new AxeBuilder({ page }).withTags(TAGS).include('nav[aria-label="Pages"]').analyze();
            expect(result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(" ")}`), `${form} ${path} ${width} ${colorScheme}`).toEqual([]);
          }
        }
      }
    });

    test(`${form}: targets are 24 by 24 px and nothing is announced by itself`, async ({ page }) => {
      for (const width of [320, 1280]) {
        await page.setViewportSize({ width, height: 900 });
        await page.goto(base + "/page/contact", { waitUntil: "networkidle" });
        const small = await page.evaluate(() => {
          const nav = document.querySelector('nav[aria-label="Pages"]');
          return [...nav.querySelectorAll("a, button, input, summary")]
            .filter((e) => e.getClientRects().length)
            .map((e) => [e.outerHTML.slice(0, 60), e.getBoundingClientRect()])
            .filter(([, r]) => r.width < 24 || r.height < 24)
            .map(([h, r]) => `${h} ${r.width}x${r.height}`);
        });
        expect(small, `${form} ${width}px`).toEqual([]);
        expect(await page.locator('nav[aria-label="Pages"] [aria-live], nav[aria-label="Pages"] [role=status]').count()).toBe(0);
      }
    });

    test(`${form}: screenshots at 320 and 1280, light and dark`, async ({ page }) => {
      await mkdir(SHOTS, { recursive: true });
      for (const width of [320, 1280]) {
        await page.setViewportSize({ width, height: 900 });
        await page.goto(base + "/page/lenses", { waitUntil: "networkidle" });
        for (const colorScheme of ["light", "dark"]) {
          await page.emulateMedia({ colorScheme });
          await page.screenshot({ path: `${SHOTS}/${form}-${width}-${colorScheme}.png` });
        }
      }
    });
  });

  if (form === "rail") {
    // The rail is sent closed: at 320 px it is one "Pages" disclosure whose summary says the
    // counts, so the page's heading is near the top of a phone's screen.
    test("rail: closed at 320 px, its summary saying the counts", async ({ page }) => {
      await page.setViewportSize({ width: 320, height: 700 });
      await page.goto(base + "/page/contact", { waitUntil: "networkidle" });
      const details = page.locator('nav[aria-label="Pages"] details.ui-nav-pages');
      await expect(details).toHaveCount(1);
      expect(await details.evaluate((d) => d.open)).toBe(false);
      const summary = details.locator("summary");
      await expect(summary).toBeVisible();
      await expect(summary).toContainText("Pages");
      await expect(summary).toContainText("lenses to try");
      await expect(page.locator('nav[aria-label="Pages"] a[href="/page/support"]')).toBeHidden();
      const top = await page.locator("main h1").first().evaluate((h) => h.getBoundingClientRect().top);
      expect(top, "the contact page's heading is near the top").toBeLessThan(350);
    });

    // At 1280 px every entry is shown and reachable by Tab, closed or not, scripts on and off.
    for (const javaScriptEnabled of [true, false]) {
      test(`rail: at 1280 px every entry is visible and reachable by Tab, scripts ${javaScriptEnabled ? "on" : "off"}`, async ({ browser }) => {
        const context = await browser.newContext({ javaScriptEnabled, viewport: { width: 1280, height: 900 } });
        const page = await context.newPage();
        await page.goto(base + "/page/contact", { waitUntil: "load" });
        expect(await page.locator("details.ui-nav-pages").evaluate((d) => d.open)).toBe(false);
        await expect(page.locator("details.ui-nav-pages > summary")).toBeHidden();
        const links = page.locator('nav[aria-label="Pages"] a[href]');
        const hrefs = await links.evaluateAll((as) => as.map((a) => a.getAttribute("href")));
        expect(hrefs.length).toBeGreaterThanOrEqual(6);
        for (let i = 0; i < hrefs.length; i += 1) await expect(links.nth(i)).toBeVisible();
        const reached = new Set();
        for (let i = 0; i < 80; i += 1) {
          await page.keyboard.press("Tab");
          const href = await page.evaluate(() => {
            const a = document.activeElement;
            return a && a.closest('nav[aria-label="Pages"]') ? a.getAttribute("href") : null;
          });
          if (href) reached.add(href);
        }
        for (const h of hrefs) expect([...reached], `Tab reaches ${h}`).toContain(h);
        await context.close();
      });
    }

    // The support page's tables (ledger #5396): each is in its own box, a region named by the
    // table's caption; Tab reaches each box, its focus is visible, and the arrow keys scroll it
    // where the table is wider than the box (320 px), while the page itself does not scroll.
    test("rail: each support table's box is named, reached by Tab, shows focus and scrolls with the arrow keys", async ({ page }) => {
      await page.setViewportSize({ width: 320, height: 900 });
      await page.goto(base + "/page/support", { waitUntil: "networkidle" });
      const boxes = page.locator("main .ui-table-scroll");
      const count = await boxes.count();
      expect(count, "one box per table").toBe(await page.locator("main table").count());
      expect(count).toBeGreaterThan(0);
      let scrolled = 0;
      for (let i = 0; i < count; i += 1) {
        const box = boxes.nth(i);
        const caption = (await box.locator("caption").innerText()).trim();
        await expect(box).toHaveAttribute("role", "region");
        await expect(box).toHaveAttribute("tabindex", "0");
        await expect(page.getByRole("region", { name: caption, exact: true })).toHaveCount(1);
        let reached = false;
        for (let t = 0; t < 200 && !reached; t += 1) {
          await page.keyboard.press("Tab");
          reached = await box.evaluate((b) => document.activeElement === b);
        }
        expect(reached, `Tab reaches the box "${caption}"`).toBe(true);
        const outline = await box.evaluate((b) => getComputedStyle(b).outlineStyle);
        expect(outline, `"${caption}": focus is visible`).not.toBe("none");
        const [scrollWidth, clientWidth] = await box.evaluate((b) => [b.scrollWidth, b.clientWidth]);
        if (scrollWidth <= clientWidth + 1) continue;
        scrolled += 1;
        await page.keyboard.press("ArrowRight");
        await page.keyboard.press("ArrowRight");
        await expect.poll(() => box.evaluate((b) => b.scrollLeft), `"${caption}": the arrow keys scroll it`).toBeGreaterThan(0);
      }
      expect(scrolled, "at 320 px at least the kinds table is wider than its box").toBeGreaterThan(0);
      expect(await sideways(page), "the page itself does not scroll sideways").toBeLessThanOrEqual(1);
    });

    // With the column shown, the root is a query container. The page's own background must still
    // fill the window below a short page, and a region that scrolls must take keyboard focus (at
    // 320 px the support page's table boxes scroll, ledger #5396).
    test("rail: with the column shown, the background fills the window and axe finds nothing in the support page", async ({ page }) => {
      for (const colorScheme of ["light", "dark"]) {
        await page.emulateMedia({ colorScheme });
        await page.setViewportSize({ width: 1280, height: 900 });
        await page.goto(base + "/page/lenses", { waitUntil: "networkidle" });
        const [root, body] = await page.evaluate(() =>
          [document.documentElement, document.body].map((e) => getComputedStyle(e).backgroundColor));
        expect(root, `${colorScheme}: the window's background is the page's`).toBe(body);
        for (const width of [320, 1152, 1280]) {
          await page.setViewportSize({ width, height: 900 });
          await page.goto(base + "/page/support", { waitUntil: "networkidle" });
          const result = await new AxeBuilder({ page }).withTags(TAGS).analyze();
          expect(result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(" ")}`), `support ${width} ${colorScheme}`).toEqual([]);
        }
      }
    });
  }

  test(`${form}: with scripts off, every page is reachable`, async ({ browser }) => {
    const context = await browser.newContext({ javaScriptEnabled: false });
    const page = await context.newPage();
    const seen = new Set();
    const open = ["/page/gallery"];
    while (open.length) {
      const path = open.shift();
      if (seen.has(path)) continue;
      seen.add(path);
      await page.goto(base + path);
      const hrefs = await page.locator('nav[aria-label="Pages"] a[href]').evaluateAll((as) => as.map((a) => a.getAttribute("href")));
      for (const h of hrefs) if (!seen.has(h)) open.push(h);
    }
    for (const path of ALL) expect([...seen], `${form}: ${path}`).toContain(path);
    await context.close();
  });
}
