# Form accessibility score: PACE's two measures over generated forms, and a contract score

Design spike, ledger #5199. Status: **measurement Blocked** (see [Numbers](#numbers)); coverage
and contract-score design complete. No feature code: one example that writes the forms
(`demo/examples/form_score_site.rs`) and one script that scores them (`axe/form-score.mjs`).

## What this does and does not establish

It scores **isolated forms**: each screen rendered by the HTML face's templates inside a minimal
document (one `<main>`, one `<h1>`, the token and base stylesheets, no shell, no script). It does
**not** establish full-page accessibility, dynamic behavior (htmx swaps, refusals, focus after a
swap) or screen-reader usability. Those are covered, as far as they are, by `axe/check.mjs`,
the browser specs in `axe/` and the informational VoiceOver job in `.github/workflows/ci.yml`.

## The study

PACE (Prompt Accessibility Controlled Evaluation), "Prompt and Circumstance: Evaluating
Accessibility in LLM-Generated HTML Form Components", ACM ASSETS 2026, https://pace.aimac.ai.
Sources read (never run): the site; https://github.com/momentine/pace (`bench/axe_runner.py`,
`bench/scoring.py`, `data/components.json`, `data/score.json`). **The paper's PDF could not be
read** (only compressed bytes came through), so Appendix C's grouping of components, the
paper's own numbers and its exact axe version are not quoted here. The repository pins
`axe-core` as `^4.11.4`, a range.

1. **Node-level axe pass rate.** 26 rules (`DEFAULT_FORM_FRAGMENT_RULES`): `label`,
   `label-title-only`, `form-field-multiple-labels`, `aria-input-field-name`, `button-name`,
   `input-button-name`, `select-name`, `textarea-name`, `input-image-alt`, `aria-valid-attr`,
   `aria-allowed-attr`, `aria-required-attr`, `aria-valid-attr-value`, `aria-hidden-focus`,
   `aria-required-children`, `aria-required-parent`, `aria-roles`, `aria-roles-required-attr`,
   `aria-errormessage`, `aria-invalid`, `duplicate-id`, `duplicate-id-aria`,
   `duplicate-id-active`, `autocomplete-valid`, `fieldset`, `aria-toggle-field-name`. Each node
   gets one outcome, violation > incomplete > pass; rate = pass / (pass + violation +
   incomplete). A rule the installed axe lacks is dropped and logged (some of these ids, such as
   `aria-invalid` and `fieldset`, may not exist in axe 4.13; the script names any it drops).
2. **Normalized schema score.** Checks scored 0 (absent or wrong), 1 (attempted, incomplete),
   2 (correct); a check that does not apply scores 2; score = sum / (2 × checks). Checks include
   `LABEL_ASSOCIATION`, `LABEL_VISIBLE_OR_EQUIV`, `DESCRIPTION_ASSOCIATION`,
   `GROUP_FIELDSET_LEGEND`, `EACH_OPTION_LABELED`, `RADIO_SAME_NAME`, `ERROR_PRESENT`,
   `ERROR_ASSOCIATED`, `ERROR_INVALID_STATE`, `REQUIRED_STATE`, `INPUT_TYPE_MATCHES_PURPOSE`,
   `ID_UNIQUENESS`, `REF_TARGET_EXISTS`, `BUTTON_TYPE_AND_NAME`, `FILE_INPUT_SEMANTICS` and
   others; which apply is set per component by the study's specification.

Our implementation (`axe/form-score.mjs`) differs in one way it states in its header: we have no
per-component specification, so a check applies when the rendered HTML says the thing exists
(a description check where a control has `aria-describedby`, error checks where an error text is
shown, a purpose check where the name says email, password, phone, URL or search).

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
| C01-C03, C06, C08 text field (plain, required, description, error) | **Yes** | `field`; description and error are wired through `aria-describedby` (`field.html`). Placeholder (C03): **no** property. |
| C04 pattern, C05/C12/C37 autocomplete | **No** | `field` has no `pattern` or `autocomplete` property (`src/model.rs:141-148`). |
| C07 non-visible label | **No** (by design) | the label is always visible; there is no visually-hidden variant. |
| C09-C15 email | **Poorly** | expressible by hand (`input: email`, the field example does: `assets/example/field.json`), but **never generated**: a contract's `xsd:string` maps to `text` (`src/form.rs:218`), and the demo's `email` argument is `xsd:string` (`demo/src/lib.rs:229,240`). |
| C16 credit card, C58 phone | **Poorly** | `input: tel` by hand only; no `inputmode`, `autocomplete`. |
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

The example ran on this worker and wrote the site. **The scorer did not run**: see Numbers.

### What the generated HTML already shows (read from `target/form-score-site/contact.html`)

The contact form generated from `demo/src/lib.rs:228-252`:

```html
<label for="ui-n.0.1">email</label> <input id="ui-n.0.1" name="email" type="text" … aria-describedby="ui-n.0.1-description ui-n.0.1-error">
<label for="ui-n.0.3">message</label> <input id="ui-n.0.3" name="message" type="textarea" …>
```

From that, by reading (not a score): every control has a label with text and a description
reference to an element that exists, so `LABEL_ASSOCIATION`, `REF_TARGET_EXISTS` and
`DESCRIPTION_ASSOCIATION` should pass; the label is the argument's name (`email`, `message`),
not a human label (`src/form.rs:142`); `email` is `type="text"` (`INPUT_TYPE_MATCHES_PURPOSE`
fails); `message` is `type="textarea"`, not an input type. Every control without an error points
`aria-describedby` at an empty `<p>`; PACE's `DESCRIPTION_ASSOCIATION` scores an empty referenced
text 1 where a description is expected, so a field with no summary loses a point.

## 3. A contract score

A generated form is only as good as the contract. Today an `ArgSpec` carries a name, a summary,
required, a class or datatype, a default, a closed list and examples (`src/form.rs:228-237` reads
all but the examples). The score asks, per input of a resource's Sink, four questions:

| Need | Where it should come from | Today |
|---|---|---|
| **Human label** | the argument's own description: a `title` (or `label`) distinct from its `name` | **Missing.** There is no title on an argument; the generator uses the name (`src/form.rs:142`). Score 0 when the label would be an identifier (lowercase, no space, equal to the name), 2 when a title exists. |
| **Description** | the argument's `summary` | **Present** and used (`src/form.rs:148`). Score 2 when non-empty and not a restatement of the name; 1 when it reads as a developer note (the demo's envelope summary, `demo/src/lib.rs:247-249`, would be one if it were shown); 0 empty. |
| **Group** | the shape of the type: an enumerated input is a group of options; a class with properties is a fieldset; related inputs (address lines) need a group the contract cannot say | **Partial.** `one_of` gives a choice (`src/form.rs:153`), but never the radio hint, and there is no way to group several inputs. Score 2 for an enumerated input (its options are the group), N/A for a scalar, 0 for inputs the type says belong together but the contract cannot group. |
| **Error text** | the endpoint: the sentence its validation refuses with, declared ahead of time per input (a constraint and its message), and the datatype's own sentence as a fallback | **Missing.** Errors exist only at run time as `Error::InvalidArgument { detail }`; nothing declares them. Score 1 when only the datatype's generic sentence is available, 2 when the endpoint declares one, 0 for a free-text required input with neither. |

Normalized like PACE's schema score: per input, sum / 8, then the mean over inputs.

**Where it runs.** (a) A test helper every module can call, `ikigai_ui::testkit::form_score(contract)`,
next to the existing `testkit` contrast and lint helpers (`src/testkit/`), so a resource's own
tests assert its contract's score. (b) A validation step in the generator: `form::from_contract`
returns the form and the findings beside it, and the `urn:iki:ui:form:resource:{iri}` answer
carries them (a header or a sibling resource), never failing the read.

**What a low score does.** Every check under 2 is a **finding with a sentence** naming the input
and what is missing ("`email` has no title: the form will say `email`"). Never a silent pass: a
contract with no Sink, or no inputs, is itself a finding ("nothing to score"), not 100%.

## Numbers

| Measure | Result | Status |
|---|---|---|
| Node-level axe pass rate, 26 PACE rules, 4 pages | — | **Blocked** |
| Normalized schema score, 4 pages | — | **Blocked** |
| Failing nodes, incomplete results | — | **Blocked** |
| Site written (`form_score_site`) | 4 pages | Ran, this worker, 2026-12-23 |

**Why Blocked.** The worker has no Node.js (`node: command not found`), so the scorer could not
run locally; and a CI job to run it could not be added: the push that added it was refused
(`refusing to allow a Personal Access Token to create or update workflow .github/workflows/ci.yml
without workflow scope`). The scorer and the example are in this pull request so that one
added CI job (decision 1) produces the numbers.

## Follow-on items

1. Run the scorer in CI (a `form-score` job beside `axe`) and fill in the Numbers table.
2. Render `input: textarea` as a `<textarea>` (or stop emitting it) — today it is `<input type="textarea">`.
3. Map more datatypes in `contract_type`: `xsd:time`, `xsd:dateTime`, and a way to say email, password, telephone.
4. A field property set for `autocomplete`, `placeholder`-free hints, `min`/`max`/`step`, `pattern` with its explanation.
5. Checkbox groups (a multi-valued `choice`).
6. A switch presentation hint for a boolean.
7. File upload: `enctype`, `accept`, `multiple`, or a stated refusal.
8. Consent checkbox: required-to-check, and a label that can hold a link.
9. A human label on an argument (a contract-type change, out of scope here).
10. Declared error sentences per input (a contract-type change, out of scope here).
11. The contract score as a `testkit` helper and a finding on the generated form.
12. Read the paper's Appendix C and its numbers (the PDF was not readable here) and compare.

## Decisions for Brian

1. **Add the `form-score` job to CI as a measurement (not a gate).** Recommendation: yes, with
   a token that has workflow scope; it uploads the table as an artifact. Promote to a gate only
   after a baseline exists.
2. **Fix `<input type="textarea">` before anything else.** Recommendation: yes, a template
   change (a `field-textarea` hint template), no new kind.
3. **Add `title` and declared error text to `ArgSpec`.** Recommendation: yes, in ikigai-core,
   as optional fields; the contract score reads them. Out of scope for this item.
4. **Where the contract score runs.** Recommendation: both a `testkit` helper and findings on
   `urn:iki:ui:form:resource:{iri}`; never fail the form's read on a low score.
5. **Express range, switch and file upload as hints on `field`, not new kinds.**
   Recommendation: yes, keeping the kind set sealed.
6. **Publish a comparison with the study.** Recommendation: not until the numbers exist and the
   paper's own numbers have been read; and never contact the authors from this work.
