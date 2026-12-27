# Design: accessibility preferences a person sets once and every screen honors

Status: **design spike, ledger #5198, 2026-12-22; not built.** This document changes no code.
`tests/accessibility_preferences.rs` pins the facts it relies on about today's behavior.
Nothing here is a claim of conformance.

The floor the crate holds itself to, for everyone, is WCAG 2.2 AA, and its evaluation is in
progress: the acceptance criteria are held as data per node kind, with Pass, Fail or Blocked
for every check (`ACCESSIBILITY.md`). Sections 4.4 and 4.7 record two Level A defects
against that floor (SC 2.2.1 and SC 2.2.2). This document
covers what ADAPTS for each person. Two decisions from 2026-12-22 frame it
(`docs/design/ui-config.md` sections 2 and 7):

- A setting is a name, `urn:iki:ui:setting:name:{name}`. It resolves through, in order: the
  host's default, the operator's configuration, the active arrangement's defaults, the
  person's preference, and an explicit value at the point of use. The last value present wins.
- Needs that are VALUES are settings, gathered into named profiles. Needs that change
  STRUCTURE are alternate arrangements (ui-configs) that a host ships beside its default.

What follows: section 1 is what exists today, section 2 the survey, section 3 the model,
section 4 one entry per need, section 5 browser defaults, section 6 the portable profile,
section 7 privacy, section 8 agents, section 9 testing, section 10 the first set and its order,
section 11 where this design differs from the ui-config note, section 12 the decisions.

## 1. What exists today

Each line below was read at `origin/main` 823e965.

| Fact | Where |
|---|---|
| There are five setting names: `target`, `theme`, `locale`, `density`, `viewer`. | `src/setting.rs:32` |
| Their defaults are `html`, `auto`, `en`, `comfortable` and `anonymous`. | `src/setting.rs:34-40`; pinned by `the_five_settings_exist_with_todays_defaults` |
| A screen space refuses a name that is not a setting, so a new preference needs a new setting name. | `src/setting.rs:80-85`; pinned by `a_name_that_is_not_a_setting_is_refused` with `not-a-setting`, a name no design proposes, so the test holds when the setting stack (PR 120, ledger #5203) adds names |
| A value is text: nonempty, at most 256 bytes, no control characters. | `src/setting.rs:42`, `src/setting.rs:65-67` |
| Each screen space is named, and the name is part of every cache key under it. | `src/setting.rs:13-16` |
| A region passes the screen's settings through. | `src/region.rs:181-183` |
| Only `target` is read from the setting stack. `theme`, `locale`, `density` and `viewer` have defaults and nothing reads them from a screen space. | `src/target.rs:858` is the one call of `setting::read` outside `src/setting.rs` (`grep -rn "setting::read" src gpui/src`) |
| The page's `data-theme` comes from the page argument `theme`, not from the setting: `page_theme` reads the request argument and checks it against the four themes. | `src/lib.rs:1670-1678` (the argument is declared at `src/lib.rs:1709`), written by `assets/shell.html:2` |
| The same `theme` is a segment of a composed name: the shell splices `urn:iki:ui:chooser:{family}:{theme}`. | `assets/shell.html:17` |
| The native window's theme is its command line's second argument, not a setting. | `gpui/src/main.rs:46-47` |
| `locale` does not reach the page. The shell writes `lang="en"` whatever the setting says. | `assets/shell.html:2` |
| There are four themes: `auto`, `light`, `dark`, `high-contrast`. | `src/lib.rs:159` |
| `auto` follows `prefers-color-scheme`, and `prefers-contrast: more` selects high contrast. `data-theme` on `<html>` overrides both. | `assets/tokens.template.css:3-42` |
| `prefers-reduced-motion: reduce` removes every animation and transition. | `assets/tokens.template.css:78-80` |
| `forced-colors: active` is respected for splitters and drop targets. | `assets/base.css:216-219`, `assets/base.css:291-294` |
| A coarse pointer widens splitters. | `assets/base.css:215` |
| Controls the shell draws are 24px targets (WCAG 2.2 SC 2.5.8). | `assets/tokens.template.css:48-50`, `assets/base.css:190-193` |
| No color is the only cue: roles and selection also use rules and text. | `assets/tokens.template.css:55-66` |
| The theme choice is kept in this browser's `localStorage`, and it DOES reach the server: with no script the chooser's GET form submits `theme=`, and `theme=` in a URL wins over the kept choice and is remembered. | `ACCESSIBILITY.md:64-66`, `README.md:137-139`, `assets/shell.js:9`, `assets/shell.js:131-134` (read on the server by `src/lib.rs:1670-1678`) |
| The theme chooser's refusal repeats the requested name, theme included: "{name}: not a theme". | `src/lib.rs:459-463`, `src/lib.rs:546-549` |
| The native face writes: `Worker::submit` issues a form's Sink under the host's capability. | `gpui/src/worker.rs:165-190` |
| The native face reads no session and has no write lapse. | Search A (below) matches only a comment about a display session (`gpui/src/native.rs:88`) and a test's `elapsed()` (`gpui/src/native.rs:1913`) |
| The native face subscribes to nothing. Its only timer is a 16 ms poll of pending work. | Search B (below) matches nothing; `gpui/src/native.rs:203-205` |
| The scene renderer has no timer-driven animation. | Search C (below) matches nothing |
| The native face fetches no map tiles. | `grep -rln tile gpui/` matches nothing |
| A workspace page can maximize one pane (`maximize={key}`); the native face has no workspace. | `src/workspace.rs:16`, `src/workspace.rs:775-779` |
| `#status` sentences are single strings: `status(text, …)` writes the one text it is given, with no short or long form. | `assets/shell.js:173-183` |
| `#status` is the page's only live region. Badges, watchers and polls (`data-ui-quiet`) never speak. | `assets/shell.js:23-27` |
| Live views refetch on a cut, at most once a second by default, and `data-ui-push-rate` changes the interval. | `assets/shell.js:34-41` |
| Write that lapses disables controls, with a note beside them. It does not warn before or offer to extend. | `assets/shell.js:694-707` |
| Every drag has a form beside it: splitters resize from the keyboard through the "Layout" form, and panes move through the "Pane" menu's forms. | `assets/shell.js:59-65` |
| The `html` descriptor advertises `hover` and `motion`. `gpui` advertises `hover` and `multi-window`. | `assets/target/html.json:3-12`, `assets/target/gpui.json:3-12`; pinned by `only_the_html_face_advertises_motion` |
| `gpui` renders seven kinds and falls back for nine. | `assets/target/gpui.json:13-31` |
| The native theme follows the system's light or dark appearance only. | `gpui/src/theme.rs:38-49` |
| Native text sizes are fixed pixels: headings `30 - 2*level`, body 16. | `gpui/src/native.rs:785`, `gpui/src/native.rs:1408` |
| The native face has no accessibility tree. It reports no system contrast or text size. | `ACCESSIBILITY.md:264-275` |
| No magnifier, speech input, switch access or braille display has been used on either face. | `ACCESSIBILITY.md:251-254` |
| axe runs each page in three media modes: light, dark, and light with more contrast. | `axe/check.mjs:16-18` |
| A person's preference has a name, `urn:iki:ui:preference:person:{p}:name:{setting}`, stored as an atom and written by a Sink. A profile is `urn:iki:ui:profile:name:{profile}`. | `docs/design/ui-config.md` section 1 |
| No node kind carries audio or video. | `assets/kind/` holds 16 kinds: button, choice, field, form, group, heading, image, link, list, nav, option, scene, status, table, text, visual |

The searches the table names, run at the same commit from the repository root:

```sh
# A: the native face and sessions
grep -rn "session\|lapse\|expires" gpui/src
# B: the native face and push
grep -rn "EventSource\|subscribe" gpui/src
# C: timers in the scene renderer
grep -n "setTimeout\|setInterval\|requestAnimationFrame" assets/scene-renderer.js
```

## 2. Survey

| Source | What it says | What this design takes |
|---|---|---|
| ISO/IEC 24751 (AccessForAll), "Individualized adaptability and accessibility in e-learning, education and training": Part 1 is the framework, Part 2 the "personal needs and preferences" (PNP) statement, Part 3 the resource description. Catalog entry for Part 1: <https://www.iso.org/standard/41521.html>. The catalog page refused automated access when this document was written, so the edition and any revision are **not verified**. Two later standards exist and have not been read for this document, since iso.org refused those fetches too: ISO/IEC 24751-4:2023, Part 4, the "Access for all" framework and registry server API (<https://www.iso.org/standard/82901.html>), and ISO/IEC 4932:2025, "Access for All metadata for accessibility core properties" (<https://www.iso.org/standard/80519.html>). 4932 is the one to read first (decisions 11 and 17). | A person states needs and preferences, separately from any one resource. Resources describe what they can adapt. A matcher pairs the two. | Preferences describe the PERSON, never the host. Each value is named apart from how a face honors it, and a face says which values it can honor: the descriptor's `capabilities`. |
| GPII, the Global Public Inclusive Infrastructure: <https://github.com/GPII/universal> ("Cross platform, core components of the GPII personalization infrastructure"). Its common preference terms, each under `http://registry.gpii.net/common/`, are in <https://github.com/GPII/universal/blob/master/testData/ontologies/flat.json5>; among them `fontSize`, `lineSpace`, `characterSpace`, `wordSpace`, `contrast`, `highContrast/enabled`, `highContrastTheme`, `invertColours`, `magnification`, `cursorSize`, `captions/enabled`, `audioDescription/enabled`, `language`, `speechRate`, `punctuationVerbosity`, `keyEcho`, `wordEcho`, `stickyKeys`, `slowKeys/enabled`, `debounce/enabled`, `onScreenKeyboard/enabled`, `simplifiedUi/enabled`, `tableOfContents` and `syllabification/enabled`. | A cloud or local preference set follows a person to any device, and per-platform "settings handlers" apply it. | A profile is portable (section 6), and each face is a settings handler for the values it can honor. |
| Morphic, from Raising the Floor: <https://morphic.org/features>, a toolbar. Its features include Text size, Magnifier, Read Selected, Contrast, Color Vision Filter, Dark Mode, and Save and Apply Setup. | One-click changes to system settings (text size, contrast, magnifier, Read Selected) that can be carried between computers. | Changing a preference must be one visible control, close at hand, never buried. |
| Fluid Project, Infusion Preferences Framework: <https://docs.fluidproject.org/infusion/development/PreferencesFramework.html>. Its primary schema names, for example, `fluid.prefs.lineSpace` (default 1, range 0.7 to 2), `fluid.prefs.textFont` (an enum that includes `open-dyslexic`) and `fluid.prefs.tableOfContents`. | Each preference has a schema with a type, a default and bounds. A panel lets a person change it, and an enactor applies it to the page. Preferences persist in the browser or a store. | A closed list of values and a default per preference (section 4), plus a split between the panel (a form) and the enactor (each face). |
| CSS Media Queries Level 5, section 12, "User Preference Media Features" (W3C Working Draft, 19 February 2026): <https://www.w3.org/TR/mediaqueries-5/>. 12.1 `prefers-reduced-motion`, 12.2 `prefers-reduced-transparency`, 12.3 `prefers-contrast`, 12.4 `forced-colors`, 12.5 `prefers-color-scheme`, 12.6 `prefers-reduced-data`. `inverted-colors` is in section 6.6. | The browser tells the page what the operating system or browser has been set to. | These are the device layer under `auto` on the HTML face (section 5). |
| WAI-Adapt Explainer (W3C Group Draft Note, 3 January 2023): <https://www.w3.org/TR/adapt/>. WAI-Adapt: Symbols Module (Candidate Recommendation Snapshot, 5 January 2023): <https://www.w3.org/TR/adapt-symbols/>, the `adapt-symbol` attribute with values from the AAC symbols registry. | Authors mark up meaning so that a person's tools can simplify, add symbols or adapt. | The `symbols` preference (section 4.6) is honored through `adapt-symbol`-style concept identifiers held as data. It waits on authored data. |
| "Making Content Usable for People with Cognitive and Learning Disabilities" (W3C Working Group Note, 29 April 2021): <https://www.w3.org/TR/coga-usable/>. Its objectives: 1 understand what things are, 2 find what they need, 3 clear content, 4 avoid mistakes, 5 help users focus, 6 processes that do not rely on memory, 7 help and support, 8 adaptation and personalization. | Patterns for people with cognitive and learning disabilities. | Section 4.6 (cognitive), 4.7 (attention) and the simplified and focus arrangements. |
| WCAG 2.2 (W3C Recommendation, 12 December 2024): <https://www.w3.org/TR/WCAG22/>. SC 1.4.4 Resize Text, 1.4.10 Reflow, 1.4.12 Text Spacing, 2.2.1 Timing Adjustable, 2.2.2 Pause, Stop, Hide, 2.3.1 Three Flashes or Below Threshold, 2.3.3 Animation from Interactions (AAA), 2.5.3 Label in Name, 2.5.7 Dragging Movements, 2.5.8 Target Size (Minimum), 3.3.4 Error Prevention (Legal, Financial, Data), 3.3.7 Redundant Entry. | The floor. | A preference never lowers the floor. It can only go beyond it, for example 44px targets or AAA motion. |
| Platforms. **Android:** `Settings.Global.ANIMATOR_DURATION_SCALE` (a float, default 1.0; 0 ends animations at once), <https://developer.android.com/reference/android/provider/Settings.Global#ANIMATOR_DURATION_SCALE>, and `Configuration.fontScale` (scaling is now nonlinear). **Windows:** `SystemParametersInfo` with `SPI_GETHIGHCONTRAST` (the `HCF_HIGHCONTRASTON` flag) and `SPI_GETCLIENTAREAANIMATION`, both in the Accessibility parameters of <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow>; the flag is described at <https://learn.microsoft.com/en-us/windows/win32/winauto/high-contrast-parameter>. **GTK 4:** `gtk-interface-contrast` (since 4.20), `gtk-interface-reduced-motion` (since 4.22), `gtk-interface-color-scheme` (since 4.20) and `gtk-enable-animations`, <https://docs.gtk.org/gtk4/class.Settings.html>. **Apple** (UIKit `UIAccessibility`, <https://developer.apple.com/documentation/uikit/uiaccessibility>): Reduce Motion, Increase Contrast, Differentiate Without Color, Reduce Transparency, Bold Text, Larger Text (Dynamic Type), VoiceOver, Switch Control and Voice Control. The page did not render when this document was written, so the Apple API names are **not verified**. | Every major platform exposes motion, contrast, color scheme and text size. Most also expose transparency and color-independence. | These are what a person has already set once. The HTML face inherits several through section 5. The native face inherits light or dark only (`ACCESSIBILITY.md:270-275`). |
| User Preference Media Features Client Hints, for example `Sec-CH-Prefers-Reduced-Motion` (experimental): <https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Sec-CH-Prefers-Reduced-Motion>. | A browser can send the preference to the server in a header. | **Not used.** It discloses a preference to the server on request (section 7). `auto` is resolved in the browser instead. |

## 3. The model

**A preference is a setting value.** Each candidate in section 4 that is a VALUE becomes a
setting name next to the five in `src/setting.rs:32`, with:

- a closed list of values, the first of which is the default;
- `auto` in the list when a device can state the need. `auto` means "the device decides" and
  is resolved by the face (section 5), never sent to the server.

The default equals today's behavior **for every page part a preference adds**: at a default
value the shell writes no `data-ui-*` attribute, so those parts of the page are byte for byte
what they are now. The token stylesheet does grow (section 5 adds rules under `[data-ui-*]`
selectors and media features), so its bytes are not compared; the computed style of every
element in the gallery is (section 9). Two things change deliberately, and the comparison
names them rather than hiding them:

- **The floor's timeout warning** (section 4.4), which fixes a defect rather than adding a
  preference. It changes no served HTML: the shell draws it near a deadline.
- **The theme chooser and `theme=`**, because rule 2 of section 7 takes the value out of the
  URL. What changes on today's pages is below.

**What changes on today's pages.** Today the header splices
`urn:iki:ui:chooser:{family}:{theme}` (`assets/shell.html:17`), a GET form with a "Theme"
select and an Apply button. With no script, Apply reloads the page with `theme=`, and with the
shell script a change applies at once and the button is hidden (`src/lib.rs:416-424`,
`436-452`). After this design:

- **A signed-out page's header** holds the chooser spliced as `urn:iki:ui:chooser:{family}`:
  the same labeled select with no Apply button and no form submission, marked to show only
  under `[data-ui-script]`, which the shell sets before first paint (`assets/shell.js:104`).
  With script, it works as today: a change applies at once and is kept in `localStorage`.
  With no script, the chooser is not shown at all, rather than shown as a control that does
  nothing, and the page follows the device's `auto` values by CSS (section 5). That person
  cannot choose a theme (decision 13).
- **A signed-in page's header** holds no form. It shows the current theme, read from the
  person's space, as text ("Theme: High contrast"), and a link, "Preferences", to the
  preferences screen. That screen is one POST form to `urn:iki:ui:preference:person:{p}`
  holding every setting a person sets, with one Save. A write sets only the names it gives
  (section 7, rule 1; decision 27, decided 2026-12-27), so a header form holding only the
  theme would change the theme alone and keep the person's text scale, motion and every other
  value. The header may therefore post the theme alone; it does not yet: a one-setting theme
  form in the header is later work, not built with decision 27. With no script, Save writes
  every name the form holds and the door answers 303 to the page named in the route's
  `redirect` (ikigai-web 0.7.0 README, "A form POST's success page"); a host binds the
  preferences route with one. **What this costs** a person who changes theme often, until the
  header form is built: a link, a choice and a Save, on another page, where today it is one
  choice in the header.
- **`?theme=` in an existing link** no longer sets anything. The page endpoint keeps `theme`
  as a declared input for one purpose: a request that carries it is answered with a 301 to the
  same URL without it, and the page then renders the person's own value (or `auto`). The
  value is not applied and not remembered, and the shell stops reading it
  (`assets/shell.js:126-134`). Keeping the input declared means an old link is redirected
  rather than refused as an unknown argument. The one door line for that request still holds
  `q=theme=…`, put there by whoever wrote the link, which no design here can prevent.

So the comparison in section 9 is: every gallery page's HTML at every default value, byte for
byte against today's, **with the header's chooser fragment cut out**; the chooser fragment
against its new expected markup, signed out and signed in; and the computed style of every
element.

**The stack.** A value resolves through the five layers in `docs/design/ui-config.md`
section 2. A person's preference is the fourth layer, so a value they set once holds on every
screen of every arrangement. For 5 of the 19 settings this design names (`target`, `viewer`,
`locale`, `density` and `config`, listed below) a point-of-use value (the fifth layer) wins
over it, and a host may pin them; the other 14 are the accessibility values. **A pin or a point-of-use value never overrides a
person's accessibility value** (decision 16, decided 2026-12-23): for an accessibility value,
a pin or a point-of-use value fills it only where the person has stated none, and the stack
skips both when the fourth layer holds a value. "Stated" means the person's stored resource
has a pair for that setting (section 7, rule 1), `auto` included: a person who chose `auto`
asked for their device's choice. A screen that needs, say, a dark scene sets it for people
who chose nothing; it never undoes a person's `theme=high-contrast`. This changes the order
`ui-config.md` section 2 gives, for these settings only. The browser's own overrides stay
out of reach of all five layers: `forced-colors` wins over every theme.

**The accessibility values**, the closed list decision 16 applies to, are these settings and
no others: `text-scale`, `spacing`, `theme`, `focus-emphasis`, `verbosity`, `target-size`,
`timing`, `plain-language`, `symbols`, `steps`, `confirm`, `live-updates`, `motion` and
`data`. A setting added later is on the list only when this list is amended. Not on it, so
a pin or a point-of-use value overrides a person as the note says: `target`, `viewer`,
`locale`, `density` and `config` (the arrangement, which a host may hold to its default with
`switch = "off"`, `ui-config.md` section 4). Whether `theme` belongs on the list is a
judgment, so it is decision 20; this design puts it there. A person who chose the
high-contrast theme keeps it on a host that pins `theme`. **A host that pins `theme` for
branding** gets its theme for everyone who stated no theme. It puts its brand in a theme it
ships as token data held to the contrast floor (`ui-config.md` section 3, its lines 72-73),
and the support matrix shows that theme like any other. It does not get the person who chose
a theme, nor the device's `prefers-contrast: more` or `forced-colors` (decision 3).

**A profile** (`urn:iki:ui:profile:name:{profile}`) is a named set of `(setting, value)`
pairs, for example `larger-text-strong-contrast` = `text-scale=200, spacing=wide,
theme=high-contrast`. A
person applies a profile, which writes each value as their own preference, and can then change
any one value. A profile is a starting point, never a diagnosis. Its name describes the
settings ("larger text"), never a condition.

**An arrangement** is a ui-config (`urn:iki:ui:setting:name:config`, `ui-config.md`
section 1). Needs that change STRUCTURE choose an arrangement: `simplified`, `focus` or
`linear`. Whether a host ships them is the host's choice (`ui-config.md` section 4), and
changing arrangement changes one setting (`ui-config.md` section 8).

**How a face honors a value.** Today nothing but `target` is read from the stack
(`src/target.rs:858`). `data-theme` is filled from the page's `theme` request argument
(`src/lib.rs:1670-1678`, `1709`), the same argument is a segment of the composed chooser name
(`assets/shell.html:17`), and the native theme is a command-line argument
(`gpui/src/main.rs:46-47`). So honoring a preference is three pieces of work, not one move:

1. **The page reads the stack.** The page endpoint reads each accessibility setting with
   `setting::read` in the screen space the request runs in, as the screen face reads `target`
   (`src/target.rs:858`), and stops taking `theme` as a request argument. Section 7 says why
   a value must not be an argument or a name segment.
2. **The shell writes attributes from what it read.** The shell writes each value as a
   `data-ui-{name}` attribute on `<html>`, and `data-theme` for a theme the person stated.
   When the person stated no theme, `data-theme="auto"` stays the default attribute, exactly
   as `assets/shell.html:2` writes it today for a page with no `theme=`, so the default page
   is unchanged byte for byte (section 9); a theme from any other layer is written beside it,
   as `data-ui-theme`, so that `prefers-contrast: more` and `forced-colors` still win over it
   (decision 3). The attributes are filled from the values the
   page endpoint read, never from a segment of a requested name. The chooser is spliced under
   a name with no value in it, and renders the value it reads from the stack. The token
   stylesheet holds the rules, CSS only, so the page honors the value with no script.
3. **The native window reads the stack.** The window reads the setting from the screen space
   its worker issues in (`gpui/src/worker.rs:186-190` issues under a capability and scope),
   replacing the command-line theme, and maps it as `Theme::parse` does today
   (`gpui/src/theme.rs:28-37`).

A face that cannot honor a value says so in the support matrix (`urn:iki:ui:support`,
`src/target.rs:32-33`) as Blocked, with the reason.

## 4. The candidate preferences, need by need

In each table, **Kind** is V for a value (a setting) or S for structure (an arrangement), and
**Values** lists the closed list with the default first and in bold. **HTML** and **GPUI**
say whether each face can honor the value today: "today" means it already does, "can" means
the face can do it once built, and "cannot" gives the reason. **Test** says how it would be
tested, and what stays Blocked.

A need that the floor already meets for everyone gets no preference. It is listed so that
nobody adds one.

### 4.1 Low vision

| Preference | Need, in the person's words | Kind | Values | HTML | GPUI | Test |
|---|---|---|---|---|---|---|
| `text-scale` | "The words are too small, and zooming the whole page makes me scroll sideways." | V | **`100`**, `125`, `150`, `200` (percent) | Can. base.css sizes text in `rem` (`assets/base.css:11`, `39-48`), so a root font size scales it, and it multiplies the browser's own zoom. Text resized to 200% without loss of content is SC 1.4.4; reflow at a width of 320 CSS px with no two-way scrolling is SC 1.4.10. Both must hold at every value. | Cannot today: text is fixed pixels (`gpui/src/native.rs:785`, `1408`) and GPUI 0.2.2 reports no system text size (`ACCESSIBILITY.md:274`). It can, by multiplying those pixel sizes. | axe at each value in a 320 CSS px viewport. A snapshot that no text node overflows. GPUI: a scene snapshot of the sizes it draws. Magnifier pass: Blocked (`ACCESSIBILITY.md:251`). |
| `spacing` | "Lines run together; I lose my place." | V | **`standard`**, `wide` (SC 1.4.12's values: line height 1.5, paragraph spacing 2, letter spacing 0.12, word spacing 0.16, in em) | Can, in the token stylesheet. `standard` is today's `line-height: 1.5` (`assets/base.css:12`). | Can: line height is GPUI styling. Not built. | axe plus a text-clipping probe at `wide`. GPUI: Blocked until built. |
| `theme` (exists) | "I need stronger contrast" or "white backgrounds hurt." | V | **`auto`**, `light`, `dark`, `high-contrast` (`src/lib.rs:159`) | Today (`assets/tokens.template.css:15-42`). | Today, but `auto` never picks high contrast (`gpui/src/theme.rs:38-41`). | Today: axe in three media modes (`axe/check.mjs:16-18`). Add one mode per explicit theme. |
| `focus-emphasis` | "I can't see where I am on the page." | V | **`standard`**, `strong` (a thicker ring plus a filled background) | Can. Today's ring is 3px (`assets/tokens.template.css:47`). | Can. Not built. | A screenshot probe that the focused element's ring is 2 CSS px or more at `standard` and 4 or more at `strong`. |

There is no `contrast` setting: `theme=high-contrast` carries it, and
`prefers-contrast: more` already selects it under `auto` (decision 3, decided 2026-12-23).

### 4.2 Screen reader use

No preference. A screen reader needs the floor: names, roles, states, one live region, focus
that never drops (`assets/shell.js:23-33`). A host must never try to detect a screen reader.
The web offers no way to do so, and guessing would mark the person (section 7).

| Preference | Need | Kind | Values | HTML | GPUI | Test |
|---|---|---|---|---|---|---|
| `verbosity` | "The status messages say too much" or "I need them to say more." | V | **`standard`**, `brief`, `full` (`brief`: the outcome only; `full`: the outcome, then what to do next, for example "Saved. Your changes are in version 4; Revert is in the Pane menu.") | Can: `#status` sentences gain a short and a long form. Today each is one string (`assets/shell.js:173-183`). | Cannot: no accessibility tree (`ACCESSIBILITY.md:264`). | Unit test of each sentence's three forms. Screen reader: VoiceOver informational job only (`ACCESSIBILITY.md:249`). Everything else Blocked (`ACCESSIBILITY.md:250`). |

`verbosity` also governs an agent (section 8). It is not in the first set.

### 4.3 Color vision

No preference. The floor already says nothing by color alone
(`assets/tokens.template.css:55-66`), and every palette pair is held to a contrast floor
before it is served (`src/lib.rs:618-632`). A color-vision palette would be a fifth theme,
data under `urn:iki:ui:palette:{name}`, which a ui-config may already ship
(`ui-config.md` section 3): decision 19. Test: the existing "never color alone" criteria, plus a grayscale
screenshot probe of each role. A person's pass with each type of color-vision deficiency:
Blocked.

### 4.4 Motor: target size, drag, timing, switch and dwell

| Preference | Need | Kind | Values | HTML | GPUI | Test |
|---|---|---|---|---|---|---|
| `target-size` | "My hand shakes; I hit the wrong thing." Also one hand, or a phone held in a moving vehicle (4.10). | V | **`24`**, `44` (CSS px, minimum per target, with spacing) | Can. Today, 24 (`assets/tokens.template.css:48-50`, `assets/base.css:190-193`), widened for a coarse pointer (`assets/base.css:215`). | Can: radios are `min_h(px(24.))` (`gpui/src/native.rs:873`). Not built for other kinds. | A browser probe that every focusable element's box is at least the value, or spaced so (SC 2.5.8's rule), at each value. GPUI: a scene snapshot of hit boxes. |
| `timing` | "I need more time; I'm slow to type" or "I switch away and come back." | V | **`floor`**, `early` (`floor`: the warning the floor requires, below; `early`: warn five minutes ahead as well, and again at the floor's warning) | Can: the shell holds the deadline (`assets/shell.js:694-707`, `800-827`). Today it only disables. | Cannot: the native face reads no session (section 1, search A), so it has no lapse to warn of. | A shell test with a fake clock: at each value, a `#status` sentence and a "Keep writing" control before the deadline, none earlier than the value says, focus unmoved, and ten renewals accepted. |
| Drag | "I can't drag." | — | No preference: every drag has a form (`assets/shell.js:59-65`, SC 2.5.7). It is the floor for every arrangement. | Today. | GPUI has no workspace. | Existing shell checks. |
| Switch and dwell | "I use one switch" or "I select by holding still." | — | No preference. They need the keyboard floor, no hover-only action (the `hover` capability, `assets/target/html.json:5`, never carries meaning alone), `target-size=44` and `timing=early`. | — | — | Switch access: Blocked (`ACCESSIBILITY.md:253`). Dwell: Blocked. |

**The timeout warning is the floor, not a preference.** WCAG 2.2 SC 2.2.1 Timing Adjustable
(Level A, <https://www.w3.org/TR/WCAG22/#timing-adjustable>) covers every time limit the
content sets. Its Understanding document says a limit "included in order to address security
concerns" is "considered to have been set by the content", and that time limits set by web
servers "are covered" (<https://www.w3.org/WAI/WCAG22/Understanding/timing-adjustable.html>,
"Notes regarding time limits"). For each such limit, one of these holds: the person can
**turn it off** before meeting it; or can **adjust** it over a range of at least ten times the
default; or (**Extend**) is warned before it expires, given at least 20 seconds to extend it
with a simple action, **and allowed to extend it at least ten times**; unless the Real-time,
Essential or 20 Hour exception applies.

Write lapse (section 1: it disables controls with no warning and no extension) is a limit
the host sets for security, and today it meets none of the three options. The Essential
exception does not fit it (decision 15 gives the counter-argument and why it fails). So this
design moves Extend to the floor for every person:

- **What the shell calls.** Today the session answer has only `writeSeconds` and `restore`
  (`assets/shell.js:818-828`), so there is nothing to call. This is a contract a host must
  add: the session answer gains `renew`, a same-origin path; the shell POSTs to it with no
  body, and the answer is a session answer of the same shape with a new `writeSeconds`. A
  host that renews must allow at least ten renewals per sign-in. A session answer with no
  `renew` means the host cannot extend, and the shell says so at the warning instead of
  offering a control.
- **The warning.** 60 seconds before the deadline (at least 20, as the criterion asks), the
  shell says once, politely, in `#status`: "Writing ends in 1 minute. Use Keep writing, beside
  your work, to continue." Beside the same element the lapse note will use, it shows a "Keep
  writing" button. Its label says what it does: after a lapse the person is still signed in
  and can still read (`assets/shell.js:707`), so "Stay signed in" would be wrong.
- **Focus stays where it is.** The person may be typing when the warning comes, and moving
  focus would send their next keystrokes into the button, or activate it with a space, and
  change context without their asking. The criterion's note says it "should be considered in
  conjunction with" SC 3.2.1 On Focus, which limits such changes. So the shell does not move focus. The `#status`
  sentence reaches a screen reader, the button is next in the tab order after the marked
  element, and activating it says "Writing extended by N minutes." in `#status`.
- **When the host cannot renew** (its grant has a fixed end), the other options are still
  open to it: let the person turn the limit off before they meet it, or adjust it to at least
  ten times its length, for example by a longer write grant chosen at sign-in. Only if it
  offers none of these is the 20 Hour exception left, which needs a limit longer than 20
  hours.

Today's behavior is a defect against the floor, to refer, not a default to keep (decision 15).
`timing` keeps only what goes beyond it: a warning earlier and again.

### 4.5 Voice control

No preference. Voice control needs the floor: every control has a visible label, and its
accessible name contains it (SC 2.5.3). The theme chooser, for example, is a labeled native
select (`src/lib.rs:418-427`). Speech input: Blocked (`ACCESSIBILITY.md:252`). Native face:
Blocked, since voice control reads the accessibility tree it lacks.

### 4.6 Cognitive and learning

| Preference | Need | Kind | Values | HTML | GPUI | Test |
|---|---|---|---|---|---|---|
| arrangement `simplified` | "Too much on the screen; I don't know where to start." (COGA objectives 1, 2, 5) | S | `config` = **host default**, `simplified` | Can, once ui-configs are built (`ui-config.md` section 9, step 2). | Can, for the kinds it renders. | Its screens are checked in every profile's column of the support matrix (section 9), with axe over every screen. A person's pass: Blocked. |
| `plain-language` | "Long words and long sentences lose me." (COGA objective 3) | V | **`standard`**, `plain` | Cannot: needs authored plain text for each string. This crate's own sentences (refusals, `#status`) can have a plain form. | Same. | A readability check (a grade bound) over this crate's sentences at `plain`. Host content: Blocked until authored. |
| `symbols` | "I read symbols better than words." (WAI-Adapt Symbols) | V | **`off`**, `beside-text` | Cannot: no symbol concept ids in the model. They would be data, a concept id per label, never a new kind. | Cannot. | Blocked until data exists. |
| `steps` | "I lose track of how far through I am." (COGA pattern 4.2.4 "Make Each Step Clear", under Objective 1, <https://www.w3.org/TR/coga-usable/#make-each-step-clear-pattern>) | V | **`shown`**, `hidden` | Can, once flows exist (`ui-config.md` section 6): "Step 2 of 4" in the step's heading. No flow exists today, so no screen changes at either value. | Can, once flows exist. | A snapshot of the step heading. |
| `confirm` | "I clicked the wrong thing and couldn't get it back." (COGA objective 4; SC 3.3.4) | V | **`as-designed`**, `every-change` | Can. A workspace edit has Revert today (`CHANGELOG.md`, workspace 5). `every-change` asks before each write and says what it will change. | Can: the native face writes through `Worker::submit` (`gpui/src/worker.rs:165-190`), so a confirm step goes before that call. Not built. | Shell test: one confirm dialog per write at `every-change`, none at `as-designed`. |
| Undo | — | — | No preference. Revert and versions are the floor for a workspace. | — | — | — |

### 4.7 Attention

| Preference | Need | Kind | Values | HTML | GPUI | Test |
|---|---|---|---|---|---|---|
| arrangement `focus` | "Only the thing I'm doing, nothing else." (COGA objective 5) | S | `config` = **host default**, `focus` | Can once ui-configs are built: one pane, maximized (a workspace already has `maximize={key}`, `src/workspace.rs:775-779`). | Can. | Its screens are checked in every profile's column (section 9). |
| `live-updates` | "Numbers changing and badges appearing pull me away." (SC 2.2.2 Pause, Stop, Hide, Level A, <https://www.w3.org/TR/WCAG22/#pause-stop-hide>: auto-updating information that starts automatically and is shown beside other content needs a mechanism to pause, stop or hide it, or to control how often it updates, unless the updating is essential. No such control exists today: `grep -rni pause src assets gpui/src` matches nothing. This preference is not that mechanism, because it is set on another screen and not at the view that updates; the missing per-view control is a defect against the floor, to refer (decision 21). This preference makes the choice hold everywhere once the floor's control exists.) | V | **`live`**, `on-request` | Can: at `on-request` the shell opens no push stream (`assets/shell.js:34-41`), so it cannot know that anything changed. Each live view shows a "Refresh" button instead, and nothing says "updated". Badges: today they are quiet only in that they are never SPOKEN (`assets/shell.js:25-27`); they still appear and poll. At `on-request` the shell starts no poll inside `[data-ui-quiet]`, and a badge shows the value it loaded with until the person presses Refresh. | Not needed today: the native face subscribes to nothing (section 1, search B, matches nothing). Its screens load once. | Shell test: no EventSource opened and no poll request at `on-request`, and one Refresh control per live view. |

### 4.8 Vestibular and seizure

| Preference | Need | Kind | Values | HTML | GPUI | Test |
|---|---|---|---|---|---|---|
| `motion` | "Moving things make me dizzy or sick." | V | **`auto`**, `reduce` | Today for `auto` with `prefers-reduced-motion` (`assets/tokens.template.css:78-80`). `reduce` applies the same rule whatever the device says. | Not needed today: the native face animates nothing and does not advertise `motion` (`assets/target/gpui.json:3-12`). | axe and a computed-style probe that `animation` and `transition` are `none` under `reduce` and with emulated `prefers-reduced-motion`. |

Flashing has no preference: nothing flashes more than three times a second for anyone
(SC 2.3.1). The scene draws a still picture (`ACCESSIBILITY.md`, "The 3D scene draws pixels
only"), and `assets/scene-renderer.js` has no timer-driven animation
(`grep -n "setTimeout\|setInterval\|requestAnimationFrame" assets/scene-renderer.js` matches
nothing).

### 4.9 Hearing

No preference today. No kind carries sound or video (`assets/kind/`), and the shell plays no
sound. Nothing is said only in sound. A `captions` preference waits on a media kind, and the
kind vocabulary is out of scope here. When a media kind arrives, captions and transcripts are
the floor and a preference only picks their style.

### 4.10 Situational limits

| Limit | What serves it | Kind | Test |
|---|---|---|---|
| One hand | `target-size=44` (4.4) and the `linear` arrangement (S): one column in reading order, no splitters. The narrow layout already stacks (`assets/base.css:220-226`). | V + S | Viewport probes at 320 px. |
| Low bandwidth | `data`: **`auto`**, `reduce`. At `reduce`: no map tiles (`CHANGELOG.md`, map renderer: tiles are opt-in), no scene canvas (show its replacement), and live views refetch at most once every 10 s instead of once a second. `data` does not change `live-updates`: whether a view updates at all is `live-updates`' alone, and `data` only sets the rate when it does. So at `live-updates=on-request` there is no stream and no rate; at `live-updates=live` with `data=reduce` the stream stays open and refetches at most every 10 s. HTML can; GPUI fetches no tiles (`grep -rln tile gpui/` matches nothing). `auto` follows `prefers-reduced-data` (Media Queries 5, 12.6), read by the shell with `matchMedia`: skipping tiles and the push stream is script, not CSS. MDN reports that no user agent supports `prefers-reduced-data` ("This feature is not supported by any user agent") (<https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@media/prefers-reduced-data>), so today `auto` equals today's behavior; once a browser ships it, `auto` stops equaling it for people whose device asks to save data. | V | Count the requests a page makes at each value. |
| Bright light | `theme=high-contrast`. The device's `prefers-contrast: more` already selects it under `auto`. | V | Existing more-contrast axe mode. |

## 5. Browser-stated preferences as the HTML face's defaults

Each row fills a setting's `auto` value, resolved in the browser and never sent. Every row is
CSS with no script, except `data=auto`: what it changes (tiles, the push stream) is requests,
which only the shell script can skip (section 4.10). An explicit value a person sets wins over the device, because it sits above it in
the stack.

| Browser feature (Media Queries 5) | Setting it supplies | Today |
|---|---|---|
| `prefers-color-scheme` (12.5) | `theme=auto`: light or dark | Yes (`assets/tokens.template.css:15-20`) |
| `prefers-contrast: more` (12.3) | `theme=auto`: high contrast | Yes (`assets/tokens.template.css:22-27`) |
| `prefers-contrast: less` | none (no low-contrast theme) | — |
| `forced-colors: active` (12.4) | No setting: the browser's colors win over every theme, and the face must not fight them | Partly (`assets/base.css:216`, `291`). Needs a full pass. |
| `prefers-reduced-motion: reduce` (12.1) | `motion=auto` | Yes (`assets/tokens.template.css:78-80`) |
| `prefers-reduced-transparency` (12.2) | No setting: nothing is translucent except the map's region fill (`assets/tokens.template.css:89`), which goes solid under it | No |
| `prefers-reduced-data` (12.6) | `data=auto` | No (pinned absent by the test) |
| `inverted-colors` (6.6) | none: images and the scene must not double-invert. A floor rule, not a setting. | No |
| `pointer: coarse` (Media Queries 4) | Not `target-size`, which stays the person's choice. The coarse-pointer splitter rule stays. | Yes (`assets/base.css:215`) |
| Browser zoom and default font size | Multiplies `text-scale` (`rem`) | Yes, implicitly |

`locale` is not an accessibility setting, but `lang` must follow it
(`assets/shell.html:2` writes `en` today). A screen reader picks its voice from `lang`, so
this is a defect to fix in the setting stack (ledger #5203), not here.

## 6. A portable profile

A person owns a profile and carries it between hosts. This section is what an implementer
builds.

**The file.** One JSON-LD 1.1 document, media type `application/ld+json`, file extension
`.jsonld`. An example, a person's export:

```json
{
  "@context": {
    "@version": 1.1,
    "setting": "urn:iki:ui:setting:name:",
    "format": "urn:iki:ui:property:name:format"
  },
  "@id": "urn:iki:ui:profile:export",
  "format": "1",
  "setting:text-scale": "200",
  "setting:theme": "high-contrast",
  "setting:motion": "reduce",
  "setting:live-updates": "on-request"
}
```

Its subject is the fixed IRI `urn:iki:ui:profile:export`, the same in every export. It sits
outside the `urn:iki:ui:profile:name:{profile}` partition, so it cannot be the name of a host's
profile (a host profile called `mine` is `urn:iki:ui:profile:name:mine`). Import accepts that
`@id` and no other, and refuses any other in words.

Expanded, it is one subject with one triple per setting: the property is the setting's own
name, `urn:iki:ui:setting:name:{name}`, and the object a plain string from that setting's
closed list. It holds a format version and nothing else: no person IRI, no display name, no
host, no condition, no date.

**Term IRIs.** `assets/context.jsonld` defines model kinds and properties only (its `@vocab`
is `urn:iki:ui:property:name:`); it has no term for a setting. Using each setting's name as a
property, as above, is a choice of vocabulary, not something that exists: decision 17. Mapping
to ISO/IEC 24751 or GPII common terms (section 2) waits on that decision and is not done here.

**Where an export is read from.** The person's preference resource,
`urn:iki:ui:preference:person:{p}` (section 7, rule 1): the type first and singular, the one
partition by its named key. Its default face is `text/plain` lines (section 7, rule 1). Export
is a Source of it with `as=application/ld+json` (`as=` takes a media type), under
`urn:cap:ui:preference:read:person:{p}`, offered as a download. Import is a Sink to it under
the write capability, with that media type. Both arrive with this section's build; until then
the resource refuses `application/ld+json` (section 7, rule 1). Neither carries a value in its name. The export is padded with
trailing spaces (JSON allows whitespace after the value) to exactly 8 KiB, the import bound
below, so its size is the same for every person: otherwise the door line's `bytes=` for an
export could be matched against the few sizes the closed lists allow (section 7, "What these
rules cannot hide").

**Import bounds.** A host refuses, in words and naming no value, a file that:

- is larger than 8 KiB;
- is not one JSON object at the top, or has any nested object or array other than
  `@context` (nesting depth 2 at most: the top object, and `@context`'s object inside it).
  **The depth check runs on the bytes before any recursive parse:** one pass counts `{` and
  `[` outside strings and refuses the file as soon as the count passes 2, so a deeply nested
  file never reaches a recursive parser;
- repeats a key in any object (JSON leaves duplicate names to the parser, RFC 8259
  section 4; this format refuses them rather than keep the first or the last);
- has a `@context` whose parsed JSON value is not equal to the one above: the same keys with
  the same string values, `@version` the number 1.1, in any key order and with any
  whitespace. What is compared is the parsed value, not the bytes. A string `@context` (a
  remote context) is refused, since following it would be a fetch by the host;
- has no `@id`, an `@id` other than `urn:iki:ui:profile:export`, or any node without one (no
  blank nodes);
- has more than 64 properties, or a value that is not a string passing `value_ok`
  (`src/setting.rs:65-67`: nonempty, at most 256 bytes, no control characters).

Within those bounds, a known setting with a value from its closed list is written. Unknown
names and values are ignored and listed in words on the preferences screen ("This host does
not offer: symbols"), naming the setting to the person and to no log: decision 18.

**Signature.** None required: it is the person's own data and grants nothing, and a setting
value cannot carry authority (`src/setting.rs:65-67` bounds it to short text). Decision 18.

**No fetch.** The host reads a profile only from a file the person uploads. It never fetches
one from a URL: a fetch by the host is a request the person's
host makes on their behalf, and a door log on the far side would see it.

**Works signed out**: with no person, the browser keeps the values in `localStorage` as it
keeps the theme (`assets/shell.js:106-125`), and exporting still works, built in the browser.
**After sign-in the person's stored preference wins.** A value kept in the browser for a
setting the person has stored is dropped. For a setting they have not stored, the preferences
screen offers it once ("This browser uses: Dark theme. Keep it?") and writes nothing until
they say yes.

## 7. Privacy rules

A preference can reveal a disability. Media Queries 5 says the same of its own features:
its Privacy Considerations section warns that user-preference features add fingerprinting
surface (<https://www.w3.org/TR/mediaqueries-5/#privacy>). Each rule below says how it is
held. What no rule here can hide is said plainly at the end.

1. **Only its person reads or writes it, through two capabilities, one to read and one to write.** A person's preferences are
   one resource, `urn:iki:ui:preference:person:{p}`, written by Sink with every
   `(setting, value)` pair in the body (decision 12, decided 2026-12-23). `{p}` is the
   person's opaque key, never an email address or a display name. Reading and writing need
   `urn:cap:ui:preference:read:person:{p}` and `urn:cap:ui:preference:write:person:{p}`, in
   the house grammar of `urn:cap:ui:workspace:write:person:{person}` (`src/workspace.rs:290-293`):
   the resource type first, the verb, then the parameter last. No operator grant, workspace
   share or agent delegation carries either unless `p` delegated exactly that (decision 26).
   **What the host can read.** This is access control between callers, not secrecy from the
   host. The host process composes every screen, so it holds every value in memory while it
   renders. Whoever runs the store can read the stored resource at rest. Encryption under a key
   only the person holds is not designed here; a host that wants it says so.

   **The write.** The Sink takes the pairs as the request BODY, never as named arguments:
   - **Media types.** Two faces of the same pairs. `text/plain`: `name value` lines, one
     pair a line, the name, one space, the value. It is what the Source answers by default,
     and a body the Sink accepts (a body with no `Content-Type` is read as lines). And
     `application/x-www-form-urlencoded`, one `setting=value` field per setting, which is
     what the preferences screen's POST form sends with no script. `application/ld+json`, the
     portable file of section 6, arrives with section 6's build; until then the Sink refuses
     it `InvalidArgument` like any other media type, and the Source does not offer it.
     ikigai-web pipes a write's body to the Sink as `content`, with its `Content-Type`, while
     only query parameters become request arguments (ikigai-web 0.7.0 README, "The mapping"),
     so the door's `q=` column (rule 4) never holds a pair. Anything else is refused
     `InvalidArgument` (rule 5 says what the person is told).
   - **The size bound.** A form or lines body is at most **1024 bytes**, checked on the
     body's length before it is parsed; a longer one is refused and nothing is stored.
     Section 6's file keeps its own bound, 8 KiB.
   - **What a field means.** An HTML `<select>` always submits its selected option, so the
     no-script form sends every setting it holds, and "Not set" is sent as `setting=` with an
     empty value. So: **an empty value removes that name's stored value.** A body in which
     every setting's value is empty is the person choosing "Not set" for all of them, and
     removes every value the form holds. A body with no field that is a setting name (an
     empty body, or only a submit button's unnamed field) changes nothing and says so in
     words ("Nothing was changed: no preference was named."): it is never a clear. Delete on
     the resource is the clear. A field whose name is not a setting a person sets, or a name
     given twice, or a value outside the setting's closed list, refuses the whole body;
     nothing is stored, and the refusal quotes no value from the body.
   - **A write sets only the names it gives** (decision 27, decided 2026-12-27). A name
     with a value sets it; a name with an empty value removes it; every stored name the body
     leaves out stays as it is. That includes a stored name this version does not know
     (written by a newer version, or a `config` from a host that no longer offers configs):
     an unrelated save never drops it. A client that sends every name (the preferences form
     always does) stores exactly what a replace stored. The read of the stored set and the
     write of the merged one are one step, so two saves that name different settings, sent
     at once, both land (`tests/preference_merge.rs`). Import is still one write: the host
     reads the stored set, lays the file's known pairs over it (section 6), and stores the
     result.
   - **No guard against two tabs in the first build.** A no-script form cannot send
     `If-Match`, and ikigai-web's README says `If-Match` narrows a lost update but cannot
     prevent one, and a field that is not a setting name refuses the body (above), so the
     first build has no conditional write. What two tabs then lose: the preferences form
     sends every name it holds, as it was drawn, so when two tabs of that form save one after
     the other, the later save restores every value the earlier one changed to what the later
     tab showed when it was drawn. The earlier change is lost, silently. Two clients that each
     send only the names they change (a header's theme form and the preferences form's
     motion, say) no longer lose each other's change: each sets only its own names (decision
     27). A guard (a version that the Sink checks inside the write) is the builder's item,
     not designed here.
   - **Removing one value.** Each control on the preferences screen has a first option
     "Not set", whose value is empty. Saving with it chosen leaves that setting with no
     stated value, so the stack falls through to the layers below (and a pin or a
     point-of-use value may fill it again, section 3). Delete on the resource removes every
     value at once. "Stated none" in section 3 means exactly this: no pair for that setting in
     the stored set.
   - **The native face.** `Worker::submit` sends one named argument per input
     (`gpui/src/worker.rs:183-186`), and a generated form asks for one input per field of a
     Sink's contract (`src/form.rs:4-6`). That would make each pair a request argument, which
     rule 3 forbids. So the preferences screen is NOT a generated form, and the native face
     writes it with one `content` argument holding the same `application/x-www-form-urlencoded`
     body. That is a change to the native face, not something it does today.

   **What decision 12 costs**, accepted with it: an agent's read covers every setting the
   person stated, not only the ones it honors (section 8), because there is no finer
   resource to delegate; one change to any setting cuts every screen that read any of them
   (rule 6); and the preferences form sends every name it holds, so with no guard in the first
   build two tabs of that form can lose one another's change (above). A client that sends
   fewer names erases nothing it left out (decision 27).
2. **No preference value in a URL, query or path.** Today's `theme=` (section 1) goes: the
   page endpoint stops taking `theme` as an argument (`src/lib.rs:1670-1678`), and the shell
   stops reading it from the URL (`assets/shell.js:131-134`). A signed-in person chooses a
   theme on the preferences screen, one POST form to their preference resource holding every
   setting, which works with no script; the header holds the current theme and a link to it
   (section 3). A signed-out person
   with script keeps the choice in `localStorage` and applies it in the browser, as today. A
   signed-out person with no script **cannot** choose an explicit value. They still get every
   `auto` value their device states, by CSS with no script (section 5). Section 3,
   "What changes on today's pages", says what the chooser becomes and what an old `?theme=`
   link gets. Decision 13.
3. **No preference value in a request argument or a segment of a requested name.** Request
   names appear in cache keys and in the kernel's readouts (`urn:kernel:cache` lists entries
   by name, `src/debug.rs:3-11`). So the page reads its values with `setting::read` in the
   screen space it runs in (section 3, "How a face honors a value") and writes the
   `data-ui-*` attributes from what it read. The chooser is spliced as
   `urn:iki:ui:chooser:{family}`, with no theme segment, unlike today's
   `urn:iki:ui:chooser:{family}:{theme}` (`assets/shell.html:17`). It keeps the existing
   unkeyed form, the family as a bare segment, so a family that overrides it changes one
   thing; keying it (`family:{family}`) belongs to a naming sweep across every shell name,
   not to this design. The one value this rule cannot yet keep out of names is the
   arrangement: see "What these rules cannot hide" and decision 22.
4. **No value and no setting name in a log line, and the line is still per person.** A trace
   or door line for a write carries the target `urn:iki:ui:preference:person:{p}` and the
   outcome, never the body. One target per person, with the pairs in the body, means no line
   names WHICH setting a person changed (decision 12). A refusal has two audiences, and rule 5
   says what each gets: the person is told which setting is in error; no log, trace or door
   line carries that sentence or the setting's name.
   **The door line is per person by design.** ikigai-log's shared door line has
   `principal=`, `bytes=` and `q=`, the served arguments as `name=value` pairs (ikigai-log
   0.16.0 README, "One door line: who did what", lines 749-773). So the log shows, per
   person, which requests arrived, how large each answer was and what arguments it carried.
   This design does not ask to change that line. It holds rules 2 and 3 so that `q=` and the
   subject never carry a value, and it says under "cannot hide" what `bytes=` and the list
   of requests still show.
5. **A refusal identifies the setting to the person, and to nobody else.** WCAG 2.2 SC 3.3.1
   Error Identification (Level A, <https://www.w3.org/TR/WCAG22/#error-identification>) asks
   that the item in error is identified and described to the person in text. So the answer
   shown to the PERSON names the setting in error, in words, and never repeats the refused
   value: "Text size: that is not one of its choices." No log line, trace line or door line
   carries that sentence or the setting's name; a line holds the target and the outcome
   only (rule 4). The log-capture test of section 10 shows the second half: it sends a
   refused write and finds the setting's name in no captured line. Today's chooser breaks
   the rule that a value is never repeated: its refusal repeats the requested name,
   theme segment included (`src/lib.rs:459-463`, `src/lib.rs:546-549`). It ends when the theme
   leaves the name (rule 3).
6. **Cache: one screen space per person, whose settings READ the stored preference.** A
   signed-in person's face requests run in a screen space named
   `urn:iki:ui:screen-space:person:{p}`: the person's key and no value, and no digest of
   values (decision 14, decided 2026-12-23). The name alone is not enough. ikigai-core keys
   the cache on a corridor's NAME and treats a name as a claim that every corridor so named
   holds the same doors (ikigai-core 0.5.7, `src/space.rs:59-69`, "A corridor's name is a
   claim"), so a space that bound the values as constants under a fixed name would go on
   serving the old page after a change. **The rule:** each setting name in the person's space
   is an endpoint that, when asked, reads the stored preference and records that its answer
   depends on `urn:iki:ui:preference:person:{p}`. A write to that resource cuts every answer
   that read it, and the same space then answers the new value. The doors are the same on
   every request, so the name's claim holds. (The setting-stack work builds the same shape per
   atom: PR 120 at 40edf64, `src/preference.rs:164-186`, `Preferences::space`.)
   **Request-level values** are never bound in the person's named space: a host puts a
   request's explicit values in a second, UNNAMED space ahead of it, so a value given once is
   never served to a later request without it (PR 120 at 40edf64, `Preferences::space`, says
   the same). **A caller who is not acting as the person** (another person handed this space
   by mistake) is answered the host's base values, never the person's. **Meta** on a setting
   in a person's space says whether the host pinned it and where a pin's value comes from (the
   host or the library default); it never states a person's value.
   **The costs.** Two people with the same values never share a cached answer. Little is lost:
   within a space every answer is already keyed on the caller's capability fingerprint
   (`src/setting.rs:13-16`), so signed-in people rarely share entries today. And because there
   is one resource per person, **one change to any of a person's preferences cuts every screen
   that read any of them**, not only the screens that read the setting changed. Preferences
   change rarely, so this is a burst of recomputation after a save, not a steady cost. The
   host's default space stays shared by everyone with no preferences.
7. **Never required.** Every value has a default, and a host never gates anything on a
   preference. No screen asks a person about their needs before it lets them in.
8. **Never reported per person.** No per-person report, support-matrix column or analytics
   event. A host that wants to know which preferences are used asks people, or counts in
   aggregate only, under decision 7.
9. **Never sent on the person's behalf.** `auto` is resolved in the browser. The face does not
   use preference client hints (section 2).

**What these rules cannot hide.** These hold whatever rules 1 to 9 do, and a reader of the
door log or of the traffic learns them per person:

- **Which requests arrive.** The door line names the principal and the subject of every
  request (rule 4). `live-updates=on-request` opens no push stream and makes no badge polls,
  and `data=reduce` fetches no map tiles, so a person's lines show those values by absence.
  So does a confirm step at `confirm=every-change` (an extra request before each write).
- **How large each answer is.** `bytes=` is per request. A page at a non-default value
  carries `data-ui-*` attributes a default page does not, so its size differs, and since
  every value is from a closed list, the sizes of a person's pages can be matched against
  the few sizes each combination gives. The export (section 6) is padded to a fixed length
  so its own `bytes=` is the same for every person; pages are not padded, because padding
  every page would cost every visitor. Dropping `bytes=` for requests in a person's space
  would be a change to ikigai-log's line, not asked for here.
- **The arrangement in the screen's name.** A ui-config's own screens are named
  `urn:iki:ui:config:name:{c}:screen:name:{s}` (`docs/design/ui-config.md:36`), so a person
  who chose `simplified`, `focus` or `linear` requests names that say so, and those names are
  door-line subjects and cache keys. That breaks rule 3 for the one preference that is
  structure. Decision 22 proposes a request name without the config; until it is decided,
  this is visible.
- **What the agent's model service is told.** The agent's enactor sends fixed behavior
  sentences, one per non-default value (section 8). Each sentence maps to one value, so the
  model's service can tell from "answer in short sentences" that the person chose
  `plain-language=plain`. What limits it: the enactor sends a sentence only for the values in
  its table, only to the service the person's agent uses, and never with the person's key or
  the setting's name; the person can turn the enactor off. It does not make the value secret
  from that service.

The log-capture test (section 10) checks values and setting names in trace and door lines,
not absences or sizes.

## 8. An agent acting for a person

An agent acting for a person honors the same preferences. **A model never reads the profile.**
The component that turns a value into a behavior is the agent's ENACTOR: plain code in the
agent's host, beside the model and not inside it, holding the table below as data. It reads
the person's preference resource, `urn:iki:ui:preference:person:{p}`, and gives the model only
the fixed behavior sentences the table maps the values to. The agent's host needs one
capability for this, `urn:cap:ui:preference:read:person:{p}`, delegated by the person and
attenuated to that scope alone (`src/context.rs:26` attenuates a capability to scopes); never
the write capability. Whether a person may delegate it at all is decision 26. The resource is
read whole, so the read covers every setting the person stated (a cost of decision 12), and
the enactor itself ignores every name not in its table. What the model's service still learns
from the sentences is said in section 7, "What these rules cannot hide". It honors the values that mean something in speech or text:

| Preference | What the agent does |
|---|---|
| `verbosity` | `brief`: the outcome only. `standard`: as the screen says it. `full`: the outcome, then what the person can do next. |
| `plain-language` | Says things in short, common words and explains any term it has to use. |
| `symbols` | When it shows text, puts symbols beside the words, as the face would. |
| `steps` | Says "step 2 of 4" before each step of a flow. |
| `confirm` | `every-change`: asks before every write and says what will change. It never waives a confirm the screen asks for. |
| `live-updates` | `on-request`: does not interrupt with changes. It says what changed when asked. |
| `timing` | `early`: tells the person five minutes before write lapses, as well as at the floor's warning. |
| arrangement `simplified` or `focus` | Summarizes only the task in hand, and offers the rest on request. |
| `text-scale`, `spacing`, `theme`, `motion`, `focus-emphasis`, `target-size` | Nothing in speech. It keeps them when it opens a screen for the person. |

What it reads aloud or summarizes is the screen's own text, in the order the linear
arrangement gives. The enactor sends behaviors to any model or service, never the profile: for
example "answer in short sentences", not "this person set `plain-language`". It never tells
anyone else what the person set.

## 9. Testing

- **Each profile is a column of the support matrix**, as `ui-config.md` section 7 says
  (its line 139), with Pass, Fail or Blocked per check and its evidence. An arrangement is not
  a column: it is a ui-config whose screens are rows, checked under every profile. Every value appears
  in at least one shipped profile, so every value is checked. Within a column, the axe
  workflow's media modes (`axe/check.mjs:16-18`) grow a mode per value the profile sets: a
  `data-ui-*` attribute on `<html>` as well as emulated media.
- **Default equals today, except where section 3 says**: a test renders the gallery with
  every new setting at its default and compares each page's HTML with today's byte for byte,
  with the header's chooser fragment cut out; compares the chooser fragment, signed out and
  signed in, with its new expected markup; checks that `?theme=dark` is answered 301 to the
  same URL without it and that nothing is stored; and compares the computed style of every
  element with today's (the stylesheet's bytes change; section 3).
  `tests/accessibility_preferences.rs` pins today's names, defaults and media features so this
  comparison has a fixed base.
- **Blocked until someone runs it**: every person's pass; screen reader beyond the eight
  VoiceOver checks (`ACCESSIBILITY.md:250`); magnifier, speech input, switch access and
  braille (`ACCESSIBILITY.md:251-254`); every native-face check that needs an accessibility
  tree; dwell; `plain-language` and `symbols` over host content.

## 10. The first set, and the order of the rest

**First set.** These four are values, need no new kind or arrangement, and each can be tested
by a machine. Two have a device default already wired on the HTML face: `theme`
(`prefers-color-scheme`, `prefers-contrast`) and `motion` (`prefers-reduced-motion`).
`text-scale` has none of its own; it multiplies the browser's font size and zoom, which
already apply (section 5). `live-updates` has no device default, since no media feature
states it, so its default is simply `live`:

1. `theme`, as a person's preference: it exists (`src/lib.rs:159`), but nothing reads it from
   the stack today. Building it means the three steps of "How a face honors a value"
   (section 3): the page endpoint reads `theme` with `setting::read` instead of the `theme`
   argument (`src/lib.rs:1670-1678`); the chooser is spliced under a name with no theme
   segment (`assets/shell.html:17`), and a signed-in person's theme is written by the
   preferences screen's one form, through a Sink that takes every pair, instead of `theme=` in
   a URL (sections 3 and 7); and the native window reads it from its screen space
   instead of its command line (`gpui/src/main.rs:46-47`).
2. `motion`: **`auto`**, `reduce`.
3. `text-scale`: **`100`**, `125`, `150`, `200`.
4. `live-updates`: **`live`**, `on-request`.

Each entry's checks, and what stays Blocked:

| Entry | Machine checks | Blocked |
|---|---|---|
| `theme` | axe in a mode per explicit theme plus the three media modes; a test that the page's `data-theme` comes from the screen space and that no requested name carries it; a GPUI scene snapshot per theme | Screen reader pass on the chooser beyond the VoiceOver informational job (`ACCESSIBILITY.md:249-250`); native-face screen reader (no accessibility tree, `ACCESSIBILITY.md:264`); a person's pass |
| `motion` | Computed-style probe at `reduce` and with emulated `prefers-reduced-motion`; axe at `reduce` | A person's pass with a vestibular disorder; native face, nothing to check (it animates nothing) |
| `text-scale` | axe at each value in a 320 CSS px viewport; overflow probe; GPUI snapshot of drawn sizes once built | Magnifier pass (`ACCESSIBILITY.md:251`); a low-vision person's pass |
| `live-updates` | Shell test: no EventSource and no poll at `on-request`, one Refresh per live view; request count | Screen reader pass that nothing is announced at `on-request`; a person's pass |

**The preferences screen** is a form, so it is tested as every form is: axe over it at every
first-set value; a keyboard test that each control is reached and changed and that saving
moves focus to one `#status` sentence; a no-script test that the POST form saves for a
signed-in person; and a test that it names every value in words. Screen reader, speech input
and switch access over it: Blocked (`ACCESSIBILITY.md:250-253`).

**Import and export** are tested as data: export then import round-trips every first-set
value exactly; each bound of section 6 has a file that crosses it and a test that it is
refused with a sentence naming no value; a file with an unknown name imports the rest and
lists the name; a file with a remote `@context` is refused and no request leaves the host;
and the exported file's bytes contain no person key.

With them come the privacy rules (section 7) as tests: a log-capture test that sets every
first-set preference to a non-default value, renders, writes, refuses and exports, and finds
in the captured trace and door lines no preference VALUE and no setting NAME of the person's
(only the target `urn:iki:ui:preference:person:{p}`). Its refused write (a value outside
`text-scale`'s list) checks both halves of rule 5: the answer to the person names the setting
in words and not the refused value, and no captured line holds that sentence or the name
`text-scale`. And a test that no requested name or
URL the page makes carries a value.

**Then, in order:** `target-size`; `spacing`; `focus-emphasis`; `data`; `timing=early` (after the floor's warning, decision 15); `confirm`;
the `linear`, `focus` and `simplified` arrangements (after ui-configs, `ui-config.md`
section 9); `steps` (after flows); `verbosity`; `plain-language`; `symbols`. The native face
follows each value where it can, `text-scale` first.

## 11. Differences from the ui-config note

`docs/design/ui-config.md` on main is the agreed note, and the setting-stack work (PR 120,
ledger #5203, at 40edf64, not merged) builds from it. One row per place this design departs
from it. "Decided" rows were decided for this design on 2026-12-23; the note and the setting
stack change to match in that work, not here. "Open" rows say what the note and PR 120 do
today and what moving either way would cost.

| Difference | The note says | This design says | Why | Decision | Status |
|---|---|---|---|---|---|
| Where a preference is stored | Section 1, line 39: an ATOM per setting, `urn:iki:ui:preference:person:{p}:name:{setting}`, written by Sink. PR 120 builds it (`src/preference.rs:6`, `33-34`). | One resource per person, `urn:iki:ui:preference:person:{p}`, the pairs in the Sink body (section 7, rule 1). | A write's name does not reveal which setting was set; no trace or door line names it. | 12 | Decided for this design; the note and the setting stack change to match |
| Contrast | Section 7, line 130: contrast is among the needs that are values. PR 120 has a `contrast` setting, `auto`, `more`, `standard` (`src/setting.rs:55-61`), and its `low-vision` profile sets `contrast more`. | No `contrast` setting; contrast is asked for through `theme=high-contrast`, and `prefers-contrast: more` selects it whenever the theme is not the person's own (section 3, decision 3). | Two settings for one look would need a rule between them, and the theme already exists and is served on every host. | 3 | Decided for this design; the note and the setting stack change to match |
| Pins | Section 2, line 58: "A host can pin a setting." PR 120's pin ignores every source after the host's, the person's included (`src/setting.rs:272-274`, `326-343`). | A pin or a point-of-use value never overrides a person's accessibility value; it fills it only where the person stated none. The list of accessibility values is closed (section 3). For the point-of-use value this also departs from "The last present wins" (`docs/design/ui-config.md:57-58`): for an accessibility value the person stated, a request's value is present and still does not win. | A person who chose the high-contrast theme, or reduced motion, must not lose it to a host's branding or a screen's default. | 16 (the list: 20) | Decided for this design; the note and the setting stack change to match |
| How a person's space is named and cached | Section 1, line 39: the preference lives "in the personal space"; the note names no space and gives no cache rule. PR 120 names a person's space by an id alone, never a value, and each setting reads the person's preferences when asked and hangs from their atoms (`src/preference.rs:164-186`). | No value and no digest of values in a space's name. The space is `urn:iki:ui:screen-space:person:{p}`, and each setting name in it is an endpoint that reads the stored preference, so a write cuts what read it (section 7, rule 6). It hangs from the one resource, not per atom. | ikigai-core keys the cache on a corridor's name; a digest of closed-list values can be enumerated. PR 120's shape already holds; only the dependency moves to the one resource (decision 12). | 14 | Decided for this design; the note and the setting stack change to match |
| Value lists for `motion`, `spacing`, `target-size` | Section 7, line 130 names the needs and gives no values. PR 120: `motion` = `auto`, `reduce`, `full`; `spacing` = `normal`, `wide`; `target-size` = `standard`, `large` (`src/setting.rs:55-61`). | `motion` = `auto`, `reduce`; `spacing` = `standard`, `wide`; `target-size` = `24`, `44` (section 4). | A value a probe can test directly (`44` CSS px), and no value nobody has asked for (`full`). | 23 | Open. Moving PR 120: change three constants, its profile files and its tests, which is small while no face reads them. Moving this design: rename values in sections 4.1, 4.4 and 4.8. |
| A profile name never describes a condition | Section 1, line 40: a profile is "a named set of setting values"; no rule on names. PR 120 ships `low-vision` and `calm` (`assets/profile/`). | A profile's name describes its settings, never a condition (section 3). | Choosing a profile named for a condition is a disclosure to anyone who sees the choice. | 24 | Open. Moving PR 120: rename one file and the tests that name it. Moving this design: drop the rule from section 3. |
| Applying a profile | Section 1, line 40, silent on how a profile applies. PR 120 stores a `profile` preference and layers single preferences over its values (`src/preference.rs:7`, `19-20`, `142-160`). | Applying a profile copies its values as the person's own (section 3). | An export carries values, not a profile name another host may lack, and a host's edit to a profile does not change a person's settings silently. | 25 | Open. Moving PR 120: drop the `profile` preference and its layering; the preferences screen copies instead. Moving this design: the resource gains a `profile` pair, and export must resolve it to values. |
| Access delegated to an agent | Section 7, line 135: readable and writable only by the person. PR 120 serves a preference to its person and root only (`Capability::acts_as`, `src/preference.rs:10-14`, `200-213`). | The person may delegate `urn:cap:ui:preference:read:person:{p}`, and only that, to their agent's host (section 8). | An agent acting for a person cannot honor preferences it cannot read. | 26 | Open. Moving PR 120: check a capability scope instead of `acts_as`. Moving this design: section 8's agent honors nothing. |
| The arrangement in a requested name | Section 1, line 36: a config's own screen is `urn:iki:ui:config:name:{c}:screen:name:{s}`. | Requested names carry no config; the active config is read from the person's space (section 7, "cannot hide"). | The arrangement is a preference, and a name is a door-line subject and a cache key. | 22 | Open. Moving the note: config screens named under the host, and two configs cannot share a screen name. Not moving: the arrangement stays visible in names. |

The `src/` lines in the PR 120 cells are at 40edf64 on its branch, not on main.

## 12. Decisions for the owner

1. **Name space for preferences.** Should each preference be a setting name under
   `urn:iki:ui:setting:name:`, widening `src/setting.rs:32`, or live in a sub-namespace?
   **Recommend:** plain setting names, because the stack and regions (`src/region.rs:181-183`)
   then honor them with no new mechanism.
2. **`auto` resolved in the browser.** **Recommend:** yes: by CSS for every setting except
   `data`, whose `auto` the shell reads with `matchMedia`, since what it changes is requests
   (section 5). Never use preference client hints, which disclose a preference to the server.
3. **Contrast is a theme, not its own setting.** **Decided (2026-12-23):** keep
   `theme=high-contrast` (`src/lib.rs:159`) and add no `contrast` setting; contrast is asked
   for through the theme only. Two settings for one look would need a rule for
   `contrast=more` with `theme=dark`, and the theme already answers it.
   **On a host whose ui-config ships no high-contrast theme:** the four themes are this
   crate's (`src/lib.rs:159`) and every host serves them; a ui-config picks a theme by name or
   ships another beside them (`ui-config.md` section 3, its lines 72-73), and cannot remove
   one. So the person chooses "High contrast" on the preferences screen (signed out, the chooser), and
   because `theme` is an accessibility value (decision 20), neither the config's default nor
   a pin takes it away. **What `prefers-contrast: more` selects:** the high-contrast tokens
   (`assets/tokens.template.css:22-27`) whenever the theme is not the person's own choice:
   at `auto`, as today, and also under a theme a host, operator, config or pin chose. The
   shell writes such a theme as `data-ui-theme` beside the default `data-theme="auto"`,
   which stays as today's attribute (`assets/shell.html:2`), so the stylesheet's
   `prefers-contrast: more` and `forced-colors` rules still win over it; it writes any other
   `data-theme` value, which overrides them
   (`assets/tokens.template.css:3-42`), only for a theme the person stated. A person who
   chose `light` or `dark` keeps it whatever the device says, since they chose it.
4. **`density`.** It exists with a default and nothing reads it. **Recommend:** keep it for
   layout density and make `target-size` a separate preference, so that a compact layout can
   never shrink targets below 24px.
5. **Text scale as steps.** **Recommend:** the closed list `100`, `125`, `150`, `200`, not a
   free number, so that each step can be tested.
6. **The first set.** **Recommend:** `theme`, `motion`, `text-scale` and `live-updates`
   (section 10).
7. **Aggregate counts.** **Recommend:** no telemetry on preferences at all in the first build.
   Revisit only with a minimum count per bucket and a published rule.
8. **Signed-out persistence.** **Recommend:** `localStorage` in this browser only, as the
   shell keeps the theme today (`assets/shell.js:106-125`), but no longer read from or sent as
   `theme=` (decision 13), with export always available.
9. **Arrangements as ui-configs.** **Recommend:** ship `linear` first among arrangements,
   because it is nearest to today's narrow layout (`assets/base.css:220-226`), then `focus`,
   then `simplified`.
10. **`lang` follows `locale`: a defect to refer, not a choice.** `assets/shell.html:2`
    writes `lang="en"` whatever `locale` says, and a screen reader picks its voice from `lang`.
    There is nothing to decide: it is a defect against the floor. **Recommend:** refer it to
    the setting-stack work (ledger #5203), which makes the page read settings at all.
11. **Interoperable vocabulary.** **Recommend:** map to ISO/IEC 24751-2 and GPII terms only
    after someone reads ISO/IEC 4932:2025, "Access for All metadata for accessibility core
    properties" (<https://www.iso.org/standard/80519.html>), the one to read, and the current
    edition of 24751; neither could be fetched when this document was written.
12. **One write target per person.** `docs/design/ui-config.md` section 1 names a preference
    per setting, `urn:iki:ui:preference:person:{p}:name:{setting}`, so every trace and door
    line names the setting changed. **Decided (2026-12-23):** one resource per person,
    `urn:iki:ui:preference:person:{p}`, with the pairs in the Sink body, so a write's name
    does not reveal which setting was set. The note's atom per setting goes away; the note
    and the setting stack change to match, in that work (section 7, rules 1 and 4). Its costs,
    accepted: an agent's read covers every setting, one change cuts every screen that read
    any of them, and the preferences form's save sends every name it holds (section 7, rule
    1); since decision 27 a save changes only the names it sends.
13. **No preference in a URL, and the signed-out person with no script.** **Recommend:** drop
    `theme=` from the page's arguments and the shell's URL reading. A signed-out person with no
    script then cannot choose an explicit value and keeps the device's `auto`; that is the
    price of never putting a preference in a request (section 7, rule 2). The alternative, a
    cookie, sends the value on every request.
14. **Cache spaces per person, not per combination.** **Decided (2026-12-23):** no value and
    no digest of values in a space's name. The space is per person
    (`urn:iki:ui:screen-space:person:{p}`), and each setting name in it is an endpoint that
    reads the stored preference, so a write cuts what read it. A per-combination name, even as
    a digest, can be enumerated from the closed lists. The costs: no sharing of cached answers
    between people with the same values, which signed-in people rarely share today; and one
    change to a person's preferences cuts every screen that read any of them (section 7,
    rule 6).
15. **The timeout warning: floor or preference.** WCAG 2.2 SC 2.2.1 is Level A and covers
    security limits; write lapse has no warning and no extension (`assets/shell.js:694-707`).
    **Recommend:** the floor. Warn at least 20 seconds ahead (60 in section 4.4), offer
    "Keep writing" at least ten times through a `renew` path the host adds to its session
    answer, and refer today's behavior as a defect against the floor (a ledger item, not this
    spike). Keep `timing` (**`floor`**, `early`) for warning earlier. **The counter-argument:**
    the Understanding document says "certain time limits implemented for security reasons,
    such as time-based / time-limited two-factor authentication tokens, can be considered
    essential, and may be exempt" ("Notes regarding time limits"). It does not apply to write
    lapse. A one-time code expires because its short life IS the security; extending it would
    invalidate it. A write grant's length is a policy the host chose, and renewing it under
    the same sign-in, with the host free to refuse, invalidates nothing; the same notes count
    server-set limits as covered. A host whose policy truly forbids renewal still has the
    turn-off and adjust options (section 4.4).
16. **Pins and point-of-use values against a person's accessibility preference.** The stack
    lets the fifth layer win over the fourth, and lets a host pin. **Decided (2026-12-23):**
    for the accessibility values (section 3 lists them; decision 20), neither overrides a
    person's stated value; they fill it only where the person stated none (section 3). A host that truly cannot honor a value says so on the
    screen and in the support matrix as Blocked, rather than silently replacing it.
17. **A vocabulary for portable profiles.** `assets/context.jsonld` has no term for a setting.
    **Recommend:** use each setting's own name, `urn:iki:ui:setting:name:{name}`, as the
    property, with a two-term context (section 6), and leave mappings to ISO/IEC 24751 and GPII
    terms for a later item once someone has read ISO/IEC 4932:2025, the one to read
    (<https://www.iso.org/standard/80519.html>).
18. **Unknown names in an imported profile, and signing.** **Recommend:** ignore unknown names
    and values, and list them to the person in words, so a profile made on a richer host still
    carries what this one offers; refuse only a file outside the bounds of section 6. Do not
    require or check a signature: the profile grants nothing, and requiring one would tie a
    person's own data to a key they must manage.
19. **A color-vision palette as a theme.** Color is never the only cue (section 4.3), so a
    palette is comfort, not access. **Recommend:** no color-vision theme in the first build.
    If one is added, it is a fifth `theme` value backed by a palette held to the same contrast
    floor (`src/lib.rs:618-632`), not a separate `color-vision` setting, so that `theme`
    stays the one place a person picks colors.
20. **`theme` among the accessibility values.** Decision 16 needs a closed list (section 3).
    Every setting on it but `theme` is plainly a need; `theme` is also what a host brands
    with. **Recommend:** `theme` on the list. A person who chose the high-contrast theme must
    not lose it to a host's pin, and contrast has no other setting (decision 3). The host
    keeps its brand for everyone who chose no theme, and ships the brand as a theme held to
    the contrast floor.
21. **SC 2.2.2: a per-view pause control is missing, a defect to refer.** Live views update
    on their own (`assets/shell.js:34-41`), and `grep -rni pause src assets gpui/src`
    matches nothing. SC 2.2.2 (Level A) asks for a mechanism to pause, stop or hide such
    updates, or to control their frequency. A preference set elsewhere is not that mechanism
    at the view. There is nothing to choose about the floor. **Recommend:** refer it as a
    ledger item: each live view gets a "Pause updates" control beside it, and
    `live-updates=on-request` then makes the paused state hold everywhere.
22. **The arrangement in a requested name.** A ui-config's own screens are named
    `urn:iki:ui:config:name:{c}:screen:name:{s}` (`ui-config.md:36`), so a person who chose
    `simplified`, `focus` or `linear` puts that preference in every screen name they request
    (section 7, "cannot hide"). **Recommend:** a person's screens are requested under the
    host's screen name, and the active config is read from the person's space like every
    other setting, so the config's name is in no requested name. A config's own new screens
    get names under the host (`urn:iki:ui:screen:name:{s}`, resolved through the active
    config) rather than under the config. The cost: two configs cannot each have a screen
    of the same name, and a config's screens are no longer addressable by config from
    outside, for example for the preview (`ui-config.md:45`), which keeps its named form
    because it is a host's tool, not a person's request.
23. **Value lists for `motion`, `spacing` and `target-size`.** The note gives none; PR 120
    has `motion` = `auto`, `reduce`, `full`; `spacing` = `normal`, `wide`; `target-size` =
    `standard`, `large`. This design has `auto`, `reduce`; `standard`, `wide`; `24`, `44`.
    **Recommend:** `target-size` as `24`, `44`, because the value is what the probe tests
    (SC 2.5.8's 24 CSS px, and 44 for the larger step) and needs no table to say what
    `large` means; for `spacing`, either word, and this design will follow PR 120's
    `normal`; for `motion`, keep `full` out of the first build unless someone names the need
    it serves (a person whose device asks to reduce motion but who wants motion on this host).
24. **A profile name never describes a condition.** PR 120 ships a profile named
    `low-vision` (`assets/profile/low-vision.txt` at 40edf64). **Recommend:** names that
    describe the settings, for example `larger-text`, because choosing a profile is visible
    to the person's agent and to anyone who sees their screen, and a condition's name makes
    the choice a disclosure.
25. **Applying a profile: copy, or a stored `profile` preference.** PR 120 stores a
    `profile` preference and layers single preferences over its values
    (`src/preference.rs:7`, `19-20`, `142-160` at 40edf64). This design copies the values as
    the person's own (section 3). **Recommend:** copy. An export then carries values, not a
    profile name another host may not have, and a host that edits a profile's data does not
    silently change a person's settings. The cost: a host's improvement to a profile reaches
    nobody who already applied it.
26. **Delegating read access to an agent.** PR 120 serves a preference only to its person
    and to root (`Capability::acts_as`, `src/preference.rs:10-14`, `200-213` at 40edf64),
    which admits no delegate. Section 8 needs the person's agent to read it.
    **Recommend:** a read capability, `urn:cap:ui:preference:read:person:{p}`, that the person
    delegates to their agent's host and nothing broader. The cost: the endpoint checks a
    capability scope instead of `acts_as`, and a delegated read covers every setting
    (decision 12).
27. **A write replaces every pair, or sets only the names it gives (an empty value removing
    that name).** **Decided (2026-12-27): saving one preference changes only that one.** A
    Sink sets only the names in its body and keeps every stored name it leaves out, one this
    version does not know included; a name with an empty value removes that name's value; a
    body that names nothing changes nothing and says so in words, and Delete still clears the
    whole set; a body with one bad name or value writes nothing; the read and the write are
    one step (section 7, rule 1; ledger #5284, `src/preference.rs`,
    `tests/preference_merge.rs`). What the header's one-setting theme form (section 3) needs
    is then in place; the form itself is later work. The analysis as it was put to the owner
    follows. **Replace** costs
    this: any client that sends a partial set erases the rest, so no screen may post fewer
    settings than the person has, and the header cannot hold a one-setting theme form
    (section 3); two tabs that save at once lose the earlier save whole (section 7, rule 1).
    **Merge** costs this: a partial form is safe, so the header could post the theme alone;
    removal is the empty value for that name, so a "Not set" option still clears one setting;
    and a client can no longer clear a setting by leaving it out, so a client that means
    "these are all my settings" must send an empty value for every name it does not set.
    **Recommend:** merge. Every form this design draws sends every name it holds (a `<select>`
    always submits its option, section 7, rule 1), so the empty value is already how a person
    removes one value, and merge then removes the one way a partial client destroys data a
    person never saw.
