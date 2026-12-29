# An `emacs` target, whose renderer lives in another repository

Ledger #5396, after the experiment of ledger #5386
([ikigai-rs/ikigai-emacs#10](https://github.com/ikigai-rs/ikigai-emacs/pull/10), its report
`docs/ikigai-ui-text-face.md`). Status: **decided for this change; the three answers below are
what the pull request builds.** The Emacs renderer is not ported to Rust.

## What the experiment found

The Emacs text face (`ikigai-ui.el`) draws `group`, `heading`, `text`, `link`, `table`, `form`,
`field`, `choice`, `option` and `button`. Every other kind it shows as its name and its words.
It loses a table cell's headers for speech, a heading's level, the tie between a field's
description and its input, a field's type, and `error`. It also never reads a button's `name`
or `value`: `ikigai-ui--submit` sends only the fields, so a form whose buttons mean different
things (`op=save` in the gallery) does not say which one was pressed. Nor does it read a
write-only field's own `resource`. The renderer is an experiment in an open pull request: it
is not released, and no test there holds it to this descriptor yet. Its two test screens were copied by
hand from this repository, so they drift. One drift is already there: the drawer reads a
field's `type` to choose several lines, but the model's property is `input`, so every field is
drawn as one line.

## What changes here

- `src/target.rs` gains a third name, `emacs`. Its descriptor is `assets/target/emacs.json`,
  compiled in and overridable from `target/emacs.json` like the other two.
- The descriptor gains three optional fields. `renderer` is the https URL of the outside
  renderer's repository. `status` says how far that renderer is: `experiment` (not released,
  and not yet tested against this descriptor) or `released` (its tests hold its drawers to
  this descriptor). It is present exactly when `renderer` is. Emacs's is `experiment` today,
  so the support page says that; when the ERT tests drafted below land in a release, the
  change here is that one line of data. `loses` says, per kind it renders and per property,
  what it draws without the meaning, in words. All three are checked: `loses` names only a
  kind the descriptor renders, and only a property that kind has (not its fallback text, which
  every face draws).
- The fallbacks hand Emacs only the ten kinds it draws: `nav` and `list` become a `group` that
  keeps their items, and `status`, `image`, `visual` and `scene` become their fallback text (a
  scene with a replacement is drawn as the replacement). No element is claimed, so each is
  expanded from its definition. The unknown-kind rule in `ikigai-ui.el` then never fires for
  anything this repository serves.
- `Descriptor::losses(screen)` lets a host say what a screen loses on a face: each kind drawn
  as another, and each property a node holds that `loses` names.
- The support matrix (`urn:iki:ui:support`) gains an `emacs` column, and two sections: "What a
  face loses" and "Renderers". The emacs accessibility column says "No criteria", since no
  criterion is written for that face yet.
- `demo/tests/model_files.rs` writes the demo's screens to `demo/model/`: each screen as
  compiled, and each as the `emacs` face hands it to a renderer. The test fails when a file is
  stale, missing or left over. `BLESS=1` rewrites them. Another repository copies them by path.

### Each property of the ten drawn kinds

`tests/target.rs` (`every_property_the_emacs_face_does_not_read_is_a_loss_or_said_why_not`)
lists what `ikigai-ui.el` reads of each drawn kind. Every property in `src/model.rs` that it
does not read is either in `loses` or listed here as not a loss. A property added to the model
fails that test until one of the two is written down. Not losses:

- `form`'s `action`: the host says where a form goes (`ikigai-ui-draw`'s `:submit`), on purpose.
- `form`'s `method`: the same; the host chooses how it sends.
- `form`'s `resource`: the same; the host knows the resource it drew the screen from.
- `form`'s `verb`: the same; sending is the host's Sink, not the screen's choice.

## 1. A fixed set, or a face that declares its own support?

**Keep the fixed set and add the one name.** A fixed list keeps things that hold today. The
target argument is `one_of` a closed list in every endpoint's contract. The `target` setting
accepts only known names. Every name has a compiled-in descriptor, so a host that binds no
directory still answers. And the support matrix is a closed table a test can check in full.

A second face outside this repository would need these, and they are what an open registry
would have to provide:

1. A name, and a compiled-in descriptor or one the host must supply (a host's
   `target/{name}.json` with no compiled-in fallback answers `NotFound` today).
2. `renderer` set, pointing at its repository, and `status` saying whether it is an
   experiment or released and tested against the descriptor.
3. Its contract's `one_of` lists and the `target` setting's choices built from the registry,
   not from a constant. That changes the contract identity of every endpoint that takes a
   target.
4. Criteria (`urn:iki:ui:criterion:…:target:{name}`), or "No criteria" in its column, as
   emacs has now. `criterion::TARGETS` is a separate closed list, so a face can join the
   matrix before it has criteria.
5. Its own exported screens, if it receives something other than what an existing face hands
   over.

When a second outside face arrives, open the list: let a host register a descriptor under a
name it declares, with items 1 to 3 above. Until then, one more constant is cheaper than a
registry nobody else uses.

## 2. One target or two: text only, and with a drawing layer (#5393)?

**Two names, added one at a time. `emacs` now is the text face.** A descriptor is one kind
coverage, and the matrix column must be true for what is drawn. A frame with no graphics
(`emacs -nw`, a speech user's batch frame) can draw only text. A drawing layer would render
`visual` and `scene` natively, so its column differs. A capability cannot express that,
because capabilities do not change which kinds are rendered.

When #5393 has a renderer and tests, add a second name (for example `emacs-graphic`) with its
own descriptor, `renderer` and rows. The host chooses between them through the `target`
setting, by what the frame can do. `emacs` stays the floor that always works. Its `visual` stays
text until the model says what a visual's datum is: today `visual` has only `label` and
`description`, so there is nothing to draw an SVG from.

## 3. How the matrix stays true when the renderer changes in another repository

The descriptor here is the claim. Its `status` says whether the outside repository's tests
check it yet. Today they do not: the Emacs renderer is an experiment (`status: experiment`),
and the tests below are only drafted. The page says so, from that field.

- **Here.** `tests/target.rs` holds the emacs descriptor to the kinds the experiment's drawers
  draw (`EMACS_DRAWS`). It checks that the emacs face of the gallery and elements screens holds
  no other kind, and that the support matrix shows `loses` and `renderer`.
  `demo/tests/model_files.rs` checks the same of every exported emacs screen.
- **There (not done yet; drafted below, for when the renderer is released).** Copy `assets/target/emacs.json` and
  `demo/model/` at a named ikigai-ui commit. An ERT test fails when the keys of
  `ikigai-ui-drawers` differ from the descriptor's `renders`, and when a property listed in
  `loses` is in fact drawn (or one it does not draw is missing). It also draws every
  `demo/model/emacs/*.json` with no error and no unknown-kind line.
- **When it is released.** Once those tests run on ikigai-emacs's main branch, set `status`
  to `released` here. That is one line, and the page then says its tests hold it.
- **When either side changes.** A new drawer in Emacs fails that test until the copied
  descriptor is changed too. That change is an ikigai-ui pull request to `assets/target/emacs.json`,
  then a re-copy. A new kind or property here changes `demo/model/` (the test makes you
  re-bless it). The Emacs copy then goes stale at its pinned commit and keeps passing until
  someone moves the pin, so the drift is visible as an old pin rather than a wrong matrix.

Drafted for ikigai-emacs (not filed from this item: its scope is this repository):

> Replace `test/fixtures/ui/{contact,dashboard}.json` with copies of ikigai-ui's
> `demo/model/emacs/*.json` and `assets/target/emacs.json` at a pinned commit, plus a script
> that re-copies them. Add ERT tests: (1) `ikigai-ui-drawers`' keys equal the descriptor's
> `renders`; (2) every copied screen draws with no `kind:` unknown line; (3) each `loses` entry
> holds (for example, `field`'s `error` is not in the buffer). Read the field's `input`
> property, not `type` (`textarea` → several lines).

## Not done here

- No criterion sheet for the emacs face. Its column says "No criteria".
- No Rust renderer, and no Emacs process in this repository's CI.
- The lensed views (the experiment's dashboard) are not exported. They are views, not
  screens, so no target face serves them. Exporting them needs a screen that shows one.
