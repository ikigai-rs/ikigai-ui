# Form accessibility score: PACE's two measures over generated forms, and a contract score

Design spike, ledger #5199. Status: measured (see [Numbers](#numbers)); coverage and
contract-score design complete; screen reader Blocked. No feature code: one example that writes
the forms (`demo/examples/form_score_site.rs`) and one script that scores them
(`axe/form-score.mjs`).

## What this does and does not establish

It scores **isolated forms**: each screen rendered by the HTML face's templates inside a minimal
document (one `<main>`, one `<h1>`, the token and base stylesheets, no shell, no script). It does
**not** establish full-page accessibility, dynamic behavior (htmx swaps, refusals, focus after a
swap) or screen-reader usability. Those are covered, as far as they are, by `axe/check.mjs`,
the browser specs in `axe/` and the informational VoiceOver job in `.github/workflows/ci.yml`.

## The study

PACE (Prompt Accessibility Controlled Evaluation), "Prompt and Circumstance: Evaluating
Accessibility in LLM-Generated HTML Form Components", ACM ASSETS 2026, https://pace.aimac.ai.
Sources read (code never run): the site; the paper,
https://faculty.washington.edu/wobbrock/pubs/assets-26.04.pdf; and
https://github.com/momentine/pace (`bench/axe_runner.py`, `bench/scoring.py`,
`data/components.json`, `data/score.json`). The repository pins `axe-core` as `^4.11.4` and
its lock file holds 4.11.4.

What the study measured, from the paper: 5 models × 3 system instructions × 58 components × 3
request variants × 10 trials = 26,100 outputs. Model means ranged from 0.78 to 0.99 on the axe
measure and from 0.75 to 0.98 on the schema measure. Range and switch controls scored 0.85 on
the schema measure, the lowest cluster. The study has no human-authored baseline. **Our numbers
below are not ranked against these**: the setup, the sample and (for the schema part) the
scorer differ, as the next paragraphs say.

1. **Node-level axe pass rate.** 26 rules (`DEFAULT_FORM_FRAGMENT_RULES`): `label`,
   `label-title-only`, `form-field-multiple-labels`, `aria-input-field-name`, `button-name`,
   `input-button-name`, `select-name`, `textarea-name`, `input-image-alt`, `aria-valid-attr`,
   `aria-allowed-attr`, `aria-required-attr`, `aria-valid-attr-value`, `aria-hidden-focus`,
   `aria-required-children`, `aria-required-parent`, `aria-roles`, `aria-roles-required-attr`,
   `aria-errormessage`, `aria-invalid`, `duplicate-id`, `duplicate-id-aria`,
   `duplicate-id-active`, `autocomplete-valid`, `fieldset`, `aria-toggle-field-name`. Each node
   gets one outcome, violation > incomplete > pass; rate = pass / (pass + violation +
   incomplete). A rule the installed axe lacks is dropped and logged. 21 of the 26 ids exist in
   axe-core 4.13.0, and in 4.11.4, the version the study repository locks; the five that do not
   are `textarea-name`, `aria-roles-required-attr`, `aria-errormessage`, `aria-invalid` and
   `fieldset`. The study drops its wrapper `#root` node; we drop our `#main`.
2. **Normalized schema score.** Checks scored 0 (absent or wrong), 1 (attempted, incomplete),
   2 (correct); a check that does not apply scores 2; score = sum / (2 × checks). Checks include
   `LABEL_ASSOCIATION`, `LABEL_VISIBLE_OR_EQUIV`, `DESCRIPTION_ASSOCIATION`,
   `GROUP_FIELDSET_LEGEND`, `EACH_OPTION_LABELED`, `RADIO_SAME_NAME`, `ERROR_PRESENT`,
   `ERROR_ASSOCIATED`, `ERROR_INVALID_STATE`, `REQUIRED_STATE`, `INPUT_TYPE_MATCHES_PURPOSE`,
   `ID_UNIQUENESS`, `REF_TARGET_EXISTS`, `BUTTON_TYPE_AND_NAME`, `FILE_INPUT_SEMANTICS` and
   others; which apply is set per component by the study's specification.

Our implementation (`axe/form-score.mjs`) runs the axe measure as the study does, over the 21
rules axe has. Its schema part is a **reduced adaptation**, and its header says so:

- it runs 13 of the study's 24 checks;
- which checks apply is read from the rendered HTML (a description check where a control has
  `aria-describedby`, error checks where an error text is shown, a purpose check where the name
  says email, password, phone, URL or search), not from a per-component specification;
- it pools every control on a page into one score, where the study scores one component per
  output against a fixed list, counts a check that does not apply as 2, then averages;
- so `ERROR_ASSOCIATED` and `DESCRIPTION_ASSOCIATION` cannot score 0 here: they are scored only
  where the markup already references an error or a description;
- a page with no form control is skipped, not scored.

What it scored is small: 15 controls, 10 of them one form (the contact service's) rendered
twice. They come in five shapes: a text field, an email field, a select, the textarea defect
(`<input type="textarea">`) and a submit button. There is no radio group, checkbox, number,
date or URL field among them, though section 1 says the generator can draw those. The result is
therefore **a ceiling over what the generator draws, not a comparison with the study.**

## 1. Coverage: PACE's 58 components against this crate

What we generate from: 16 kinds (`src/model.rs:134-182`). The form-bearing ones are `field`
(`name`, optional `input`, `value`, `required`, `description`, `error`, `resource`;
`src/model.rs:137-149`), `choice` with `option` children (`src/model.rs:150-157`), `button`,
`form` and `group`. A `choice` may be hinted as radio buttons, a `<fieldset>` with a `<legend>`
(`src/model.rs:283-295`, `assets/template/hint/choice-radio.html`). Custom elements
(`assets/element/`: card, disclosure, key-value, meter, rating, tag-list) are display, not
input.

The decisive fact: a field's `input` is free `Text` (`src/model.rs:142`) and is written
straight into `type="…"` (`assets/template/kind/field.html`). So any `<input type>` string can be
*expressed* by a hand-written node, but nothing checks it, and the contract generator emits only
six (`src/form.rs:70-80`).

| PACE components | Can we express it? | Notes |
|---|---|---|
| C01-C03, C06, C08 text field (plain, required, description, error) | **Yes** | `field`; description and error are wired through `aria-describedby` (`field.html`). Placeholder (C03): **no** property. For C08 the study also scores `STATUS_ANNOUNCE`, a live region inside the fragment; this markup has none by design (one page-level status region), so it would lose that check. The same holds for C15, C23 and C32. |
| C04 pattern, C05/C12/C37 autocomplete | **No** | `field` has no `pattern` or `autocomplete` property (`src/model.rs:141-148`). |
| C07 non-visible label | **No** (by design) | the label is always visible; there is no visually-hidden variant. |
| C09-C15 email | **Poorly** | expressible by hand (`input: email`, the field example does: `assets/example/field.json`), but **never generated**: a contract's `xsd:string` maps to `text` (`src/form.rs:218`), and the demo's `email` argument is `xsd:string` (`demo/src/lib.rs:229,240`). |
| C16 credit card | **Yes** | the study expects `type="text"` here, which a `field` gives; but no `inputmode` or `autocomplete`. |
| C58 phone | **Poorly** | `input: tel` by hand only; never generated; no `autocomplete`. |
| C17 quantity | **Yes** | `xsd:integer` → `number` (`src/form.rs:212-214`); no min/max/step. |
| C18-C20 select | **Yes** | `choice` → `<select>` with label, description, error (`choice.html`). |
| C21-C23 radio group | **Yes** | `choice` + radio hint → fieldset/legend, one `name` (`choice-radio.html`, `option-radio.html`). The contract generator never sets the hint (`src/form.rs:153-170`). |
| C24-C26 checkbox group | **No** | no multi-select kind; a `choice` is single-valued. |
| C27 consent checkbox | **Poorly** | `xsd:boolean` → `checkbox` (`src/form.rs:215`), but the field template puts `value=""` and emits `<label>` before the box; no way to make it required-to-be-checked. |
| C28 consent with link | **No** | a label is text; a link cannot sit inside it. |
| C29-C32 textarea | **Poorly (defect)** | `schema:Text` → `input: textarea` (`src/form.rs:78,222`), which renders `<input type="textarea">` (`field.html`); the browser draws a one-line text box. Nothing in `src/` writes `<textarea>`. Observed in the demo's `message` field. |
| C57 textarea with counter | **No** | — |
| C33 submit, C51 reset | **Yes** / **No** | `button` is always `type="submit"`; no reset. |
| C34 submit with icon | **No** | no icon in a button. |
| C35-C39 password | **Poorly** | `input: password` by hand; never generated (no datatype or flag says "secret"); no autocomplete. |
| C40 range | **Poorly** | `input: range` by hand gives a native slider with no min/max/step and no visible value; never generated. |
| C41 URL | **Yes** | `xsd:anyURI` or any class → `url` (`src/form.rs:217,224`). |
| C42 search, C43 color | **Poorly** | by hand only. |
| C44 date | **Yes** | `xsd:date` → `date` (`src/form.rs:216`). |
| C45 time, C46 datetime-local | **Poorly** | by hand only; `xsd:time`, `xsd:dateTime` fall to `text` (`src/form.rs:218`). |
| C47-C50 file upload | **No** | `type="file"` by hand would post a filename only: the form has no `enctype`, no `accept`, no `multiple` (`form.html`). |
| C52 disabled, C53 readonly | **No** | no property (a 403 uses `aria-disabled`, set by the shell, not the model). |
| C54-C56 switch | **No** | no switch; a boolean is a checkbox (`role="switch"` cannot be set). |

Summary: of the six checked first, **range** and **password** are hand-only and never generated,
**switch** and **file upload** cannot be expressed, **date** is generated but **time** and
**date-time** are not, and the **consent checkbox** is expressed poorly.

## 2. Measure

`cargo run -p ikigai-ui-demo --example form_score_site -- target/form-score-site` writes four
pages: `kinds.html` (the gallery screen: every kind's example, `assets/gallery.json`),
`elements.html` (every custom element's example), and the demo host's two form screens,
`contact.html` and `write.html` (`demo/screens/contact.outline`, `demo/screens/write.outline`),
each the form generated from the contact service's contract. `node axe/form-score.mjs
target/form-score-site` scores them with `axe-core` 4.13.0 and `@axe-core/playwright` 4.13.0
(the pins in `axe/package.json`) in Playwright 1.64.0's Chromium, the setup `axe/check.mjs` uses.
`elements.html` has no form control (custom elements are display), so the scorer skips it.

The scorer passes `.options()` before `.withRules()`: in `@axe-core/playwright`, `.options()`
replaces the rule selection `.withRules()` made, so the other order runs all of axe's default
rules instead of the study's.

### What the generated HTML shows (from `contact.html`)

The contact form generated from `demo/src/lib.rs:228-252`:

```html
<label for="ui-n.0.1">email</label> <input id="ui-n.0.1" name="email" type="text" … aria-describedby="ui-n.0.1-description ui-n.0.1-error">
<label for="ui-n.0.3">message</label> <input id="ui-n.0.3" name="message" type="textarea" …>
```

Every control has a label with text and a description reference to an element that exists, so
`LABEL_ASSOCIATION` and `REF_TARGET_EXISTS` pass. The label is the argument's name (`email`,
`message`), not a human label (`src/form.rs:142`); neither measure can see that. `email` is
`type="text"`: `INPUT_TYPE_MATCHES_PURPOSE` scores 1, the study's text fallback. `message` is
`type="textarea"`, not an input type, so the browser draws a one-line text box:
`NAME_ROLE_VALUE_NATIVE` scores 0. Both pages that carry this form lose those three points.

Every control without an error points `aria-describedby` at an empty `<p>`. Our script scores
that 1 under `DESCRIPTION_ASSOCIATION`, which is how the `form` example's `name` field on
`kinds.html` (`assets/example/form.json:11-16`) loses a point. That is **our script's rule, not
the study's**: PACE's `DESCRIPTION_ASSOCIATION` applies only where the component asks for a
description.

**The axe measure is at its ceiling.** Under the 21 rules, no node fails and none is incomplete.
`<input type="textarea">` and an email field drawn as `type="text"` both pass it: none of the
rules checks that a type exists or fits the purpose. Only the schema part sees the two defects.

## 3. A contract score

A generated form is only as good as the contract. Today an `ArgSpec` carries a name, a summary,
required, a class or datatype, a default, a closed list and examples (`src/form.rs:228-237` reads
all but the examples). The score asks, per input of a resource's Sink, four questions:

| Need | Where it should come from | Today |
|---|---|---|
| **Human label** | the argument's own description: a `title` (or `label`) distinct from its `name` | **Missing.** There is no title on an argument; the generator uses the name (`src/form.rs:142`). Score 0 when the label would be an identifier (lowercase, no space, equal to the name), 2 when a title exists. |
| **Description** | the argument's `summary` | **Present** and used (`src/form.rs:148`). Score 2 when non-empty and not equal to the name (case and separators ignored); 0 when empty or equal to the name. Whether a summary reads as a developer note (the demo's envelope summary, `demo/src/lib.rs:247-249`, would if it were shown) is not decidable by a rule: it is a **review question** the finding asks, not a score. |
| **Group** | the shape of the type: an enumerated input is a group of options; a class with properties is a fieldset | **Partial.** `one_of` gives a choice (`src/form.rs:153`), but never the radio hint, and there is no way to group several inputs. Score 2 for an enumerated input (its options are the group); 0 for an input whose class has properties but is rendered as one field. A scalar input has no group need: the need does not apply. Whether separate inputs belong together (address lines) cannot be read from today's types; it is a **review question**, not a score. |
| **Error text** | the endpoint: the sentence its validation refuses with, declared ahead of time per input (a constraint and its message), and the datatype's own sentence as a fallback | **Missing.** Errors exist only at run time as `Error::InvalidArgument { detail }`; nothing declares them. Score 1 when only the datatype's generic sentence is available, 2 when the endpoint declares one, 0 for a free-text required input with neither. |

Normalized like PACE's schema score, except that a need that does not apply leaves the
denominator (it is not counted as 2): per input, sum / (2 × needs that apply), then the mean
over inputs.

**Where it runs.** (a) A test helper every module can call, `ikigai_ui::testkit::form_score(contract)`,
next to the existing `testkit` contrast and lint helpers (`src/testkit/`), so a resource's own
tests assert its contract's score. (b) A validation step beside the generator: a separate
function computes the findings from the same contract, so `form::from_contract` keeps its
signature (`src/form.rs:244`, `fn from_contract(resource: &str, contract: &[u8]) -> Result<Node,
Error>`). The findings are served as a sibling resource of `urn:iki:ui:form:resource:{iri}`,
never failing the form's read.

**What a low score does.** Every check under 2 is a **finding with a sentence** naming the input
and what is missing ("`email` has no title: the form will say `email`"). Never a silent pass: a
contract with no Sink, or no inputs, is itself a finding ("nothing to score"), not 100%.

## Numbers

Run by the maintainers, 2026-12-23: Node 26.12, axe-core 4.13.0, @axe-core/playwright 4.13.0,
Playwright 1.64.0 Chromium. 21 of 26 PACE rules run; dropped (not in this axe): `textarea-name`,
`aria-roles-required-attr`, `aria-errormessage`, `aria-invalid`, `fieldset`.

| page | nodes pass | violation | incomplete | axe pass rate | schema raw/max | schema score |
|---|---|---|---|---|---|---|
| /contact.html | 16 | 0 | 0 | 100.0% | 37/40 | 92.5% |
| /kinds.html | 24 | 0 | 0 | 100.0% | 37/38 | 97.4% |
| /write.html | 17 | 0 | 0 | 100.0% | 37/40 | 92.5% |
| **all** | **57** | **0** | **0** | **100.0%** | **111/118** | **94.1%** |
| /elements.html | — | — | — | skipped | — | no form control |

Every check under 2 (the script's `SCHEMA` lines); there is no `VIOLATION` and no `INCOMPLETE`
line:

| page | node | check | score | why |
|---|---|---|---|---|
| /contact.html | `email` | `INPUT_TYPE_MATCHES_PURPOSE` | 1 | asks for email, is `type="text"` |
| /contact.html | `message` | `NAME_ROLE_VALUE_NATIVE` | 0 | `type="textarea"` is not an input type |
| /write.html | `email` | `INPUT_TYPE_MATCHES_PURPOSE` | 1 | asks for email, is `type="text"` |
| /write.html | `message` | `NAME_ROLE_VALUE_NATIVE` | 0 | `type="textarea"` is not an input type |
| /kinds.html | `name` | `DESCRIPTION_ASSOCIATION` | 1 | the referenced description is empty |

| Measure | Status |
|---|---|
| Node-level axe pass rate, 21 of 26 PACE rules | Ran: 57/57, 100.0% (a ceiling: see section 2) |
| Reduced schema score, 13 of 24 checks | Ran: 111/118, 94.1% (an adaptation, not the study's scorer) |
| The five rules axe 4.13.0 lacks | **Blocked**: the rules do not exist in this axe or in 4.11.4 |
| The study's other 11 schema checks | **Blocked**: they need its per-component specification |
| Screen reader | **Blocked**: not run; out of scope for an isolated-form spike |

## Follow-on items

1. Run the scorer in CI as a step in the existing axe workflow (`.github/workflows/axe.yml`), so
   the Numbers table is regenerated on every change.
2. Render `input: textarea` as a `<textarea>` (or stop emitting it) — today it is `<input type="textarea">`.
3. Map more datatypes in `contract_type`: `xsd:time`, `xsd:dateTime`, and a way to say email, password, telephone.
4. A field property set for `autocomplete`, `placeholder`-free hints, `min`/`max`/`step`, `pattern` with its explanation.
5. Checkbox groups (a multi-valued `choice`).
6. A switch presentation hint for a boolean.
7. File upload: `enctype`, `accept`, `multiple`, or a stated refusal.
8. Consent checkbox: required-to-check, and a label that can hold a link.
9. A human label on an argument (a contract-type change, out of scope here).
10. Declared error sentences per input (a contract-type change, out of scope here).
11. The contract score as a `testkit` helper and findings served as a sibling resource of the
    generated form.
12. Give the scorer forms that exercise what the generator can draw but the demo does not use
    (radio group, checkbox, number, date, URL), so the ceiling covers them.

## Decisions for Brian

1. **Run the scorer in CI as a measurement, not a gate.** Recommendation: yes, as a step in the
   existing axe workflow (`.github/workflows/axe.yml`), printing the table; promote it to a gate
   only after a baseline exists.
2. **Fix `<input type="textarea">` before anything else.** Recommendation: yes, a template
   change (a `field-textarea` hint template), no new kind. It is one of the two defects the
   schema measure found, and the axe measure cannot see it.
3. **A human label and error text for each input.** Recommendation: take the smaller step first,
   in ikigai-ui only: derive the label from the argument's name (`email` → "Email", separators
   to spaces), and give each datatype one error sentence. No ikigai-core change. Revisit a
   `title` and declared error text on `ArgSpec` once that step shows what it cannot do.
4. **Where the contract score runs.** Recommendation: both a `testkit` helper and findings
   served as a sibling resource of `urn:iki:ui:form:resource:{iri}`, keeping
   `form::from_contract`'s signature; never fail the form's read on a low score.
5. **Express range and switch as presentation hints on `field`, not new kinds.**
   Recommendation: yes, keeping the kind set sealed. **File upload is not a presentation hint**:
   it changes the submission (`enctype`, what is posted), so it needs its own decision.
6. **Publish a comparison with the study.** Recommendation: no. Report our numbers as a ceiling
   over what the generator draws; never rank them against the study's model means.
