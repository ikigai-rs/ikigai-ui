// The shell script's behavior in a real browser (UI conventions D12, D13, D14):
// `node axe/shell-smoke.mjs <site-dir>`, over the demo site `cargo run --example axe_site`
// writes. Each check prints ok or FAIL; the exit status is 1 on any failure. It ends by running
// axe/aria.spec.mjs, the accessibility-tree snapshots, over the same site.
//
// Controls the demo pages do not carry are added with page.evaluate and handed to htmx with
// htmx.process: the test driver is not the page, so the door CSP does not apply to it.
import { chromium } from "playwright";
import { AxeBuilder } from "@axe-core/playwright";
import { spawnSync } from "node:child_process";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { serve, CSP } from "./serve.mjs";

const dir = process.argv[2];
if (!dir) {
  console.error("usage: node axe/shell-smoke.mjs <site-dir>");
  process.exit(2);
}
const site = await serve(dir);
const browser = await chromium.launch();
let failures = 0;

async function check(name, run, on = browser) {
  const context = await on.newContext();
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  try {
    const why = await run(page);
    if (errors.length) throw new Error(`page error: ${errors.join("; ")}`);
    if (why) throw new Error(why);
    console.log(`ok   ${name}`);
  } catch (e) {
    failures += 1;
    console.log(`FAIL ${name}: ${e.message}`);
  }
  await context.close();
}

async function add(page, html, parent = "#main") {
  await page.evaluate(
    ([html, parent]) => {
      const host = document.querySelector(parent);
      host.insertAdjacentHTML("beforeend", html);
      window.htmx.process(host);
    },
    [html, parent],
  );
}

const home = site.base + "/home-auto.html";

// One status region (D13): a note in #main is plain text with no role, the control it belongs
// to points at it with aria-describedby, and #status says the same sentence, naming the control.
const linked = (page, control) =>
  page.evaluate((control) => {
    const c = document.querySelector(control);
    const ids = (c.getAttribute("aria-describedby") || "").split(/\s+/).filter(Boolean);
    const notes = ids.map((id) => document.getElementById(id)).filter((n) => n && n.matches("p.ui-note"));
    return { ids, notes: notes.map((n) => n.id) };
  }, control);
async function oneRegion(page, note, control, said) {
  const role = await page.locator(note).getAttribute("role");
  if (role !== null) return `the note has role=${role}`;
  if ((await page.locator('#main [role="status"], #main [role="alert"], #main [aria-live]').count()) !== 0)
    return "a live region inside #main";
  const id = await page.locator(note).getAttribute("id");
  if (!id) return "the note has no id";
  const link = await linked(page, control);
  if (JSON.stringify(link.ids) !== JSON.stringify([id])) return `${control} aria-describedby is ${JSON.stringify(link.ids)}, not [${id}]`;
  const mirror = await page.textContent("#status");
  if (mirror !== said) return `#status says ${JSON.stringify(mirror)}, not ${JSON.stringify(said)}`;
  if ((await page.locator('#status [role="alert"]').count()) !== 0) return "the #status mirror is an alert";
  return null;
}

// The button itself: its name is also in the #status mirror, so text= would find two.
const details = 'button[hx-get="/demo/fragment/missing"]';
await check("a refusal is shown as text after the control that asked", async (page) => {
  await page.goto(home);
  await page.click(details);
  const note = page.locator("button + p.ui-note");
  await note.waitFor();
  const text = await note.textContent();
  if (text !== "not found") return `the note says ${JSON.stringify(text)}`;
  if (await page.locator(details).isDisabled()) return "a 404 disabled the control";
  const first = await oneRegion(page, "button + p.ui-note", details, "Load details: not found");
  if (first) return first;
  const oldId = await note.getAttribute("id");
  await page.click(details);
  await page.waitForTimeout(200);
  if ((await page.locator("p.ui-note").count()) !== 1) return "a second refusal stacked a note";
  // The replaced note's link went with it; the control points at the new one only.
  const again = await oneRegion(page, "button + p.ui-note", details, "Load details: not found");
  if (again) return `after a second refusal: ${again}`;
  const newId = await note.getAttribute("id");
  if (newId !== oldId && (await page.locator(`[aria-describedby~="${oldId}"]`).count()) !== 0)
    return "a link to the replaced note is left";
});

// A 403 marks its control aria-disabled and nothing more (ledger #3547): `disabled` would take
// a button out of the tab order, so a keyboard or screen-reader user could no longer reach it or
// hear why it is unavailable. It stays focusable, announces as unavailable, its description is
// the refusal, and the shell blocks its activation: a click, Enter, Space or a form submit it
// would make sends nothing.
await check("a 403 leaves its control focusable, aria-disabled, and inert; markup in a refusal is text", async (page) => {
  await page.goto(home);
  await add(
    page,
    '<form id="deny-form" action="/_status/200" method="get"><button id="before" type="button">Before</button>' +
      '<button id="deny" hx-get="/_status/403" hx-target="#detail">Deny <b>it</b></button></form>',
  );
  await page.click("#deny");
  await page.locator("#deny + p.ui-note").waitFor();
  // The DOM property, not isDisabled(): Playwright counts aria-disabled as disabled too.
  if (await page.evaluate(() => document.getElementById("deny").disabled))
    return "the button is disabled, so out of the tab order";
  if ((await page.getAttribute("#deny", "aria-disabled")) !== "true") return "no aria-disabled";
  const note = await page.textContent("#deny + p.ui-note");
  if (!note.includes("urn:cap:example:403")) return `the note says ${JSON.stringify(note)}`;
  const region = await oneRegion(page, "#deny + p.ui-note", "#deny", "Deny it: refused: needs urn:cap:example:403");
  if (region) return region;
  // Its accessible description is the refusal.
  const described = await page.evaluate(() =>
    (document.getElementById("deny").getAttribute("aria-describedby") || "")
      .split(/\s+/)
      .filter(Boolean)
      .map((id) => document.getElementById(id).textContent)
      .join(" "),
  );
  if (described !== note) return `its description is ${JSON.stringify(described)}, not the refusal`;
  // Tab reaches it.
  await page.focus("#before");
  await page.keyboard.press("Tab");
  if ((await page.evaluate(() => document.activeElement && document.activeElement.id)) !== "deny")
    return "Tab does not reach the refused button";
  // Activating it does nothing and sends nothing.
  const sent = [];
  page.on("request", (r) => sent.push(r.url()));
  const at = page.url();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  // force: Playwright waits for an aria-disabled control to be enabled before it clicks.
  await page.click("#deny", { force: true });
  await page.evaluate(() => document.getElementById("deny-form").requestSubmit(document.getElementById("deny")));
  await page.waitForTimeout(300);
  if (sent.length) return `activating the refused button sent ${JSON.stringify(sent)}`;
  if (page.url() !== at) return `activating the refused button navigated to ${page.url()}`;
  if ((await page.locator("p.ui-note").count()) !== 1) return "activating the refused button changed its note";
  if ((await page.evaluate(() => document.activeElement && document.activeElement.id)) !== "deny")
    return "activating the refused button moved focus";
  return null;
});

// htmx's eval and script evaluation are off in a SERVED page (ledger #3525): the shell's
// htmx-config meta is what htmx read, not only what the HTML says. A swapped-in <script src> is
// same-origin, so the CSP alone would let htmx run it: only allowScriptTags:false stops it. An
// hx-vals js: expression fires htmx's evalDisallowedError only under allowEval:false (the CSP
// would refuse the eval too, but silently, as a different error).
await check("htmx eval and script tags are off in a served page", async (page) => {
  await page.route("**/_probe/**", (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/_probe/ran.js")
      return route.fulfill({ status: 200, contentType: "text/javascript", headers: { "content-security-policy": CSP }, body: "window.__ran = true;" });
    if (path === "/_probe/fragment")
      return route.fulfill({ status: 200, contentType: "text/html; charset=utf-8", headers: { "content-security-policy": CSP }, body: '<p id="landed">landed</p><script src="/_probe/ran.js"></script>' });
    return route.fulfill({ status: 200, contentType: "text/html; charset=utf-8", headers: { "content-security-policy": CSP }, body: '<p id="sent">sent</p>' });
  });
  await page.goto(home);
  const config = await page.evaluate(() => ({ eval: window.htmx.config.allowEval, scripts: window.htmx.config.allowScriptTags }));
  if (config.eval !== false || config.scripts !== false) return `htmx.config in force: ${JSON.stringify(config)}`;
  await add(page, '<div id="probe-swap" hx-get="/_probe/fragment" hx-trigger="load"></div>');
  await page.locator("#landed").waitFor();
  await page.waitForTimeout(300);
  if (await page.evaluate(() => window.__ran === true)) return "a swapped-in <script> ran";
  await page.evaluate(() => {
    window.__disallowed = 0;
    document.addEventListener("htmx:evalDisallowedError", () => { window.__disallowed += 1; });
  });
  await add(page, '<button id="probe-eval" hx-get="/_probe/vals" hx-vals="js:{v: (window.__evaluated = 1)}" hx-target="this">Probe</button>');
  await page.click("#probe-eval");
  await page.waitForTimeout(300);
  const after = await page.evaluate(() => ({ evaluated: window.__evaluated === 1, disallowed: window.__disallowed }));
  if (after.evaluated) return "an hx-vals js: expression was evaluated";
  if (after.disallowed < 1) return "htmx did not refuse the js: expression as allowEval:false does";
});

await check("a control that swaps into itself gets the note in place, and loses the link when it goes", async (page) => {
  await page.goto(home);
  await add(page, '<section id="lazy" aria-label="Details" hx-get="/_status/500" hx-trigger="load">loading…</section>');
  await page.locator("#lazy > p.ui-note").waitFor();
  const text = await page.textContent("#lazy");
  if (text.includes("loading")) return "the placeholder is still there";
  const linkedNow = await oneRegion(page, "#lazy > p.ui-note", "#lazy", "Details: refused: needs urn:cap:example:500");
  if (linkedNow) return linkedNow;
  // A later answer that swaps the note away takes the link with it.
  await add(page, '<button id="fill" hx-get="/about-auto.html" hx-select="main h1" hx-target="#lazy">Fill</button>');
  await page.click("#fill");
  await page.locator("#lazy h1").waitFor();
  await page.waitForTimeout(100);
  if ((await page.locator("#lazy p.ui-note").count()) !== 0) return "the note is still there";
  const left = await page.getAttribute("#lazy", "aria-describedby");
  if (left !== null) return `#lazy still has aria-describedby=${JSON.stringify(left)}`;
});

await check("a failure outside #main is an alert in #status; a quiet one says nothing", async (page) => {
  await page.goto(home);
  await add(page, '<span data-ui-quiet><button id="badge" hx-get="/_status/503">Badge</button></span>', "header");
  await page.click("#badge");
  await page.waitForTimeout(300);
  if ((await page.textContent("#status")) !== "") return "a quiet element wrote to #status";
  await add(page, '<button id="loud" hx-get="/_status/500">Loud</button>', "header");
  await page.click("#loud");
  await page.locator('#status p[role="alert"]').waitFor();
});

// Riding out a restart (ledger #3810): a GET that gets a 502, 503 or 504, or no answer, is sent
// again with backoff before anything is shown. `flaky` answers each request to /_flaky/* from
// `answers` in turn (the last one repeats), records when each came and with what method, and
// `abort` stands for no answer. The page's timing is set on <html> (data-ui-retry-base,
// data-ui-retry-limit) and Math.random is pinned to the top of its range, so each backoff wait is
// its full ceiling and the timing below is deterministic.
async function flaky(page, answers, { base = 100, limit } = {}) {
  const seen = [];
  await page.route("**/_flaky/**", (route) => {
    const req = route.request();
    seen.push({ at: Date.now(), method: req.method() });
    const a = answers[Math.min(seen.length - 1, answers.length - 1)];
    if (a === "abort") return route.abort("connectionrefused");
    const [code, headers = {}] = Array.isArray(a) ? a : [a];
    const body = code === 200 ? '<p id="flaky-ok">back</p>' : `refused: needs urn:cap:example:${code}`;
    return route.fulfill({
      status: code,
      contentType: code === 200 ? "text/html; charset=utf-8" : "text/plain",
      headers: { "content-security-policy": CSP, ...headers },
      body,
    });
  });
  await page.goto(home);
  await page.evaluate(([base, limit]) => {
    Math.random = () => 0.999999;
    if (base != null) document.documentElement.setAttribute("data-ui-retry-base", String(base));
    if (limit !== undefined) document.documentElement.setAttribute("data-ui-retry-limit", String(limit));
    // Every #status change that brings "Reconnecting…" in.
    window.__reconnecting = 0;
    new MutationObserver((records) => {
      for (const r of records)
        for (const n of r.addedNodes) if (n.textContent === "Reconnecting…") window.__reconnecting += 1;
    }).observe(document.getElementById("status"), { childList: true, subtree: true });
  }, [base, limit]);
  return seen;
}
const flakyButton = (verb = "get") =>
  `<button id="flaky" hx-${verb}="/_flaky/x" hx-target="#flaky-out">Flaky</button><div id="flaky-out"></div>`;
const noteOf = (page) => page.locator("#flaky + p.ui-note");

await check("a GET that gets 503s then a 200 swaps the answer with no note, saying Reconnecting once", async (page) => {
  const seen = await flaky(page, [503, 502, 504, 200]);
  await add(page, flakyButton());
  await page.focus("#flaky");
  await page.click("#flaky");
  await page.waitForFunction(() => document.getElementById("status").textContent === "Reconnecting…");
  if ((await page.locator('#status [role="alert"]').count()) !== 0) return "Reconnecting is an alert";
  await page.locator("#flaky-out #flaky-ok").waitFor({ timeout: 5000 });
  await page.waitForTimeout(100);
  if (seen.length !== 4) return `${seen.length} requests, not 4`;
  if ((await page.locator("p.ui-note").count()) !== 0) return "a note was shown";
  if ((await page.getAttribute("#flaky", "aria-describedby")) !== null) return "the control is described by a note";
  const said = await page.textContent("#status");
  if (said !== "") return `#status still says ${JSON.stringify(said)}`;
  const times = await page.evaluate(() => window.__reconnecting);
  if (times !== 1) return `Reconnecting was said ${times} times, not once`;
  const where = await page.evaluate(() => document.activeElement && document.activeElement.id);
  if (where !== "flaky") return `focus moved to ${JSON.stringify(where)}`;
});

await check("a GET with no answer is retried too", async (page) => {
  const seen = await flaky(page, ["abort", 200]);
  await add(page, flakyButton());
  await page.click("#flaky");
  await page.locator("#flaky-out #flaky-ok").waitFor({ timeout: 5000 });
  if (seen.length !== 2) return `${seen.length} requests, not 2`;
  if ((await page.locator("p.ui-note").count()) !== 0) return "a note was shown";
});

await check("a Retry-After: 2 is waited out", async (page) => {
  // base 50: without the header the retry would come within 50 ms.
  const seen = await flaky(page, [[503, { "retry-after": "2" }], 200], { base: 50 });
  await add(page, flakyButton());
  await page.click("#flaky");
  await page.locator("#flaky-out #flaky-ok").waitFor({ timeout: 6000 });
  if (seen.length !== 2) return `${seen.length} requests, not 2`;
  const gap = seen[1].at - seen[0].at;
  if (gap < 1950) return `the retry came ${gap} ms after the 503, before its Retry-After: 2`;
});

await check("after the retry limit the note shows as today", async (page) => {
  const seen = await flaky(page, [503], { base: 100, limit: 700 });
  await add(page, flakyButton());
  await page.click("#flaky");
  await noteOf(page).waitFor({ timeout: 5000 });
  const took = Date.now() - seen[0].at;
  if (seen.length < 3) return `gave up after ${seen.length} requests`;
  if (took < 650) return `gave up ${took} ms after the first failure, before the 700 ms limit`;
  const region = await oneRegion(page, "#flaky + p.ui-note", "#flaky", "Flaky: refused: needs urn:cap:example:503");
  if (region) return region;
  const count = seen.length;
  await page.waitForTimeout(500);
  if (seen.length !== count) return "requests went on after giving up";
});

await check("a 500 shows the note at once and is not resent", async (page) => {
  const seen = await flaky(page, [500], { base: 50 });
  await add(page, flakyButton());
  await page.click("#flaky");
  await noteOf(page).waitFor({ timeout: 1000 });
  await page.waitForTimeout(500);
  if (seen.length !== 1) return `${seen.length} requests for one 500`;
  if ((await page.evaluate(() => window.__reconnecting)) !== 0) return "a 500 said Reconnecting";
});

await check("a POST that gets a 503 is not resent", async (page) => {
  const seen = await flaky(page, [503, 200], { base: 50 });
  await add(page, flakyButton("post"));
  await page.click("#flaky");
  await noteOf(page).waitFor({ timeout: 1000 });
  await page.waitForTimeout(500);
  if (seen.length !== 1 || seen[0].method !== "POST") return `requests: ${JSON.stringify(seen)}`;
  if ((await page.evaluate(() => window.__reconnecting)) !== 0) return "a POST said Reconnecting";
});

await check("data-ui-retry-base and data-ui-retry-limit set the timing", async (page) => {
  // The defaults (base 1000): with Math.random pinned high, the first retry comes about 1 s on.
  const slow = await flaky(page, [503, 200], { base: null });
  await add(page, flakyButton());
  await page.click("#flaky");
  await page.locator("#flaky-out #flaky-ok").waitFor({ timeout: 5000 });
  const defaultGap = slow[1].at - slow[0].at;
  if (defaultGap < 950) return `with the default base the retry came after ${defaultGap} ms`;
  await page.unrouteAll();
  // base 300, limit 1000: retries at about 300 and 900 ms (300 + 600), then the limit.
  const seen = await flaky(page, [503], { base: 300, limit: 1000 });
  await add(page, flakyButton());
  await page.click("#flaky");
  await noteOf(page).waitFor({ timeout: 5000 });
  const took = Date.now() - seen[0].at;
  const gaps = seen.slice(1).map((s, i) => s.at - seen[i].at);
  if (gaps[0] < 280 || gaps[0] > 700) return `the first wait was ${gaps[0]} ms with base 300`;
  if (gaps[1] < 560) return `the second wait was ${gaps[1]} ms, not doubled`;
  if (took < 950 || took > 2500) return `gave up after ${took} ms with limit 1000`;
});

await check("a swap into #main moves focus to its heading", async (page) => {
  await page.goto(home);
  await add(page, '<a id="nav" href="/about-auto.html" hx-get="/about-auto.html" hx-select="main > *" hx-target="#main">About</a>', "header");
  await page.focus("#nav");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => document.activeElement && document.activeElement.tagName === "H1");
  const text = await page.evaluate(() => document.activeElement.textContent);
  if (text !== "About") return `focus is on ${JSON.stringify(text)}`;
});

// htmx 2 itself restores focus to an element with the same id after a swap (measured: this
// check passes with the script's afterSettle handler removed, and the #main one does not). It
// is kept as the contract: the script's part is the case htmx cannot cover (the next check).
await check("focus survives a swap that replaced the focused element", async (page) => {
  await page.goto(home);
  // The shell's own theme select, made to replace itself with the server's copy.
  await page.evaluate(() => {
    const select = document.getElementById("ui-theme");
    select.setAttribute("hx-get", "/home-auto.html");
    select.setAttribute("hx-select", "#ui-theme");
    select.setAttribute("hx-swap", "outerHTML");
    select.setAttribute("hx-trigger", "change");
    window.htmx.process(select);
    window.__old = select;
  });
  await page.focus("#ui-theme");
  await page.selectOption("#ui-theme", "dark");
  await page.waitForFunction(() => document.getElementById("ui-theme") !== window.__old);
  await page.waitForTimeout(200);
  const where = await page.evaluate(() => {
    const a = document.activeElement;
    return a ? `${a.tagName}#${a.id}` : "nothing";
  });
  if (where !== "SELECT#ui-theme") return `focus is on ${where}`;
  // The server's copy says auto; the chooser that replaced it shows the theme in force.
  const shown = await page.inputValue("#ui-theme");
  if (shown !== "dark") return `the swapped-in chooser shows ${shown}`;
});

// The case htmx cannot cover: the focused control had no id, so nothing in the new content is
// "the same element". The script gives focus to the region that took it.
await check("a swap that removed a focused control with no id gives focus to its region", async (page) => {
  await page.goto(home);
  await add(page, '<section id="holder" aria-label="Holder"><button hx-get="/about-auto.html" hx-select="main h1" hx-target="#holder">Replace me</button></section>');
  await page.focus("#holder button");
  await page.keyboard.press("Enter");
  await page.locator("#holder h1").waitFor();
  await page.waitForTimeout(200);
  const where = await page.evaluate(() => {
    const a = document.activeElement;
    return a ? `${a.tagName}#${a.id}` : "nothing";
  });
  if (where !== "SECTION#holder") return `focus is on ${where}`;
});

// A page nobody has focused (ledger #2899): a poll or a lazily loaded region swaps in the
// background, and that is not focus lost. Focus stays on <body> and the page does not scroll
// to whatever swapped. The page is made tall and scrolled first, and the swapping element is
// handed to htmx only then, so the first swap cannot come before the scroll. The swapping
// element keeps a fixed size: it sits above the viewport, and content that grows there moves
// scrollY by scroll anchoring (measured, 40-60px), which keeps the view still and is not a jump.
const idle = (page, where, html, swapping) =>
  page.evaluate(
    ([where, html, swapping]) => {
      const spacer = document.createElement("div");
      spacer.style.height = "4000px";
      document.getElementById("main").appendChild(spacer);
      window.__settled = 0;
      document.addEventListener("htmx:afterSettle", () => (window.__settled += 1));
      const host = document.querySelector(where);
      host.insertAdjacentHTML("afterbegin", html);
      const el = document.querySelector(swapping);
      el.style.display = "block";
      el.style.height = "3em";
      el.style.overflow = "hidden";
      window.scrollTo(0, 2000);
      window.htmx.process(host);
      return window.scrollY;
    },
    [where, html, swapping],
  );
async function untouched(page, scrolled, swaps) {
  if (scrolled < 1000) return `the page did not scroll for the test (scrollY ${scrolled})`;
  await page.waitForFunction((n) => window.__settled >= n, swaps);
  await page.waitForTimeout(200);
  const after = await page.evaluate(() => {
    const a = document.activeElement;
    return { on: a ? (a === document.body ? "BODY" : `${a.tagName}#${a.id}`) : "nothing", y: window.scrollY };
  });
  if (after.on !== "BODY") return `focus moved to ${after.on}`;
  if (after.y !== scrolled) return `the page scrolled from ${scrolled} to ${after.y}`;
  return null;
}

await check("an idle page's poll leaves focus on <body> and the scroll where it was", async (page) => {
  await page.goto(home);
  const scrolled = await idle(
    page,
    "header",
    '<span data-ui-quiet><span id="badge-poll" hx-get="/about-auto.html" hx-select="main h1" hx-trigger="load, every 150ms">0</span></span>',
    "#badge-poll",
  );
  return untouched(page, scrolled, 3);
});

await check("an idle page's lazily loaded region leaves focus on <body> and the scroll where it was", async (page) => {
  await page.goto(home);
  const scrolled = await idle(
    page,
    "#main",
    '<section id="lazy-region" aria-label="Lazy" hx-get="/about-auto.html" hx-select="main h1" hx-trigger="load">loading…</section>',
    "#lazy-region",
  );
  return untouched(page, scrolled, 1);
});

await check("theme= is applied and remembered, and the chooser changes it", async (page) => {
  await page.goto(home + "?theme=dark");
  if ((await page.getAttribute("html", "data-theme")) !== "dark") return "theme=dark not applied";
  await page.goto(home);
  if ((await page.getAttribute("html", "data-theme")) !== "dark") return "the choice was not remembered";
  // The server rendered auto selected; the chooser shows the remembered theme instead.
  if ((await page.inputValue("#ui-theme")) !== "dark") return "the chooser does not show the remembered theme";
  await page.selectOption("#ui-theme", "high-contrast");
  if ((await page.getAttribute("html", "data-theme")) !== "high-contrast") return "the chooser did not apply";
  await page.selectOption("#ui-theme", "auto");
  await page.goto(home);
  if ((await page.getAttribute("html", "data-theme")) !== "auto") return "auto did not forget the choice";
});

// The shell's chooser (ledger #2835): every header has it, a choice applies at once, is kept in
// this browser's localStorage (auto keeps nothing), and holds across a reload.
const KEY = "ikigai-ui:theme";
const stored = (page) => page.evaluate((key) => window.localStorage.getItem(key), KEY);
await check("the header's chooser applies each theme at once and keeps it across a reload", async (page) => {
  await page.goto(home);
  if ((await page.locator("header select#ui-theme[data-ui-theme]").count()) !== 1) return "no chooser in the header";
  if (await page.locator("header .ui-theme-apply").isVisible()) return "the Apply button shows with the script running";
  for (const theme of ["light", "dark", "high-contrast", "auto"]) {
    await page.selectOption("#ui-theme", theme);
    if ((await page.getAttribute("html", "data-theme")) !== theme) return `${theme}: data-theme not applied`;
    const kept = await stored(page);
    if (kept !== (theme === "auto" ? null : theme)) return `${theme}: localStorage holds ${JSON.stringify(kept)}`;
    if (!page.url().endsWith("/home-auto.html")) return `${theme}: the page navigated to ${page.url()}`;
    await page.reload();
    if ((await page.getAttribute("html", "data-theme")) !== theme) return `${theme}: not kept across a reload`;
    if ((await page.inputValue("#ui-theme")) !== theme) return `${theme}: the chooser shows ${await page.inputValue("#ui-theme")} after a reload`;
    if ((await stored(page)) !== kept) return `${theme}: the reload changed the remembered value`;
  }
});

await check("the chooser is reached and changed from the keyboard", async (page) => {
  await page.goto(home);
  let reached = false;
  for (let i = 0; i < 10 && !reached; i += 1) {
    await page.keyboard.press("Tab");
    reached = await page.evaluate(() => document.activeElement && document.activeElement.id === "ui-theme");
  }
  if (!reached) return "Tab never reached the chooser";
  const name = await page.evaluate(() => document.activeElement.labels[0].textContent);
  if (name !== "Theme") return `the chooser is labeled ${JSON.stringify(name)}`;
  await page.keyboard.press("ArrowDown");
  if ((await page.getAttribute("html", "data-theme")) !== "light") return "ArrowDown did not choose light";
});

// With no script, the form is the chooser: Apply shows, and submitting it asks for the page
// with theme= (serve.mjs answers as a door does, with the page in that theme).
const noScript = { newContext: () => browser.newContext({ javaScriptEnabled: false }) };
await check("with no script, the chooser submits theme= and the page comes back in it", async (page) => {
  await page.goto(home);
  if (!(await page.locator("header .ui-theme-apply").isVisible())) return "no Apply button with no script";
  await page.selectOption("#ui-theme", "dark");
  await Promise.all([page.waitForURL(/\?theme=dark$/), page.click("header .ui-theme-apply")]);
  if ((await page.getAttribute("html", "data-theme")) !== "dark") return "the page did not come back dark";
  if ((await page.inputValue("#ui-theme")) !== "dark") return "the chooser does not show dark";
}, noScript);

// ---- live views (D9): the push stream stand-in in serve.mjs -----------------------------------
// The embedded 3D scene (ledger #3514) on the gallery. With WebGPU and an adapter the canvas
// draws (shown, marked drawn, and not blank); with none, or with no script, the canvas stays
// hidden and the replacement (every edge as text, linked from the caption) is what shows.
// CI's headless Chromium may have no adapter: the check says which path it took.
const gallery = site.base + "/gallery.html";
const replacementShows = async (page) => {
  const table = page.locator(".ui-scene-replacement table");
  if (!(await table.isVisible())) return "the replacement table is not visible";
  if ((await page.locator(".ui-scene-replacement tr").count()) !== 8) return "the replacement lacks a row per edge";
  const href = await page.getAttribute(".ui-scene figcaption a.ui-scene-text", "href");
  if (!href || !(await page.locator(href.replace(/\./g, "\\.")).isVisible())) return `the caption's link ${href} does not reach the replacement`;
};
const canvasHidden = async (page) => {
  if (await page.locator("canvas.ui-scene-canvas").isVisible()) return "the canvas shows with nothing drawn on it";
  if (await page.getAttribute("figure.ui-scene", "data-ui-scene-drawn") !== null) return "marked drawn";
};
// The renderer's one fetch stays on the page's origin whatever the page's attribute says
// (ledger #3525): `/\\host` and `/<tab>/host` start with one `/`, but the URL parser reads both
// as `//host`. A stand-in WebGPU (any adapter will do: the fetch comes before any drawing) makes
// the renderer reach its fetch in a browser with none; the door CSP would block the request, so
// the check watches for the attempt, as a request or as a CSP violation, not for a response.
for (const steer of ["/\\evil.example/datum", "/\t/evil.example/datum"]) {
  await check(`the scene renderer never fetches off-origin (data-ui-scene=${JSON.stringify(steer)})`, async (page) => {
    await page.addInitScript(() => {
      window.__offOrigin = [];
      document.addEventListener("securitypolicyviolation", (e) => window.__offOrigin.push(e.blockedURI));
      const gpu = {
        requestAdapter: async () => ({ requestDevice: async () => ({}) }),
        getPreferredCanvasFormat: () => "bgra8unorm",
      };
      Object.defineProperty(Navigator.prototype, "gpu", { configurable: true, get: () => gpu });
    });
    const requests = [];
    page.on("request", (r) => { if (new URL(r.url()).host === "evil.example") requests.push(r.url()); });
    await page.route("**/*", (route) => {
      if (new URL(route.request().url()).host === "evil.example") return route.abort();
      return route.continue();
    });
    await page.route(gallery, async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replace(/data-ui-scene="[^"]*"/, `data-ui-scene="${steer.replace("\t", "&#9;")}"`);
      await route.fulfill({ response, body });
    });
    await page.goto(gallery);
    await page.waitForTimeout(500);
    const blocked = await page.evaluate(() => window.__offOrigin.filter((u) => u.includes("evil.example")));
    if (requests.length || blocked.length) return `it reached for ${[...requests, ...blocked].join(", ")}`;
  });
}
await check("a scene draws its canvas where WebGPU is, else its replacement is the scene", async (page) => {
  await page.goto(gallery);
  const gpu = await page.evaluate(async () => !!(navigator.gpu && (await navigator.gpu.requestAdapter())));
  if (!gpu) {
    console.log("     (no WebGPU adapter in this browser: checked the absent path)");
    await page.waitForTimeout(500);
    return (await canvasHidden(page)) || (await replacementShows(page));
  }
  const drawn = await page
    .waitForSelector("figure.ui-scene[data-ui-scene-drawn]", { timeout: 5000 })
    .then(() => true, () => false);
  if (!drawn) return "WebGPU is present but the scene was not drawn";
  if (!(await page.locator("canvas.ui-scene-canvas").isVisible())) return "drawn, but the canvas is hidden";
  // Not blank: copy the presented frame to a 2D canvas and look for a painted pixel.
  const painted = await page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => {
    const src = document.querySelector("canvas.ui-scene-canvas");
    const c = document.createElement("canvas");
    c.width = src.width; c.height = src.height;
    const g = c.getContext("2d");
    g.drawImage(src, 0, 0);
    const d = g.getImageData(0, 0, c.width, c.height).data;
    for (let i = 3; i < d.length; i += 4) if (d[i] !== 0) return ok(true);
    ok(false);
  })));
  if (!painted) return "the canvas is blank";
  console.log("     (WebGPU adapter present: checked the drawn path)");
  // The keyboard selects, and #status says it.
  await page.focus("canvas.ui-scene-canvas");
  await page.keyboard.press("n");
  const said = await page.textContent("#status");
  if (!/^Selected /.test(said || "")) return `#status says ${JSON.stringify(said)} after N`;
  return replacementShows(page);
});
await check("with WebGPU absent, a scene's replacement is what shows", async (page) => {
  await page.addInitScript(() => Object.defineProperty(Navigator.prototype, "gpu", { get: () => undefined }));
  await page.goto(gallery);
  await page.waitForTimeout(500);
  return (await canvasHidden(page)) || (await replacementShows(page));
});
await check("with no script, a scene's replacement is what shows", async (page) => {
  await page.goto(gallery);
  return (await canvasHidden(page)) || (await replacementShows(page));
}, { newContext: () => browser.newContext({ javaScriptEnabled: false }) });

const live = site.base + "/live-auto.html";

async function subscribed(paths) {
  const want = JSON.stringify(paths);
  for (let i = 0; i < 50; i += 1) {
    if (site.push.streams().some((s) => JSON.stringify(s) === want)) return true;
    await new Promise((ok) => setTimeout(ok, 100));
  }
  return false;
}
const countText = (page) => page.textContent("#count-focus");

await check("a live view subscribes to what it shows, and only its own cut refetches it", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return `no stream for /_live/count: ${JSON.stringify(site.push.streams())}`;
  await page.focus("#elsewhere");
  const before = await countText(page);
  site.push.cut(["/_live/other"]);
  await page.waitForTimeout(300);
  if ((await countText(page)) !== before) return "a cut on another path refetched it";
  site.push.cut(["/_live/count"]);
  await page.waitForFunction((b) => document.getElementById("count-focus").textContent !== b, before);
  if ((await page.textContent("#status")) !== "") return "a refetch wrote to #status";
  const where = await page.evaluate(() => document.activeElement && document.activeElement.id);
  if (where !== "elsewhere") return `focus moved to ${where}`;
});

await check("a burst of cuts is coalesced across whole-view swaps", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  site.live.views.rate = { push: "/_live/count" };
  site.live.reads.rate = 0;
  await add(page, '<div id="rate" hx-get="/_live/view/rate" hx-trigger="ikigai:cut" hx-swap="outerHTML" data-ui-push="/_live/count">rate 0</div>');
  site.push.cut(["/_live/count"]);
  await page.waitForFunction(() => document.querySelector("#rate").textContent === "rate 1");
  await page.waitForTimeout(100);
  site.push.cut(["/_live/count"]);
  site.push.cut(["/_live/count"]);
  await page.waitForTimeout(350);
  if (site.live.reads.rate !== 1) return `burst made ${site.live.reads.rate} reads within one second`;
  await page.waitForFunction(() => document.querySelector("#rate").textContent === "rate 2", null, { timeout: 3000 });
  await page.waitForTimeout(200);
  if (site.live.reads.rate !== 2) return `burst made ${site.live.reads.rate} reads`;
});

await check("each live view can choose its own refetch interval", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  site.live.views.fast = { push: "/_live/count", attrs: 'data-ui-push-rate="0"' };
  site.live.reads.fast = 0;
  await add(page, '<div id="fast" hx-get="/_live/view/fast" hx-trigger="ikigai:cut" hx-swap="outerHTML" data-ui-push="/_live/count" data-ui-push-rate="0">fast 0</div>');
  const before = site.live.count;
  site.push.cut(["/_live/count"]);
  await page.waitForFunction(() => document.querySelector("#fast").textContent === "fast 1");
  await page.waitForTimeout(100);
  site.push.cut(["/_live/count"]);
  await page.waitForFunction(() => document.querySelector("#fast").textContent === "fast 2", null, { timeout: 600 });
  if (site.live.count - before !== 1) return "the default-rate neighbor did not keep its own interval";
});

await check("focus inside a live view is kept across its refetch", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  await page.focus("#count-focus");
  const before = await countText(page);
  site.push.cut(["/_live/count"]);
  await page.waitForFunction((b) => document.getElementById("count-focus").textContent !== b, before);
  await page.waitForTimeout(100);
  const where = await page.evaluate(() => document.activeElement && document.activeElement.id);
  if (where !== "count-focus") return `focus is on ${where}`;
});

const largeSentence = "This answer has 8 nodes, so it is shown as a table instead of a drawing.";

await check("a large lens has its reason and keyboard links without script", async (page) => {
  await page.goto(site.base + "/lens-large.html");
  if (!(await page.textContent("main")).includes(largeSentence)) return "missing reason";
  await page.locator("main button").last().focus();
  for (let i = 0; i < 3; i++) {
    await page.keyboard.press("Tab");
    if (await page.locator("main table a:focus").count()) return;
  }
  return "Tab did not reach a result link";
}, noScript);

await check("a live drawing replaced by a table quietly keeps focus in its region", async (page) => {
  await page.goto(site.base + "/lens-contact-graph-light.html");
  const drawing = await page.innerHTML("main");
  await page.goto(site.base + "/lens-large.html");
  const table = await page.innerHTML("main");
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  await page.locator("#count").evaluate((region, html) => { region.innerHTML = html; }, drawing);
  await page.locator("#count .ui-list a").first().focus();
  await page.route("**/_live/count", (route) => route.fulfill({
    contentType: "text/html",
    body: '<div id="count" data-ui-push="">' + table + '</div>',
  }));
  site.push.cut(["/_live/count"]);
  await page.waitForSelector("#count:focus table");
  if (!(await page.textContent("#count")).includes(largeSentence)) return "missing reason";
  if (await page.textContent("#status")) return "a live redraw wrote to #status";
  if (await page.locator('#count [aria-live], #count [role="status"], #count [role="alert"]').count())
    return "the reason became a live announcement";
});

await check("a resync refetches every live view", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  const before = await countText(page);
  site.push.resync();
  await page.waitForFunction((b) => document.getElementById("count-focus").textContent !== b, before);
});

await check("a live view's failed refetch is quiet and stacks nothing", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  site.live.fail = true;
  try {
    site.push.cut(["/_live/count"]);
    await page.waitForTimeout(300);
    site.push.cut(["/_live/count"]);
    await page.waitForTimeout(300);
  } finally {
    site.live.fail = false;
  }
  if ((await page.textContent("#status")) !== "") return "a failed refetch wrote to #status";
  if ((await page.locator("p.ui-note").count()) !== 0) return "a failed refetch left a note";
  if (!(await page.locator("#count-focus").isEnabled())) return "the view was disabled";
});

await check("a page with no live view opens no stream", async (page) => {
  const opened = site.push.streams().length;
  await page.goto(home);
  await page.waitForTimeout(300);
  // home declares no live view, so nothing subscribes even though its head names the stream.
  if (site.push.streams().length > opened) return "a page with no live view opened a stream";
});

// ---- the three timing and visibility gaps (ledger #2151), each driven at an exact moment ------
const until = async (test, what) => {
  for (let i = 0; i < 50; i += 1) {
    if (test()) return null;
    await new Promise((ok) => setTimeout(ok, 100));
  }
  return what;
};

// The same sequence for a view whose indicator is itself (htmx's default, which the class check
// already covered) and for one whose indicator is elsewhere: the first is the harness's control.
for (const [name, indicator] of [["self", ""], ["elsewhere", 'hx-indicator="#spin"']]) {
  await check(`a cut during a refetch is sent again (indicator ${name})`, async (page) => {
    await page.goto(live);
    if (!(await subscribed(["/_live/count"]))) return "no stream";
    const id = `ind-${name}`;
    site.live.views[id] = { push: "/_live/count", attrs: indicator };
    site.live.reads[id] = 0;
    await add(
      page,
      `<span id="spin">working</span><div id="${id}" hx-get="/_live/view/${id}" hx-trigger="ikigai:cut" ` +
        `hx-swap="outerHTML" ${indicator} data-ui-push="/_live/count">${id} 0</div>`,
    );
    site.live.views[id].hold = true;
    site.push.cut(["/_live/count"]);
    if (await until(() => site.live.waiting[id] === 1, "x")) return "the first refetch never left";
    // The second cut lands while the first refetch is still on the wire.
    const counted = site.live.count;
    site.push.cut(["/_live/count"]);
    await page.waitForTimeout(300);
    // The neighbor on the same path takes that cut once; a held cut never loops through it.
    site.live.release(id);
    if (await until(() => site.live.count > counted, "x")) return "the neighbor did not refetch";
    const neighbor = site.live.count - counted;
    if (neighbor !== 1) return `the neighbor view refetched ${neighbor} times for one cut`;
    if (await until(() => site.live.reads[id] >= 2, "x")) return `the held cut was dropped: ${site.live.reads[id]} read(s)`;
  });
}

await check("a stream reopened for a new path set misses no cut in the gap", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  const before = await countText(page);
  site.live.views.more = { push: "/_live/more" };
  site.push.hold();
  try {
    // A view that loads itself: its swap changes the declared paths, so the stream reopens.
    await add(page, '<div id="more" hx-get="/_live/view/more" hx-trigger="load" hx-swap="outerHTML" data-ui-push="/_live/more"></div>');
    const reopened = await until(
      () => site.push.held() === 1 && !site.push.streams().some((s) => s.includes("/_live/count")),
      `the stream did not reopen: open ${JSON.stringify(site.push.streams())}, held ${site.push.held()}`,
    );
    if (reopened) return reopened;
    // Nobody is listening now: the old stream is closed and the new one is not registered yet.
    site.push.cut(["/_live/count"]);
  } finally {
    site.push.release();
  }
  if (!(await subscribed(["/_live/count", "/_live/more"]))) return `not resubscribed: ${JSON.stringify(site.push.streams())}`;
  const changed = await page
    .waitForFunction((b) => document.getElementById("count-focus").textContent !== b, before, { timeout: 3000 })
    .then(() => true, () => false);
  if (!changed) return "the cut in the gap was missed";
});

await check("a refused stream is said once in #status, and only then", async (page) => {
  site.push.refuse = "3 subscriptions; a stream carries at most 2";
  try {
    await page.goto(live);
    await page.locator("#status p.ui-note").waitFor({ timeout: 5000 });
    await page.waitForTimeout(500);
    const notes = await page.locator("#status p.ui-note").count();
    if (notes !== 1) return `${notes} notes in #status`;
    if ((await page.locator("#main p.ui-note").count()) !== 0) return "a note in #main";
    // A new path set opens a new stream, refused too: the note stands, never said again.
    await page.evaluate(() => (window.__note = document.querySelector("#status p.ui-note")));
    site.live.views.refused = { push: "/_live/refused" };
    const opened = site.live.reads.refused || 0;
    await add(page, '<div id="refused" hx-get="/_live/view/refused" hx-trigger="load" hx-swap="outerHTML" data-ui-push="/_live/refused"></div>');
    if (await until(() => (site.live.reads.refused || 0) > opened, "x")) return "the new view never loaded";
    await page.waitForTimeout(500);
    const same = await page.evaluate(() => document.querySelector("#status p.ui-note") === window.__note);
    if (!same) return "a second refusal was said again";
  } finally {
    site.push.refuse = null;
  }
  // An accepted stream says nothing.
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  await page.waitForTimeout(300);
  if ((await page.textContent("#status")) !== "") return "an accepted stream wrote to #status";
});

// The back-forward cache (ledger #2161). Playwright launches Chromium with bfcache off
// ("--disable-back-forward-cache"), and its default headless shell refuses it anyway
// ("BackForwardCacheDisabledForDelegate", measured), so this check runs in the full Chromium
// build (channel "chromium", which `playwright install chromium` installs too) without that one
// switch. It fails unless the page really came back from the cache (pageshow persisted): a page
// that was loaded again instead would refetch everything and prove nothing.
const bfcache = await chromium.launch({ channel: "chromium", ignoreDefaultArgs: ["--disable-back-forward-cache"] });
await check("a page back from the back-forward cache misses no cut made while it was away", async (page) => {
  await page.goto(live);
  if (!(await subscribed(["/_live/count"]))) return "no stream";
  const before = await countText(page);
  await page.evaluate(() => {
    window.__restored = false;
    window.addEventListener("pageshow", (e) => (window.__restored = e.persisted));
  });
  await page.goto(home);
  const closed = await until(
    () => !site.push.streams().some((s) => s.includes("/_live/count")),
    `the stream stayed open after pagehide: ${JSON.stringify(site.push.streams())}`,
  );
  if (closed) return closed;
  // Nobody is listening: the page sits in the cache with its stream closed.
  site.push.cut(["/_live/count"]);
  // A restore from the cache fires no load event: wait for the commit, then for pageshow.
  await page.goBack({ waitUntil: "commit" });
  const restored = await page
    .waitForFunction(() => window.__restored === true, null, { timeout: 5000 })
    .then(() => true, () => false);
  if (!restored) return "the page was not restored from the back-forward cache";
  if (!(await subscribed(["/_live/count"]))) return `not resubscribed: ${JSON.stringify(site.push.streams())}`;
  const changed = await page
    .waitForFunction((b) => document.getElementById("count-focus").textContent !== b, before, { timeout: 3000 })
    .then(() => true, () => false);
  if (!changed) return "the cut made while the page was in the back-forward cache was missed";
}, bfcache);
await bfcache.close();

// Write that lapses (ledger #3822). The home page is served with <meta name="ikigai-ui-session">
// naming `/_session`, which answers `answer` (JSON) or `code`, and with three controls: a form
// and a button marked data-ui-write, and a GET button that is not. Every request to /_write/* is
// recorded with its method.
const WRITE_LAPSED = "Writing has lapsed for this session. Sign in again to write; you can still read.";
const WRITE_NEVER = "This session cannot write: its sign-in only reads. Sign in with write access to make changes.";
const writeControls =
  '<form id="w-form" data-ui-write hx-post="/_write/form" hx-target="#w-out">' +
  '<label for="w-text">Comment</label> <input id="w-text" name="text"> <button id="w-send">Send</button></form>' +
  '<button id="w-del" type="button" data-ui-write hx-post="/_write/del" hx-target="#w-out">Delete</button>' +
  '<button id="w-read" type="button" hx-get="/_write/read" hx-target="#w-out">Read</button>' +
  '<div id="w-out"></div>';
async function writePage(page, { answer, code = 200, meta = true } = {}) {
  const sent = [];
  await page.route("**/home-auto.html", async (route) => {
    const response = await route.fetch();
    let body = await response.text();
    if (meta) body = body.replace("</head>", '<meta name="ikigai-ui-session" content="/_session">\n</head>');
    body = body.replace("</main>", writeControls + "\n</main>");
    await route.fulfill({ response, body });
  });
  await page.route("**/_session", (route) =>
    route.fulfill({
      status: code,
      contentType: code === 200 ? "application/json" : "text/plain",
      headers: { "content-security-policy": CSP },
      body: code === 200 ? JSON.stringify(answer) : "no session",
    }),
  );
  await page.route("**/_write/**", (route) => {
    sent.push(route.request().method());
    return route.fulfill({
      status: 200,
      contentType: "text/html; charset=utf-8",
      headers: { "content-security-policy": CSP },
      body: `<p id="w-done-${sent.length}">done</p>`,
    });
  });
  await page.addInitScript(() => {
    // Init scripts accumulate across writePage calls on one page: the first one listens.
    if (window.__said) return;
    window.__said = [];
    document.addEventListener("DOMContentLoaded", () => {
      new MutationObserver((records) => {
        for (const r of records) for (const n of r.addedNodes) if (n.textContent) window.__said.push(n.textContent);
      }).observe(document.getElementById("status"), { childList: true, subtree: true });
    });
  });
  await page.goto(home);
  return sent;
}
// What a disabled write control looks like to assistive technology, and that it does nothing.
async function writeOff(page, sent, sentence) {
  for (const [sel, name] of [["#w-del", "Delete"], ["#w-send", "Send"], ["#w-text", "Comment"]]) {
    const c = page.locator(sel);
    if ((await c.getAttribute("aria-disabled")) !== "true") return `${sel} is not aria-disabled`;
    if ((await page.getByRole(sel === "#w-text" ? "textbox" : "button", { name, exact: true }).count()) !== 1)
      return `${sel} lost its accessible name ${name}`;
    const why = await page.evaluate((sel) => {
      const c = document.querySelector(sel);
      return (c.getAttribute("aria-describedby") || "").split(/\s+/).filter(Boolean)
        .map((id) => document.getElementById(id))
        .filter((n) => n && n.matches("p.ui-note") && n.checkVisibility())
        .map((n) => n.textContent);
    }, sel);
    if (JSON.stringify(why) !== JSON.stringify([sentence])) return `${sel} is described by ${JSON.stringify(why)}`;
  }
  if (!(await page.locator("#w-text").evaluate((i) => i.readOnly))) return "the text field is still editable";
  if ((await page.locator("#w-read").getAttribute("aria-disabled")) !== null) return "the read control was disabled";
  if ((await page.locator("p.ui-note").count()) !== 2) return `${await page.locator("p.ui-note").count()} notes, not one per marked element`;
  await page.waitForTimeout(100);
  const said = await page.evaluate(() => window.__said);
  if (JSON.stringify(said) !== JSON.stringify([sentence])) return `#status said ${JSON.stringify(said)}, not the sentence once`;
  if ((await page.locator('#status [role="alert"]').count()) !== 0) return "the #status sentence is an alert";
  // force: Playwright waits for an aria-disabled control to be enabled; a person can still press it.
  await page.click("#w-del", { force: true });
  await page.focus("#w-text");
  await page.keyboard.press("Enter");
  await page.click("#w-send", { force: true });
  await page.waitForTimeout(300);
  if (sent.length) return `write requests were sent: ${JSON.stringify(sent)}`;
  // A read still works.
  await page.click("#w-read");
  await page.locator("#w-out p").waitFor({ timeout: 2000 });
  if (JSON.stringify(sent) !== '["GET"]') return `requests: ${JSON.stringify(sent)}`;
  return null;
}

await check("write controls are disabled the moment writeSeconds reaches 0, said once", async (page) => {
  const sent = await writePage(page, { answer: { writeSeconds: 2, restore: [] } });
  const loaded = Date.now();
  if ((await page.locator("#w-del").getAttribute("aria-disabled")) !== null) return "disabled before write lapsed";
  await page.waitForFunction(() => document.getElementById("w-del").getAttribute("aria-disabled") === "true", null, { timeout: 5000 });
  const took = Date.now() - loaded;
  if (took < 1500) return `disabled ${took} ms after load, before writeSeconds 2 ran out`;
  return writeOff(page, sent, WRITE_LAPSED);
});

await check("writeSeconds 0 with something to restore is lapsed, with nothing it never could", async (page) => {
  let sent = await writePage(page, { answer: { writeSeconds: 0, restore: ["urn:cap:gonk:write"] } });
  await page.waitForFunction(() => document.getElementById("w-del").getAttribute("aria-disabled") === "true", null, { timeout: 3000 });
  const lapsed = await writeOff(page, sent, WRITE_LAPSED);
  if (lapsed) return `lapsed: ${lapsed}`;
  await page.unrouteAll();
  sent = await writePage(page, { answer: { writeSeconds: 0, restore: [] } });
  await page.waitForFunction(() => document.getElementById("w-del").getAttribute("aria-disabled") === "true", null, { timeout: 3000 });
  const never = await writeOff(page, sent, WRITE_NEVER);
  if (never) return `never: ${never}`;
});

await check("a host that does not report writeSeconds sees no change", async (page) => {
  for (const [what, opts] of [
    ["no writeSeconds", { answer: { seconds: 0, restore: [] } }],
    ["a 404", { code: 404 }],
    ["no session meta", { meta: false, answer: { writeSeconds: 0, restore: [] } }],
  ]) {
    await page.unrouteAll();
    const sent = await writePage(page, opts);
    await page.waitForTimeout(500);
    if ((await page.locator("[aria-disabled]").count()) !== 0) return `${what}: a control was disabled`;
    if ((await page.locator("p.ui-note").count()) !== 0) return `${what}: a note was shown`;
    await page.click("#w-del");
    await page.locator("#w-out p").waitFor({ timeout: 2000 });
    if (JSON.stringify(sent) !== '["POST"]') return `${what}: requests ${JSON.stringify(sent)}`;
  }
});

// ---- 10. linked selection (ledger #3942) ----------------------------------------------------
// The axe site's lensed list with `selected=` the email field and the bug topic: both are in its
// answer. Opened with the selection in its address, #status says the count once, politely;
// opened without one, it says nothing (the paragraph on screen says the same either way).
const selectedPage = site.base + "/lens-selected-contact-list-light.html";
const selectedSentence = "2 selected. The contact service's parts, by type holds 2 of them.";
await check("a page with a selection in its address says once in #status how much of it each view holds", async (page) => {
  await page.goto(selectedPage + "?selected=" + encodeURIComponent("urn:iki:ui:example:graph:contact:email urn:iki:ui:example:graph:contact:bug"));
  await page.waitForFunction(() => document.querySelector("#status p"), null, { timeout: 3000 });
  const st = await page.evaluate(() => ({
    said: [...document.querySelectorAll("#status p")].map((p) => [p.textContent, p.className]),
    alerts: document.querySelectorAll('#status [role="alert"]').length,
    focus: document.activeElement === document.body,
    marked: [...document.querySelectorAll("li.ui-selected")].map((li) => li.textContent),
    holds: document.querySelector("[data-ui-holds]").textContent,
  }));
  if (JSON.stringify(st.said) !== JSON.stringify([[selectedSentence, "ui-sr-only"]])) return `#status says ${JSON.stringify(st.said)}`;
  if (st.alerts) return "the count is an alert";
  if (!st.focus) return "the count moved focus";
  if (JSON.stringify(st.marked) !== JSON.stringify(["email (selected)", "bug (selected)"])) return `marked ${JSON.stringify(st.marked)}`;
  if (!/holds 2 of 2 selected/.test(st.holds)) return `the paragraph says ${JSON.stringify(st.holds)}`;
});
await check("a page whose selection is not in its address says nothing in #status", async (page) => {
  await page.goto(selectedPage);
  await page.waitForTimeout(400);
  const said = await page.textContent("#status");
  if (said) return `#status says ${JSON.stringify(said)}`;
});
await check("a selected row's mark is not color alone: an outline and weight beside its words", async (page) => {
  await page.goto(site.base + "/lens-selected-contact-table-light.html");
  const st = await page.evaluate(() => {
    const row = document.querySelector("tr.ui-selected");
    const plain = document.querySelector("tr:not(.ui-selected):not(:first-child)");
    const a = getComputedStyle(row);
    const b = getComputedStyle(plain);
    return { words: row.textContent, outline: a.outlineStyle, weight: [a.fontWeight, b.fontWeight] };
  });
  if (!/\(selected\)/.test(st.words)) return `the row says ${JSON.stringify(st.words)}`;
  if (st.outline !== "dotted") return `the row's outline is ${st.outline}`;
  if (!(Number(st.weight[0]) > Number(st.weight[1]))) return `weights ${st.weight}`;
});

// ---- 8. workspace splitters (ledger #3951) -------------------------------------------------
// The axe site's workspace: Contacts (400) beside a stacked split (600) of the tabs led by Graph
// (600) above Table (400). Its Layout form
// posts to the edit Sink; here the test answers it and keeps each body.
const WORKSPACE = site.base + "/workspace.html";
const SPLITTER = ".ui-split-row > .ui-splitter";
const editUrl = (url) => url.href.includes("%3Aedit");
async function workspacePage(page, answer = { status: 200, body: "" }) {
  const posts = [];
  await page.route(editUrl, async (route) => {
    posts.push(Object.fromEntries(new URLSearchParams(route.request().postData() || "")));
    if (answer.delay) await new Promise((ok) => setTimeout(ok, answer.delay));
    await route.fulfill({ status: answer.status, contentType: "text/plain", body: answer.body });
  });
  await page.goto(WORKSPACE);
  await page.locator(SPLITTER + "[data-ui-splitter-ready]").waitFor({ timeout: 3000 });
  return posts;
}
await check("a host fetch hook receives workspace saves", async (page) => {
  const posts = await workspacePage(page);
  await page.evaluate(() => {
    window.ikigaiUiFetch = async (url, init) => {
      window.__hookCalled = true;
      return window.fetch(url, init);
    };
  });
  await page.locator(SPLITTER).focus();
  await page.keyboard.press("ArrowRight");
  await page.locator(SPLITTER).blur();
  await page.waitForTimeout(500);
  if (!await page.evaluate(() => window.__hookCalled)) return "host hook was not called";
  if (posts.length !== 1) return `${posts.length} saves`;
});
await check("a leaving save reaches the host hook with keepalive and is forwarded", async (page) => {
  const posts = await workspacePage(page);
  await page.evaluate(() => {
    window.ikigaiUiFetch = (url, init) => {
      window.__leavingKeepalive = init.keepalive;
      return window.fetch(url, init);
    };
  });
  await page.locator(SPLITTER).focus();
  await page.keyboard.press("ArrowRight");
  await page.evaluate(() => window.dispatchEvent(new PageTransitionEvent("pagehide")));
  await page.waitForFunction(() => window.__leavingKeepalive === true);
  await page.waitForTimeout(200);
  if (posts.length !== 1) return `${posts.length} forwarded saves`;
  if (posts[0]["share.0"] !== "410") return `unexpected save ${JSON.stringify(posts[0])}`;
});
const splitState = (page) =>
  page.evaluate((sel) => {
    const s = document.querySelector(sel);
    const kids = [...s.parentElement.children].filter((c) => c.classList.contains("ui-share"));
    const status = document.getElementById("status");
    return {
      now: Number(s.getAttribute("aria-valuenow")),
      min: Number(s.getAttribute("aria-valuemin")),
      max: Number(s.getAttribute("aria-valuemax")),
      text: s.getAttribute("aria-valuetext"),
      dragging: s.hasAttribute("data-ui-dragging"),
      focused: document.activeElement === s,
      widths: kids.map((k) => k.getBoundingClientRect().width),
      rem: parseFloat(getComputedStyle(document.documentElement).fontSize),
      status: status ? status.textContent : null,
    };
  }, SPLITTER);
const splitterBox = async (page) => (await page.locator(SPLITTER).boundingBox());
// What a drag of `shares` thousandths moves the pointer by, in CSS pixels.
const pixels = async (page, shares) => {
  const st = await splitState(page);
  return ((st.widths[0] + st.widths[1]) * shares) / 1000;
};
const sameEdit = (posted, shares) => {
  const want = { op: "resize", "share.0": String(shares[0]), "share.1": String(shares[1]) };
  for (const [k, v] of Object.entries(want)) if (posted[k] !== v) return `${k} is ${JSON.stringify(posted[k])}, not ${v}`;
  return null;
};

await check("a workspace splitter is a separator in the tab order, its value in words, a 24px target", async (page) => {
  await workspacePage(page);
  const attrs = await page.locator(SPLITTER).evaluate((s) =>
    Object.fromEntries(["tabindex", "role", "aria-orientation", "aria-controls", "aria-label"].map((a) => [a, s.getAttribute(a)])),
  );
  const want = {
    tabindex: "0",
    role: "separator",
    "aria-orientation": "vertical",
    "aria-controls": "pane-list pane-graph",
    "aria-label": "Resize Contacts and Graph",
  };
  if (JSON.stringify(attrs) !== JSON.stringify(want)) return `attributes ${JSON.stringify(attrs)}`;
  const st = await splitState(page);
  if (st.now !== 400 || st.text !== "Contacts 40%, Graph 60%") return `value ${st.now}, ${JSON.stringify(st.text)}`;
  if (!(st.min >= 50 && st.max <= 950 && st.min < 400 && st.max > 400)) return `range ${st.min} to ${st.max}`;
  const box = await splitterBox(page);
  if (box.width < 24 || box.height < 24) return `the hit area is ${box.width} by ${box.height}`;
  if ((await page.locator(SPLITTER).evaluate((s) => getComputedStyle(s).touchAction)) !== "none") return "touch-action is not none";
  if ((await page.locator("main").evaluate((m) => getComputedStyle(m).touchAction)) === "none") return "the page lost touch scrolling";
});

await check("the keyboard moves a splitter by 1% (Shift 10%), Home and End to either minimum, saving once a second after the last key", async (page) => {
  const posts = await workspacePage(page);
  const before = await splitState(page);
  await page.locator(SPLITTER).focus();
  for (let n = 0; n < 5; n++) await page.keyboard.press("ArrowRight");
  let st = await splitState(page);
  if (st.now !== 450 || st.text !== "Contacts 45%, Graph 55%") return `after five Right: ${st.now}, ${JSON.stringify(st.text)}`;
  if (!(st.widths[0] > before.widths[0] + 1)) return "the panes did not resize as the keys moved it";
  await page.waitForTimeout(500);
  if (posts.length !== 0) return `saved before the second was up: ${posts.length}`;
  await page.waitForTimeout(900);
  if (posts.length !== 1) return `${posts.length} saves a second after the last key, not 1`;
  const edit = sameEdit(posts[0], [450, 550]);
  if (edit) return edit;
  if (posts[0]["if-version"] !== "1") return `if-version ${posts[0]["if-version"]}`;
  if ((await splitState(page)).status) return `a keyboard resize said ${JSON.stringify((await splitState(page)).status)}`;
  // Shift moves 100; losing focus saves at once, against the version the first save wrote.
  await page.keyboard.press("Shift+ArrowLeft");
  if ((await splitState(page)).now !== 350) return "Shift+Left did not move it by 100";
  await page.keyboard.press("ArrowUp");
  if ((await splitState(page)).now !== 340) return "Up did not move it by 10";
  await page.locator(SPLITTER).evaluate((s) => s.blur());
  await page.waitForTimeout(200);
  if (posts.length !== 2) return `${posts.length} saves after leaving it, not 2`;
  if (sameEdit(posts[1], [340, 660]) || posts[1]["if-version"] !== "2") return `the second save: ${JSON.stringify(posts[1])}`;
  await page.locator(SPLITTER).focus();
  await page.keyboard.press("Home");
  st = await splitState(page);
  if (st.now !== st.min) return `Home: ${st.now}, not the minimum ${st.min}`;
  if (st.widths[0] < 16 * st.rem - 1) return `Home left Contacts ${st.widths[0]}px wide, under 16rem`;
  await page.keyboard.press("End");
  st = await splitState(page);
  if (st.now !== st.max) return `End: ${st.now}, not the maximum ${st.max}`;
  if (st.widths[1] < 16 * st.rem - 1) return `End left Graph ${st.widths[1]}px wide, under 16rem`;
  await page.keyboard.press("ArrowRight");
  if ((await splitState(page)).now !== st.max) return "Right moved it past the maximum";
});

await check("a stacked split's splitter is horizontal: Up and Down, and a vertical drag, size its two children", async (page) => {
  const posts = await workspacePage(page);
  const sel = ".ui-split-column > .ui-splitter";
  const sep = page.locator(sel);
  const st = () =>
    sep.evaluate((s) => ({
      o: s.getAttribute("aria-orientation"),
      label: s.getAttribute("aria-label"),
      now: Number(s.getAttribute("aria-valuenow")),
      text: s.getAttribute("aria-valuetext"),
      heights: [...s.parentElement.children].filter((c) => c.classList.contains("ui-share")).map((k) => k.getBoundingClientRect().height),
      status: document.getElementById("status").textContent,
    }));
  const before = await st();
  if (before.o !== "horizontal" || before.label !== "Resize Graph and Table" || before.now !== 600 || before.text !== "Graph 60%, Table 40%")
    return `before: ${JSON.stringify(before)}`;
  await sep.focus();
  for (let n = 0; n < 3; n++) await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowUp");
  const keyed = await st();
  if (keyed.now !== 620 || !(keyed.heights[0] > before.heights[0])) return `after the keys: ${keyed.now}, ${keyed.heights}`;
  await page.waitForTimeout(1300);
  if (posts.length !== 1) return `${posts.length} saves`;
  const want = { op: "resize", "share.0": "400", "share.1": "600", "share.1.0": "620", "share.1.1": "380" };
  for (const [k, v] of Object.entries(want)) if (posts[0][k] !== v) return `${k} is ${posts[0][k]}`;
  const box = await sep.boundingBox();
  const x = box.x + Math.min(box.width / 2, 40);
  const y = box.y + box.height / 2;
  const room = keyed.heights[0] + keyed.heights[1];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y - room / 10, { steps: 5 });
  await page.mouse.up();
  await page.waitForTimeout(300);
  const dragged = await st();
  if (dragged.now !== 520 || posts.length !== 2 || posts[1]["share.1.0"] !== "520") return `after the drag: ${dragged.now}, ${JSON.stringify(posts[1])}`;
  if (dragged.status !== "Graph is now 52% tall.") return `#status says ${JSON.stringify(dragged.status)}`;
  if (dragged.heights[1] < 8 * 16 - 1) return `Table is ${dragged.heights[1]}px tall`;
});

// A drag in steps, by mouse: down on the splitter's middle, `dx` across, then `finish`.
async function mouseDrag(page, dx, finish) {
  const box = await splitterBox(page);
  const x = box.x + box.width / 2;
  const y = box.y + Math.min(box.height / 2, 40); // on screen: the splitter is the panes' height
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y, { steps: 6 });
  await page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))));
  if (finish) await finish();
  return { x, y };
}

await check("a mouse drag resizes live and saves once at pointerup, the same edit as the keys", async (page) => {
  const posts = await workspacePage(page);
  const before = await splitState(page);
  const dx = await pixels(page, 50);
  let mid;
  await mouseDrag(page, dx, async () => {
    mid = await splitState(page);
  });
  if (!mid.dragging) return "not marked as dragging mid-drag";
  if (mid.now !== 450 || mid.text !== "Contacts 45%, Graph 55%") return `mid-drag: ${mid.now}, ${JSON.stringify(mid.text)}`;
  if (!(mid.widths[0] > before.widths[0] + dx / 2)) return `mid-drag Contacts is ${mid.widths[0]}px, from ${before.widths[0]}px`;
  if (posts.length !== 0) return "saved before pointerup";
  await page.mouse.up();
  await page.waitForTimeout(300);
  if (posts.length !== 1) return `${posts.length} saves at the end of a drag, not 1`;
  const edit = sameEdit(posts[0], [450, 550]);
  if (edit) return edit;
  const after = await splitState(page);
  if (after.dragging || !after.focused) return `after: dragging ${after.dragging}, focused ${after.focused}`;
  if (after.status !== "Contacts is now 45% wide.") return `#status says ${JSON.stringify(after.status)}`;
  await page.waitForTimeout(1200);
  if (posts.length !== 1) return `${posts.length} saves a second later`;
  // A press and release without a move saves nothing.
  const box = await splitterBox(page);
  await page.mouse.click(box.x + box.width / 2, box.y + 40);
  await page.waitForTimeout(300);
  if (posts.length !== 1) return "a click with no move saved";
});

// A touch drag through Chromium's own touch input, so the page gets pointer events of type
// touch, as from a finger.
async function touchDrag(page, dx, end = "touchEnd") {
  const cdp = await page.context().newCDPSession(page);
  const box = await splitterBox(page);
  const x = box.x + box.width / 2;
  const y = box.y + Math.min(box.height / 2, 40); // on screen: the splitter is the panes' height
  const seen = [];
  await page.exposeFunction("__seenPointer", (t) => seen.push(t)).catch(() => {});
  await page.evaluate((sel) => {
    const s = document.querySelector(sel);
    for (const t of ["pointerdown", "pointercancel"]) s.addEventListener(t, (e) => window.__seenPointer(`${t}:${e.pointerType}`));
  }, SPLITTER);
  await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] });
  for (let n = 1; n <= 6; n++) {
    await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x: x + (dx * n) / 6, y }] });
  }
  await page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))));
  const mid = await splitState(page);
  await cdp.send("Input.dispatchTouchEvent", { type: end, touchPoints: [] });
  await page.waitForTimeout(300);
  return { mid, seen };
}
const touch = { newContext: () => browser.newContext({ hasTouch: true }) };

await check("a touch drag resizes live and saves once at the end, the same edit as the keys", async (page) => {
  const posts = await workspacePage(page);
  const { mid, seen } = await touchDrag(page, await pixels(page, 50));
  if (!seen.includes("pointerdown:touch")) return `no touch pointer: ${JSON.stringify(seen)}`;
  if (mid.now !== 450 || !mid.dragging) return `mid-drag: ${mid.now}, dragging ${mid.dragging}`;
  if (posts.length !== 1) return `${posts.length} saves at the end of a touch drag, not 1`;
  const edit = sameEdit(posts[0], [450, 550]);
  if (edit) return edit;
  if ((await splitState(page)).status !== "Contacts is now 45% wide.") return "no sentence at the end";
}, touch);

await check("pointercancel puts the splitter back and saves nothing", async (page) => {
  const posts = await workspacePage(page);
  const before = await splitState(page);
  const { mid, seen } = await touchDrag(page, await pixels(page, 100), "touchCancel");
  if (mid.now !== 500) return `mid-drag: ${mid.now}`;
  if (!seen.includes("pointercancel:touch")) return `no pointercancel: ${JSON.stringify(seen)}`;
  await page.waitForTimeout(1200);
  const st = await splitState(page);
  if (st.now !== 400 || st.text !== before.text || st.dragging) return `after: ${st.now}, ${st.text}, dragging ${st.dragging}`;
  if (Math.abs(st.widths[0] - before.widths[0]) > 0.5) return `Contacts is ${st.widths[0]}px, was ${before.widths[0]}px`;
  if (posts.length !== 0) return `${posts.length} saves`;
}, touch);

await check("Escape during a drag puts the splitter back and saves nothing, even at pointerup", async (page) => {
  const posts = await workspacePage(page);
  const before = await splitState(page);
  await mouseDrag(page, await pixels(page, 150), async () => {
    if ((await splitState(page)).now !== 550) throw new Error("the drag did not move it");
    await page.keyboard.press("Escape");
  });
  await page.mouse.move(before.widths[0] + 400, 10);
  await page.mouse.up();
  await page.waitForTimeout(1200);
  const st = await splitState(page);
  if (st.now !== 400 || st.text !== "Contacts 40%, Graph 60%" || st.dragging) return `after: ${st.now}, ${st.text}, dragging ${st.dragging}`;
  if (Math.abs(st.widths[0] - before.widths[0]) > 0.5) return `Contacts is ${st.widths[0]}px, was ${before.widths[0]}px`;
  if (posts.length !== 0) return `${posts.length} saves`;
  if (st.status) return `#status says ${JSON.stringify(st.status)}`;
});

await check("a drag stops where either pane would go under 16rem, and no share under 50", async (page) => {
  const posts = await workspacePage(page);
  await mouseDrag(page, -2000, () => page.mouse.up());
  let st = await splitState(page);
  if (st.widths[0] < 16 * st.rem - 1 || st.now < 50 || st.now !== st.min) return `left: Contacts ${st.widths[0]}px, share ${st.now}, min ${st.min}`;
  await mouseDrag(page, 4000, () => page.mouse.up());
  st = await splitState(page);
  if (st.widths[1] < 16 * st.rem - 1 || 1000 - st.now < 50 || st.now !== st.max) return `right: Graph ${st.widths[1]}px, share ${st.now}, max ${st.max}`;
  if (posts.length !== 2) return `${posts.length} saves for two drags`;
  if (Number(posts[1]["share.0"]) + Number(posts[1]["share.1"]) !== 1000) return `the shares ${JSON.stringify(posts[1])}`;
});

await check("saves go one at a time, in order, each against the version the one before wrote", async (page) => {
  const posts = await workspacePage(page, { status: 200, body: "", delay: 400 });
  const dx = await pixels(page, 50);
  await mouseDrag(page, dx, () => page.mouse.up());
  await mouseDrag(page, dx, () => page.mouse.up());
  await page.waitForTimeout(100);
  if (posts.length !== 1) return `${posts.length} saves in flight at once`;
  await page.waitForTimeout(900);
  if (posts.length !== 2) return `${posts.length} saves, not 2`;
  const got = posts.map((p) => [p["if-version"], p["share.0"]]);
  if (JSON.stringify(got) !== JSON.stringify([["1", "450"], ["2", "500"]])) return `saves ${JSON.stringify(got)}`;
});

await check("a refused save puts the layout back and says why once", async (page) => {
  await workspacePage(page, { status: 422, body: "refused: a share is under 50" });
  await mouseDrag(page, await pixels(page, 100), () => page.mouse.up());
  await page.waitForFunction(() => /not saved/.test(document.getElementById("status").textContent), null, { timeout: 3000 });
  const st = await splitState(page);
  if (st.status !== "The layout was not saved: refused: a share is under 50.") return `#status says ${JSON.stringify(st.status)}`;
  if (st.now !== 400) return `the splitter stayed at ${st.now}`;
  const field = await page.locator('form input[name="share.0"]').inputValue();
  if (field !== "400") return `the Layout form says ${field}`;
});

for (const mode of ["reject", "throw"]) {
  await check(`a hook that ${mode}s a save restores it and announces the failure once`, async (page) => {
    const posts = await workspacePage(page);
    await page.evaluate((mode) => {
      window.__said = [];
      new MutationObserver(() => window.__said.push(document.querySelector("#status").textContent))
        .observe(document.querySelector("#status"), { childList: true, subtree: true, characterData: true });
      window.ikigaiUiFetch = () => {
        if (mode === "throw") throw new Error("host refused");
        return Promise.reject(new Error("host refused"));
      };
    }, mode);
    await mouseDrag(page, await pixels(page, 100), () => page.mouse.up());
    await page.waitForFunction(() => /not saved/.test(document.querySelector("#status").textContent));
    const st = await splitState(page);
    if (st.now !== 400 || posts.length) return `value ${st.now}, ${posts.length} posts`;
    if (st.status !== "The layout was not saved: host refused.") return `status ${JSON.stringify(st.status)}`;
    const said = await page.evaluate(() => window.__said.filter((s) => s.includes("host refused")));
    if (said.length !== 1) return `announced ${said.length} times`;
  });
}

// A save made against a version that is no longer the latest (ledger #3954): a 409, so the
// splitter goes back, the page shows the latest layout, and #status says the one sentence.
await check("a save refused as a conflict shows the latest and says so once", async (page) => {
  await workspacePage(page, { status: 409, body: "This workspace changed in another window. Showing the latest; your last change was not saved." });
  await mouseDrag(page, await pixels(page, 100), () => page.mouse.up());
  await page.waitForFunction(() => /another window/.test(document.getElementById("status").textContent), null, { timeout: 5000 });
  await page.waitForTimeout(300);
  const st = await splitState(page);
  if (st.status !== "This workspace changed in another window. Showing the latest; your last change was not saved.") return `#status says ${JSON.stringify(st.status)}`;
  if (st.now !== 400) return `the splitter stayed at ${st.now}`;
});

await check("an aria-disabled splitter does nothing", async (page) => {
  const posts = await workspacePage(page);
  await page.locator(SPLITTER).evaluate((s) => s.setAttribute("aria-disabled", "true"));
  await page.locator(SPLITTER).focus();
  await page.keyboard.press("ArrowRight");
  await mouseDrag(page, await pixels(page, 100), () => page.mouse.up());
  await page.waitForTimeout(1200);
  const st = await splitState(page);
  if (st.now !== 400 || posts.length !== 0) return `value ${st.now}, ${posts.length} saves`;
});

// axe over the workspace mid-drag and after it, in light, dark and more contrast.
for (const mode of [
  { name: "light", media: { colorScheme: "light" } },
  { name: "dark", media: { colorScheme: "dark" } },
  { name: "more-contrast", media: { colorScheme: "light", contrast: "more" } },
]) {
  await check(`axe passes a workspace mid-drag and after it (${mode.name})`, async (page) => {
    await page.emulateMedia(mode.media);
    await workspacePage(page);
    const tags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"];
    const run = async (when) => {
      const r = await new AxeBuilder({ page }).withTags(tags).analyze();
      return r.violations.map((v) => `${when}: ${v.id} at ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
    };
    let found = [];
    await mouseDrag(page, await pixels(page, 100), async () => {
      found = found.concat(await run("mid-drag"));
      await page.mouse.up();
    });
    found = found.concat(await run("after"));
    if (found.length) return found.join("; ");
  });
}

await check("axe passes the expanded document comparison", async (page) => {
  await page.goto(site.base + "/text-diff.html");
  await page.locator("main summary").click();
  for (const colorScheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme });
    const result = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
    if (result.violations.length) return `${colorScheme}: ${result.violations.map((v) => v.id).join(", ")}`;
  }
});

// The comparison's native disclosure works with no page script, and long lines reflow.
{
  const context = await browser.newContext({ javaScriptEnabled: false, viewport: { width: 320, height: 800 } });
  const page = await context.newPage();
  try {
    await page.goto(site.base + "/text-diff.html");
    const summary = page.locator("main summary");
    if ((await summary.innerText()).trim() !== "10 unchanged lines") throw new Error("wrong folded count");
    for (let i = 0; i < 100 && !(await summary.evaluate((e) => e === document.activeElement)); i++) await page.keyboard.press("Tab");
    if (!(await summary.evaluate((e) => e === document.activeElement))) throw new Error("summary is not keyboard reachable");
    await page.keyboard.press("Enter");
    if (!(await page.locator("main details").evaluate((e) => e.open))) throw new Error("Enter did not open the disclosure");
    if ((await page.locator("main details th[scope=row]").count()) !== 10) throw new Error("folded lines missing");
    const captions = await page.locator("main table caption").allTextContents();
    if (captions.length !== 3 || new Set(captions).size !== 3 || await page.locator("table table").count()) throw new Error("expected separate, distinctly captioned tables");
    const line = page.locator("main details pre").first();
    if (!(await line.textContent()).startsWith("  \t") || await line.evaluate(e => getComputedStyle(e).whiteSpace !== "pre-wrap")) throw new Error("indentation lost");
    if (await page.locator("main pre").last().textContent() !== "\t<approved>") throw new Error("markup or tab changed");
    if (await page.locator("main pre").evaluateAll(lines => lines.some(e => e.scrollWidth > e.clientWidth))) throw new Error("a line scrolls sideways");
    if (await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth)) throw new Error("page scrolls sideways at 320px");
    console.log("ok   text diff: keyboard without script, folded lines and 320px reflow");
  } catch (e) {
    failures += 1;
    console.log(`FAIL text diff: ${e.message}`);
  }
  await context.close();
}

await browser.close();
await site.close();
console.log(`${failures} failure(s)`);

// Then each kind's role, name and state in Chromium's accessibility tree (axe/aria.spec.mjs,
// ledger #3550), by the @playwright/test this directory's lock pins. It runs from here, in the
// axe job's smoke step, because the workflow token cannot change .github/workflows; its own
// step there would read the same.
const here = fileURLToPath(new URL(".", import.meta.url));
const aria = spawnSync(
  process.execPath,
  [join(here, "node_modules/@playwright/test/cli.js"), "test", "-c", join(here, "playwright.config.mjs")],
  { stdio: "inherit", env: { ...process.env, AXE_SITE: resolve(dir) } },
);
if (aria.status !== 0) console.log(`FAIL accessibility-tree snapshots (axe/aria.spec.mjs): exit ${aria.status ?? aria.signal}`);
process.exit(failures === 0 && aria.status === 0 ? 0 : 1);
