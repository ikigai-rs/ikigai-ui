# Accessibility

What `ikigai-ui` shows people, the rules its output follows, how each rule is tested, and how to
report a barrier. It is not a conformance claim. ikigai-ui is the shared shell every ikigai UI
builds on, so what it guarantees, every page over it inherits; what a page puts inside the shell
is the host's to keep accessible.

| Field | Value |
|---|---|
| Target | WCAG 2.2 Level AA (UI conventions D13), for what this repository renders |
| Status | Evaluation in progress. No conformance claim. |
| Owner | the maintainers of this repository |
| Report a barrier | [a GitHub issue](https://github.com/ikigai-rs/ikigai-ui/issues/new) (see [Reporting a barrier](#reporting-a-barrier)) |
| Last reviewed | 2026-11-12 |

## What it shows people

- **The HTML face**: the shell (`urn:iki:ui:template:shell`: skip link, header with the theme
  chooser, `#main`, one status region), `tokens.css` and its palettes, `shell.js`, and the HTML
  every node kind and custom element renders to. The demo (`demo/`) and the static site
  `cargo run --example axe_site` writes are pages built from them.
- **The native face** (`gpui/`): GPUI 0.2.2 windows that draw the same screens, and the reader
  spike (`apps/reader`), a feed reader with an HTML and a native face.
- **The embedded 3D scene** (`scene`): a WebGPU canvas on the HTML face, always with a
  replacement in core kinds.
- **The support matrix** (`urn:iki:ui:support`): a page and JSON saying, per target, what each
  face renders and its accessibility tally, and what each face loses (`loses`). Its `emacs`
  column describes a renderer outside this repository (ikigai-emacs), whose own tests hold it
  to its descriptor (`status`). What that face emits is
  that repository's, and no criterion is written for it here yet, so its column says "No
  criteria".
- **Documentation**: this file, the READMEs and the README's screenshots (`docs/screenshots/`).

## The rules its output follows

### The shell

- **Contrast.** Text 4.5:1; component borders (`--line`) and the focus ring 3:1, in light and
  dark; decorative rules (`--rule`, exempt from SC 1.4.11) at least 1.3:1; 7:1 for every pair in
  high contrast. No color outside the palette tables, and every `var(--x)` is defined. A palette
  a host rebinds is parsed as a table and held to the same floor before either face draws with it:
  a value that is not `#rrggbb`, an unknown token or a pair below its floor is refused, naming it.
- **Landmarks.** A skip link, one `<header>`, one `<main id="main" tabindex="-1">`, one status
  region (`#status`, `role="status" aria-live="polite"`).
- **One live region.** An in-place note has no role; its control points at it with
  `aria-describedby` (removed when the note goes), and `#status` says the sentence, naming the
  control. Empty, `#status` is visually hidden but stays in the accessibility tree (never
  `display: none`), so a reader that announces only a region it already knew hears the first
  sentence (ledger #3565).
- **Focus after a swap.** A swap into `#main` focuses its first heading; a swap that took the
  focused element never leaves focus on `<body>`; on a page nobody has focused, a poll or a lazily
  loaded region leaves focus on `<body>` and the scroll where it was.
- **Refusals as text, in place** (PR 68). A 403 marks its control `aria-disabled` alone, never
  `disabled`: it stays in the tab order, announces as unavailable, is described by the refusal
  note, and the shell blocks its activation (a click, Enter, Space, a form submit it would make,
  any request htmx would send for it). Markup in a refusal is text. Quiet elements never announce.
- **Reconnecting** (ledger #3810). While a GET is retried through a `502`, `503`, `504` or no
  answer, `#status` says "Reconnecting…" once, politely (no `role="alert"`), not once per
  attempt, and focus does not move. On success it is cleared; after the limit it is replaced by
  the error note's sentence, announced the same way as any refusal's.
- **Live views** (D9). A refetch never announces, leaves no note, and keeps focus where it was,
  inside the view or not. A refused live stream is said once in the status region; an accepted
  one says nothing.
- **The theme chooser.** In every page's header (the shell's, `urn:iki:ui:theme-chooser:{theme}`,
  for a page composed over the shell without `Pages` too): a visible "Theme" label on a native
  select, its four choices in words (Auto (system), Light, Dark, High contrast), reached and
  changed from the keyboard. A change applies at once; with no script its Apply button reloads
  the page with `theme=`. The choice is kept in this browser only (`localStorage`,
  `ikigai-ui:theme`; auto keeps nothing), shown by the chooser and held across a reload; it
  reaches the server only as `theme=` when the form is submitted with no script. The chooser is
  drawn with `--fg` on `--bg` and a `--line` border, pairs the floor already holds.
- **Media preferences.** `prefers-color-scheme` and `prefers-contrast: more` choose the palette
  when the theme is auto; `prefers-reduced-motion: reduce` turns off animation, transitions and
  smooth scrolling.
- **Target size.** Navigation links are at least 24 px (SC 2.5.8).
- **Moving between panes** (ledger #3956). On a workspace, the "Panes" list always works. With the
  script, Alt+Shift+Arrow Right and Alt+Shift+Arrow Left (Option+Shift on a Mac) move focus to the
  heading of the next and the previous shown pane, wrapping; the "Panes" list says so in words.
  The keys use modifiers, so SC 2.1.4 does not apply; a text field keeps them (they select by word
  there on macOS); nothing is said in `#status` and nothing is saved.

### Kinds and custom elements on the HTML face

- **Custom elements** (PR 23) reach assistive technology only as the core kinds they expand
  into, never as markup of their own: no face claims `card`, `key-value` or `tag-list` natively.
  Expanded, a `card` is a `<section>` named by its title (`aria-label`) with a real heading at its
  `level`, its body a `<p>` and its links a named `<ul>` of `<a>`; a `key-value` is a `<table>`
  whose `<caption>` names it and whose terms are `<th scope="row">` row headers, so each value is
  announced with its term; a `tag-list` is a `<ul>` named by its label (`aria-label`), each tag a
  list item, a link when it has one. With no definition readable, the element is one `<p>` of its
  `fallback` text, with no heading, table or list semantics and none of its links or children.
- **`meter`** (PR 59). Native: a `<meter>` with a `<label for>` matching its unique node-path
  `id`; value, min/max, low/high and optimum are numeric attributes (defaults: 0, 1, min, max,
  midpoint), so the browser exposes meter semantics and the range and value. Visible text also
  states the original value, bounds, thresholds, optimum and assessment; a reading beyond the
  range stays explicit in text even though the bar clamps. Expanded (native off in the
  descriptor): an ordinary paragraph, "{label}: {value} of {max}", with no meter role or
  thresholds implied. With the definition unavailable, the ordinary ladder uses a supplied
  core-kind replacement, else the required fallback text, carrying only their core-kind semantics.
- **`disclosure`** (PR 42). Native: a `<details class="ui-disclosure">` whose `<summary>` is the
  summary line, with `open` only when the model's initial `open` is true; the browser gives the
  summary its button role and expanded or collapsed state, toggles it by Enter, Space and
  pointer, with no script and no ARIA written; the body is in the tab order and the accessibility
  tree only while open. Expanded: a `<section>` named by the summary (`aria-label`) with the
  summary as a real heading at its `level` and the body always shown.
- **The embedded 3D scene** (PR 41) is never the only form of what it shows: a `scene` without a
  `replacement` is refused, and the replacement (the gallery's: a table with a row per edge of the
  graph, row headers on the subject) is the accessible form. On the HTML face it is always on the
  page, after the canvas, and the caption links to it ("The same graph as text"); a face with no
  3D, a browser with no WebGPU and a page with no script show it in the scene's place, and the
  canvas stays `hidden` (out of the accessibility tree) until it has drawn. The drawn canvas is
  focusable (`tabindex="0"`, `role="application"`, `aria-roledescription="3D scene"`), its
  `aria-label` names the scene and its keys; arrow keys orbit, `+`/`-` zoom, `N`/`Shift+N` select
  the next or previous node, `Escape` clears; the mouse does the same (drag, wheel, click). The
  selection ("Selected topic (PropertyValueSpecification): 3 out, 1 in.") is said in `#status`.
  The scene moves only when the viewer moves it, so `prefers-reduced-motion` needs nothing more.

### The native (GPUI) face

- It draws only with the palettes, read as `urn:iki:ui:palette:{name}` through the kernel: light,
  dark and high contrast, `auto` following the window's light or dark appearance live. No color is
  written in `gpui/src`, and every pair it draws (`fg`, `muted`, `accent`, `danger` on `bg`;
  `accent-fg` on `accent`; `line`, `rule`, `focus` on `bg`) is one `PAIRS` holds.
- Custom elements expanded draw the same group, heading, table (rows of cells) and list as the
  HTML face. `meter` native is a noninteractive palette bar (accent on surface, warn for a
  suboptimal region, danger for the region farthest from optimum or a value beyond the bounds)
  with a line border and an inset, beside the same visible reading, bounds, thresholds, optimum
  and assessment as HTML: color only reinforces words (SC 1.4.1), and it adds no tab stop.
  `disclosure` native is one focusable control in the window's tab order, toggled by Space, Enter
  or pointer, its state (▸ closed, ▾ open) held by the window, not the model; open, its body's
  controls follow it in the tab order, closed, they leave it.
- Links: `/page/{name}` loads the screen `{name}` through the host's kernel; a name that is not a
  screen name, or one the kernel has no screen for, is refused in words and the screen shown
  stays. A window holds the keyboard focus when it opens and after each screen loads, so Tab
  reaches the first link or control without a click.
- **The reader spike** (PR 43). Feeds: a level-1 heading "Public feeds" and a list named "Public
  feeds" of links, one per public feed, named by the feed's label. A feed: a "Back" nav ("All
  feeds"), the feed's label as the level-1 heading, then a list named "Entries, newest first",
  each entry a group named by its title with a level-2 heading, its date as text and a link "Read
  {title}". An entry: a "Back" nav ("Back to the feed", "All feeds"), its title as the level-1
  heading, its date, and its Markdown as headings, text, lists and `https:` links only (raw HTML
  and other schemes dropped). Keyboard path: Tab reaches each feed link, Enter opens it; in a
  feed, Tab passes "All feeds" to each "Read" link, Enter opens the entry; in an entry, Tab to
  "Back to the feed" and Enter returns.

### Per-kind acceptance criteria

Every node kind (`urn:iki:ui:criterion:kind:{kind}:target:{html,gpui}`, linked from the kind's
descriptor) and the elements `card`, `key-value`, `tag-list`, `disclosure` and `meter`
(`urn:iki:ui:criterion:element:{element}:target:{html,gpui}`) has a criterion per face (PRs 65
to 67): what the face emits, its keys, what a screen reader announces (Name, Role, Group, State)
and its SEE and HEAR checks. `meter`'s and `scene`'s html criteria are written from this file
(the rules above), which neither third-party source covers. The gpui criteria are desktop-native
ones (PR 66), our own, drawn from Apple's accessibility guidelines and AppKit roles, Windows UI
Automation's control types, AT-SPI's roles and states, GNOME's keyboard guidelines and AccessKit's
roles, with what VoiceOver, Narrator and Orca should announce once there is a tree. GPUI 0.2.2
exposes no tree, so every gpui HEAR check is `blocked` by the toolkit, and so are the settings it
does not report (system text size, platform high contrast, a magnifier following focus).

ikigai-ui relies on all of them: it is where they are defined and the face that renders them. The
support matrix's accessibility column is the per-kind summary: for each target and kind or
element, the SEE checks a test verifies of all of them, those blocked by the toolkit, and the HEAR
checks no test verifies. On main today it counts, summed over the 16 kinds and 5 elements:

| Target | SEE checks | with a test | blocked by the toolkit | HEAR checks, untested |
|---|---|---|---|---|
| html | 124 | 103 | 0 | 53 |
| gpui | 161 | 18 | 49 | 31 |

The column counts every HEAR check as untested, because the matrix records no screen-reader
result. Eight of the 53 html HEAR checks have been heard, in the informational `voiceover` job
(below): the first of `button`, `link`, `field`, `heading`, `list`, `table` and `meter` pass,
and `disclosure`'s first fails. The other 45 are untested.

The html SEE checks with a test are held by `tests/criterion.rs` on every node of their kind on
the gallery and elements screens: the element or attribute emitted, native focusability or none,
the 3px `:focus-visible` ring, the accessible name (from its text, `<label for>`,
`aria-labelledby` or `aria-label`), the heading level, the content as text, a table's caption and
scoped headers, a list's items, an image's alt, an option's value, a status that is no live
region, a disclosure's open state, a meter's range, a scene's hidden canvas and linked
replacement, the hint and error in `aria-describedby`, `aria-required` and `aria-invalid`, and no
`px` font sizes. The 21 without a test are each kind's 400% zoom check. The gpui SEE checks with a
test (tab order and toggles) are in a window test CI does not run (below).

## How it is tested

Every named check has a result: Pass, Fail or Blocked, with evidence. A Pass covers only the
stated check, not overall accessibility. Each Pass below was run on main at a60eb0e on
2026-11-12: the cargo tests locally (`cargo test --workspace`, cargo 1.99.0, Linux, all passed)
and in CI's `ci / fmt · clippy · test` job; the browser checks in CI's `axe (WCAG 2.2 AA)` job
([run 43319333090](https://github.com/ikigai-rs/ikigai-ui/actions/runs/43319333090)), Node 22,
Playwright 1.64.0 and axe-core 4.13.0 (`@axe-core/playwright` 4.13.0, pinned in
`axe/package-lock.json`), headless Chrome for Testing 156.0.8078.4. CI repeats both on every pull
request and every push to main. A historical run CI does not repeat is Blocked, with its date.
The screen-reader checks were run separately, in CI's informational `voiceover` job on pull
request 99 at 472f046 on 2026-11-27, three times: run 46011867849, attempts
[1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3), each one `1 passed`, all eight checks in one VoiceOver
session (`voiceover/hear.spec.mjs`), each with the result recorded below. The commit after
472f046 only touches this file. The first, `button`'s alone, was heard before that on main at
2a72d63 ([run 45764115337](https://github.com/ikigai-rs/ikigai-ui/actions/runs/45764115337)).
Both used real VoiceOver on GitHub's `macos-15-arm64` image, macOS 15.8.2 (image
20261118.0550.1 for 2a72d63 and attempt 1, 20261123.0558.1 for attempts 2 and 3), driven by Guidepup 0.40.0 (`@guidepup/playwright` 0.21.0, `@guidepup/setup`
0.29.3, pinned in `voiceover/package-lock.json` and the workflow), with Playwright 1.64.0's
WebKit 27.2 and Node 24.

| Check | Result | Evidence |
|---|---|---|
| Palette contrast floors, light, dark and high contrast | Pass | `tests/palettes.rs`, through ikigai-a11y, over the palette tables. Covers every pair in the tables; not a host's own CSS. |
| No color outside the palettes; every `var(--x)` defined | Pass | `tests/palettes.rs`, the test kit's lints. |
| A rebound palette held to the floor, or refused naming the value | Pass | `tests/palettes.rs` (rebound palettes through `tokens.css`), `gpui/src/theme.rs` unit tests. |
| `prefers-color-scheme` and `prefers-contrast: more` pick the palette | Pass | `tests/palettes.rs` (the media rules and their order in `tokens.css`); axe in light, dark and more-contrast media (below). |
| `prefers-reduced-motion: reduce` rule | Pass | `tests/pages.rs` holds `tokens.css` to its snapshot, rule included. Covers the rule's presence only: no test emulates the setting and observes motion. |
| Landmarks and one status region | Pass | `tests/pages.rs` (`the_shell_has_its_landmarks_and_one_status_region`). |
| In-place notes and the one live region | Pass | `tests/shell.rs`; `axe/shell-smoke.mjs` in Chromium. |
| Focus after a swap, a poll and a lazy load | Pass | `axe/shell-smoke.mjs` in Chromium (five checks). Scripted focus; not a person's keyboard pass. |
| A 403 leaves its control focusable, `aria-disabled` and inert (PR 68) | Pass | `axe/shell-smoke.mjs`, "a 403 leaves its control focusable, aria-disabled, and inert; markup in a refusal is text". |
| A GET rides out a 502, 503, 504 or no answer; "Reconnecting…" said once, politely, focus kept; POST never resent | Pass | `axe/shell-smoke.mjs` (seven retry checks, ledger #3810). Scripted in Chromium; not what a screen reader says. |
| Live views refetch quietly, keep focus; a refused stream said once | Pass | `axe/shell-smoke.mjs` (ten live-view checks). |
| Theme chooser: label, choices in words, keyboard, no-script Apply, kept in this browser | Pass | `tests/pages.rs` (snapshots in each theme), `tests/chooser.rs`, `axe/shell-smoke.mjs` (four chooser checks). |
| Automated checker: axe, WCAG 2.0, 2.1 and 2.2 A and AA rules | Pass | `axe/check.mjs`: 63 pages (every demo page in every theme, the gallery, elements and lens pages, the preferences page, the debugger's pages, and each of the demo's four ui-configs' entry screens, `/config-{default,compact,simplified,focus}.html`) x 3 media settings, 0 failures ("63 page(s) x 3 media settings, 0 failure(s)", the `axe` job on PR 124, [run 51379135592](https://github.com/ikigai-rs/ikigai-ui/actions/runs/51379135592)), under the door default CSP. Includes axe's target-size rule (SC 2.5.8). axe finds only what rules can find. |
| Accessibility tree: each kind's role and name (PR 69) | Pass | `axe/aria.spec.mjs` (`toMatchAriaSnapshot`), 14 tests passed, run at the end of `axe/shell-smoke.mjs`. Covers Chromium's tree for buttons, links, fields with hint-then-error descriptions, the radio group, checkboxes, the table, card, key-value, tag-list, meter, image, figure, disclosure's expanded state and `#status`; each expectation derived from its kind's html criterion. Not what a screen reader says. |
| Workspace splitter: pointer and keyboard resize (ledger #3951, SC 2.1.1, 2.5.2, 2.5.7, 2.5.8) | Pass | `tests/workspace.rs` (the separator's markup; a `resize` edit moves shares only; the "Layout" form is a resize edit). `axe/shell-smoke.mjs` (fourteen checks): a focusable `role="separator"` with its value in words and a 24px target; a stacked split's horizontal splitter by Up, Down and a vertical drag; arrows by 1%, Shift by 10%, Home and End to either minimum, one save a second after the last key or on blur, nothing in `#status`; a mouse drag and a touch drag (Chromium touch input) resizing live and saving one edit at the end with the same shares as the keys; Escape and `pointercancel` putting it back with no save; the 16rem minimum; saves one at a time, each against the version the one before wrote; a refused save put back and said once; an `aria-disabled` splitter inert; axe mid-drag and after in light, dark and more contrast. `axe/aria.spec.mjs`: the separator in Chromium's tree before, mid-drag and after. Chromium leaves a separator's `valuetext` out of its tree, so what a screen reader says for it is not checked; no person's keyboard or screen-reader pass yet. |
| Workspace page: reflow at 320 CSS px, the tab list's keys, hidden fields (ledger #3967, SC 1.4.10, 2.1.1, 2.4.3, 1.3.1) | Pass | `axe/workspace.spec.mjs`, over the demo door's `/workspace/{iri}` (run by `scripts/screenshots.sh`, so in the `screenshots` job): at 320 CSS px no horizontal scroll, nothing past the right edge, the panes in one column in the "Panes" list's order, no splitter, the tab list kept and working; at 1000 px the same page side by side (so the check tells them apart); one tab in the tab order, Right and Left (wrapping), Home and End moving focus and showing that tab's panel, the others hidden; a "Panes" link into a hidden pane showing its tab on the same page. `tests/workspace.rs`: the Layout form's `op` and `if-version` are bare hidden inputs, with no label naming no control. Screenshots of the page in light, dark and more contrast (`docs/screenshots/workspace-*.webp`). No person's keyboard or screen-reader pass yet. |
| Workspace selection: selection links and boosted selection (ledger #3955, SC 2.4.3, 2.4.4, 3.2.2, 4.1.3) | Pass (scripted); a person's keyboard and screen-reader pass not yet done | `demo/tests/door.rs` (`a_selection_link_is_a_get_of_the_workspace_with_the_role_changed`): in a pane that emits a role, each result link is a link to the same workspace with `select.{role}=` changed, the resource's home beside it as "Open" (named "Open {label}"), and with no script following it is a GET of the whole workspace. `axe/selection.spec.mjs` over the demo door's selection workspace: by keyboard (Enter) and by a single pointer click, every pane that follows the role is swapped, the emitting pane too when it follows the role (so the page matches the no-script GET), and a pane that does not follow it keeps its element; the address is pushed; focus stays on the activated link, moved to the same link (role and IRI) in its pane's new section; `#status` says one polite sentence ("email selected. Parts and Part now show it.", the label without "(selected)") and nothing else is announced; Back and Forward move the following panes, keep focus on the selection link that had it and say nothing; the same link with JavaScript off loads the whole workspace; axe after a boosted selection in light, dark and more contrast. No screen reader has heard the sentence. |
| Workspace rearrange and tabs: the "Pane" menu, drag and drop, tab order (ledger #3952, SC 2.1.1, 2.4.3, 2.5.7, 1.3.2, 4.1.3, 1.4.10, 1.4.11) | Pass (scripted); a person's keyboard and screen-reader pass not yet done | `tests/workspace.rs`: each of the five places and a reorder as an edit, the bounds not offered and refused in words, every pane's "Pane" menu of edit forms (their fields are the edit a drag sends), its `<details>` markup and drop places. `demo/tests/door.rs`: a move and a reorder posted as the menu posts them with no script each write a version that a second viewer's next read shows, DOM order and "Panes" list matching; a stale `if-version` writes nothing. `axe/rearrange.spec.mjs` over the demo door: the menu by keyboard alone; the same move by a pointer drag onto a target labelled in words, writing the same atom; Escape and a drop off any target send nothing; a place the pane does not offer is not shown; a tab dragged and "Move tab earlier" write the same order; focus on the moved pane's heading and one `#status` sentence after each; no horizontal scroll at 320 px with the menu open and after a move; axe after a move, mid-drag and at 320 px in light, dark and more contrast; screenshots of the drop target in those and forced colors (the `screenshots` artifact). The menu is a native `<details>` disclosure, not `aria-haspopup`: it holds forms, not menu items. |
| Workspace pane keys: next and previous pane by keyboard (ledger #3956, SC 2.1.1, 2.1.4, 2.4.3, 3.2.1) | Pass (scripted); a person's keyboard and screen-reader pass not yet done | [Run 46214843325](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46214843325) at 760e3db, `screenshots` job (7 passed, with the other workspace specs: 25 passed). `axe/panes.spec.mjs` over the demo door (run by `scripts/screenshots.sh`, so in the `screenshots` job): the "Panes" list says "Next pane: Alt+Shift+Arrow Right. Previous pane: Alt+Shift+Arrow Left."; from the page, Alt+Shift+Arrow Right focuses Contacts' heading, then Dashboard's, wrapping, and Left goes back; a hidden tab's pane is not a stop, and is once its tab is shown; from a "Panes" link, the first pane after it or the last; on a tab, the tab is not switched; a number field keeps the keys; a maximized workspace has one stop; nothing in `#status`, no request, the address unchanged; axe with a pane heading focused in light, dark and more contrast. In Chromium only, with Playwright's synthesized keys. |
| Workspace pane keys, heard: VoiceOver says each pane's heading as Option+Shift+Right moves to it | Pass | `voiceover/workspace.spec.mjs` ("next pane"), run 46214843325 at 760e3db, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46214843325/attempts/1) and [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46214843325/attempts/2), in the informational `voiceover` job (in attempt 1 the maximize check before it could not Tab to Maximize Contacts; attempt 2 passed all four): pressed with VoiceOver's own keys from the page, VoiceOver said "heading level 2 Contacts Contacts region", then "heading level 2 Dashboard Dashboard region" (the `voiceover` artifact, `spoken-next-pane-last-phrases.json`). Matched by pattern. One reader (VoiceOver, macOS 15) in WebKit, scripted: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| Workspace pane keys: a person's keyboard and screen-reader pass of the demo's fixture workspace | Blocked | Nobody has run it yet. What to run: `cargo run -p ikigai-ui-demo -- 127.0.0.1:8080` and open `/workspace/urn:iki:ui:workspace:person:urn:person:demo:name:contacts`; with the keyboard alone, and again with a desktop screen reader (VoiceOver in Safari; NVDA or JAWS in Firefox or Chrome, in browse mode and focus mode), check that the "Panes" list's sentence is read with the list, that Alt+Shift+Arrow Right and Left (Option+Shift on a Mac) reach Contacts and Dashboard (and Table once its tab is shown) and say each pane's region and heading, that the browser and the reader take neither key, that focus is always visible and never hidden by a header, and that the keys do nothing in the Layout form's fields. Record the result here (Pass or Fail), with the date, the browser, the reader and their versions.
| Custom elements expand to core kinds; fallback text | Pass | `tests/element.rs` (expanded and fallback HTML held to `tests/snapshots/elements-*.html`, the support matrix), `gpui/tests/worker.rs` (the native face receives only kinds it draws), axe over `/elements.html`. |
| `meter`, HTML native and expanded | Pass | `tests/element.rs`, `tests/snapshots/meter-{native,defaults,expanded}.html`, `tests/meter.rs`, axe over `/elements.html`. |
| `disclosure`, HTML native and expanded | Pass | `tests/element.rs`, `tests/snapshots/disclosure-{native,expanded}.html`, `axe/aria.spec.mjs` (collapsed, then expanded). |
| A scene needs a replacement; the replacement shows with WebGPU absent or no script | Pass | `tests/scene.rs`; `axe/shell-smoke.mjs` (CI's browser had no WebGPU adapter: "checked the absent path"). |
| The drawn scene canvas: focus, keys and the selection in `#status` | Blocked | CI's headless Chromium has no WebGPU adapter, so `axe/shell-smoke.mjs` takes the absent path. The drawn path has been checked by hand in Safari and Chrome; the date and browser versions were not recorded, and the check is not repeated. |
| Per-kind criteria: shape, sources, gpui HEAR blocked by the toolkit | Pass | `tests/criterion.rs` (9 tests: the sheets and the closed shape agree, no gpui source is MagentaA11y's or atomica11y's, every gpui HEAR check blocked, no html check blocked). |
| html SEE checks with a probe (103 of 124) | Pass | `tests/criterion.rs` (`every_see_check_holds_on_the_gallery_html`, HTML parsed by scraper, CSS by cssparser, PR 70; `a_broken_face_fails_its_probes`). On the gallery and elements screens only. |
| Support matrix accessibility column | Pass | `tests/criterion.rs` (`the_support_matrix_counts_verified_see_and_untested_hear_checks`). |
| Reader spike screens through the HTML face; Markdown sanitizing | Pass | `apps/reader/tests/reader.rs`. Locally it needs a umask that leaves its temporary directory unwritable by others (`umask 022`): under `umask 0002` two tests refuse the state key's directory, as the host is meant to. |
| Native face draws only palette colors | Pass | `gpui/tests/palette_source.rs` (`no_color_is_written_in_the_native_face`), `tests/palettes.rs` (every drawn pair in `PAIRS`). |
| Native windows: themes, keyboard paths, focus on open, `meter` bar, `disclosure` toggle, links | Blocked | `gpui/src/native.rs` window tests and `apps/reader/tests/window.rs` are macOS-only and CI's `macos` input is off (the job is skipped). Recorded as passing locally on macOS (`gpui/README.md`, "Verification"), and on Linux (lawnboy) with GPUI's `test-support` taken on 2026-11-12 (PRs 58 and 67); not run for this review, and CI does not repeat them. |
| gpui SEE checks with a probe (18 of 161) | Blocked | `gpui/src/native.rs` (`every_gpui_see_check_with_a_probe_holds`), a macOS-only window test: passed on Linux with `test-support` taken on 2026-11-12 (PR 67); no CI job runs it. |
| gpui SEE checks with no probe and not blocked (94 of 161): display scale, the explicit high-contrast theme, what is drawn | Blocked | No test verifies them; nobody has checked them on a real window for this review. |
| 400% zoom and reflow (SC 1.4.4, 1.4.10) | Blocked | Each kind's 400% zoom check has no probe, and no browser run at 320 CSS px or 400% zoom is part of CI. |
| Real native windows looked at | Blocked | Looked at on macOS by hand, and on Linux (X11 under Xvfb, Wayland under weston, lawnboy) on 2026-11-12 for text and theme only (`gpui/README.md`, "Verification"). Never on Windows or FreeBSD; nobody has driven a real keyboard, IME or appearance change on Linux or Windows. |
| Manual keyboard | Blocked | The keyboard checks above are scripted. No person has done a keyboard pass of the HTML face for this review. |
| `button`'s first html HEAR check: "WHEN I Tab to the button with a desktop screen reader … I HEAR its purpose is clear and I HEAR it identify its role of button" | Pass | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): by Tab (VoiceOver following focus), the gallery's button said "Sign up button". Also passed on main at 2a72d63 ([run 45764115337](https://github.com/ikigai-rs/ikigai-ui/actions/runs/45764115337)), by Tab and by VoiceOver's cursor. Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| `link`'s first html HEAR check: "WHEN I Tab to the link with a desktop screen reader … I HEAR its purpose is clear and I HEAR it identify itself as a link" | Pass | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): the gallery's "Help" link said "link Help". Reached by Option+Tab, not Tab: WebKit, like Safari with "Press Tab to highlight each item" off (its default), stops Tab at form controls only; 80 Tabs in run 45879605406 cycled Theme to Save and never met a link. Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| `field`'s first html HEAR check: "WHEN I Tab to the input with a desktop screen reader … I HEAR its purpose is clear and I HEAR it identify itself as its input type" | Pass | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): by Tab, the gallery's Name input said "Name edit text" (and its form, "Sign up form"). Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| `heading`'s first html HEAR check: "WHEN I move by headings with a desktop screen reader … I HEAR the heading's text and I HEAR it identify itself as a heading at its level" | Pass | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): by VoiceOver's next-heading command (VO-Command-H), the gallery's h2 said "heading level 2 Structure". Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| `list`'s first html HEAR check: "WHEN I reach the list with a desktop screen reader … I HEAR its name, the role of list and how many items it has" | Pass | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): by VoiceOver's next-list command (VO-Command-X), the gallery's list said "list Steps 2 items". Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| `table`'s first html HEAR check: "WHEN I reach the table with a desktop screen reader … I HEAR its caption and its number of rows and columns" | Pass | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): by VoiceOver's next-table command (VO-Command-T), the gallery's table said "Totals table 2 columns, 2 rows": the test pins 2 rows and 2 columns, what `assets/example/table.json` holds. Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| `disclosure`'s first html HEAR check: "WHEN I Tab to the summary with a desktop screen reader … I HEAR its text, a button role and collapsed or expanded" | Fail | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): by Tab, the elements screen's `<details>` summary said "How often is the gauge read? collapsed summary": its text and state, but the role VoiceOver gave it in WebKit is "summary", not button. The test holds this check to a heard Fail: it asserts the summary was reached, its text and state were heard and only the role was not, so the job goes red if VoiceOver starts saying a button, or if the Fail stops resting on what was heard. Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| `meter`'s first html HEAR check: "WHEN I reach the meter with a desktop screen reader … I HEAR its label, the role of meter and its value" | Pass | `voiceover/hear.spec.mjs`, run 46011867849 at 472f046, attempts [1](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/1), [2](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/2) and [3](https://github.com/ikigai-rs/ikigai-ui/actions/runs/46011867849/attempts/3): by VoiceOver's cursor (VO+Right; it has no find command for meters), the elements screen's meter said "82, suboptimal value Reservoir capacity (%) level indicator": VoiceOver's word for the meter role is "level indicator". Matched by pattern, not VoiceOver's exact wording; what it said for each check is in the run's `voiceover` artifact (`checks.json`, `spoken.json`). One item, one reader (VoiceOver, macOS 15), one browser (WebKit) and one OS image: not NVDA, JAWS or a mobile reader, and not a person's pass. |
| The `voiceover` job (`.github/workflows/ci.yml`, ledgers #4278 and #4279) | Informational | Runs on every pull request and every push to main, with `continue-on-error: true`, no retries and a 30-minute limit. It is never a required check and must never be made one. A red run usually means macOS or VoiceOver changed, not that the face regressed. The blocking accessibility-tree check stays `axe/aria.spec.mjs` in the `axe` job. |
| Screen reader, every other check | Blocked | Apart from the eight first html HEAR checks above, no screen reader has been used for this review, so 45 of the 53 html HEAR checks are untested. The native face cannot be heard at all: GPUI 0.2.2 exposes no accessibility tree, so every gpui HEAR check (31) is blocked by the toolkit. |
| Screen magnifier | Blocked | No magnifier has been used on either face. GPUI 0.2.2 does not report focus to one (blocked by the toolkit). |
| Speech input | Blocked | No speech-input software has been used on either face. |
| Switch access | Blocked | No switch-access software has been used on either face. |
| Braille display | Blocked | No braille display has been used on either face. |

## Known limitations

- **A page that fixes its theme.** On a page composed over the shell whose binding writes
  `theme=auto` on its own line, the chooser's no-script Apply asks for the page with `theme=` and
  the host refuses it, so without script a viewer cannot change the theme there. The README's
  recipe (PR 17) declares `theme` as an input with a default instead, which answers Apply
  (`tests/chooser.rs`); with script the choice applies at once either way, and a page built with
  `pages()` or `Pages` takes `theme=`.
- **The native face has no accessibility tree.** GPUI 0.2.2 exposes none (no AccessKit), so
  VoiceOver, Orca and Narrator hear nothing of a window's content, and native windows are not
  checked by axe or any screen reader on any platform. GPUI's main branch has AccessKit
  (zed-industries/zed#56065, merged 2026-05-27), but no release carries it, Zed runs with it off
  by default, and bugs in its focus reporting are open; `gpui/README.md`, "Accessibility tree",
  says what adopting it would take.
- **The native face's settings.** GPUI 0.2.2 reports a window's appearance as light or dark only,
  not macOS "Increase contrast", the Linux portal's `contrast` or Windows' contrast themes, so
  `auto` never picks high contrast there (choose `high-contrast` explicitly). `auto` follows
  macOS's Appearance, the Linux XDG portal's `color-scheme` (light when there is no portal) and
  Windows' app mode. It reports no system text size, so windows' text does not follow Windows'
  Text size or GNOME's text scaling factor; display scaling it follows.
- **The native face's tests.** Its window tests run on GPUI's test platform, which can neither
  change a window's appearance (the test calls the appearance observer's handler) nor show the
  pixels a real window paints: they check the colors the window draws with, not a screenshot. On
  Windows only the portable tests are meant to run, and the windows are untested there.
- **The 3D scene draws pixels only.** A screen reader hears the scene's name, its keys and what
  `#status` says, and reads the graph itself in the replacement: the replacement is the
  accessible form, not a description of the picture. The GPUI face shows the replacement.
- **Preferences are lost at restart.** A person's preferences (`ikigai_ui::preference`) are held
  in the host's memory, `preference::Preferences`, and nothing writes them to disk: when the host
  restarts, every person's preferences, and the profile they chose, are gone, and each setting
  falls back to the host's and the library's defaults until they set it again.

## Settings for needs that are values (ledger #5203)

A person sets these on a preferences screen generated from the settings' own contracts
(`ikigai_ui::preference::screen`), mounted on the demo host at `/page/preferences` for its one
fixed person. Each setting is stored and resolved through the setting stack, where a value the
person states is theirs: neither the host's pin nor a request value overrides it (decided
2026-12-23, `setting::Stack`). No face reads one yet: only each setting's default holds. The generated support matrix (`urn:iki:ui:support`,
"Accessibility settings") says the same per target. Contrast is no setting of its own: it is
asked for through the theme (`high-contrast`), which `prefers-contrast: more` selects under
`auto`.

| Setting | Values (default first) | HTML | GPUI | Evidence |
|---|---|---|---|---|
| `motion` | `auto`, `reduce`, `full` | Blocked: no face reads it; only the default (`auto`) holds, which follows `prefers-reduced-motion` | Blocked: no face reads it; only the default holds | `tests/setting_stack.rs` (`every_new_setting_has_a_row_in_the_support_matrix`), `assets/tokens.template.css` |
| `text-scale` | `100`, `125`, `150`, `200` | Blocked: no face reads it; only the default holds | Blocked: no face reads it; only the default holds | the same |
| `spacing` | `normal`, `wide` | Blocked: no face reads it; only the default holds | Blocked: no face reads it; only the default holds | the same |
| `target-size` | `standard`, `large` | Blocked: no face reads it; only the default holds | Blocked: no face reads it; only the default holds | the same |

| Check on the preferences screen (HTML face) | Result | Evidence |
|---|---|---|
| Each control labeled by its setting | Pass | `tests/setting_stack.rs` (`the_preferences_screen_is_generated_from_the_settings_contracts`); `demo/tests/door.rs` (`the_preferences_page_saves_announces_and_shows_a_change`): no control labeled `value` |
| Axe (WCAG 2.2 AA), light, dark and more contrast | Pass | The `axe` job (`.github/workflows/axe.yml`, axe-core 4.13.0) over `/preferences.html`, which `examples/axe_site.rs` writes (one form, a set preference and profile, the rest at "No preference"), first green on PR 120 at c92f3db (CI run 51264131162); and `axe/preferences.spec.mjs` over the live page after a change, light and dark |
| A change is announced: `#status` holds the Sink's sentence once | Pass | `axe/preferences.spec.mjs` in the `screenshots` job (Chromium, Playwright 1.64.0 from `axe/package-lock.json`): Motion changed by keyboard, then `#status` holds "Your preferences are saved." exactly once, after a save and after a clear; first green on PR 120 at c92f3db (CI run 51264131162). Its first run (77fe7fa) failed and found a defect, a save refused for the submit button's nameless field, fixed in c92f3db |
| Focus kept, and the form shows the stored value | Pass | The same spec and run: focus on the same control (Save) of the re-rendered form, which is a new element whose option carries `selected` from the server; `assets/shell.js` swaps the form for its re-rendered self |
| The next page shows the new value; a preference can be cleared ("No preference", then Save) | Pass | `demo/tests/door.rs` (`the_preferences_page_saves_announces_and_shows_a_change`); `tests/setting_stack.rs` |
| Keyboard only | Pass, for the path driven | `axe/preferences.spec.mjs`: Motion chosen with Home and Arrow Down, Tab to "Save preferences", Enter, then cleared the same way. The other choices are the same native `<select>`; no person has driven the page |
| Screen reader (VoiceOver, NVDA, JAWS) | Blocked | No screen reader has been run over the page |
| GPUI face: the preferences screen | Blocked | Not rendered by the GPUI face in any test; every screen-reader check on the native face is Blocked |

## ui-configs and the Layout choice (ledger #5204)

A host may ship several ui-configs (`ikigai_ui::config`) and let a person choose among them.
With `ui.config.switch = "off"`, the default, it emits nothing new: every demo page is byte for
byte what it was (`demo/tests/switch_off.rs`). With switching on, this repository emits:

- **The Layout choice** on the preferences screen: a "Layout" `<select>` in the screen's ONE
  form (`preference::screen_offering`), its options the configs this caller may choose, saved
  with the person's other preferences. A save is said once in the page's one status region
  ("Your preferences are saved.") and focus stays on the same control of the re-rendered form.
  It works without script: the form posts to `/preference`, answered 303 back to the page.
- **The "Layout and preferences" link** in the shell's header beside the theme chooser, to the
  preferences screen; present only when switching is allowed.
- **The fallback sentence** (`config::FELL_BACK`): "The layout you chose is no longer
  available, so this page shows this host's default." When a person's stored choice no longer
  loads, the entry or replaced screen opens with it, as a `status` node at the top of `<main>`
  (on both faces). It is not in the shell's `#status` at page load (a decision for the owner).
- **A config's refusal sentences**, each naming the config and the line (or form): a kind that
  does not exist, style or script, authority, another config's names, a cycle or an over-long
  chain of its own parts, a setting it may not default, a replacement the host did not allow.
  They are an operator's and an author's, not a person's: a host stops at start on one, and a
  page whose chosen config is refused falls back with the sentence above.
- **The four demo configs' screens** (`demo/config/`): `default`, `compact`, `simplified`
  (one task per screen, plain words, its own `step` element: the step counter) and `focus`
  (only the message form), each built from the core kinds the criteria below cover.

- **The command-line list and refusals** (`--config-list`, `--config NAME`, on both demo hosts,
  `ikigai_ui_demo::list_text` and `config::Configs::unavailable`): terminal text in plain words,
  with no color, no escape sequences and no table drawing, so each line reads alone, line by
  line, in a terminal's screen reader or braille display. The list is one config per line,
  `name: Label. Summary.`, the default marked by the word "default" in parentheses after its
  name; with switching off, a last line says so in a sentence. A config that does not load is
  one sentence on stderr naming it and its reason. A refused selection is one sentence on
  stderr that names the config and lists the ones that are available (or says switching is
  off and names the default), and the exit status is 2. A name or value repeated from the
  command line or a file, and a reason a config does not load, carry no control character
  raw: each is escaped as `\u{1b}`, so no escape sequence reaches the terminal, and a config's
  `label` or `summary` holding one is refused at validation with its line. One line of each
  kind:

  ```text
  default (default): Default. Today's screens.
  compact: Compact. The same tasks with less on each screen.
  ikigai-ui demo: the ui-config `compact` does not load, so it is not listed: …
  Switching is off (ui.config.switch = "off"): this host opens only `default`.
  ikigai-ui demo: --config: the ui-config `sepia` is not one this host offers; the ones it offers are: default, compact, simplified, focus
  ```

| Check | Result | Evidence |
|---|---|---|
| The chooser has a label ("Layout"), on the preferences screen's one form | Pass | `demo/tests/configs.rs` (`switching_through_the_door_changes_the_entry_page`: `>Layout<`, one `data-ui-form`); `axe/layout.spec.mjs` finds it by its label |
| The header link has a name and is present only when switching is allowed | Pass | `demo/tests/configs.rs` (`switching_through_the_door_changes_the_entry_page`, `switch_off_has_no_chooser`); `axe/layout.spec.mjs` ("the header links to the layout choice by name") |
| A change is announced through the one status region, said once | Pass | `axe/layout.spec.mjs` in the `screenshots` job (Chromium, Playwright 1.64.0, @axe-core/playwright 4.13.0): `#status` holds "Your preferences are saved." exactly once after each of three saves; PR 124, [run 51379135592](https://github.com/ikigai-rs/ikigai-ui/actions/runs/51379135592) |
| Focus kept on the same control after the save | Pass | the same spec and run: "Save preferences" focused in the re-rendered form after each save |
| The chooser by keyboard alone | Pass, for the path driven | the same spec: `focus`, `simplified` and "No preference" chosen with Home and Arrow Down, Tab to Save, Enter. No person has driven it |
| The chooser without script: a POST of `config=…` with the other pairs answers 303 and stores the pair | Pass | `demo/tests/door.rs` (`a_layout_post_without_script_goes_back_and_stores_the_pair`) |
| `simplified` and `focus` against the repository's criteria for each kind they use (group, text, heading, nav, link, form, field, choice, option, button) | Pass | `tests/criterion.rs` (`every_see_check_holds_on_the_simplified_and_focus_configs`): every html SEE check with a probe, on every node of each kind on both configs' entry and contact screens, 0 failed |
| axe (WCAG 2.2 AA) on each config's entry screen, light, dark and more contrast | Pass | the `axe` job: `ok /config-{default,compact,simplified,focus}.html` in light, dark and more contrast, within "63 page(s) x 3 media settings, 0 failure(s)"; PR 124, [run 51379135592](https://github.com/ikigai-rs/ikigai-ui/actions/runs/51379135592) |
| axe on the entry page after switching to `focus`, light and dark | Pass | `axe/layout.spec.mjs`, the same run |
| `switch = "off"` leaves every demo page unchanged | Pass | `demo/tests/switch_off.rs`, snapshots written from main d6a12e5 |
| The fallback sentence is shown when a stored choice no longer loads | Pass | `tests/config.rs` (`a_stored_choice_no_longer_shipped_falls_back_with_the_note`, `a_broken_chosen_file_falls_back_for_settings_and_screens_alike`) |
| Screen reader (HEAR) on the chooser, the fallback sentence, `simplified` and `focus`, HTML face | Blocked | Nobody has run a screen reader on them. The informational `voiceover` job covers the gallery only |
| The command-line list and refusals are plain text: no color, no escape sequences, no table drawing, one sentence or entry per line | Pass | `demo/tests/config_cli.rs`. Asserted byte for byte: the list for the four shipped configs and the list with switching off (from the built HTML demo as a child process), the list under a configuration file (in process); the refusals of an unknown name, of a selection with switching off, of a `--config` name holding an escape character and of a `--config-file` whose `default` holds one (each the whole of the child's stderr). Asserted by their start, their line and the absence of any control character but newlines, not byte for byte, because they repeat a parser's reason: a config that does not load in the list, a default that does not load (also asserted equal to the start's refusal), a selected config that does not load at start. A config's `label` or `summary` holding a control character is refused byte for byte in both written forms (`tests/config.rs`) |
| The command-line list and refusals in a terminal screen reader | Blocked | Nobody has run one over them |
| Screen reader on the native face, every config | Blocked | GPUI 0.2.2 exposes no accessibility tree; every gpui HEAR check is blocked by the toolkit |
| The native face draws each config in a window (visual, keyboard) | Blocked | No window opened for this review. The snapshot each window loads is checked headless: `gpui/tests/worker.rs` (`the_native_demo_opens_each_of_the_four_configs`) |

## The inventory and the starting template (ledger #5533)

`urn:iki:ui:inventory` is a page for someone who writes ui-configs: what a config here may use.
The demo serves it at `/page/inventory`.

- **Structure.** One section for each part of the list, named by its `h2`. Each entry is a native
  `<details>`, its `<summary>` holding the entry's label and the name a config line uses. No script.
- **An entry the reader may not use is absent.** The page says so once, in a sentence, and never
  names the entry.
- **The contract inside each entry is JSON** in a `<pre>`, for an author. It is not plain language.
- **The starting template's comments** are whole sentences, each on its own line above the part it
  explains, in both written forms.
- **The refusals** (a config named `template`, an inventory entry the host may not declare) are one
  sentence each, for an operator, with no control character raw.

| Check | Result | Evidence |
|---|---|---|
| Each section is named by its heading; one named `<summary>` for each entry; no script | Pass | `tests/inventory.rs` (`the_inventory_page_needs_no_script_and_names_every_entry_a_keyboard_reaches`), `demo/tests/inventory.rs` (`the_inventory_page_works_without_script_and_names_every_entry`) |
| Keyboard, script off: Tab reaches every entry and both template links; Enter opens an entry | Pass | `axe/inventory.spec.mjs` in the `screenshots` job (Chromium) |
| axe (WCAG 2.2 AA), light, dark and more contrast | Pass | the `axe` job over `/inventory.html`; `axe/inventory.spec.mjs` over the demo's page |
| The page does not scroll sideways at 320 and 1280 px, 100% and 200% text, every entry open | Pass | Measured by hand on 2026-12-31 in headless Chromium (`scrollWidth` equals the window's width); no automated test. A contract's `<pre>` scrolls inside its own box |
| Screen reader (HEAR), HTML face | Blocked | Nobody has run one on this page |
| The native face | Blocked | The page is HTML only |

## The page's navigation and its four forms (ledger #5313)

A host that declares its pages (`ikigai_ui::navigation`) and turns it on for a page family
(`Pages::navigation(true)`) gets, right after the shell's `<header>`:

- **One navigation landmark**, `<nav aria-label="Pages">`, whatever the form. Each group is a
  list named by its visible label (`aria-labelledby`). The entry for the current page carries
  `aria-current="page"` in every form; in `place`, the current group's link carries
  `aria-current="true"`. The current entry's label is also underlined (the label only, not its
  count), never marked by color alone.
- **Counts in words.** A count is the number and the words that go with it, inside the link
  ("Contact 2 messages received"), never a color or a badge alone. A count that cannot be read
  shows no number (never 0), and a sum over it is not shown (neither a group's in `place` nor
  its words in the `rail` summary), so a part of a total is never read as the total. A number has a fixed width in tabular figures, so a count that
  changes does not move the links after it; nothing in the navigation is a live region, so a
  count is never announced by itself and never moves focus.
- **No script.** Every form is links and, in `rail` and `place`, a plain GET "Go to" form when
  the host declares one. In `place`, a group is a link to its first entry, whose page shows the
  group's entries.
- **Reflow.** `bar` and `place` wrap; `board`'s tiles become two columns where the page is
  narrow (30em); `rail` is one `<details>` named "Pages", sent CLOSED. Below 72em (a phone or a
  tablet held upright, or 200% text) it is a disclosure above the page whose summary says each count's sum,
  so a phone shows the page's own heading near the top, not every page first. From 72em it is a
  column at the start side whose content shows whatever the open state
  (`.ui-nav-pages::details-content`) and whose summary is hidden, both inside
  `@supports selector(::details-content)`: a browser without it keeps a working "Pages"
  disclosure at every width. "72em" is measured in the page's own text size (a container
  query on the root, `@container ui-nav-page`), not a media query's, so at 1280 px and 200%
  text the rail is the disclosure and leaves the page its full width. No script decides any of
  it.
- **Targets** (links, the summary, the "Go to" field and button) are at least 24 by 24 CSS px.
- **The host's own block** (who is signed in, sign-in, consent, step-up) stays in `<header>`:
  no form moves, hides or restyles it; the navigation is a sibling after it.
- **The settings** `density`, `text-scale`, `spacing` and `target-size` apply as they do to every
  screen: no face reads them yet (see "Settings for needs that are values"); the navigation's
  lengths are in rem and em, so a browser's text size moves them.
- **The support page never scrolls sideways** (ledger #5396). Each of its three tables is in its
  own box that scrolls sideways when the table is wider than the window: `<div
  class="ui-table-scroll" role="region" tabindex="0" aria-label>` named by the table's
  caption (the same words; the caption itself is unchanged), styled in `base.css` with a visible focus ring. Tab reaches each box and the arrow
  keys scroll it; the table's headings and caption are unchanged inside it. A word longer than its line
  in the page's text (an IRI, a URL) breaks where it would otherwise overflow (`main {
  overflow-wrap: break-word; }`).
- **The native (GPUI) face** reads `urn:iki:ui:navigation:arranged:page:{p}` and draws every
  form, `bar`, `board`, `rail` and `place`, as `bar` does: the groups in order, each with its
  label, each entry a link with its count in words after it, the current page's label
  underlined and bold. Each entry is in the window's Tab order, first, and Enter follows it. It
  draws only for a host whose HTML pages show the navigation
  (`Configs::declares_navigation`); otherwise the window keeps its two fixed links. Known
  limitation: an entry whose page the window has no route for (the demo's Workspace) opens a
  page that says so.
- **Unchanged when off.** A family that does not turn it on, and the demo with switching off,
  serve byte for byte what they served before (`demo/tests/switch_off.rs` and the snapshots). The
  demo with switching off and a default config that has a `navigation` part (`--config-default
  rail`) draws it in that fixed layout (`demo/tests/configs.rs`,
  `a_fixed_layout_with_a_navigation_part_draws_it_with_switching_off`).

| Check | Result | Evidence |
|---|---|---|
| One landmark named "Pages", each group a named list, `aria-current="page"` in every form | Pass | `tests/navigation.rs` (`the_current_page_says_so_in_every_form_in_one_landmark_named_pages`), `demo/tests/configs.rs` (`the_navigation_follows_the_active_config_and_switching_off_keeps_the_header`) |
| An entry the viewer may not use is absent, in the data and every form | Pass | `tests/navigation.rs` (`an_entry_the_viewer_may_not_use_is_absent_from_the_data_and_every_form`) |
| axe on each form, light, dark and more contrast | Pass | `axe/check.mjs` over `/navigation-{bar,board,rail,place}.html` in the axe site (the `axe` job), and `axe/navigation.spec.mjs` (`{form}: axe finds nothing, light and dark, at 320 and 1280`) over three live demo doors in the `screenshots` job; Playwright 1.64.0, axe-core 4.13.0, Chromium |
| No sideways scroll at 320, 768, 1024, 1152 and 1280 px, 100% and 200% text: the lenses, support and contact pages everywhere | Pass | `axe/navigation.spec.mjs` (`{form}: no sideways scroll at 320, 768, 1024, 1152, 1280 px, text 100% and 200%`), the `screenshots` job |
| The support page's table boxes: keyboard (Tab reaches each box, focus is visible, the arrow keys scroll it) | Pass | `axe/navigation.spec.mjs` (`rail: each support table's box is named, reached by Tab, shows focus and scrolls with the arrow keys`, at 320 px), the `screenshots` job |
| The support page's table boxes: name (each a `region` named by its table's caption) | Pass | `tests/target.rs` (`every_support_table_scrolls_in_its_own_named_box`: every table in a box, `role="region"`, `tabindex="0"`, `aria-label` the words of its own table's caption); `axe/navigation.spec.mjs` (the same test, by accessible name) |
| The support page's table boxes: axe | Pass | `axe/navigation.spec.mjs` (`rail: with the column shown, the background fills the window and axe finds nothing in the support page`: the whole page at 320, 1152 and 1280 px, light and dark, including `scrollable-region-focusable`), the `screenshots` job; Playwright 1.64.0, axe-core 4.13.0, Chromium |
| Keyboard order matches reading order; with scripts off every page is reachable; 24 px targets; nothing announced by itself | Pass | `axe/navigation.spec.mjs` (`keyboard order matches reading order`, `with scripts off, every page is reachable`, `targets are 24 by 24 px and nothing is announced by itself`), the `screenshots` job |
| `rail` closed at 320 px with its counts in the summary; at 1280 px every entry visible and reached by Tab, scripts on and off | Pass | `axe/navigation.spec.mjs` (`rail: closed at 320 px, its summary saying the counts`, `rail: at 1280 px every entry is visible and reachable by Tab, scripts on` and `scripts off`), the `screenshots` job |
| Screen reader (HEAR) on each form, HTML face | Blocked | Nobody has run a screen reader on them; the informational `voiceover` job covers the gallery only |
| The native (GPUI) face draws the navigation as `bar`, with labels, counts in words and the current page marked | Pass | `gpui/tests/worker.rs` (`the_worker_reads_the_navigation_arranged_by_the_active_config`: the groups in order, labels, counts and words, one current entry; run by CI). `gpui/src/native.rs` (`the_declared_navigation_is_drawn_with_labels_and_counts_in_words`: every group's and entry's label and each count with its words are in the drawn text runs, one focus handle per entry) is a window test on GPUI 0.2.2's test platform, macOS-only in the manifest, so CI does not run it; it passed on Linux on 2026-12-27 with GPUI's `test-support` taken for the run (all 27 window tests in `src/native.rs`). The current page is drawn bold and underlined in `fg`; that styling is not asserted by a test. |
| The native face's navigation in a real window (visual) | Blocked | No real window was opened and looked at for this change; the check above draws on GPUI's test platform |
| Screen reader on the native face's navigation | Blocked | GPUI 0.2.2 exposes no accessibility tree; every gpui HEAR check is blocked by the toolkit |

## A lens over any resource's Turtle face (ledger #5647)

`urn:iki:ui:lens:turtle:{iri}` is a graph a lens reads, not a page: it draws nothing itself, and
a lens over it renders with the lens's own renderer, so every drawing keeps its text form (a
table, a list, a graph's text) and the keyboard and no-script behavior of that renderer. What it
adds that people read:

- **A resource the viewer may not read** is the lens's existing withheld sentence ("{legend}:
  withheld. You may not read what this lens reads for {resource}."), naming the scope when the
  denial names one; never an empty table, and never what another viewer read before
  (`tests/lens_turtle.rs`, `the_source_reads_under_the_callers_capability`).
- **A resource with no Turtle face** refuses the lensed view in one sentence naming the resource
  and what it answered: "`{iri}` has no Turtle face: asked for text/turtle, it answered
  text/html." (`a_lens_over_a_resource_with_no_turtle_face_is_refused_in_words`).
- **A Turtle face of a Turtle face** is refused: "`{iri}` is already a Turtle face; name the
  resource itself."

Each name in those sentences is escaped as every echoed name is (`echo`), so a crafted IRI
cannot insert markup or control characters.

## Document comparison (ledger #5656)

The demo gallery links to **Document comparison** at `/page/text-diff`. The result comes
first. It counts additions and removals or says the documents are the same. It identifies
empty documents, missing final newlines and a change between LF and CRLF. When only the
final newline differs, the message names the side that lacks it and there are no tables.

Each table caption gives the line range in each document. The row header says Same, Added
or Removed. Before line and After line count from one. None means the line is absent on
that side. An empty line reads “Blank line.” Runs of 6 to 100 unchanged lines appear in a
disclosure labeled with their count. Its table sits between the surrounding tables.
In HTML, Tab reaches the summary and Enter or Space toggles it without script.

One screen shows up to 500 data rows, including rows inside disclosures. Added and
removed lines take priority. Longer unchanged runs and those that do not fit are
replaced by their count and the line range in each document. If changes exceed the
row limit or the 512 KiB available for JSON-escaped line text, a warning immediately
after the result says how much is shown. Hosts must withhold approval when
`Comparison::all_changes_shown()` is false. Hosts need not split the comparison
across screens.

The HTML `preformatted` text hint preserves indentation. The base stylesheet wraps long
lines. GPUI presents tables as lists and uses its own disclosure. Emacs keeps tables and
expands the disclosure. Both ignore the hint and keep the text, including tabs. Plain
text consumers can read all `Comparison::rows`, even when a disclosure is closed.
Carriage returns, other controls except tabs, invisible format characters including
bidirectional overrides, and line and paragraph separators appear as `\u{…}`. Markup
is text. Refusals give the actual size and limit. Both reads require the viewer's access.

| Check | Result | Evidence |
| --- | --- | --- |
| Text, labels, projection, folding and limits | Pass | `cargo test --test text_diff` checks the model, HTML, GPUI and Emacs projections and refusal sentences. |
| Keyboard without script | Pass | `axe/shell-smoke.mjs` tabs to the summary in Chromium, presses Enter and finds ten rows. |
| Reflow | Pass | The same check at 320 CSS pixels tests the open disclosure and long lines. |
| Automated accessibility | Pass | `axe/check.mjs` scans light, dark and more contrast. `axe/shell-smoke.mjs` scans the expanded comparison in light and dark. |
| Human keyboard and screen reader | Blocked | No human keyboard or screen reader pass has been run on this screen. |

## A lens's sentence for an empty answer (ledger #5657)

With no rows or constructed nodes, a lens can explain the result in its own words, such
as "No alerts since the shift started at 08:00." The sentence is one ordinary `text`
node after the lens controls and any filter and context descriptions. HTML renders it
as a paragraph. There is no new focus stop, live region or drawing. A withheld answer
keeps the refusal and a nonempty answer keeps its renderer and text equivalent.

| Check | Result | Evidence |
|---|---|---|
| Text and escaping | Pass | `empty_sentence_fills_only_chosen_facets_once_as_text` checks the model, escaped HTML and native GET form. |
| Keyboard with JavaScript disabled | Pass | Playwright 1.64.0, Chromium 156.0.8078.4, rendered Alerts fixture from `tests/lens.rs`. Tab to "Since: 08:00", Space to check, Tab to Show, Enter to submit. The accessibility tree included the checked box and the paragraph "Alerts (alerts): nothing since 08:00." |
| Automated WCAG A and AA checks | Pass | axe-core 4.13.0 in the same Chromium version on the rendered empty Alerts page, zero violations for WCAG 2.0, 2.1 and 2.2 A and AA rules available in axe. |
| Screen reader | Blocked | No live screen reader session was available. The Chromium accessibility tree was checked separately. |

## One graph per row (ledger #5648)

A `per-row` lens keeps the source order even if a later graph answers first.
The initial page contains the results and the ordinary GET form. Tab reaches
the lens chooser, Show and the table links. Arrow keys change the lens within
the radio group. These controls work with script off. A map retains the same
places in its linked table (`tests/lens_per_row.rs`, `the_table_and_get_form_are_in_the_initial_html`
and `a_map_retains_every_place_in_its_linked_text_table`).

The table says “(none)” for a missing match. The usual overflow sentence tells
the viewer when more rows exist. An unselected facet says “Not counted: this
lens reads only the rows shown.” The selected value uses the current count.
A denied source gives the existing withheld sentence in place of the result.
An unavailable row keeps its source cells, says “Not available” in its detail
cells, and a sentence above the table says how many rows could not be read.
This is distinct from “(none),” which means a successful read without a match.
Invalid declarations, literal or comma-bearing graph names, multiple matches
and conflicting columns give a written refusal. None of these states
relies on color, timing or a new live announcement.

## Contributing

Read this file before changing anything listed above, and keep the rules above. A page composed
over the shell is the host's: name each `<nav>` with `aria-label` when there is more than one,
label every control, and run the test kit and the axe workflow (`.github/workflows/axe.yml`) over
your own pages. In a pull request's `## Accessibility` section, give each check a row in a
Check | Result | Evidence table: Pass, Fail or Blocked, with the test or command, tool and version
used, or why it could not run. Keep unrun checks as Blocked, including a screen reader nobody
ran; never call it "not applicable".

## Reporting a barrier

[Open an issue](https://github.com/ikigai-rs/ikigai-ui/issues/new) with "accessibility" in its
title: what you were doing, what happened, and your browser or platform and any assistive
technology, if you are comfortable sharing them. You never need to disclose a disability. This
repository has no private reporting channel yet; for anything security-sensitive, open an issue
that says only that you have something to report privately, with no details.
**We acknowledge a report within 7 days**, and promise nothing further.

## A renderer chosen by answer size (ledger #5649)

The reason precedes the result as ordinary model text on every target. For example,
“This answer has 8 nodes, so it is shown as a table instead of a drawing.”
A partial answer says “more than” followed by the known lower bound. A withheld
answer gives no count. A drawing keeps its text replacement and selection links.

The table and its links work with script off. On a live redraw the shell keeps
focus on the same control if it survives by ID, or on the refreshed region if the
control disappears (D13). The change writes nothing to the live region (D9).
`axe/shell-smoke.mjs` checks both keyboard access without script and a live
drawing replaced by a table. `tests/lens.rs` checks the wording on HTML, GPUI
and the text target, including a denial after a privileged read.
