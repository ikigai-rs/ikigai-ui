// The form-accessibility measurement (ledger #5199, docs/design/form-accessibility-score.md):
// `node axe/form-score.mjs <site-dir>`, over the site
// `cargo run -p ikigai-ui-demo --example form_score_site -- <site-dir>` writes.
//
// It applies the two measures of the PACE study ("Prompt and Circumstance: Evaluating
// Accessibility in LLM-Generated HTML Form Components", ASSETS 2026, https://pace.aimac.ai),
// implemented here from the study's description and its published rule list
// (github.com/momentine/pace, bench/axe_runner.py and bench/scoring.py, read, never run):
//
// 1. A node-level axe pass rate over the study's 26 form rules: each node axe reports gets one
//    outcome, violation > incomplete > pass, and the rate is passes / (passes + violations +
//    incomplete). Incomplete results count in the denominator. A rule the installed axe does
//    not have is dropped and named: 21 of the 26 ids exist in axe-core 4.13.0 (and in 4.11.4,
//    which the study repository locks). The `#main` wrapper node is not counted, as the study
//    drops its `#root`.
// 2. A normalized schema score: checks scored 0 (absent or wrong), 1 (attempted, incomplete)
//    or 2 (correct), summed and divided by twice the number of checks scored. This part is a
//    REDUCED ADAPTATION, not the study's scorer: 13 of the study's 24 checks, applicability
//    read from the HTML, pooled per page over every control. The study scores one component
//    per output against a fixed per-component list, counts a check that does not apply as 2,
//    then averages. Here ERROR_ASSOCIATED and DESCRIPTION_ASSOCIATION cannot score 0: they are
//    scored only where the markup already references an error or a description.
//
// A page with no form control (only the page-level checks) is skipped and named, not scored.
//
// It is a MEASUREMENT, not a gate: it prints the numbers, every failing node and every incomplete
// result, and exits 0 whatever they are. It exits 1 only when it measured nothing (no pages, or
// no form nodes), so a run that covered nothing cannot read as a score. The gate stays
// axe/check.mjs. It scores isolated forms: no shell, no script, no dynamic behavior.
import { chromium } from "playwright";
import { AxeBuilder } from "@axe-core/playwright";
import { pages, serve } from "./serve.mjs";

// PACE's DEFAULT_FORM_FRAGMENT_RULES, in its order.
export const RULES = [
  "label", "label-title-only", "form-field-multiple-labels", "aria-input-field-name",
  "button-name", "input-button-name", "select-name", "textarea-name", "input-image-alt",
  "aria-valid-attr", "aria-allowed-attr", "aria-required-attr", "aria-valid-attr-value",
  "aria-hidden-focus", "aria-required-children", "aria-required-parent", "aria-roles",
  "aria-roles-required-attr", "aria-errormessage", "aria-invalid", "duplicate-id",
  "duplicate-id-aria", "duplicate-id-active", "autocomplete-valid", "fieldset",
  "aria-toggle-field-name",
];

const dir = process.argv[2];
if (!dir) {
  console.error("usage: node axe/form-score.mjs <site-dir>");
  process.exit(2);
}
const list = await pages(dir);
if (list.length === 0) {
  console.error(`no .html pages under ${dir}`);
  process.exit(1);
}

// The schema checks, run in the page. Each control (an input that is not hidden, a select, a
// textarea, a button) and each group (a fieldset or a role=radiogroup/group) is scored.
function schema() {
  const text = (el) => (el ? (el.textContent || "").trim() : "");
  const byId = (id) => document.getElementById(id);
  const refs = (el, attr) => (el.getAttribute(attr) || "").split(/\s+/).filter(Boolean);
  const where = (el) => {
    const id = el.id ? `#${el.id}` : "";
    const name = el.getAttribute("name") ? `[name=${el.getAttribute("name")}]` : "";
    return `${el.tagName.toLowerCase()}${id}${name}`;
  };
  const out = [];
  const check = (el, id, score, why) => out.push({ node: where(el), check: id, score, why });
  const ids = {};
  for (const el of document.querySelectorAll("main [id]")) ids[el.id] = (ids[el.id] || 0) + 1;
  const PURPOSE = [
    [/e-?mail/i, "email"], [/passw/i, "password"], [/phone|tel\b/i, "tel"],
    [/\burl\b|website|homepage/i, "url"], [/search/i, "search"],
  ];
  const describe = (el) => {
    // DESCRIPTION_ASSOCIATION, on a control that references descriptions at all.
    const r = refs(el, "aria-describedby");
    if (r.length === 0) return;
    const missing = r.filter((id) => !byId(id));
    const said = r.map((id) => text(byId(id))).filter(Boolean);
    if (missing.length) check(el, "DESCRIPTION_ASSOCIATION", 1, `references missing ids ${missing.join(" ")}`);
    else if (said.length === 0) check(el, "DESCRIPTION_ASSOCIATION", 1, "every referenced description is empty");
    else check(el, "DESCRIPTION_ASSOCIATION", 2, "");
  };
  const errors = (el) => {
    // ERROR_ASSOCIATED and ERROR_INVALID_STATE, only where an error text is shown.
    const r = [...refs(el, "aria-describedby"), ...refs(el, "aria-errormessage")];
    const shown = r.map(byId).filter((e) => e && e.classList.contains("ui-note") && text(e));
    if (shown.length === 0) return;
    check(el, "ERROR_ASSOCIATED", 2, "");
    const inv = el.getAttribute("aria-invalid") === "true";
    check(el, "ERROR_INVALID_STATE", inv ? 2 : 0, inv ? "" : "error text shown, aria-invalid is not true");
  };
  const all = document.querySelectorAll(
    "main input:not([type=hidden]), main select, main textarea, main button",
  );
  for (const el of all) {
    const tag = el.tagName.toLowerCase();
    const type = (el.getAttribute("type") || "").toLowerCase();
    if (tag === "button" || type === "submit" || type === "reset") {
      const named = text(el) || el.getAttribute("aria-label") || el.value;
      const typed = el.hasAttribute("type");
      check(el, "BUTTON_TYPE_AND_NAME", named && typed ? 2 : named || typed ? 1 : 0,
        named && typed ? "" : !named ? "no name" : "no explicit type");
      continue;
    }
    if (type === "radio") continue; // scored with its group
    // LABEL_ASSOCIATION / LABEL_VISIBLE_OR_EQUIV.
    const labels = el.labels ? [...el.labels] : [];
    const lby = refs(el, "aria-labelledby").map(byId);
    const named = labels.some((l) => text(l)) || lby.some((l) => text(l));
    check(el, "LABEL_ASSOCIATION", named ? 2 : labels.length || lby.length ? 1 : 0,
      named ? "" : "no label with text");
    if (named) check(el, "LABEL_VISIBLE_OR_EQUIV", 2, "");
    else check(el, "LABEL_VISIBLE_OR_EQUIV", el.getAttribute("aria-label") ? 1 : 0, "no visible label");
    // INPUT_TYPE_MATCHES_PURPOSE, where the name says the purpose.
    const purpose = `${el.getAttribute("name") || ""} ${labels.map(text).join(" ")}`;
    for (const [re, want] of PURPOSE) {
      if (re.test(purpose)) {
        check(el, "INPUT_TYPE_MATCHES_PURPOSE", type === want ? 2 : type === "text" || type === "" ? 1 : 0,
          type === want ? "" : `asks for ${want}, is ${tag}${type ? `[type=${type}]` : ""}`);
        break;
      }
    }
    // An `input` whose type the browser does not know falls back to text.
    const unknown = tag === "input" && type && el.type !== type;
    check(el, "NAME_ROLE_VALUE_NATIVE", unknown ? 0 : el.hasAttribute("role") ? 1 : 2, unknown ? `type="${type}" is not an input type; the browser draws text` : "role override on a native control");
    describe(el);
    errors(el);
  }
  for (const g of document.querySelectorAll("main fieldset, main [role=radiogroup], main [role=group]")) {
    const legend = g.tagName === "FIELDSET" ? g.querySelector(":scope > legend") : null;
    const lby = refs(g, "aria-labelledby").map(byId);
    const named = text(legend) || lby.some((l) => text(l)) || g.getAttribute("aria-label");
    check(g, "GROUP_FIELDSET_LEGEND", g.tagName === "FIELDSET" && text(legend) ? 2 : named ? 1 : 0,
      g.tagName === "FIELDSET" && text(legend) ? "" : "no fieldset with a legend");
    const opts = [...g.querySelectorAll("input[type=radio], input[type=checkbox]")];
    if (opts.length) {
      const lab = opts.filter((o) => o.labels && [...o.labels].some((l) => text(l))).length;
      check(g, "EACH_OPTION_LABELED", lab === opts.length ? 2 : lab ? 1 : 0, lab === opts.length ? "" : `${opts.length - lab} unlabeled`);
      const radios = opts.filter((o) => o.type === "radio");
      if (radios.length) {
        const names = new Set(radios.map((r) => r.name));
        check(g, "RADIO_SAME_NAME", radios.length >= 2 && names.size === 1 && !names.has("") ? 2 : names.size > 1 ? 1 : 0, "");
      }
    }
    describe(g);
    errors(g);
  }
  // ID_UNIQUENESS and REF_TARGET_EXISTS, once per page.
  const dup = Object.entries(ids).filter(([, n]) => n > 1).map(([id]) => id);
  const main = document.querySelector("main");
  out.push({ node: "main", check: "ID_UNIQUENESS", score: dup.length ? 0 : 2, why: dup.length ? `duplicated: ${dup.join(" ")}` : "" });
  const dangling = [];
  for (const el of main.querySelectorAll("[aria-describedby], [aria-labelledby], [aria-errormessage], label[for]")) {
    for (const a of ["aria-describedby", "aria-labelledby", "aria-errormessage", "for"]) {
      for (const id of refs(el, a)) if (!byId(id)) dangling.push(`${where(el)} ${a}=${id}`);
    }
  }
  out.push({ node: "main", check: "REF_TARGET_EXISTS", score: dangling.length ? 0 : 2, why: dangling.join("; ") });
  return out;
}

const site = await serve(dir);
const browser = await chromium.launch();
const totals = { pass: 0, violation: 0, incomplete: 0, raw: 0, max: 0 };
const rows = [];
let version = "";
let dropped = [];
for (const path of list) {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto(site.base + path, { waitUntil: "load" });
  // A rule this axe lacks is dropped and named, as the study's runner does.
  const result = await new AxeBuilder({ page })
    .include("main")
    .options({ resultTypes: ["violations", "incomplete", "passes", "inapplicable"] })
    .withRules(RULES)
    .analyze()
    .catch(async (e) => {
      // An unknown rule id throws; drop the ones this axe lacks and run again.
      const have = await page.evaluate(() => window.axe.getRules().map((r) => r.ruleId));
      dropped = RULES.filter((r) => !have.includes(r));
      if (dropped.length === 0) throw e;
      return new AxeBuilder({ page })
        .include("main")
        .options({ resultTypes: ["violations", "incomplete", "passes", "inapplicable"] })
        .withRules(RULES.filter((r) => have.includes(r)))
        .analyze();
    });
  version = result.testEngine.version;
  // One outcome per node: violation > incomplete > pass.
  const RANK = { pass: 1, incomplete: 2, violation: 3 };
  const nodes = new Map();
  const seen = (kind, rules) => {
    for (const r of rules) {
      for (const n of r.nodes) {
        const key = n.target.join(" ");
        if (key === "#main") continue; // the wrapper, as the study drops its #root
        const prev = nodes.get(key);
        const entry = prev || { outcome: kind, rules: [] };
        if (RANK[kind] > RANK[entry.outcome]) entry.outcome = kind;
        if (kind !== "pass") entry.rules.push(`${kind} ${r.id}: ${r.help}`);
        nodes.set(key, entry);
      }
    }
  };
  seen("pass", result.passes);
  seen("incomplete", result.incomplete);
  seen("violation", result.violations);
  const count = { pass: 0, violation: 0, incomplete: 0 };
  for (const [key, n] of nodes) {
    count[n.outcome] += 1;
    if (n.outcome !== "pass") {
      for (const r of n.rules) console.log(`${n.outcome.toUpperCase()} ${path} ${key}: ${r}`);
    }
  }
  const checks = await page.evaluate(schema);
  if (!checks.some((c) => c.node !== "main")) { console.log(`SKIP ${path}: no form control; not scored`); await context.close(); continue; }
  let raw = 0;
  for (const c of checks) {
    raw += c.score;
    if (c.score < 2) console.log(`SCHEMA ${path} ${c.node} ${c.check}=${c.score}: ${c.why}`);
  }
  const max = 2 * checks.length;
  const denom = count.pass + count.violation + count.incomplete;
  rows.push({ path, ...count, rate: denom ? count.pass / denom : 1, raw, max, schema: max ? raw / max : 1 });
  for (const k of ["pass", "violation", "incomplete"]) totals[k] += count[k];
  totals.raw += raw;
  totals.max += max;
  await context.close();
}
await browser.close();
await site.close();

const pct = (x) => `${(100 * x).toFixed(1)}%`;
console.log("");
console.log(`axe-core ${version}; ${RULES.length - dropped.length} of ${RULES.length} PACE rules run`);
if (dropped.length) console.log(`dropped (not in this axe): ${dropped.join(", ")}`);
console.log("| page | nodes pass | violation | incomplete | axe pass rate | schema raw/max | schema score |");
console.log("|---|---|---|---|---|---|---|");
for (const r of rows) {
  console.log(`| ${r.path} | ${r.pass} | ${r.violation} | ${r.incomplete} | ${pct(r.rate)} | ${r.raw}/${r.max} | ${pct(r.schema)} |`);
}
const denom = totals.pass + totals.violation + totals.incomplete;
console.log(`| all | ${totals.pass} | ${totals.violation} | ${totals.incomplete} | ${pct(denom ? totals.pass / denom : 1)} | ${totals.raw}/${totals.max} | ${pct(totals.max ? totals.raw / totals.max : 1)} |`);
process.exit(denom === 0 || totals.max === 0 ? 1 : 0);
