# ikigai-ui

The shared UI path for [ikigai](https://github.com/ikigai-rs) hosts, as resources. Bind one
space and every page you serve gets the same htmx, the same themes, the same refusal and focus
behavior, and the same tests.

## What it looks like

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/gallery-dark.webp">
  <img src="docs/screenshots/gallery-light.webp" width="480" alt="The demo gallery page in the shared shell: a header with Gallery, Elements, Contact and Support links and a Theme chooser set to Auto (system), then every node kind rendered by the html target: headings and text, a sign-up form with the note An email address has an @ in it under its email field, navigation links, lists, a fruit table, and media.">
</picture>

The HTML gallery above is generated from the demo's fixtures (`scripts/screenshots.sh`; light or
dark follows your GitHub theme). The same fixtures in native GPUI windows, captured by
`scripts/gpui-screenshots.sh` on a Linux desktop (X11 through Xwayland). Each picture shows the
top of its window; the pages continue below, as the HTML pictures show in full.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/gpui-gallery-dark.png">
  <img src="docs/screenshots/gpui-gallery-light.png" width="480" alt="The native gallery window, top part: Gallery and Contact links, then the gallery's Text section with the heading Quarterly report, the sentence Three items need review. with a literal b tag shown as text, a Saved. status line, and the start of the Input section.">
</picture>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/gpui-elements-dark.png">
  <img src="docs/screenshots/gpui-elements-light.png" width="480" alt="The native elements window, top part: Gallery and Contact links, the heading Custom elements, a rating reading Service: 4 out of 5, then a Field notes card with the sentence The weekly survey of the river gauges, with the readings each station sent, and the start of its links.">
</picture>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/gpui-contact-dark.png">
  <img src="docs/screenshots/gpui-contact-light.png" width="480" alt="The native contact window, top part: Gallery and Contact links, then a bordered Contact form generated from a resource contract: its description, a required name field showing Type here… with the hint Who is writing., and the start of the required email field.">
</picture>

See [native capture requirements](gpui/README.md#readme-images) before running the script.

| name | what you get |
|---|---|
| `urn:iki:ui:htmx` | htmx 2.0.4, vendored and SHA-256 pinned; the shell loads it with `integrity=` and configures it once (`allowEval:false`, `allowScriptTags:false`) |
| `urn:iki:ui:tokens.css` | one token set (gonk's names, with `--line` for component borders and `--rule` for decorative lines) in light, dark and high contrast; `auto` follows the system, `prefers-contrast: more` picks high contrast, `data-theme` overrides; every pair contrast-tested (WCAG 2.2 AA, AAA for high contrast) |
| `urn:iki:ui:base.css` | an opt-in base stylesheet for a family with no look of its own (`Pages::stylesheet("/ui/base.css")`): system type, the header, groups as cards, fields, buttons, tables, lists, figures and the disclosure, every color a token, so it follows the theme; the demo uses it, gonk keeps its own |
| `urn:iki:ui:shell.js` | the one first-party script: refusals shown as text where they happened, a GET retried through a 502, 503, 504 or no answer before it fails, a 403 disables its control, `data-ui-write` controls disabled once the session's write lapses, one status region, focus after a swap, the theme applied before first paint, and live views refetched from the door's push stream |
| `urn:iki:ui:template:shell` | the page shell: landmarks, a skip link, the status region, the theme chooser in the header, no inline script or style |
| `urn:iki:ui:theme-chooser:{theme}` | the theme chooser, `{theme}` selected: a GET form with a "Theme" label, a native select of Auto (system), Light, Dark and High contrast, and an Apply button for a page with no script |
| `urn:iki:ui:chooser:{family}:{theme}` | what the shell puts in a family's header, for ANY family: the family's `urn:iki:ui:chooser-override:{family}:{theme}` if one is bound, else the theme chooser |
| `urn:iki:ui:form:resource:{iri}` | a `form` node generated from a MODEL, not written by hand: `{iri}`'s own contract (its Meta), one field per input its Sink reads, required or optional, typed, a choice for a closed set, its default as the value. The contract is the model; OpenAPI is one projection of it, and a SHACL shape or a JSON Schema would serve the same way |
| `urn:iki:ui:form:openapi:{doc}:operation:{op}` | the same form from an OpenAPI 3.1 document's operation, for a service that is not an ikigai resource; the same model gives the same form |
| `urn:iki:ui:view:resource:{iri}` | the view of `{iri}` (ledger #3366): the curated `urn:iki:ui:view:type:{class}` for its type when one is bound (`{iri}` in its text is the resource), else generated from what it says about itself: its contract (Meta), its data (Source as JSON, `@type` its classes, `{"@id":…}` another resource), its types' shapes at `urn:iki:ui:shape:type:{class}` (SHACL in any RDF syntax: Sourced `as=application/ld+json`, through the kernel's transreptors for Turtle and the rest, then flattened and compacted against the view's own context by the host's `urn:jsonld:flatten` and `urn:jsonld:compact`, so prefixes and form do not matter; labels, order, `table` layout; a bound shape that cannot be read so is a note in the view) and a form for each action the CALLER may take (`urn:kernel:actions`). Nested resources render through their own views, bounded by depth and nodes; past a bound or at a cycle, a link. A resource the caller may not read is withheld. `urn:iki:ui:view:generated:{iri}` is always the generated one, for a curated view to start from |
| `pages(family, base)` | your `{base}page:{name}` pages: the shell over your `{base}header` (then the theme chooser), `{base}title:{name}` and `{base}fragment:{name}`; a name with `:` in it (`item:5`) reaches them whole |
| `Pages::new(family, base)` | the same, with your own stylesheets and scripts in `<head>`, the door's push stream named for live views, and the chooser turned off with `.theme_chooser(false)`; `.lenses(true)` serves `{base}page:lens:{lens}:resource:{iri}`, a lensed view as a full page in the shell (its legend the title, its scene drawn by the renderer), which a door routes from `/lens/name/{lens}/resource/{+iri}`, the path a resource view's "Lenses" form opens; `.views(true)` serves `{base}page:view:resource:{iri}`, a resource's own view (`urn:iki:ui:view:resource:{iri}`) as a full page in the shell, titled by the view's label and read under the caller's capability, which a door routes from `/ui/view/resource/{+iri}` (the path `view::href` writes for every link to a resource's view) ahead of any `/ui/{+rest}` route: a host that links to resources needs both the option and the route |
| `urn:iki:ui:target:name:{target}` | the `html` or `gpui` descriptor: versioned capabilities, rendered kinds, fallbacks and target limits |
| `urn:iki:ui:criterion:kind:{kind}:target:{target}` | `{kind}`'s accessibility acceptance criterion on the `html` or `gpui` face (ledgers #3541, #3542), linked from the kind's descriptor: the element or role it emits, its keys and their outcomes, what a screen reader announces (Name, Role, Group: hint, error and group name after the label, State), device-settings checks (text at 200%, zoom, high contrast) and SEE checks (a test can verify them, and `probe` names how) and HEAR checks (they need assistive technology), each `blocked` by the toolkit where it cannot pass yet; a gpui criterion also says what VoiceOver, Narrator and Orca should announce once there is a tree (`announce`, ledger #3546). Turtle by default, `as=text/plain` in words; every kind. `tests/criterion.rs` verifies every html SEE check with a probe against the rendered HTML of every node of its kind on the gallery and elements screens, and reports the ones it cannot; the gpui face's probes run in the window tests (`gpui/src/native.rs`). The html wording is seeded from magentaA11y and atomica11y-skills (Apache-2.0, `NOTICE`); the gpui criteria are our own, from each desktop platform's guidance |
| `urn:iki:ui:criterion:element:{element}:target:{target}` | the same for this crate's custom elements: `card`, `key-value`, `tag-list`, `disclosure` and `meter` (`meter`'s, and `scene`'s, html criteria written from `ACCESSIBILITY.md`, which neither source covers) |
| `urn:iki:ui:shape:criterion` | the criterion vocabulary (`urn:iki:ui:criterion:term:`) and its closed SHACL shapes, Turtle; `ikigai_ui::criterion::validate` says the same in Rust |
| `urn:iki:ui:support` | every target against every kind, plus capabilities, composed from descriptors; JSON by default, `as=text/html` for the support page |
| `urn:iki:ui:face:target:{target}:screen:{screen}` | `urn:iki:ui:screen:name:{screen}` with the descriptor's fallbacks applied; model JSON by default, `as=application/ld+json` for named JSON-LD nodes |
| `urn:iki:ui:element:name:{name}` | a custom element's definition (ledger #3358): its argument contract and its expansion, a model template over core kinds and other elements; a face renders an element natively when its descriptor claims it, else expands it (bounded by depth and nodes produced, a cycle refused), else its declared `replacement`, else its `fallback` text. `rating`, `card`, `key-value`, `tag-list`, `disclosure` and `meter` are this crate's, shown at `urn:iki:ui:screen:name:elements` (the demo's `/page/elements`); `disclosure` is native on both faces (HTML `<details>`/`<summary>` from `urn:iki:ui:template:element:disclosure`, GPUI a toggle whose state is the window's), `meter` is also native on both faces (HTML `<meter>` with an associated label, GPUI a palette bar with its numeric reading beside it); the others expand on every face |
| `urn:iki:ui:hint:choice:radio` | a presentation hint on a `choice` (value `radio`, ledger #3537): a face whose descriptor claims `urn:iki:ui:hint:choice:` draws it as radio buttons, the html face a `<fieldset>` with its `<legend>` and one native radio per option (`urn:iki:ui:template:hint:choice-radio` and `:option-radio`; the arrow keys move within the group), the GPUI face a radio group (one tab stop, the arrows move the selection, the choice announced in the status line); a face that does not claim it keeps its select. The lens chooser, on a lensed view and on a resource's view, carries it |
| `urn:iki:ui:hint:role:mark` | a presentation hint on a list item or a table row (value `danger`, `asserted` or `derived`, ledger #3521): a face whose descriptor claims `urn:iki:ui:hint:role:` draws a violation in the palette's danger color with a solid danger rule, an asserted row with a solid rule and a derived one with a dashed rule (the html face a `ui-role-{role}` class on the `<li>` or `<tr>`, the GPUI face the same rules natively); the row's own text always says the same, so a face that drops the hint loses a line, never the meaning. A lens's query states it per row as `?role` |
| `selected=` on a lensed screen | linked selection (ledger #3942): a request-local set of at most 8 IRIs, space-separated. Every renderer marks the links, rows, items and nodes that hold one with "(selected)" after the label and `urn:iki:ui:hint:role:selected` (the html face a `ui-selected` class on the `<li>` or `<tr>`: a dotted outline and weight, never color alone), never the focus; the view says how many of the selection it holds, and the shell says every view's count in one polite `#status` sentence when a page arrives with a selection in its address. A workspace gives each lensed pane only the IRIs of the roles it follows (a pinned pane, nothing) |
| `urn:iki:ui:lens:report:{graph}`, `urn:iki:ui:lens:inferred:{graph}` | graphs a lens joins to its data (ledger #3521): `{graph}`'s SHACL report (`urn:shacl:validate` against the host's `urn:iki:ui:lens:shapes:{graph}`), and what OWL 2 RL derives from it and it does not assert (`urn:reason:inferred`), both read under the CALLER's capability. A lens names them in `graphs` as `urn:iki:ui:lens:report:{focus}`. The example lenses `shacl-violations` (renderer `violations`: the failing nodes as a scene, as links and as a table, each in the danger role and saying its severity, message and shape; a checkbox per severity) and `asserted-vs-derived` (renderer `split`: a legend, and every triple as a row, asserted solid, derived dashed, its last cell saying which, OWL 2 RL or PROV-O) need `urn:shacl:validate` and `urn:reason:inferred` bound beside them |
| `urn:iki:ui:lens:turtle:{iri}` | any resource's Turtle face as a graph a lens names in `graphs` (ledger #5647): `{iri}` read with `as=text/turtle` under the viewer's capability, its answer kept with the resource's own expiry, so a cacheable resource stays cached and a live one is read again each time. `urn:sparql:*` asks a source for Turtle itself only when its default face is plain JSON; name `urn:iki:ui:lens:turtle:{focus}` for a resource whose default face is a model, a page or a JSON type of its own. An answer that is not Turtle is refused in words ("`{iri}` has no Turtle face: asked for text/turtle, it answered text/html"), never loaded as an empty or guessed graph |
| `urn:iki:ui:scene:graph:{graph}` | an embedded 3D scene's DATUM (ledger #3514), `application/vnd.ikigai.ui.scene+json`: `{graph}`'s nodes (labels, types, positions), its edges (labels) and a camera; data, never code (no shaders, no scripts: the datum is closed). `{graph}` is read under the CALLER's capability, in its own face when that is JSON(-LD), else `as=application/ld+json` |
| `urn:iki:ui:layout:graph:{graph}` | 3D positions for `{graph}`'s nodes: a force-directed layout from a fixed seed, fitted to the unit sphere; cacheable and golden-threaded from the graph, so an unchanged graph is laid out once and an edit to it cuts the layout |
| `urn:iki:ui:shape:scene` | the scene datum's SHACL shape (Turtle); `ikigai_ui::scene::validate` says the same in Rust |
| `urn:iki:ui:scene-renderer.js` | the html face's WebGPU renderer, a first-party script like shell.js: fixed shaders, reads only the datum its `scene` names (a same-origin path), orbit/zoom/select by mouse and keyboard, the selection said in `#status`. With no WebGPU, no adapter or no script the canvas stays hidden and the scene's replacement is the scene |
| `scene` (a core kind) | `label` (its fallback text), `datum` (the scene datum's IRI) and a REQUIRED `replacement`, its accessible form (the same graph as text). The html face draws the canvas with the replacement beside it, linked from the caption; a face that does not claim `scene` (gpui in phase 1, or an html descriptor a host overrides) shows the replacement in its place, else the label. The gallery's is the demo's contact contract as triples, `urn:iki:ui:example:graph:contact`. The s-expression face spells a replacement `:replacement (…)` |
| `urn:iki:ui:view:lens:{lens}:resource:{iri}` with a `construct` lens | a lens whose renderer is `construct` (ledger #3520) has no template: its read-only SPARQL CONSTRUCT builds the UI model as RDF in the model's own vocabulary (each node `a urn:iki:ui:kind:name:{kind}`, its properties `urn:iki:ui:property:name:{p}`, children `…:child` placed by an integer `…:order`), framed to the model's JSON by the model's context and validated and bounded exactly as any screen is; an IRI `href` links through the home mapping; past its bound (in nodes) it shows nothing and says so. `contact-dashboard` is the example: a table of counts by type and a line on the required fields |
| `urn:iki:ui:config` | the ui-configs this caller may choose here (ledger #5204), JSON: each one's name, label, summary and whether it is the default; only those that load. With `ui.config.switch = "off"` (the default), the default alone. Bound by a host's `config::Configs::space` |
| `urn:iki:ui:config:name:{c}` | one ui-config as JSON (the default): its setting defaults, the host screens it replaces, its own screens and elements; written out with `as=text/plain` (an outline), `as=text/x-ikigai-ui-sexpr`, `as=text/turtle` or `as=application/ld+json`. A config is DATA (an outline or an s-expression datum), declares no authority, adds names only under its own, carries no style or script; refused at validation, `InvalidArgument`, with a sentence naming the line. NotFound for one this host does not offer |
| `urn:iki:ui:config:name:template` | a starting file for a new ui-config (ledger #5533), generated from what the caller may use here: the same faces as any config, the outline and the s-expression with a comment line above every part. `template` is reserved: a host that ships a config by that name, or opens in it, is refused at start. Only with `config::Configs::inventory`; never listed or chosen |
| `urn:iki:ui:inventory` | what a ui-config here may use, under the caller's capability (ledger #5533): the kinds, the structural nodes, and each element, lens, view and action the host declares (`inventory::Inventory`) that the caller may read, each with its contract. An HTML fragment (the default) or `as=application/json`. What the caller may not use is absent |
| `urn:iki:ui:navigation` | the host's page navigation (ledger #5313): the entries the caller may use, JSON; arranged by the active ui-config at `urn:iki:ui:navigation:arranged:page:{p}` (JSON) and `urn:iki:ui:html:navigation:page:{p}` (markup). Bound by a host's `navigation::space`; see "The page's navigation" below |
| `urn:iki:ui:config:name:{c}:source` | a config's written form: compiled in, or the file `config/{c}.outline` under the host's UI directory, which wins; an edit to it cuts every page and setting that read it |
| `urn:iki:ui:config:name:{c}:screen:name:{s}` | a config's own screen, compiled like any screen under the VIEWER's capability (one that names what the viewer may not read is refused for that viewer); `home` is what the host's entry screen shows under that config. Model JSON, `as=application/ld+json`, or `as=text/x-ikigai-ui-sexpr` |
| `urn:iki:ui:config:name:{c}:element:name:{e}` | a config's own custom element, an expansion into kinds, usable only inside that config; its screens and elements naming each other may not cycle or chain past `config::MAX_CHAIN` |
| `urn:iki:ui:setting:name:config` | the active ui-config, a setting through the same stack: the host's `ui.config.default`, pinned when switching is off, else the person's `config` pair in their one preference resource (the preferences screen's "Layout" choice). A choice that is not available here falls back to the default, and the page says so |
| `artifacts(&[Artifact], dir)` | your own artifacts, with the same two deliveries: compiled in, or a file under your directory prefix |

The gallery's scene as a reader without WebGPU gets it, its replacement (the canvas is not
pictured: headless Chromium's screenshots do not carry WebGPU pixels):

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/scene-dark.webp">
  <img src="docs/screenshots/scene-light.webp" width="360" alt="The gallery's scene, the contact contract as a graph, shown as its replacement because the browser that took this had no WebGPU: the caption with a link to the same graph as text, then a From, Relation, To table listing contact hasPart name, email, topic and message, and topic valueReference question, bug and other.">
</picture>

```rust
let kernel = Kernel::new(Arc::new(Fallback::new(vec![
    Arc::new(ikigai_ui::space()),                      // the artifacts, palettes, tokens.css
    Arc::new(ikigai_ui::pages("app", "urn:app:")?),    // urn:app:page:{name}
    Arc::new(my_app),                                  // urn:app:header, :title:{name}, :fragment:{name}
    // Optional: override any artifact from a directory, golden-threaded.
    Arc::new(EndpointSpace::new().bind(
        UriTemplate::parse("urn:iki:ui:dir:{path}")?,
        ikigai_fs::FileEndpoint::new("ui/").cacheable(),
    )),
])));
// Door routes: /ui/{…} → urn:iki:ui:{…} (one route-table prefix entry, D10) and
// /app/page/{name} → urn:app:page:{name} (the mechanical rule).
```

**Compiled in, or from a directory, under the same names.** Every artifact is compiled in. Bind
a directory at `urn:iki:ui:dir:` and a file there (`shell.html`, `shell.js`, `tokens.template.css`,
`htmx.min.js`) replaces that one artifact, and a write to it recomputes every page over it. A
directory cannot add a name and nothing here serves a header or a CSP: those belong to the door.

**The page splices what the host says, never what the request says.** A page's fragment is
fixed by its own name and family, so a request argument cannot point the shell at another
resource. The page name is bounded before anything is read (RFC 3986's unreserved characters
and `:`; no `/ ? # %`), so it picks among your own `{base}fragment:…` names and nothing else.

**A theme chooser on every page.** The shell puts the chooser in every page's `<header>`, after
your `{base}header`, with the page's theme selected, so a family gets it without writing it (the
same chooser the tutorial books have: auto, light, dark, high contrast, in words). With the shell
script, a change applies at once and the Apply button is hidden; with no script, Apply reloads
the page with `theme=`, which the page renders. To put it somewhere else, turn the shell's off
(`Pages::new(…).theme_chooser(false)`) and splice `urn:iki:ui:theme-chooser:{theme}` where you
want it; to have none, just turn it off. One chooser per page (its select is `#ui-theme`).

**A page composed over the shell directly** (`urn:iki:fn:compose src=<urn:iki:ui:template:shell>
family=… name=…`, say from a names file) gets the chooser too, with nothing to bind: the shell
reads `urn:iki:ui:chooser:{family}:{theme}`, and this crate's space answers it for every family.
Declare `theme` as an input of the name, with a default, so the chooser's no-script Apply works:

```text
urn:quakes:page = source urn:iki:fn:compose src=<urn:iki:ui:template:shell> family=quakes name=home
  input theme default=auto one-of="auto" one-of="light" one-of="dark" one-of="high-contrast"
```

A bare request renders `auto`, Apply's `?theme=dark` renders dark, and a value that is not a theme
is refused. Do not write `theme=auto` on the binding's own line: that fixes the argument, and a
caller who gives a fixed argument is refused, so Apply is too (with script, the choice still
applies at once, since it never reaches the server).

To turn the chooser off, bind the family's override to nothing, for every theme:

```text
urn:iki:ui:chooser-override:quakes:{theme} = source urn:file:empty.html
```

Bind the override to your own markup to replace the chooser there instead. A page that fixes its
theme only needs that theme's override, but with a `theme` input, an override for `auto` alone
brings the chooser back at `?theme=dark`. Bind the override, not
`urn:iki:ui:chooser:{family}:{theme}` itself: a host resolves a name in the first space that binds
it, and this crate's space usually comes first (a names layer comes last), so a binding of the
shell's own name after it is never reached. `Pages::theme_chooser(false)` binds the same override,
so it holds wherever the host puts the family.

A viewer's choice is kept in this browser only: `localStorage` under `ikigai-ui:theme` (choosing
auto clears it), applied before first paint over the server's `auto`. It is never sent to the
server, except as `theme=` in the URL when the form is submitted with no script. A GET form's
`theme=` replaces the page's own query string, so a page whose query matters wants the script,
or its own chooser.

**Riding out a restart.** A GET the shell script sends through htmx that gets a `502`, `503` or
`504`, or no answer at all, is sent again rather than shown as a failure: exponential backoff
with full jitter (each wait a random part of base × 2ⁿ, capped at 30 s), never sooner than the
answer's `Retry-After` (seconds or an HTTP date), until the limit has passed since the first
failure; then the last failure is shown as any other. While a request is being retried,
`#status` says "Reconnecting…" once, politely, without moving focus, and is cleared when it
succeeds. A `500`, any `4xx` and any other answer is shown at once. A `POST`, `PUT`, `PATCH` or
`DELETE` is never sent again: resending a write safely needs an idempotency key the page does
not have. Elements inside `[data-ui-quiet]` (and live views) are left alone, as they retry on
their own. Two attributes on `<html>`, both in milliseconds and read at each failure, are part
of the shell's contract:

| Attribute | Default | Meaning |
|---|---|---|
| `data-ui-retry-limit` | `90000` | how long after the first failure the page stops retrying and shows the error; `0` turns retrying off |
| `data-ui-retry-base` | `1000` | the first wait's ceiling, doubled on each retry up to 30 s |

Set them so that a host's pages and any faces it frames give up at the same moment (the
`ikigai` command line's `connect.retry.*`).

**Host fetch hook.** A host can set `window.ikigaiUiFetch` in an external script allowed by
its Content Security Policy. The shell looks it up on every request it makes itself, including
workspace saves and reads, so the host script may load after `shell.js`. With no function set,
the shell uses `window.fetch` as before. The hook takes `(url, init)` and returns a promise for
a `Response`; it may await a per-request proof before forwarding the unchanged options with
additional headers. For example, in an external script:

```js
window.ikigaiUiFetch = async (url, init) => {
  const headers = new Headers(init.headers);
  headers.set("X-Host-Proof", await makeProof(url, init));
  return window.fetch(url, { ...init, headers });
};
```

A save made while leaving passes `keepalive: true` in `init`; the hook must preserve `init`
when forwarding it. Have anything needed for an async proof ready beforehand: work awaited
during `pagehide` may not complete. A save lost then has the same result as a leaving save
that fails today: the server keeps the last saved layout.

A thrown or rejected hook is handled as a failed request. This hook covers only the shell's
own fetches; htmx, forms, live streams, and navigation need host handling of their own. See the
[workspace host contract](docs/design/workspace.md#host-request-transport) for the boundaries.

**Write that lapses.** Name the host's session answer on the family
(`Pages::new(…).session("/auth/session")`, gonk's path) and mark every control that needs
write with `data-ui-write`, on the control itself or on a form or region around it:

```html
<form data-ui-write hx-post="/item/5/comment">…</form>
```

The shell script reads the answer once the page has loaded. When its `writeSeconds` reaches 0,
counted down in the page, the marked controls are disabled the same way a `403` disables one:
`aria-disabled`, so each keeps its name and its tab stop, a text field turns read-only,
activating or submitting does nothing, and they are grayed out. A visible note after each marked
element, which its controls point at with `aria-describedby`, says "Writing has lapsed for this
session. Sign in again to write; you can still read." `#status` says it once, politely. A session
that never could write (`writeSeconds` 0 at once with an empty `restore`) is told "This session
cannot write: its sign-in only reads. Sign in with write access to make changes." Controls
swapped in later are marked as they arrive. A family with no session URL, or an answer without
a numeric `writeSeconds`, sees no change, so gonk's pages and any face that uses the shell
disable write at the same moment.

**Live views.** Name the push stream on the family (`Pages::new(…).push("/_ikigai/push")`, the
cli door's path), and a view that says what it shows refetches itself on a cut:

```html
<div id="board" hx-get="/app/fragment/board" hx-trigger="ikigai:cut" hx-swap="outerHTML" data-ui-push="">…</div>
```

`data-ui-push` holds the paths the view shows (empty: its own `hx-get`). The shell script opens
one `EventSource` for every such view on the page, sends `ikigai:cut` to the views a cut's
`paths` name (all of them on a `resync`), keeps the refetch quiet and keeps focus. Each view
refetches at most once per second by default, coalescing cuts into a trailing whole-view refetch.
Set `data-ui-push-rate` to a non-negative integer number of milliseconds to choose another
minimum interval (0 disables the limit); invalid values use the default. Keep that attribute on
the replacement when using `outerHTML`. A cut that
lands while a view's own request is in flight is sent again once it settles (tracked on the
view, so an `hx-indicator` elsewhere does not hide it); a view that swaps `outerHTML` wants an
`id`, which is how its replacement is found. When a swap changes the declared paths the stream
is reopened, and every view is refetched once the new stream is ready, since a cut in the gap
was heard by nobody. A stream the door refuses (a `400` past its subscription bound) is said
once in `#status`. The door grants `urn:cap:kernel:listen` for the stream to answer.

### A form's 412 (ledger #5655)

A Sink that checks a version (`If-Match`, or a version field the form carries) refuses a write
made against an older one with 412 Precondition Failed. Answer that 412 with
`conflict::kept(&form, &mine, &stored, version, again, changed)`: the same form, holding what the
person sent (`mine`, the request's own names and values, in order), each field whose stored value
differs described "Stored now: {value}." as text, and, in place of the form's buttons, "Use my
version" (submit, with the name and value of the button the person pressed) and "Start again" (a
link to `again`, a path on the page's own origin that shows what is stored now).

- Name the version field, `conflict::Version::Field("version")`: it takes the stored version, so
  the next save is checked against what is stored now. It must be in the form and in `stored`,
  or `kept` refuses (each save would be answered 412 again). If you send the version in a header,
  pass `conflict::Version::Header`. Every other hidden field keeps what was sent; one whose stored
  value differs is refused, naming it, since the person can neither see nor settle it.
- Fields that share a name are matched in the order they were sent, and `stored` in the same
  order; a checkbox by its name and value. A checkbox's stored value is `true`, `false` or the
  checkbox's own value (`on` or empty when it names none); anything else is refused.
- A password and a write-only field are never sent back, and nothing stored is shown for them; a
  file field says the file must be chosen again. Stored text is escaped as the library escapes
  what it repeats and shortened to `conflict::SHOWN` characters, saying how many were left out.
- `changed` replaces the first sentence of the description ("This changed after you opened the
  page."), for example "calendar.toml was changed on disk at 10:41, after this page was opened."
  Do not say who changed it.

Read `stored` under the viewer's own capability, as you would to draw the form; a stored name the
form does not hold is never shown. Draw the node in the page's own screen, in the form's place, so
it keeps the form's id: the shell's script swaps a 412 answer holding the ui form of the same id in
place of the sent one, takes no other markup from the answer (an `HX-` response header acts as on
any answer), and says its description once in
`#status`; with no script, answer the whole page with it. A 412 with no such form is a refusal
like any other.

A form confirmed with a passkey (`confirm`, ledger #5654) is sent by the shell's passkey script,
not by htmx, and that script says the sentence it finds in a `[data-ui-said]` element of the
answer. So when you answer such a form's 412 with a kept form, put a `[data-ui-said]` text beside
it holding the form's description (`conflict::KEPT`, or your own first sentence then
`conflict::NOT_SAVED`), so the person hears the right sentence.

## Target contracts and screen faces

The descriptors are data in `assets/target/html.json`, `assets/target/gpui.json` and
`assets/target/emacs.json`. A host can override them through `urn:iki:ui:dir:target/html.json`,
`…:target/gpui.json` and `…:target/emacs.json`, with the
same file dependency and refusal rules as other artifacts. Writes through the kernel cut the
cached descriptor, support matrix and every face that read it. Files cannot add a target;
an unknown target answers `NotFound`.

Each descriptor has named `name`, `capabilities`, `renders`, `fallback` and `limits`
fields. Unknown fields are refused with a message naming the field, including inside
capabilities and limits. `capabilities` is a list of unique feature names with explicit,
nonempty versions, for example `{"name":"hover","version":"1.0"}`. HTML advertises hover
and motion; the future GPUI contract advertises hover and multi-window. Versions are
identifiers here; elements and hints will declare their `requires` in a later phase, which
will define requirement matching. Advertising a feature does not install its renderer.

The face applies this fallback ladder to every node:

1. Render natively when the descriptor's `renders` claims the kind and its limits and child
   constraints permit it.
2. Expand into core kinds. A custom element (`urn:{ns}:ui:element:name:{name}`) the descriptor
   does not claim in `elements` is replaced by its definition's expansion, its arguments and
   children spliced in, recursively and bounded (`ikigai_ui::element`, ledger #3358); the result walks
   this same ladder. An element with no readable definition goes on to step 3.
3. Use the node's optional `replacement` subtree, otherwise the descriptor's
   `fallback` kind. A replacement subtree walks the same ladder. Descriptor chains try
   native rendering at each destination, then its expansion, then its next replacement.
4. Show the original kind's required fallback text (`alt` for image, `caption` for table,
   and so on). Descriptor destination `text` requests that same text directly.

Node `fallback` is refused. The shape-level `urn:iki:ui:property:name:fallback`
annotation still identifies the property containing a kind's fallback text; a node's
replacement subtree uses `urn:iki:ui:property:name:replacement`.

Every nonnative kind needs a descriptor fallback decision; native kinds may also declare
one for when a limit or projected child constraint prevents native rendering. `text` must
be rendered and cannot have a descriptor replacement. All descriptor chains must terminate,
even those beginning at native kinds. Projection copies destination-compatible properties,
maps the source's fallback text to the destination's fallback property and projects children
when the destination takes them. Faces remove replacement metadata after making their choice,
so a client walks only renderable nodes. An unsupported kind is never a rendering error;
a malformed screen or descriptor remains an input/configuration error.

A node's replacement is another validated node, not raw markup. The model's size/depth bounds,
closed kind/property validation, safe URL checks, Turtle shapes and named JSON-LD paths
include replacement subtrees. For example:

```json
{
  "kind": "image",
  "properties": {"alt": "Revenue chart", "src": "/revenue.png"},
  "replacement": {"kind": "text", "properties": {"content": "Revenue increased 10%."}}
}
```

The HTML contract covers every current kind for the HTMX and Web Components target, with a
table bound of 1000 rows and 100 columns. Rows are the table's group children; columns count
each row's children. Larger tables use caption text. GPUI currently keeps heading, text,
button, link, list, status and group; table and nav become lists, while field, choice, option, form,
image, visual and scene use fallback text (a scene's replacement first, ledger #3514); html
renders scene natively, its WebGPU canvas with the replacement beside it. This is the contract for a future GPUI renderer; the
renderer itself is not part of this phase. The gallery's HTML face is unchanged, and its
GPUI face differs exactly at those descriptor decisions. The JSON and HTML support matrix
includes versioned capabilities and limits as well as kinds.

The `emacs` descriptor (ledger #5396, `docs/design/emacs-target.md`) describes a renderer that
lives outside this repository, the Emacs text face in
[ikigai-emacs](https://github.com/ikigai-rs/ikigai-emacs), named by its `renderer` field. Its
`status` field says that renderer is released: its tests hold its drawers to this descriptor.
It is installed from its main branch, which is tested against copies of this descriptor and the demo screens. It renders group, heading, text, link, table, form, field, choice, option and button. Nav and list
become a group that keeps their items. Status, image, visual and scene become their fallback
text. No element is claimed. Its optional `loses` field says, per rendered kind and property,
what that face draws without the meaning (a heading's level, a cell's headers, a field's
description, input type and error, a button's name and value). `Descriptor::losses(screen)` lists what one screen loses on a
face, and the support matrix shows `loses`, `renderer` and `status` for every target. The demo's screens are
written out as model JSON under `demo/model/` (each as compiled, and as the emacs face hands it on)
by `demo/tests/model_files.rs`. That test fails when a file is stale, so another repository can
copy them by path.

**Scope limitation:** the face is the target's entry point and no target argument is passed
to a screen, example, or other downstream endpoint. It reads both the descriptor and screen
in the caller's existing resolution scope. An endpoint can call `Invocation::confine`, but
that removes root resolution and would hide host screens and descriptor directory overrides.
Only the host's `Kernel::issue_in` can inject a corridor while keeping the root. Consequently
this phase does **not** install a target resolution corridor; it preserves the caller's
scope without inventing a root bypass. `tests/target.rs` reproduces that kernel limitation.
A host needing a structural corridor must arrange it at the kernel boundary.

## A screen is a space (ledger #3361)

A screen composes references and spaces; the face composes them away before the descriptor
projects.

- **Settings** are names, `urn:iki:ui:setting:name:{name}` (`target`, `theme`, `locale`,
  `density`, `viewer`, and the accessibility settings `motion`, `text-scale`, `spacing`,
  `target-size`; contrast is asked for through the theme, `high-contrast`), answered by the space the screen runs in. A setting resolves in
  one order, nearest last: the library's default, the host's configuration, the active
  ui-config's setting defaults (`config::Configs::layer`: read from the config's source through
  the kernel inside the setting's own answer, so an edit to `config/{c}.outline` reaches every
  cached setting that took a value from it), the person's preference, an explicit
  value in the request. The last present wins, except that a person's accessibility value
  (`setting::is_accessibility`: the accessibility settings and `theme`) is theirs: neither a
  host's pin (`setting::Stack`) nor a request value overrides their stated preference, or their
  profile's, and a request value (`setting::request_space`, `Preferences::request_space`) fills
  such a setting only where they stated none. A host can pin any other setting. A person's preferences are ONE resource,
  `urn:iki:ui:preference:person:{p}`, whose body holds `name value` pairs (a Sink sets only the
  names it gives, an empty value removing one, and keeps every other stored name: saving one
  preference changes only that one; Delete clears the set), readable and writable by that person only (`preference::Preferences`), and a profile, `urn:iki:ui:profile:name:{profile}`, sets several
  at once. The demo host mounts the preferences screen at `/page/preferences`; no face reads the
  accessibility settings yet, so only their defaults hold. The library's space answers
  each with its default; a host builds a named screen space (`setting::screen_space`) and
  injects it ahead of the root with `Kernel::issue_in` (`setting::scope`).
  `urn:iki:ui:face:screen:{screen}` reads its target from `setting:name:target` there;
  `urn:iki:ui:face:target:{target}:screen:{screen}` stays the entry point that names one. Each
  screen space is its own cache partition, and every answer stays keyed on the capability.
- **A `reference`** (`resource`, `fallback`) names a resource. The face reads it under the
  CALLER's capability; one the caller may not read is withheld: its fallback text renders, and
  the value is in no byte of the face and no cache entry readable under that grant.
- **A `region`** (`label`, `allow`, `scopes`) is a group whose children compose in a narrowed
  space: `Invocation::confine` to the names `allow` lists and the screen's settings, read under
  the caller's capability attenuated to `scopes`. A reference, an element definition or what an
  element's expansion reads outside it is `Unresolved`, and the face refuses.
- **A write-only field** names its own `resource`: the face makes it a form that sinks to that
  resource (input `password` by default), and it holds no `value`, so a password or a card
  number is never read back into the screen.

`reference` and `region` are structural nodes, not kinds: their shapes are
`urn:iki:ui:structure:name:{name}`, their examples `urn:iki:ui:example:structure:{name}`, and the
JSON-LD context names them. `tests/space.rs` and `tests/reference.rs` hold the behaviour, and
`tests/model.rs` holds the shapes and the validator to agreement. The demo's contact screen
references `urn:iki:uidemo:inbox`, which the door's grant may not read: every visitor sees its
withheld rung.

## The demo

```sh
cargo run -p ikigai-ui-demo            # http://127.0.0.1:8080/
cargo run -p ikigai-ui-demo -- 127.0.0.1:9000
```

One binary (`demo/`, the workspace member `ikigai-ui-demo`, never published), one kernel and
one ikigai-web door. It serves four pages in the shared shell:

- `/` or `/page/gallery`: the gallery screen, every node kind rendered by the html target.
- `/page/elements`: the custom elements (`rating`, `card`, `key-value`, `tag-list`, each
  expanded into core kinds by the html target, `disclosure`, native as `<details>`, and `meter`, a labeled reservoir reading
  native as `<meter>` with value text; the GPUI face draws a palette bar and the same text).

  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/elements-dark.webp">
    <img src="docs/screenshots/elements-light.webp" width="480" alt="The demo elements page: a rating reading Service: 4 out of 5; a Field notes card with two links; a Gauge 14 key-value table of station Mill Lane, level 2.31 m, read 2026-11-10; a tag list of hydrology, flooding and open data; a closed disclosure asking How often is the gauge read?; and a reservoir capacity meter at 82 of 100, outside its optimum region.">
  </picture>

- `/page/contact`: a contact form. **The form is a client generated from the service's
  model, not written by hand.**

  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/contact-refusal-dark.webp">
    <img src="docs/screenshots/contact-refusal-light.webp" width="480" alt="The generated contact form after a refused submission: name Ada Example, email ada-at-example with the refusal 'an address like ada@example.org' in red directly under the email field, topic question, a message, and a Submit button.">
  </picture>

  The model is the contact service's own contract (the
  one its OpenAPI description is projected from). `urn:iki:ui:screen:name:contact` is an alias
  for `urn:iki:ui:form:resource:urn:iki:uidemo:contact`, and the html target renders the
  generated node. The same generation works from an OpenAPI document
  (`urn:iki:ui:form:openapi:{doc}:operation:{op}`) or other models. Submitting the form calls
  the Sink that contract describes. That Sink takes `name`, `email`, `topic` (one of
  `question`, `feedback`, `support`) and `message`. They arrive as an argument envelope in the
  POST body. The Sink validates them, refuses a bad one with `InvalidArgument` naming the
  field (the shell lands the refusal on it), and stores the message at
  `urn:iki:uidemo:submission:id:{id}`. `urn:iki:uidemo:submission` lists the stored ones. Both
  require `urn:cap:uidemo:submission:read`, which the door does not grant.
- `/page/support`: the support matrix, what each target renders of each node kind.

  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/support-dark.webp">
    <img src="docs/screenshots/support-light.webp" width="480" alt="The support page: a table of each node kind against the gpui and html targets, html rendering every kind and gpui rendering some and falling back to text or a list for the rest; below it, the custom elements, expanded on both targets except the native disclosure and meter, and each target's capabilities.">
  </picture>

### Choosing a ui-config from the command line (ledger #5204)

Both demo hosts, the HTML one and the native one (`ikigai-ui-demo-native`), take the same five
ui-config options, and `--help` names them: `--config-file PATH` (the host's TOML
configuration, `[ui.config]` with `default` and `switch`), `--config-default NAME`,
`--config-switch off|shipped`, `--config-list` and `--config NAME` (or `--config=NAME`).

`--config-list` prints the configs that can be chosen here, one per line, and exits 0 without
serving or opening a window. It reads the same file and flags a start would; a config whose
file does not load is named on stderr with its reason and left out, and a default that does
not load is refused as a start refuses it. With `--config NAME` also given, `--config-list` is
still a list and nothing else: it lists the same configs, the default still marked (a
selection does not change the default), and it exits 0 without opening one; a NAME that is not
available is refused first, as a start refuses it, with exit 2 and no list:

```console
$ cargo run -p ikigai-ui-demo -- --config-switch shipped --config-list
default (default): Default. Today's screens.
compact: Compact. The same tasks with less on each screen.
simplified: Simplified. One task per screen, in plain words, with a step counter.
focus: Focus. Only the current task: no counters or secondary panels.
board: Status board. What is waiting, at a glance, above the pages.
rail: Side rail. Pages down the side, with room for the page.
place: One place at a time. The places first, then the pages of the one you are in.
$ cargo run -p ikigai-ui-demo -- --config-list
default (default): Default. Today's screens.
Switching is off (ui.config.switch = "off"): this host opens only `default`.
```

`--config NAME` opens this run in a config for the run alone: nothing is written, the
configured default does not change (the list still marks it), and a person may still choose
another on the preferences screen, which wins over the selection. A name that is not available
is refused at start, and the sentence lists the ones that are; with switching off, only the
default may be named:

```console
$ cargo run -p ikigai-ui-demo -- --config-switch shipped --config simplified
ikigai-ui demo on http://127.0.0.1:8080/ (the gallery, /page/elements, /page/contact, /page/support)
$ cargo run -p ikigai-ui-demo -- --config-switch shipped --config sepia
ikigai-ui demo: --config: the ui-config `sepia` is not one this host offers; the ones it offers are: default, compact, simplified, focus, board, rail, place
```

### The page's navigation, arranged by a ui-config (ledger #5313)

A host states once what its pages are, and the active ui-config says how they are arranged
(`ikigai_ui::navigation`). The host builds a `Navigation`: its groups (name and label, in order)
and its entries (name, label, href, group, optionally a count: the name of a resource whose
answer is a whole number, and the words that go with it, "messages received"; optionally the
grants the caller must hold, so an entry the viewer may not use is absent), and optionally a
"Go to" box (a label and a plain GET form with one text field). It binds
`navigation::space(navigation, Some(configs))`, checks its configs against it
(`Configs::navigation`), and turns it on for a family with `Pages::navigation(true)`.

| name | what it is |
|---|---|
| `urn:iki:ui:navigation` | the entries the caller may use, in the host's groups and order, JSON |
| `urn:iki:ui:navigation:entry:name:{e}` | one entry, JSON; NotFound for a caller who may not use it |
| `urn:iki:ui:navigation:arranged:page:{p}` | the entries in the active config's arrangement, page `p` current, counts read, JSON |
| `urn:iki:ui:html:navigation:page:{p}` | the same, as markup: ONE `<nav aria-label="Pages">`, each group a list named by its label |
| `urn:iki:ui:navigation:family:{family}:page:{p}` | what the shell splices right after `</header>`: the family's navigation when it turned it on, else nothing |
| `urn:iki:ui:navigation.css` | the forms' stylesheet, linked from inside the navigation |

A config arranges it with a `navigation` part, in both written forms:

```text
config name=rail label="Side rail" summary="Pages down the side, with room for the page."
  navigation form=rail
    group name=work label="Work"
      entry name=dashboard
      entry name=queue
```

```lisp
(config :name "rail" :label "Side rail" :summary "Pages down the side, with room for the page."
  (navigation :form "rail"
    (group :name "work" :label "Work" (entry :name "dashboard") (entry :name "queue"))))
```

`form` is `bar` (groups on one line that wraps; the default, and what a config with no
`navigation` part gets, in the host's own order), `board` (the entries with a count as tiles,
then the rest as a plain line of links), `rail` (the groups in a column at the start side; a
"Pages" disclosure above the page where it is narrow) or `place` (the groups first, each a link
to its first entry with the sum of its counts, then the current group's entries). An entry the
host offers and the config does not name is under a last group, "More", so no page is lost. A
config may label a group but not relabel an entry or change its address; an entry the host does
not declare is refused at validation, naming the line. A sum adds only counts with the same
words; a group whose counts differ, or that holds a count that could not be read, shows none
(a part of the total is never shown as the total), and so does a sum that would overflow. A
count that cannot be read shows no number. `rail` is sent closed: below 72em it is a "Pages"
disclosure whose summary says the counts; from 72em, in a browser with `::details-content`,
its content shows and the summary is hidden (elsewhere the disclosure stays, at every width).
The 72em is the page's own text size, so 200% text needs a window twice as wide for the column.
The native (GPUI) face reads the same arranged data and draws every form as `bar` does.

The demo declares its six pages in two groups ("Explore" and "Talk to us"; Lenses and Contact
with a count) and a "Go to" box (`/goto?q=`, the page whose name or title is `q`, else a page
listing every page), and ships three more configs, `board`, `rail` and `place`. With switching
on the preferences screen's Layout choice lists all seven, and `--config rail` opens a run in
one. With switching off and a default config that has a `navigation` part
(`--config-default rail`), the declared navigation is served in that fixed layout. With
switching off and the shipped default, which has none, the demo serves its hand-written
header, byte for byte as before:

```console
$ cargo run -p ikigai-ui-demo -- --config-switch shipped --config rail
```

### The kernel debugger (ledger #4775)

The front page's "Kernel debugger" link opens
`/workspace/urn:iki:ui:workspace:person:urn:person:demo:name:debug`: a debugger made of data,
six lenses and one workspace over the kernel's own readouts, with no renderer written for it.

```sh
cargo run -p ikigai-ui-demo
# then open http://127.0.0.1:8080/workspace/urn:iki:ui:workspace:person:urn:person:demo:name:debug
```

| Pane | Lens | Reads | Drawn as |
|---|---|---|---|
| Spaces | `kernel-space` | `urn:kernel:topology` | a tree |
| Actions | `kernel-action` | `urn:kernel:actions` | a table |
| Catalog | `kernel-catalog` | `urn:kernel:catalog`, joined with `actions` for each endpoint's door | a table |
| Cache | `kernel-cache` | `urn:kernel:cache` | a list, grouped by the name each entry hangs from |
| Explain | `kernel-explain` | `urn:kernel:explain target={name}` | a table: each chain member's answer in words, each required scope held or lacked by the caller |
| Dependents | `kernel-dependent` | `urn:kernel:dependents thread={name}` | a table: what a cut of the name would recompute |

The lenses are `assets/debug/*.json` and `*.rq`, and the workspace is
`assets/debug/workspace.json`. A host mounts them with one call,
`ikigai_ui::debug::mount(person, selected)`, which returns the space and the workspace's IRI
(the demo's is `ikigai_ui_demo::debugger()`). Each pane reads its readout through
`urn:iki:ui:lens:readout:name:{readout}[:subject:{iri}]`, under the viewer's capability, and
never from the cache. Selecting a name in Actions, Catalog, Cache or Dependents (the `name` role)
focuses Explain and Dependents on it, and the status region says so once.

A resource's name in a pane links to its own view, `/ui/view/resource/{iri}`, which the demo
serves as a page (`Pages::views(true)`, ledger #5404). A resource whose plain read wants an
argument (`urn:sparql:select`, say) shows its title, summary and contract and says which argument
it cannot be shown without; a name that no endpoint answers (a chain or space of the topology)
says so in one sentence.

The demo's viewer does not hold `urn:cap:kernel:inspect`. So Spaces, Catalog, Cache, Explain and
Dependents each say that they are withheld and name that scope; Actions still answers. The
panes have no pane for `urn:kernel:uncached` yet: it answers only `text/plain` today. The
native window does not show the debugger yet.

There is no sign-in yet: the door grants every request a write to the contact service and
nothing else. Sign-in comes later (#2169). The submissions live in memory and are gone
when the process stops. `demo/tests/door.rs` drives the door end to end.

### Choose a demo person (ledger #5205): a demonstration, not authentication

```sh
cargo run -p ikigai-ui-demo -- --person-step
# then open http://127.0.0.1:8080/person
```

`--person-step` turns on a page, `/person`, where a visitor picks one of three demo people.
It is in the web demo only: the native demo (`ikigai-ui-demo-native`) refuses the option,
since it serves its door under its one fixed person. Each person has different grants, all
listed in one file, `demo/people.json`:

| Person | May |
|---|---|
| Owner (`urn:person:owner`) | read and write everything the demo has, the kernel debugger included |
| Reader (`urn:person:reader`) | read the inbox and the stored messages, and write nothing: no contact form, no workspace change |
| Narrow (`urn:person:narrow`) | send a message and arrange their own workspace, read the stored messages without the sender's email, and not read the inbox |

After choosing, every request composes under that person's capability, resolved per request.
What they may not read is absent: the inbox, the contact form, a message's `email` field, the
debugger's panes. Each person has their own preferences (posted to `/preference/person/{iri}`)
and their own `contacts` and `debug` workspaces, which "Workspace" and "Kernel debugger" open
(`/my/workspace` too). Nobody chosen holds the door's public grant, the same as with the step
off. "Switch person" and "Leave" are in the host's own header on every page. The page is the
host's trusted path: no ui-config can replace it or draw into it.

Two things to know:

- A page that is already open shows the new person after a reload or on its next request, not
  by itself: nothing tells an open page that the cookie changed.
- A workspace can be read by anyone who knows its name, as before this step. Only its owner
  may change it, and a copy is saved in the copier's own partition, which needs their own
  write.

**This is not authentication. Never copy it into a real host.** The chosen person travels in a
cookie, `uidemo-person`, whose value is the person's short name. Anyone can write that value,
so it is a bearer value. That is acceptable here only because nothing real is behind it: no
identity, and no data beyond the demo's fixtures held in memory. Its limits:

- `HttpOnly`, `SameSite=Strict`, `Path=/`, one hour; read only from a loopback peer.
- The demo refuses to start with `--person-step` on any address but loopback, and says why.
- While the step is on, the door answers only to `127.0.0.1`, `[::1]` and `localhost` with its
  own port; any other `Host` gets one sentence and `421`, so a page that points its own name at
  127.0.0.1 reads nothing.
- Every write the door takes (choosing a person included) must come from the door's own page:
  a cross-site post is refused `403` by `ikigai_web::OriginCheck`. The form works without
  script: the door sends `Referrer-Policy: same-origin` (not `no-referrer`, under which a
  browser's form post says `Origin: null`).

A real host carries a credential bound to its holder, such as a passkey's signed session.

With the step off (the default) the demo behaves as before, its one fixed person included.
`demo/tests/people.rs` drives the step end to end.

## Lenses

A host can compare the same SELECT lens result in two named contexts with
`context::diff`. Pass the lens result Source request, the viewer's capability, the
before and after contexts, and a projected variable that uniquely identifies each
row. It issues each read in its own context and returns SPARQL results JSON, with
`key`, `change` and `role` columns, the original columns, `before` and `after` as
readable text (`name: value; ...`), and the complete bindings as JSON text in
`beforeJson` and `afterJson`. Added, removed and changed rows are named in words.
The `diff` renderer shows the key first, then the change, before and after, and
marks the rows. Hosts can parse the
result with `lens::rows` and render it with `lens::expand` and that renderer.
Duplicate, unbound or blank-node keys, incompatible result shapes and answers past
the lens's bound are refused; a query's own LIMIT defines its answer. Projected
context variables are compared too, so omit them when they are not part of a row's
meaning.

A lens pairs a read-only SPARQL query with a named renderer template. The templates
are JSON data, expanded into ordinary core nodes; HTML and GPUI use the same screen,
radio lens chooser, linked selection, and checkbox facets. Queries still run under
the caller's capability and the store's time and answer budgets. A denied graph is
reported as withheld in words.

A lens can choose another renderer for a large answer (ledger #5649). For example,
this definition keeps the drawing through 50 nodes and 150 edges. Exceeding either
limit switches to a table and puts the reason before it in the model.

```json
{
  "renderer": "graph",
  "large": {"nodes": 50, "edges": 150, "renderer": "table"},
  "legend": "Connections",
  "bound": 100
}
```

Either graph limit can stand alone. For a row count use
`"large": {"rows": 50, "renderer": "table"}`. Omit `large` to keep one renderer.
Use different templates. The `construct` renderer builds a whole model and cannot
switch. A CONSTRUCT **query** with a template has `node` and `label` columns.
The graph and violations drawings can count nodes or edges. A SELECT drawing
counts distinct IRI values of `?node` in the answer window, including the extra
row, and has no edges. A CONSTRUCT counts the entire returned graph, including
nodes reached only by edges, before applying the display bound or laying it out.

Load `urn:iki:ui:lens:name:{lens}:prepared` at setup to check the definition and
query together without running the query. Hosts with both files in memory can
use `Lens::parse`, `lens::prepare` and `Lens::check_large`. The second renderer
must be built in. A table accepts any projection. For a template that names
columns, project them explicitly in SELECT (aliases work). A missing column
fails preparation even if the query would return no rows.

The viewer's authorized result supplies both the count and the content. For SELECT,
the read window is the larger of `bound` and the row or node limit (at most 1000),
or 1000 if either template uses a structured window. The query asks for one extra
row to detect overflow. An explicit query LIMIT still holds. The chosen template
keeps its usual display bound. For a list with a bound of 20 and a row limit
of 50, 50 rows keep the list. At 51 the table shows the first 20 and the reason
says “more than 50 rows.” No additional count query runs.

A lens can give a successful empty answer its own sentence. For example, a host that
labels a view context "08:00" for the start of a shift can put
`"empty": "No alerts since the shift started at {context}."` in the lens JSON.
Use a time that describes the actual query window. The sentence does not filter the query.

| Slot | Value already available to the view |
|---|---|
| `{focus}` | The resource IRI |
| `{lens}`, `{legend}` | The lens name and its heading |
| `{context}`, `{as-of}` | The named context's label and its UTC instant |
| `{facet:since}` | The selected value of a declared facet named `since` |

A sentence can also be literal text. Values are inserted once as plain text. If the lens
omits `empty` or a slot has no value, the view uses its usual sentence. Blank templates,
unmatched braces, unknown slots and undeclared facets are refused. The filled text is
limited to 64 KiB. Only zero rows or an empty constructed graph use the sentence.
An ASK answer of "no", a refusal and a result past the bound keep their own wording.

Each facet checkbox says how many rows choosing it would select (ledger #3945), as its
description: "Selects 4 rows.", "Selects no rows.", or "Selects more than {bound} rows."
past the answer window. A count is the very result request the view makes when that value
is chosen (the facet's choice replaced, the other facets kept), so it runs the same query
under the caller's capability and context and is the same cached result. A value over what
the caller may not read is never counted: it says "Not counted: you may not read what this
lens reads.", and a view whose result is denied asks for no counts at all. A count never
fails the view: one that cannot be read (a time budget, a malformed answer) says "Not
counted: the count could not be read." A render counts at most 64 values; the rest say "Not
counted: too many facet values to count." A `construct` lens shows no counts.
A [per-row lens](#one-graph-per-row-ledger-5648) counts only the current
selection so a count never probes an undisplayed row.

A vocabulary lens can declare gestures in its JSON definition:

```json
"actions": {
  "extend": {"graph": "urn:example:vocabulary"},
  "connect": {"graph": "urn:example:vocabulary"}
}
```

`urn:iki:ui:lens:name:{lens}:action:extend` and `:action:connect` are data on
Source and named Sinks on submission. The surrounding screen offers a linked
selection, links to select rendered terms, editable term fields (including terms
from another vocabulary), and forms generated through
`urn:iki:ui:form:resource:{action}`. `selected=` and `target=` pre-fill those forms.
Extend adds `target rdfs:subClassOf selected` and types the new class; connect adds
`selected relation target`, choosing `rdfs:subClassOf`, `owl:equivalentClass`, or
SKOS `exactMatch` / `closeMatch`. No renderer executes a gesture.

Forms appear only when the caller's `urn:kernel:actions` offers
`urn:iki:store:graph-update` and the caller holds
`urn:cap:store:write:graph:<graph>`. Submission checks again. The lens fixes the
graph; form inputs cannot override it. Extend verifies the selected class through
`urn:iki:store:graph-ask`. If `urn:iki:ui:lens:shapes:{graph}` exists, the proposed
complete graph is checked through `urn:shacl:validate` before writing. These reads
need the graph's read grant too. SHACL is a pre-flight, not an atomic transaction
with other writers. The store cuts the graph's thread on success, refreshing lenses
that read it. Refusals remain at the form on both faces.

The operations composition is
`urn:iki:ui:view:lens:operations:resource:{personal-iri}`, also available through
`/lens/name/operations/resource/{personal-iri}`. Its ordinary text field accepts a
personal dropped set, for example:

```json
[{"iri":"urn:person:alice"},
 {"value":"2","datatype":"http://www.w3.org/2001/XMLSchema#integer"}]
```

The selection is request-local, never shared mutable state. Resource types are
read under the caller's capability (JSON-LD or the host's RDF/SPARQL reader);
literals default to `xsd:string`. The capability-scoped manifold ranks matching
Sink operations. Each operation uses its generated form, pre-filled by input
class, with editable values. Submission goes through
`urn:iki:ui:lens:operation:{operation-iri}`, which rechecks availability and calls
`urn:kernel:validate` before invoking the target under the same capability.
Selections are limited to 32 values, and the first 32 fitting forms are shown;
limits and withheld reads are said in words. Template operations that still need
IRI bindings are omitted. The kernel validation argument format cannot escape
ampersands or newlines, so those submitted values receive an explicit refusal.

The four structured examples are attached to `urn:iki:ui:example:graph:lenses` by
`lens::examples()`, which the demo installs. Open, for example,
`http://127.0.0.1:8080/lens/name/demo-board/resource/urn%3Aiki%3Aui%3Aexample%3Agraph%3Alenses`.
The chooser opens the other examples. On macOS, open the same screen natively with:

```sh
cargo run -p ikigai-ui-gpui --bin ikigai-ui-demo-native -- 127.0.0.1:8080 light \
  lens:demo-board:resource:urn:iki:ui:example:graph:lenses
```

| Template | Projected columns | Behavior past the display bound |
| --- | --- | --- |
| `thread` | `item`, `label`, optional `replyTo`, `participant`, `participantName`, `time` | Each long thread keeps its root and first and last replies, ordered by time, with a reply count. Participants remain a separate list. |
| `board` | `item`, `label`, `status`, `assignee`, `assigneeName`, `related` | Status columns page independently within their own rows, using the same one-based **Column page** control. Each reports its page count; short columns can be empty on later pages. |
| `tree` | `item`, `label`, optional `broader` | Counts unique descendants in the answer. Stops after the display bound or 16 levels, says where it stopped, and keeps links in Selection. Cycles are disclosed. Map SKOS broader/narrower or `rdfs:subClassOf` onto `broader` in the query. |
| `timeline` | `item`, `label`, `time` | Orders RFC 3339 instants, normalizes day groups to UTC, and shows the first bounded rows per day. Missing or invalid dates go under Undated. |

These renderers read an answer window of at most 1000 rows (plus one to detect
more); the display bound applies inside that window. Counts and first/last replies
describe the window, not an unseen dataset. An overflow notice says when the window
is incomplete. Explicit query LIMITs and stricter store budgets still apply. Every
result item remains in the linked Selection list through the home mapping. Narrow
large answers with queries or facets. Board paging is a presentation parameter,
not SPARQL text, and preserves selected facets.

The `session` template renders a bounded, chronological list of recorded tool calls. Its
query projects `time`, `tool`, `outcome`, `duration` (milliseconds), and `digest`;
`demo-session` illustrates the mapping from ikigai-log's `ToolCall` vocabulary. The
fixture is fictional. The renderer shows neither prompts nor argument or result text,
and does not create a live announcement region. A host supplies the session trail,
query and any live updates; the example reads a fixed session from the demo graph.

The bounded template operations are documented in [`lens`](src/lens.rs): grouped
repeats, distinct values, ordered UTC day groups, and an identity/parent hierarchy.
`urn:iki:ui:hint:group:columns` asks a face to wrap a group's children as columns;
a face without that hint keeps their stacked reading order. GET navigation forms
work with or without browser script and navigate through the native snapshot worker
in GPUI. Renderer assets, example queries, and the demo fixture live in
[`assets/renderer`](assets/renderer) and [`assets/lens`](assets/lens).

![The board after choosing page two and the Todo facet, showing its fourth task.](docs/screenshots/lens-board-page-2-light.webp)

### The map renderer (ledger #3887)

A lens whose renderer is `map` draws its rows' coordinates: each row's `?geo` a `geo:` URI
(RFC 5870, WGS 84) or a WKT literal (`POINT`, `MULTIPOINT`, `LINESTRING`, `MULTILINESTRING`,
`POLYGON`, `MULTIPOLYGON`, longitude first, optionally led by GeoSPARQL's CRS84 IRI; any other
coordinate system is refused in words, never guessed). Its accessible equivalent is not an
afterthought: the renderer IS a table of the same rows (`?item` as a link through the home
mapping, where it is in words, the coordinates as given), and a face that claims
`urn:iki:ui:hint:map:` (the html face) draws the map from that table, before it. Each point
or region is a link to the same href as its row's link, so a click on the map selects what the
row selects, in a lensed page or a workspace pane alike; the SVG is `aria-hidden` and its links
take no tab stop, so keyboard and screen reader users meet each place once, in the table,
which the map's caption links to. A row the map cannot draw stays in the table and says why.
GPUI, and any face that does not claim the hint, shows the table alone.

The base map's tiles are a resource the host binds at `urn:iki:ui:map:tiles`:
`{"template": "/tiles/{z}/{x}/{y}.png", "attribution": "…", "max_zoom": 18}`. The template
must be a path on the page's own origin (a host proxies a tile service there), so no
third-party URL is ever written into a page; one that is not, or a missing attribution, is
said under the map and the places are drawn on a plain ground. Unbound, there are no tiles.
At most 10,000 positions are drawn and 24 tiles fetched. The demo lens is `demo-map`.

![The demo map: an office, a station, a park drawn as a region and a river walk drawn as a line, then the table of the same five places, the archive saying it is not on the map.](docs/screenshots/lens-map-light.webp)

### One graph per row (ledger #5648)

Use `per-row` when a SELECT answer names the graphs to read. For example, a
`stations` lens can list stations from one catalog and project each station's
latest reading graph as `?reading`. Give it a stable order and a bound of at
least 50 for this example.

```sparql
SELECT ?focus ?station ?reading WHERE {
  GRAPH ?focus { ?station <urn:example:readingGraph> ?reading }
} ORDER BY ?station
```

Set the catalog lens's `graphs` to `["{focus}"]`. A second lens uses the same
focus and names the first lens and its graph column in place of `graphs`.

```json
{
  "renderer": "table", "legend": "Station readings", "bound": 50,
  "per-row": { "lens": "stations", "graph": "reading",
               "prefix": "urn:example:readings:" }
}
```

The required `prefix` is one string or a nonempty list of strings, each an IRI
ending in `:` or `/`. Only graph names starting with a declared prefix may be
read. A row cannot name this lens's own result. Each request gets one allowed
graph IRI through `graph=`; no row text enters the query. Graph reads that wait
without blocking a thread run at the same time. Reads that block a thread do
not, and the page waits for its slowest row. In a release build, 50 rows that
are never cached cost about 110 ms per view.

```sparql
SELECT ?focus ?temperature WHERE {
  GRAPH ?g { ?sensor <urn:example:temperature> ?temperature }
}
```

The table keeps the catalog order and adds the temperature column. No match
leaves that cell unbound. More than one match or conflicting bindings for a
shared column refuse the answer. Use an aggregate or an ordered `LIMIT 1` to
choose one reading. A graph column must hold an IRI, including when computed
with SPARQL `IRI()`. A literal or a comma in a graph name refuses the batch
before any reading is requested. An unbound graph name is unavailable.

The source must be an ordinary SELECT lens with a bound at least as large as
the second lens's. The second bound is 1–50, even for a renderer with a larger
answer window. The extra source row signals overflow and is never probed.
Both queries run under the viewer's capability and context. Every row graph
must belong to the context's corpus when it has one. A row graph that cannot
be read, including a denied graph, an unbound or missing name, an invalid RDF
graph, or a graph outside the prefix or corpus, leaves its row in place with
“Not available” in its detail columns. The page says how many rows could not
be read. Name the detail columns in the SELECT: with `SELECT *`, a page on
which no row could be read has the count and no detail columns. “(none)” means
the graph was read and had no match. An unavailable row keeps the answer
uncached so it can recover. A denied source lens still withholds the whole
result. A live reading keeps the result live.

A per-row lens can also have a [`large`](#lenses) rule. Its row or node limit is at most its
bound, because no row past the bound is read. The second template may use the source lens's
columns too; those are checked when the lens is prepared, not by `Lens::check_large`.

Declare matching facets on both lenses to limit the source rows before the
graph reads. The selected value gets the displayed answer's count. Checking an
alternative's count would require reading graphs outside the displayed rows,
so its checkbox explains why it was not counted.

### A lensed view in a named context (ledger #3943)

A host can issue any lensed view (or a screen or workspace holding one) in a named
**context**: a closed JSON resource with a `label` and up to three narrowings,
`as-of` (an RFC 3339 instant), `scopes` (a narrowed principal) and `corpus` (the
graphs a lens may read). The host turns it into corridors with
[`context::issue`](src/context.rs): the context's space, binding
`urn:iki:ui:view-context:in-force` and named by the SHA-256 of the context, ahead of
the root, under the viewer's capability attenuated to `scopes`. Each view says its
context in words ("In the context “Spring audit”: as of 2026-03-01T00:00:00Z; …").

- **As of an instant.** A lens declares `"as-of": "{variable}"`, the variable its
  query binds to the instant as an `xsd:dateTime` term (projected, like the focus,
  and kept out of the rendered columns). Write the filter so that it holds outside an
  as-of context too: `FILTER (COALESCE(?at <= ?asOf, true))`. A lens that declares
  none **refuses** an as-of context in words, and runs nothing, rather than show the
  present. Declare it only where every source the lens reads only appends (ledger
  events, layer feeds, log segments, git): the store keeps no snapshots.
- **As another principal** is only an attenuation of the viewer's own grant. A context
  naming a grant the viewer does not hold, including another principal, is refused;
  the lens's own reads also attenuate to the context's scopes.
- **Over a corpus**: a lens reads only its graphs that are in the corpus (none, and it
  says so), and a lens naming no graphs reads the corpus.

### Knowledge lenses

`lens::examples()` also installs the fixture-backed `answer`, `passage`,
`entity-card`, and `disagreement-list` lenses. Open the
[example answer](http://127.0.0.1:8080/lens/name/answer/resource/urn%3Aiki%3Aui%3Aexample%3Aknowledge%3Aanswer)
in the running demo. Its citations open the passage lens, where the document
text is listed in order with the cited range labeled and highlighted. The
entity card lists accepted facts and neighbors. Its lens chooser offers
`entity-neighborhood` for the same neighborhood as a graph with a text table.
The disagreement table places the two passages and their ranks side by side.

Hosts can bind their own definitions at `urn:iki:ui:lens:name:{name}` ahead of
`lens::examples()` and set `graphs` to their own graph resources. The queries
under [`assets/lens`](assets/lens) define what each lens reads. Replace the
query at `urn:iki:ui:lens:name:{name}:query` to map a different vocabulary to
the same renderer columns.

The `answer` and `passage` lenses read the answer that ikigai-knowledge's decision
trail returns with `as=text/turtle`. Each topic's answer has its own keyed IRI,
`urn:knowledge:trail:corpus:{c}:topic:{digest}`, where `{digest}` is the hex
BLAKE3 of the topic text (`ikigai_knowledge::trail_answer_iri`). Point a host's
`answer` lens `graphs` at that answer, and set the focus to the keyed IRI. A
focus of the unkeyed `urn:knowledge:trail:corpus:{c}` matches no claim, so the
answer lens is empty and reports no error. Each claim is one `oa:Annotation` at
`{answer}#claim-{digest}-{n}`, where `{digest}` is the claim's own digest. Focus
the passage lens on that IRI. The claim's sentence is the annotation's
`oa:bodyValue`. Its target names the cited passage with `oa:hasSource`, an
`oa:TextQuoteSelector`, and an `oa:TextPositionSelector`. The answer lists claims
in `n` order, the number after the last hyphen. It reads three terms from the published
[`https://ikigai-rs.dev/ns/knowledge#`](https://ikigai-rs.dev/ns/knowledge)
vocabulary on the answer's own IRI. `knowledge:abstained` makes the answer say
that it abstains. `knowledge:removedClaims` reports how many claims the citation
check removed. `knowledge:truncated` reports that the context was cut. The
passage lens takes the cited text from the source's `rdf:value`. For a work-ledger
passage, it takes the text from `dcterms:title` and `ledger:body`, joined by a
blank line when both exist, which is the text ikigai-knowledge quotes. The
passage query checks the quote against the zero-based, end-exclusive Unicode
code point range before marking it. See
[Web Annotation selectors](https://www.w3.org/TR/annotation-model/#selectors).

The `entity-card`, `entity-neighborhood`, and `disagreement-list` lenses still
use the fixture-only `urn:iki:ui:fixture:knowledge:` namespace. ikigai-knowledge
has no terms yet for these fields:
`k:acceptedFact`, `k:proposedFact`, `k:neighbor`, `k:citation`,
`k:disagreement`, `k:left`, `k:right`, and `k:authorityRank`.

## The test kit

`ikigai-ui = { version = "0.6", features = ["testkit"] }` as a dev-dependency gives a UI repo:

- `snapshot`: pages held to files in the repo (written once, never re-blessed by a switch);
  `snapshot::assert_snapshots` checks every page, writes all missing files, then fails once
  listing every new, changed, or unreadable snapshot;
- `vectors`: FND-H's escaping and link vectors, ikigai-fn's file verbatim, to run any escaper against;
- `contrast`: the floor for every palette, through ikigai-a11y;
- `lint`: no hex color outside the palette tables, every `var(--x)` defined;
- `site`: rendered pages written as a static site, for axe.

And axe as a CI step:

```yaml
  axe:
    uses: ikigai-rs/ikigai-ui/.github/workflows/axe.yml@main
    with:
      prepare: cargo run --example axe_site -- target/axe-site
      site: target/axe-site
```

It serves the site with the door default CSP and fails on any WCAG 2.2 A/AA violation, page
error or console error, in light, dark and more-contrast media.

## Decisions

The UI conventions record (D7, D12, D13, D14, D17, D18) is the design; this crate is its shared
path. Migrating the existing apps onto it comes after the demo app and book.

Two of those decisions stand as amended on 2026-11-01 (ledger #2133, carried out in #2832):

- **D13, one status region.** `#status` is the page's only live region. A refusal note beside its
  control is plain text with no role; the control points at it with `aria-describedby` (removed
  when the note goes), and `#status` says the same sentence politely, naming the control
  ("Load details: not found"). `role="alert"` is kept for a failure with no control to sit
  beside. Quiet elements and live views say nothing.
- **D12, the 3:1 floor on component borders only.** `--line` is the border that identifies a
  control (an input, a button) and is held to SC 1.4.11's 3:1. `--rule` is a decorative line (a
  table rule, a section divider), which SC 1.4.11 exempts; it is held to a stated 1.3:1 so no
  palette can make it vanish, and light keeps gonk's `#c9d1d9`. High contrast holds both to 7:1.
- **D12, a palette is data, read as a table.** `urn:iki:ui:palette:{name}` is a resource a host
  may rebind, so it is never spliced as text: `palette::Table::parse` reads it (every token of
  `TOKENS` once, each value `#rrggbb`, nothing else) and holds it to the floor (`PAIRS`) before
  either face draws with it. `tokens.css` is written from the parsed colors, and a palette that
  carries `}` or `;`, a value that is not a color or a pair below its floor refuses the stylesheet,
  naming why (ledger #3529). The native face reads the same table.

### Design notes

- The [ui-config design](docs/design/ui-config.md) describes how a host can ship, select and trust
  named arrangements of screens, slots, lenses, flows and setting defaults.

## License

MIT OR Apache-2.0. htmx is 0BSD (`vendor/htmx-2.0.4.LICENSE`).
