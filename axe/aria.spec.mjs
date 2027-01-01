// What the browser exposes for each node kind (ledger #3550): its role, its accessible name
// and the state the kind's criterion promises, from Chromium's accessibility tree, before any
// real screen reader runs. A criterion's HEAR check says "I HEAR its name X and its role Y";
// this checks the name and the role Chromium hands to a screen reader, so a screen-reader job
// would only have to catch where a reader and the browser disagree.
//
// The expectations are derived from the per-kind criteria (`assets/criterion/{kind}.json`,
// ledger #3541/#3542): each one below names the kind whose html criterion it checks, and the
// first test holds the criterion's Role sentence to the ARIA role this file expects, so a
// criterion that changes its role fails here until the snapshot follows it. Names are the
// fixtures' labels (the gallery's and the elements' own examples); nothing else of a page's
// text is in a snapshot, and toMatchAriaSnapshot matches a template partially (children in
// order, unlisted ones ignored), so a new paragraph or a reworded hint does not fail it.
//
// Two things Playwright's snapshot does not carry are checked beside it: an accessible
// DESCRIPTION (a field's hint and error) with toHaveAccessibleDescription, and the disclosure's
// expanded state, which Playwright's role table leaves out for a native <summary> (it has no
// ARIA role in HTML-AAM): that is read from Chromium's own tree over CDP.
import { readFileSync } from "node:fs";
import { test, expect } from "@playwright/test";
import { serve } from "./serve.mjs";

const dir = process.env.AXE_SITE;
if (!dir) throw new Error("set AXE_SITE to the site directory (cargo run --example axe_site -- <dir>)");

// The ARIA role each kind's html criterion names, and the words of its Role sentence that say so.
const ROLES = {
  button: ["button", /^Button\./],
  link: ["link", /^Link\./],
  field: ["textbox", /text input/],
  choice: ["combobox, radiogroup", /^Combo box .*radio group/],
  option: ["option, radio", /^Option .*radio button/],
  form: ["form", /^Form\./],
  heading: ["heading", /^Heading, level 1 to 6/],
  text: ["paragraph", /^None \(text\); some screen readers say paragraph/],
  status: ["(none: text)", /^None \(text\)/],
  nav: ["navigation", /^Navigation landmark, and a list/],
  list: ["list", /^List, with its number of items/],
  table: ["table", /^Table, with its number of rows and columns/],
  group: ["region", /^Region \(a named section\)/],
  card: ["region, heading", /^Region \(a named section\), its title a heading/],
  "key-value": ["table", /^Table\./],
  "tag-list": ["list", /^List, with its number of tags/],
  image: ["img", /^Image \(graphic\)/],
  visual: ["figure, img", /^Image \(graphic\), in a figure/],
  disclosure: ["button (summary), expanded", /^Button \(disclosure\)/],
  meter: ["meter", /^Meter, with its value in its range/],
};

function criterion(kind) {
  const url = new URL(`../assets/criterion/${kind}.json`, import.meta.url);
  let sheet;
  try {
    sheet = JSON.parse(readFileSync(url, "utf8"));
  } catch {
    sheet = JSON.parse(readFileSync(new URL(`../assets/element/${kind}.json`, import.meta.url), "utf8"));
  }
  return sheet.criteria.find((c) => c.target === "html");
}

let site;
test.beforeAll(async () => {
  site = await serve(dir);
});
test.afterAll(async () => {
  await site?.close();
});

async function open(page, path) {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(site.base + path, { waitUntil: "load" });
  return errors;
}

test("each kind's criterion names the role this file checks", () => {
  for (const [kind, [, words]] of Object.entries(ROLES)) {
    const c = criterion(kind);
    expect(c, `${kind} has an html criterion`).toBeTruthy();
    expect(c.role, `${kind}'s criterion Role`).toMatch(words);
  }
});

test.describe("gallery", () => {
  test.beforeEach(async ({ page }) => {
    expect(await open(page, "/gallery.html")).toEqual([]);
  });

  test("heading and text: a heading with its level; a paragraph, not named", async ({ page }) => {
    await expect(page.getByRole("region", { name: "Text", exact: true })).toMatchAriaSnapshot(`
      - region "Text":
        - heading "Text" [level=2]
        - heading "Quarterly report" [level=2]
        - paragraph
    `);
  });

  test("status kind: plain text in #main, never a live region", async ({ page }) => {
    await expect(page.getByText("Saved.", { exact: true })).toMatchAriaSnapshot(`- paragraph: Saved.`);
    await expect(page.locator("#main").getByRole("status")).toHaveCount(0);
  });

  test("form, field and button: names from their labels, invalid state, hint and error as the description", async ({ page }) => {
    const input = page.getByRole("region", { name: "Input", exact: true });
    await expect(input).toMatchAriaSnapshot(`
      - region "Input":
        - form "Sign up":
          - heading "Sign up" [level=3]
          - textbox "Name"
          - button "Sign up"
        - textbox "Email" [invalid]
        - combobox "Size":
          - option "Small"
          - option "Large" [selected]
        - button "Save"
    `);
    // A field's hint, then its error, read after its label (the field criterion's Group).
    const email = input.getByRole("textbox", { name: "Email", exact: true });
    await expect(email).toHaveAccessibleDescription("Where the reply goes. An email address has an @ in it.");
    await expect(email).toHaveAttribute("aria-invalid", "true");
    await expect(input.getByRole("combobox", { name: "Size", exact: true })).toHaveAccessibleDescription(/^The size to ship\./);
    // A field with no hint and no error has no description, not an empty one read aloud.
    await expect(input.getByRole("textbox", { name: "Name", exact: true })).toHaveAccessibleDescription("");
  });

  test("link and nav: a link by its text; a named navigation landmark with a list of links", async ({ page }) => {
    await expect(page.getByRole("region", { name: "Navigation", exact: true })).toMatchAriaSnapshot(`
      - region "Navigation":
        - link "Help"
        - navigation "Site":
          - list:
            - listitem:
              - link "Home"
            - listitem:
              - link "About"
    `);
  });

  test("list, table and group: a named list, the table's caption and its column and row headers, a named region", async ({ page }) => {
    await expect(page.getByRole("region", { name: "Structure", exact: true })).toMatchAriaSnapshot(`
      - region "Structure":
        - list "Steps":
          - listitem
          - listitem
        - table "Totals":
          - caption: Totals
          - rowgroup:
            - row:
              - columnheader "Fruit"
              - columnheader "Count"
            - row:
              - rowheader "Apples"
              - cell "3"
        - region "Contact"
    `);
  });

  test("image and visual: an image by its alt; a chart's image in a figure named by its caption", async ({ page }) => {
    await expect(page.getByRole("region", { name: "Media", exact: true })).toMatchAriaSnapshot(`
      - region "Media":
        - img "A lighthouse at dusk"
        - figure "Sales rose every month from January to June.":
          - img "Sales by month"
    `);
  });

  test("the shell's status region: one, outside #main, polite", async ({ page }) => {
    // Empty, it is in the tree already (ledger #3565): visually hidden, never display:none, so a
    // reader that announces only a region it knew before the change hears the first sentence.
    const status = page.getByRole("status");
    await expect(status).toHaveCount(1);
    await expect(status).toBeEmpty();
    await expect(status).toMatchAriaSnapshot(`- status`);
    // ...and takes no room on the page while it says nothing.
    const box = await status.boundingBox();
    expect(box.width * box.height).toBeLessThanOrEqual(1);
    await expect(page.locator("#main #status")).toHaveCount(0);
    await expect(status).toHaveAttribute("id", "status");
    await expect(status).toHaveAttribute("aria-live", "polite");
  });
});

test.describe("elements", () => {
  test.beforeEach(async ({ page }) => {
    expect(await open(page, "/elements.html")).toEqual([]);
  });

  test("card, key-value, tag-list and meter: names and roles", async ({ page }) => {
    await expect(page.getByRole("region", { name: "Custom elements", exact: true })).toMatchAriaSnapshot(`
      - region "Custom elements":
        - region "Field notes":
          - heading "Field notes" [level=3]
          - list "Field notes links":
            - listitem:
              - link "Read the survey"
            - listitem:
              - link "Station map"
        - table "Gauge 14":
          - caption: Gauge 14
          - rowgroup:
            - row:
              - rowheader "Station"
              - cell "Mill Lane"
        - list "Topics":
          - listitem:
            - link "hydrology"
        - meter "Reservoir capacity (%)"
    `);
    // The meter's value in its range (the meter criterion's Role), as Chromium exposes it.
    const meter = page.getByRole("meter", { name: "Reservoir capacity (%)", exact: true });
    await expect(meter).toHaveJSProperty("min", 0);
    await expect(meter).toHaveJSProperty("max", 100);
  });

  test("disclosure: a button named by its summary, collapsed, then expanded once opened", async ({ page }) => {
    const details = page.locator("details.ui-disclosure");
    const summary = details.locator("summary");
    const ax = async () => {
      const cdp = await page.context().newCDPSession(page);
      const { nodes } = await cdp.send("Accessibility.getFullAXTree");
      await cdp.detach();
      const node = nodes.find((n) => !n.ignored && n.name?.value === "How often is the gauge read?" && n.role?.value !== "StaticText");
      if (!node) return null;
      const expanded = (node.properties || []).find((p) => p.name === "expanded");
      return { role: node.role.value, expanded: expanded ? expanded.value.value : undefined };
    };
    // Chromium's role for a <summary> is DisclosureTriangle: a screen reader says "button" (or
    // "disclosure triangle") with its expanded state.
    expect(await ax()).toEqual({ role: "DisclosureTriangle", expanded: false });
    await expect(details).toMatchAriaSnapshot(`- group: How often is the gauge read?`);
    await summary.click();
    expect(await ax()).toEqual({ role: "DisclosureTriangle", expanded: true });
    await expect(details).toHaveAttribute("open", "");
  });
});

test.describe("contact", () => {
  test("choice as radios: a radio group named by its legend, each radio by its label, one checked", async ({ page }) => {
    expect(await open(page, "/lens-contact-dashboard-light.html")).toEqual([]);
    await expect(page.locator("#main")).toMatchAriaSnapshot(`
      - region "The contact service at a glance":
        - heading "The contact service at a glance" [level=2]
        - form "Lens and facets":
          - radiogroup "Lens":
            - radio "contact-graph"
            - radio "contact-dashboard" [checked]
          - button "Show"
        - region "At a glance":
          - table "Nodes by type":
            - caption: Nodes by type
            - rowgroup:
              - row:
                - columnheader "Type"
                - columnheader "Count"
    `);
  });

  test("checkboxes: each named by its label, in the form whose label names their group", async ({ page }) => {
    expect(await open(page, "/lens-board-light.html")).toEqual([]);
    await expect(page.getByRole("form", { name: "Lens and facets", exact: true })).toMatchAriaSnapshot(`
      - form "Lens and facets":
        - radiogroup "Lens":
          - radio "demo-board" [checked]
        - 'checkbox "Status: Todo"'
        - 'checkbox "Status: Doing"'
    `);
  });
});

// The workspace splitter (ledger #3951): a focusable separator between the two children it sizes,
// named for them, its value the first child's share and said in words; before a drag, mid-drag
// and after it. Playwright's snapshot carries the role, the name and the order; the value, its
// range, the orientation and the panes it controls are read from Chromium's own tree over CDP.
// Chromium's tree leaves a separator's valuetext empty, so its words are read from the attribute.
test.describe("workspace", () => {
  const axSplitter = async (page) => {
    const cdp = await page.context().newCDPSession(page);
    const { nodes } = await cdp.send("Accessibility.getFullAXTree");
    await cdp.detach();
    const node = nodes.find((n) => !n.ignored && n.role?.value === "separator" && n.name?.value === "Resize Contacts and Graph");
    if (!node) return null;
    const prop = (name) => (node.properties || []).find((p) => p.name === name)?.value.value;
    const words = await page.getByRole("separator", { name: "Resize Contacts and Graph", exact: true }).getAttribute("aria-valuetext");
    return {
      value: node.value?.value,
      text: words,
      controls: prop("controls"),
      orientation: prop("orientation"),
      focusable: prop("focusable"),
      min: prop("valuemin"),
      max: prop("valuemax"),
    };
  };
  const layout = `
    - 'group "Side by side: Contacts, Graph"':
      - region "Contacts":
        - heading "Contacts" [level=2]
      - separator "Resize Contacts and Graph"
      - 'group "Stacked: Graph, Table"':
        - 'group "Tabs: Graph, Dashboard"':
          - 'tablist "Tabs: Graph, Dashboard"':
            - tab "Graph" [selected]
            - tab "Dashboard"
        - separator "Resize Graph and Table"
        - region "Table":
          - heading "Table" [level=2]
  `;

  test("the splitter: a focusable separator naming both sides, its value in words, before, mid-drag and after a drag", async ({ page }) => {
    await page.route((url) => url.href.includes("%3Aedit"), (route) => route.fulfill({ status: 200, body: "" }));
    expect(await open(page, "/workspace.html")).toEqual([]);
    const split = page.locator(".ui-split-row").first();
    const splitter = page.getByRole("separator", { name: "Resize Contacts and Graph", exact: true });
    await expect(splitter).toHaveAttribute("data-ui-splitter-ready", "");
    await expect(split).toMatchAriaSnapshot(layout);
    const before = await axSplitter(page);
    expect(before).toMatchObject({ value: 400, text: "Contacts 40%, Graph 60%", orientation: "vertical", focusable: true, controls: "pane-list pane-graph" });
    expect(before.min).toBeGreaterThanOrEqual(50);
    expect(before.max).toBeLessThanOrEqual(950);
    const box = await splitter.boundingBox();
    const room = await page.locator(".ui-split-row > .ui-share").evaluateAll((k) => k[0].getBoundingClientRect().width + k[1].getBoundingClientRect().width);
    const x = box.x + box.width / 2;
    const y = box.y + 40;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + room / 10, y, { steps: 5 });
    await page.evaluate(() => new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))));
    await expect(split).toMatchAriaSnapshot(layout);
    expect(await axSplitter(page)).toMatchObject({ value: 500, text: "Contacts 50%, Graph 50%", orientation: "vertical" });
    await page.mouse.up();
    await expect(split).toMatchAriaSnapshot(layout);
    expect(await axSplitter(page)).toMatchObject({ value: 500, text: "Contacts 50%, Graph 50%", orientation: "vertical" });
    await expect(splitter).toBeFocused();
    await expect(page.getByRole("status")).toMatchAriaSnapshot(`
      - status:
        - paragraph: "Contacts is now 50% wide."
    `);
  });
});

test("the status region says a refusal, naming the control", async ({ page }) => {
  expect(await open(page, "/home-auto.html")).toEqual([]);
  await page.getByRole("button", { name: "Load details", exact: true }).click();
  await expect(page.getByRole("status")).toMatchAriaSnapshot(`
    - status:
      - paragraph: "Load details: not found"
  `);
});

for (const javaScriptEnabled of [false, true]) {
  test.describe(`dependent fields with script ${javaScriptEnabled ? "on" : "off"}`, () => {
    test.use({ javaScriptEnabled });
    test("a keyboard can update the form and send several values and a secret name", async ({ page }) => {
      const posts = [];
      const draft = readFileSync(`${dir}/updated.html`, "utf8");
      await page.route("**/resolution/iri/**", async (route) => {
        posts.push(new URLSearchParams(route.request().postData()));
        const body = posts.length === 1
          ? (javaScriptEnabled ? draft.match(/<form [^>]*data-ui-form[^>]*>.*?<\/form>/s)[0] : draft)
          : "<p>Saved</p>";
        await route.fulfill({ contentType: "text/html", body });
      });
      await open(page, "/edit.html");
      const form = page.getByRole("form", { name: "Edit" });
      const source = form.getByRole("combobox", { name: "Source" });
      await expect(form.getByRole("textbox", { name: "Directory" })).toHaveCount(0);
      await source.focus();
      const key = (name) => page.keyboard.press(name);
      await key("p");
      await key("Tab");
      await key("f");
      await key("Tab");
      await key("Tab");
      await key("Tab");
      await expect(form.getByRole("button", { name: "Update fields" })).toBeFocused();
      await key("Enter");
      const read = form.getByRole("checkbox", { name: "Read files" });
      await expect(read).toBeVisible();
      expect(Object.fromEntries(posts[0])).toEqual({
        source: "public", kind: "folder", tags: "", key: "", _action: "update",
      });
      await expect(form.getByRole("textbox", { name: "Socket" })).toHaveCount(0);
      await source.focus();
      await key("Tab");
      await expect(read).toBeFocused();
      await key("Space");
      await key("Tab");
      await key("Space");
      await key("Tab");
      await key("Tab");
      await expect(form.getByRole("textbox", { name: "Directory" })).toBeFocused();
      await page.keyboard.type("docs");
      await key("Tab");
      const tags = form.getByRole("textbox", { name: "Tags" });
      await expect(tags).toHaveAccessibleDescription(/one value per line/);
      await page.keyboard.type("one");
      await key("Enter");
      await page.keyboard.type("two");
      await key("Tab");
      const secret = form.getByRole("combobox", { name: "Secret name" });
      await expect(secret).toBeFocused();
      await expect(secret).toHaveAccessibleDescription(/Never enter its value/);
      await key("b");
      await key("Tab");
      await key("Tab");
      await expect(form.getByRole("button", { name: "Submit" })).toBeFocused();
      await key("Enter");
      await expect(page.getByText("Saved")).toBeVisible();
      expect(Object.fromEntries(posts[1])).toEqual({
        source: "public", "rights.read": "on", "rights.add": "on", kind: "folder",
        directory: "docs", tags: expect.stringMatching(/^one\r?\ntwo$/), key: "backup_1", _action: "submit",
      });
    });
  });
}

test("updating the second form preserves labels and focus and announces once", async ({ page }) => {
  const draft = readFileSync(`${dir}/updated.html`, "utf8").match(/<form [^>]*data-ui-form[^>]*>.*?<\/form>/s)[0];
  await page.route("**/resolution/iri/**", (route) => route.fulfill({ contentType: "text/html", body: draft }));
  await open(page, "/edit.html");
  await page.evaluate(() => {
    window.updates = [];
    new MutationObserver((records) => {
      for (const record of records) {
        for (const node of record.addedNodes) window.updates.push(node.textContent);
      }
    }).observe(document.querySelector("#status"), { childList: true });
  });
  const form = page.getByRole("form", { name: "Edit" });
  await form.getByLabel("Source").selectOption("public");
  await form.getByLabel("Kind").selectOption("folder");
  await form.getByRole("button", { name: "Update fields" }).press("Enter");
  await expect(page.getByLabel("Directory")).toBeVisible();
  expect.soft(await page.evaluate(() => {
    const ids = [...document.querySelectorAll("[id]")].map((el) => el.id);
    return ids.filter((id, i) => ids.indexOf(id) !== i);
  })).toEqual([]);
  expect.soft(await page.locator("form input, form select, form textarea").evaluateAll(
    (fields) => fields.filter((field) => !field.labels.length).map((field) => field.name)
  )).toEqual([]);
  expect(await page.locator("form label").evaluateAll(
    (labels) => labels.every((label) => label.control?.form === label.closest("form"))
  )).toBe(true);
  await expect.soft(page.locator("form:focus-within")).toHaveId("ui-n.1");
  await expect(page.locator("#status")).toHaveText("Fields updated.");
  expect(await page.evaluate(() => window.updates)).toEqual(["Fields updated."]);
});

test("a group refusal describes and focuses the first checkbox", async ({ page }) => {
  await page.route("**/resolution/iri/**", (route) => route.fulfill({
    status: 400, contentType: "text/plain", body: "invalid argument `rights`: Select Update fields, then fill in Permissions.",
  }));
  await open(page, "/updated.html");
  await page.getByRole("button", { name: "Submit" }).press("Enter");
  const read = page.getByRole("checkbox", { name: "Read files" });
  await expect(read).toBeFocused();
  await expect(read).toHaveAttribute("aria-invalid", "true");
  await expect(read).toHaveAccessibleDescription(/Select Update fields, then fill in Permissions/);
});

for (const javaScriptEnabled of [false, true]) {
  test.describe(`one-line input with script ${javaScriptEnabled ? "on" : "off"}`, () => {
    test.use({ javaScriptEnabled });
    test("Enter updates without submitting", async ({ page }) => {
      await page.route("**/resolution/iri/**", (route) => route.fulfill({ body: "Updated" }));
      await open(page, "/updated.html");
      const request = page.waitForRequest("**/resolution/iri/**");
      await page.getByLabel("Directory").press("Enter");
      expect(new URLSearchParams((await request).postData()).get("_action")).toBe("update");
    });
  });
}
