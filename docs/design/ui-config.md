# Design: ui-configs

Status: **decided 2026-12-22; partly built.** This is a design document. The
setting stack of section 2 and a person's preferences are built (`setting::Stack`,
`preference`, ledger #5203); the ui-config resource, the listing and the choice
among shipped configs are built (`config`, ledger #5204); a config arranging the page's
navigation is built (`navigation`, ledger #5313, section 3A; the demo host ships seven
configs, three of them navigation layouts); the inventory and the starting template are built
(`inventory`, ledger #5533, section 1); a config's preview under a named grant set is built
(`config::GrantSet`, ledger #5534, section 1A); slots, flows, supplied configs and trust are not.

A **ui-config** is a named arrangement of screens, slots, lenses, flows and setting
defaults. A host ships one or more, one of them the default. A host that allows it
lets a person choose among them, and lets an operator supply others from a
directory, a URL or a git repository, signed by someone the host trusts. A
ui-config is data. It compiles to the same model every face already reads
(`src/model.rs:1-2`), and every element in it is composed under the viewer's
capability.

A host may have any UI its developer wants. This is one approach, adoptable
where wanted.

## 0. What exists, and the gap

| Piece | What exists | Where it stops |
|---|---|---|
| Screens | Outline, s-expression and Lisp screens compile to the model (`src/lib.rs:29-32`). Forms come from a resource's contract (`src/form.rs:4-7`). Generated views read its contract, data and shapes (`src/view.rs:11-18`). Lenses render query results with named templates (`src/lens.rs:1-2`). | Nothing names the set of screens a host presents. |
| Directory | `urn:iki:ui:dir:{path}` replaces a shipped artifact per name (`src/lib.rs:49-53`). | It cannot add a name (`src/lib.rs:61-62`). |
| Settings | A host-built screen space answers `urn:iki:ui:setting:name:{name}` ahead of root defaults for `target`, `theme`, `locale`, `density`, `viewer` and the accessibility settings `motion`, `text-scale`, `spacing`, `target-size`, contrast being asked for through the theme (`high-contrast`) (`src/setting.rs:1-14`, `src/setting.rs:41-64`). | The order of section 2 is implemented (`setting::Stack`, `src/setting.rs:304`), with the ui-config's place in it still empty, and a host can pin a setting; neither a pin nor a request value overrides a person's accessibility value (`setting::is_accessibility`, section 2). A person's preferences are one resource, `urn:iki:ui:preference:person:{p}`, its pairs in the body (`src/preference.rs:38`, `src/preference.rs:338`). The demo host binds it and its preferences screen (`/page/preferences`), but no host injects a stack into its faces yet, and no face reads an accessibility setting: only their defaults hold. |
| Workspace | Panes saved per person (`src/workspace.rs:1-8`) and a composed `addable` list (`src/workspace.rs:2824-2831`). | It is one person's layout, not what a host ships. |
| Slots | Designed (a visual space with named slots and contributions under the narrower of two capabilities). | Not built. |
| Trust | None in this crate for supplied configs. | Signed artifacts were "later". |

## 1. Resource map

| Set | Name | Kind | How |
|---|---|---|---|
| ui config | `urn:iki:ui:config` | composition | every config the caller may choose here |
| one config | `urn:iki:ui:config:name:{c}` | data | its parts by name, its setting defaults, its flows, the slots it fills |
| a config in a format | the same name with `as=` | transreption | outline, s-expression, Turtle, JSON-LD |
| starting template | `urn:iki:ui:config:name:template` | composition | generated from the caller's inventory, answered as any config is, each written form commenting every part; `template` is a reserved name, never a file, and a host shipping or opening in it is refused at start (built, ledger #5533) |
| a config's own screen | `urn:iki:ui:config:name:{c}:screen:name:{s}` | composition | never a host name |
| source | `urn:iki:ui:config:source:name:{s}` | data | where, which trust set, refresh |
| active config | `urn:iki:ui:setting:name:config` | setting | resolved through the stack in section 2 |
| a person's preferences | `urn:iki:ui:preference:person:{p}` | **resource** | one per person, the `(setting, value)` pairs in its body, written whole by Sink (decided 2026-12-23: ikigai-ui PR 119, decision 12) |
| profile | `urn:iki:ui:profile:name:{profile}` | list of names | a named set of setting values |
| inventory | `urn:iki:ui:inventory` | composition | what a config here may use, under the caller's capability: the kinds, the structural nodes, and each element, lens, view and action the host declares whose read under that capability succeeds, each with its contract; absent, never listed as denied; an HTML fragment, or data with `as=application/json` (built, ledger #5533) |
| flow | `urn:iki:ui:flow:name:{f}` | data | ordered steps, each with a gate |
| current step | `urn:iki:ui:flow:name:{f}:step` | tiny function | the first step whose gate or completion is not met |
| flow draft | `urn:iki:ui:flow:name:{f}:draft:person:{p}` | **ATOM** | only for a wizard with unsaved answers |
| preview | `urn:iki:ui:config:name:{c}:preview:grant:{set}` | composition | the config under a named grant set the host declares (built, ledger #5534, section 1A) |

One atom, and one resource per person for their preferences. Everything a person sees is composed.

Code that cannot be a composition: the model-to-outline compiler, the signature
check, and the builder libraries for TypeScript and Python (which live in their
own repositories).

## 1A. Preview (built, ledger #5534)

- The HOST declares named grant sets (`config::GrantSet`: a name, a label, the grants);
  `Configs::grants`. A host that declares none has no previews: the name is not bound.
- A preview is config `c` as someone holding only set `s` would see it: the host's entry as
  `c` arranges it, each replaceable host screen (`c`'s where it replaces it, else the host's
  own), then `c`'s other screens, each read and composed under the caller's capability
  attenuated to `s`. What `s` may not read is absent, even when the caller may read it; when
  `s` may not read `c` itself, the preview is refused before its label is said.
- Nothing is left for a face or a browser to read later, because it would be read under the
  CALLER's capability: a scene is its replacement, an image its alternative text, a map its
  table.
- A screen that does not load for a reason other than its grants says so in its place.
- It does not show `c`'s navigation or its setting defaults. A screen that names a host screen
  by its own name gets the ACTIVE config's answer for it, not `c`'s (open).
- A preview inside a preview is refused.
- It never widens: refused (Denied) unless the caller is root or holds every grant of `s`
  exactly. A broad grant (a path prefix, a grant ending in `*`) is not counted, because attenuation
  keeps a grant only when it is held exactly: counting it would show less than `s` while
  saying it shows `s`.
- Nothing in it can write: a form is shown as a group of its fields, with no submit; a button
  is text.
- Its first line is a level-1 heading saying it is a preview, of which config and under which
  set.
- The set is in the preview's name, and every read inside is attenuated, so one set's cached
  answer is never served for another.

## 2. Spaces

- **The setting stack.** A setting resolves through, in order: the host's
  default, the operator's configuration, the active ui-config's defaults, the
  person's preference, an explicit value at the point of use. The last present
  wins, with one exception. A host can pin a setting.
- **A person's accessibility value is theirs.** For the accessibility settings
  (`motion`, `text-scale`, `spacing`, `target-size`, and `theme`, which carries
  contrast), neither a host's pin NOR an explicit value at the point of use
  overrides a value the person stated: a pair in their stored preferences
  (`auto` included) or the value of the profile they chose. A pin or a
  point-of-use value fills such a setting only where the person stated none.
  This departs from this section's first rule (the last present wins) by the
  owner's decision of 2026-12-23 (ikigai-ui PR 119, decision 16). Any other
  pinned setting ignores every source after the host's, and any other setting
  follows the point-of-use value (`setting::Stack::resolve`;
  `setting::request_space` binds no accessibility setting the person stated).
- **The config's corridor.** A supplied config composes inside a region confined
  to the names it declares (`src/region.rs:1-18`). It declares no authority, so
  it holds none.
- **Sealed.** The kinds; the trusted path (sign-in, consent, step-up, the frame
  that names a contribution's source); the door's headers and content security
  policy (`src/lib.rs:63`); every other config's names.

## 3. What a ui-config may do

- Add screens, elements and flows under its own name.
- Replace a host screen only where the host marks it replaceable.
- Add into slots the host opens.
- Arrange navigation.
- Pick a theme by name, or ship one as token data that meets the contrast floor
  (`src/lib.rs:55-59`).

It may not add a kind, ship stylesheet text or script, draw the trusted path,
grant anything, or read what its viewer cannot.

## 3A. Navigation (built, ledger #5313)

- The HOST declares its pages once (`navigation::Navigation`): groups, entries (label, href,
  group, an optional count: a resource whose answer is a whole number and the words that go
  with it), the grants an entry needs, and an optional "Go to" box (a plain GET form, one
  field). `urn:iki:ui:navigation` answers the entries the caller may use; one entry is
  `urn:iki:ui:navigation:entry:name:{e}`.
- A config's `navigation` part picks a form (`bar`, the default; `board`; `rail`; `place`),
  the group order and labels and the entry order. It names entries only by name: it may not
  relabel one or change its address. An entry it leaves out is drawn under a last group,
  "More". An entry the host does not declare is refused at validation; a config in a directory
  shared by two hosts that names an entry one of them lacks does not load in that one, which
  falls back to its default and says so (`FELL_BACK`); a page never fails over it.
- `urn:iki:ui:navigation:arranged:page:{p}` (JSON) and `urn:iki:ui:html:navigation:page:{p}`
  (markup) are the composition, under the viewer's capability. A sum of counts adds only
  counts with the same words, and only when every count in it could be read and the addition
  does not overflow; otherwise none is shown.
- The shell splices `urn:iki:ui:navigation:family:{family}:page:{+name}` right after
  `</header>`: nothing unless the family turned navigation on. The demo turns it on when a
  person may choose a layout, or when the config it opens in has a `navigation` part; a host
  without it, and the demo with switching off and the shipped default, serve byte for byte
  what they did. The host's header (who is signed in, the trusted path) is untouched.
- `rail` is sent closed: a "Pages" disclosure where the page is narrow, its content always
  shown from 72em (of the page's own text size) where the browser has `::details-content`.
- The native (GPUI) face reads the arranged JSON and draws every form as `bar`.
- No atom.

## 4. Host policy

Policy lives in the host's configuration, mirrored by command-line flags:

```toml
[ui.config]
default  = "default"       # which config opens
switch   = "shipped"       # off | shipped | any
source   = ["dir:~/.ikigai/ui"]
trust    = ["urn:iki:principal:name:design-team"]
unsigned = "refuse"        # refuse | local-only
```

- `switch = "off"`: the default is the only UI, and nothing else in this note
  applies. The host behaves as it does without ui-configs.
- `switch = "shipped"`: a person may choose among the host's own.
- `switch = "any"`: supplied ones too (section 5).
- An operator-named default that does not load stops the host at start, with the
  reason in words. A person's stored choice that no longer loads falls back to the
  host's default and says so in the status region.

## 5. Trust

- One trust set, shared with signed bundles and scripts.
- A data-only ui-config loads on a trusted signature.
- A ui-config that holds a program is an application document: it lands as a
  draft and a person publishes it.
- An unsigned data-only config is admitted only from a local directory, by an
  explicit setting.
- Every host that accepts supplied configs has a safe mode and says what is
  supplied.

## 6. Flows

A flow is an ordered list of steps (screens), each with a gate: a grant the
caller must hold, or a condition on a resource.

- The current step is the first whose gate or completion is not met. It is
  computed, never stored. A wizard that holds unsaved answers across steps keeps
  one draft per person.
- "First you must sign in": the screen's elements need a grant the caller lacks,
  so they are absent, and the flow's first step is the host's sign-in.
- "You may sign in for more": the element is withheld with an explanation, and a
  step-up is offered beside it.
- A wizard: steps that are forms generated from contracts; the last step is the
  write.
- The trusted path is drawn by the host. A flow says where such a step falls and
  what it is for.
- A flow cannot grant anything, skip a gate, or draw the trusted path.

## 7. Accessibility

- Needs that are VALUES (text scale, spacing, motion, target size, verbosity,
  timing) are settings, gathered into profiles, honored by every ui-config
  through the setting stack. Contrast is asked for through the theme
  (`high-contrast`; decided 2026-12-23: ikigai-ui PR 119, decision 3), not a
  setting of its own.
- Needs that change STRUCTURE (a simplified arrangement, a focus arrangement, a
  linear one) are alternate ui-configs a host ships beside its default.
- A person's profile belongs to them. It is readable and writable only by them,
  never written to a log, and never required in order to use a host.
- On the HTML face, the browser's stated preferences (reduced motion, forced
  colors, color scheme) give the defaults of the matching settings, and
  `prefers-contrast: more` selects the high-contrast theme under `auto`.
- Each profile is a column in the support matrix, with Pass, Fail or Blocked and
  its evidence.
- The native (GPUI) face exposes no accessibility tree today
  (`ACCESSIBILITY.md:264-268`), so every screen-reader check there is Blocked.
  A host that ships a native window also serves the same ui-configs on the HTML face.
- A contract is scored for what a generated form needs: a label, a description,
  a group and error text.

## 8. Economics and refusals

- A config, the inventory and each format are cacheable and hang from their
  files, so an edit refreshes open pages.
- Switching config changes one setting.
- Unknown config: NotFound. Untrusted or unsigned: Denied, in words. Malformed:
  InvalidArgument at validation.

## 9. Order of work

1. The setting stack: precedence, pinning, a person's preference, profiles.
2. The ui-config resource, the listing, and the choice among shipped ones.
3. The demo host: a "choose a demo person" step, so flows and per-person
   preferences can be shown.
4. The inventory, the starting template and emit.
5. Visual spaces, slots and a ui-config's placements.
6. Flows.
7. Sources, the trust check, safe mode and the source label.
8. A theme shipped as token data.

The demo host ships seven ui-configs (four arrangements of screens, three of navigation); it
is done when every override in
sections 3 to 5 works. A stand-alone layers desktop application is the second
adopter; larger hosts follow.
