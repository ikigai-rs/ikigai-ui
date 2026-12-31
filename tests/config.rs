//! ui-configs (ledger #5204): the two written forms, every refusal with its sentence, the
//! config's place in the setting stack, host policy, the listing, replacement, switching
//! between two people who never share a cache entry, and a directory edit that refreshes.
mod common;

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    ArgRef, Capability, EndpointSpace, Error, Iri, Kernel, Request, Scope, UriTemplate, Verb,
};
use ikigai_ui::config::{self, Configs, Policy, Switch};
use ikigai_ui::model::{self, Node};
use ikigai_ui::preference::{self, Preferences};
use ikigai_ui::setting::{self, Source, Stack};
use ikigai_ui::Artifact;

const ALICE: &str = "urn:person:alice";
const BOB: &str = "urn:person:bob";
const DIR: &str = "urn:iki:ui:dir:";

const PLAIN: &str = "config name=plain label=\"Plain\" summary=\"The host's own screens.\"\n";
const CALM: &str = "\
# A config with an entry screen, a replacement, an element of its own and setting defaults.
config name=calm label=\"Calm\" summary=\"Less at once.\"
  setting name=motion value=\"reduce\"
  setting name=density value=\"compact\"
  replace screen=about
  element name=note
    text content=\"A calm note\"
  screen name=home
    group label=\"Calm home\"
      urn:iki:ui:config:name:calm:element:name:note
      heading content=\"Calm\" level=2
  screen name=about
    group label=\"Calm about\"
      text content=\"About, calmly\"
";
const CALM_SEXPR: &str = r#"
; The same config as CALM.
(config :name "calm" :label "Calm" :summary "Less at once."
  (setting :name "motion" :value "reduce")
  (setting :name "density" :value "compact")
  (replace :screen "about")
  (element :name "note" (text :content "A calm note"))
  (screen :name "home"
    (group :label "Calm home"
      (urn:iki:ui:config:name:calm:element:name:note)
      (heading :content "Calm" :level 2)))
  (screen :name "about"
    (group :label "Calm about" (text :content "About, calmly"))))
"#;
const BOLD: &str = "\
config name=bold label=\"Bold\" summary=\"More at once.\"
  setting name=density value=\"spacious\"
  screen name=home
    group label=\"Bold home\"
      text content=\"Bold\"
";

fn artifact(name: &'static str, bytes: &'static str) -> Artifact {
    let iri: &'static str = Box::leak(format!("{}{name}:source", config::PREFIX).into_boxed_str());
    let file: &'static str = Box::leak(format!("config/{name}.outline").into_boxed_str());
    Artifact {
        iri,
        id: "test-config",
        file,
        media_type: config::OUTLINE,
        bytes: bytes.as_bytes(),
    }
}

fn shipped() -> Vec<Artifact> {
    vec![
        artifact("plain", PLAIN),
        artifact("calm", CALM),
        artifact("bold", BOLD),
    ]
}

fn policy(default: &str, switch: Switch) -> Policy {
    Policy::new(default, switch).unwrap()
}

fn configs(p: Policy) -> Configs {
    Configs::new(&shipped(), &["about"], "home", "plain-home", p).unwrap()
}

fn json_screen(label: &str) -> String {
    serde_json::json!({"kind": "group", "properties": {"label": label},
        "children": [{"kind": "text", "properties": {"content": label}}]})
    .to_string()
}

/// A host: the configs, the preferences offering them, the host's own `about` and entry
/// screens, and (optionally) a real directory at `urn:iki:ui:dir:`.
fn host(configs: &Configs, prefs: &Preferences, dir: Option<&std::path::Path>) -> Kernel {
    let own = EndpointSpace::new()
        .bind(
            UriTemplate::parse(format!("{}{{p}}", preference::PREFIX)).unwrap(),
            prefs.endpoint(),
        )
        .bind(
            ikigai_core::Exact::new("urn:iki:ui:screen:name:plain-home"),
            fixed(json_screen("Host home")),
        )
        .bind(
            ikigai_core::Exact::new("urn:iki:ui:screen:name:about:source"),
            ikigai_core::FnEndpoint::new("about-source", |_: &ikigai_core::Invocation<'_>| {
                Ok(ikigai_core::Representation::new(
                    ikigai_core::ReprType::new("text/plain"),
                    b"group label=\"Host about\"\n  text content=\"About the host\"\n".to_vec(),
                )
                .cacheable())
            }),
        );
    common::host_with(
        dir,
        vec![
            Arc::new(configs.space(DIR).unwrap()),
            Arc::new(own),
            Arc::new(ikigai_ui::screen::screens()),
        ],
    )
}

fn fixed(body: String) -> ikigai_core::FnEndpoint {
    ikigai_core::FnEndpoint::new("fixed-screen", move |_: &ikigai_core::Invocation<'_>| {
        Ok(ikigai_core::Representation::new(
            ikigai_core::ReprType::new(model::MEDIA_TYPE),
            body.clone().into_bytes(),
        )
        .cacheable())
    })
}

fn person(p: &str) -> Capability {
    Capability::scoped(["urn:cap:demo:ui"])
        .with_principal(p)
        .unwrap()
}

fn read_in(kernel: &Kernel, iri: &str, cap: &Capability, scope: Scope) -> Result<Vec<u8>, Error> {
    let r = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    block_on(kernel.issue_in(r, cap, scope)).map(|r| r.bytes)
}

fn node_in(kernel: &Kernel, iri: &str, cap: &Capability, scope: Scope) -> Node {
    model::parse(&read_in(kernel, iri, cap, scope).unwrap()).unwrap()
}

fn label(node: &Node) -> String {
    match node.properties.get("label") {
        Some(model::Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

fn sink(kernel: &Kernel, who: &str, body: &str) -> Result<(), Error> {
    let r = Request::new(
        Verb::Sink,
        Iri::parse(preference::name(who).unwrap()).unwrap(),
    )
    .with_arg("content", ArgRef::Inline(body.as_bytes().to_vec()));
    block_on(kernel.issue(r, &person(who))).map(|_| ())
}

fn refusal(name: &str, text: &str) -> String {
    match config::parse(name, text.as_bytes(), config::OUTLINE) {
        Err(Error::InvalidArgument { detail, .. }) => detail,
        other => panic!("not refused: {other:?}"),
    }
}

fn refusal_sexpr(name: &str, text: &str) -> String {
    match config::parse(name, text.as_bytes(), config::SEXPR) {
        Err(Error::InvalidArgument { detail, .. }) => detail,
        other => panic!("not refused: {other:?}"),
    }
}

// --- the written forms --------------------------------------------------------------------

#[test]
fn both_written_forms_read_to_one_config() {
    let outline = config::parse("calm", CALM.as_bytes(), config::OUTLINE).unwrap();
    let sexpr = config::parse("calm", CALM_SEXPR.as_bytes(), config::SEXPR).unwrap();
    assert_eq!(outline.positionless(), sexpr.positionless());
    assert_eq!(outline.defaults.len(), 2);
    assert!(outline.replaces("about"));
    assert_eq!(outline.screens.len(), 2);
    assert_eq!(outline.elements[0].name, "note");
    // Positions are the source's own: the outline counts lines.
    assert_eq!(outline.screens[0].at, 8);
    assert_eq!(outline.screens[0].body.root.number, 9);
}

// --- the refusals ---------------------------------------------------------------------------

#[test]
fn a_config_naming_a_kind_that_does_not_exist_is_refused_at_its_line() {
    let detail = refusal(
        "x",
        "config name=x label=\"X\"\n  screen name=home\n    widget label=\"W\"\n",
    );
    assert!(detail.contains("line 3"), "{detail}");
    assert!(detail.contains("`widget` is not a kind"), "{detail}");
    let detail = refusal(
        "x",
        "config name=x label=\"X\"\n  screen name=home\n    group label=\"G\"\n      urn:iki:ui:kind:widget\n",
    );
    assert_eq!(
        detail,
        "urn:iki:ui:config:name:x line 4: `urn:iki:ui:kind:widget` names a kind that does not exist"
    );
    let detail = refusal("x", "config name=x label=\"X\"\n  kind name=widget\n");
    assert_eq!(
        detail,
        "urn:iki:ui:config:name:x line 2: a config adds no kind"
    );
}

#[test]
fn a_config_carrying_style_or_script_is_refused_at_its_line() {
    let want = "a config carries no style or script";
    for (text, line) in [
        ("config name=x label=\"X\"\n  style name=dark\n", 2),
        ("config name=x label=\"X\"\n  script name=go\n", 2),
        (
            "config name=x label=\"X\"\n  screen name=home\n    group label=\"G\" style=\"color: red\"\n",
            3,
        ),
        (
            "config name=x label=\"X\"\n  screen name=home\n    group label=\"G\"\n      link label=\"Go\" href=\"javascript:alert(1)\"\n",
            4,
        ),
        (
            "config name=x label=\"X\"\n  screen name=home\n    group label=\"G\"\n      script src=\"/x.js\"\n",
            4,
        ),
        ("config name=x label=\"<script>\"\n", 1),
    ] {
        let detail = refusal("x", text);
        assert_eq!(
            detail,
            format!("urn:iki:ui:config:name:x line {line}: {want}"),
            "{text}"
        );
    }
    let detail = refusal_sexpr(
        "x",
        "(config :name \"x\" :label \"X\" (style :name \"dark\"))",
    );
    assert_eq!(detail, format!("urn:iki:ui:config:name:x form 2: {want}"));
}

#[test]
fn a_config_label_or_summary_holding_a_control_character_is_refused_at_its_line_in_both_forms() {
    let want = "a config's `label` and `summary` hold no control character";
    for (label, summary) in [("Com\u{1b}[2Jpact", "Less."), ("Compact", "Le\u{7}ss.")] {
        let outline =
            format!("# a config\nconfig name=x label=\"{label}\" summary=\"{summary}\"\n");
        assert_eq!(
            refusal("x", &outline),
            format!("urn:iki:ui:config:name:x line 2: {want}"),
            "{outline:?}"
        );
        let sexpr = format!("(config :name \"x\" :label \"{label}\" :summary \"{summary}\")");
        assert_eq!(
            refusal_sexpr("x", &sexpr),
            format!("urn:iki:ui:config:name:x form 1: {want}"),
            "{sexpr:?}"
        );
    }
}

#[test]
fn a_config_declaring_authority_is_refused_at_its_line() {
    let want =
        "a config declares no authority: what it shows composes under the viewer's capability";
    for (text, line) in [
        ("config name=x label=\"X\" requires=\"urn:cap:admin\"\n", 1),
        ("config name=x label=\"X\"\n  grant name=admin\n", 2),
        (
            "config name=x label=\"X\"\n  screen name=home\n    group label=\"G\"\n      urn:cap:admin\n",
            4,
        ),
    ] {
        assert_eq!(
            refusal("x", text),
            format!("urn:iki:ui:config:name:x line {line}: {want}"),
            "{text}"
        );
    }
}

#[test]
fn a_config_uses_only_its_own_names_and_settings_it_may_default() {
    let detail = refusal(
        "x",
        "config name=x label=\"X\"\n  screen name=home\n    group label=\"G\"\n      urn:iki:ui:config:name:calm:element:name:note\n",
    );
    assert_eq!(
        detail,
        "urn:iki:ui:config:name:x line 4: a config uses only its own names, never another config's"
    );
    let detail = refusal(
        "x",
        "config name=x label=\"X\"\n  screen name=home\n    group label=\"G\"\n      urn:iki:ui:config:name:x:element:name:missing\n",
    );
    assert!(detail.contains("line 4: `urn:iki:ui:config:name:x:element:name:missing` is not an element or screen this config declares"), "{detail}");
    assert_eq!(
        refusal("x", "config name=x label=\"X\"\n  setting name=viewer value=\"root\"\n"),
        "urn:iki:ui:config:name:x line 2: `viewer` is not a setting a config may give a default for"
    );
    assert_eq!(
        refusal("x", "config name=x label=\"X\"\n  setting name=config value=\"x\"\n"),
        "urn:iki:ui:config:name:x line 2: `config` is not a setting a config may give a default for"
    );
    assert_eq!(
        refusal(
            "x",
            "config name=x label=\"X\"\n  setting name=motion value=\"sideways\"\n"
        ),
        "urn:iki:ui:config:name:x line 2: not a value of `motion`"
    );
    assert_eq!(
        refusal("y", "config name=x label=\"X\"\n"),
        "urn:iki:ui:config:name:y line 1: the config's `name` is not the name it is served under"
    );
}

#[test]
fn a_replacement_of_a_screen_the_host_did_not_mark_replaceable_is_refused() {
    let err = Configs::new(
        &shipped(),
        &[],
        "home",
        "plain-home",
        policy("plain", Switch::Off),
    )
    .unwrap_err();
    assert_eq!(
        err.0,
        "urn:iki:ui:config:name:calm line 5: the host does not mark the screen `about` replaceable"
    );
}

// --- the stack ----------------------------------------------------------------------------

/// Setting `name` as `who` reads it through their own `Preferences::scope` over `base`.
fn setting_of(kernel: &Kernel, prefs: &Preferences, who: &str, base: &Stack, name: &str) -> String {
    let id = format!("urn:iki:space:person:{}", who.rsplit(':').next().unwrap());
    let scope = prefs.scope(who, base, &id).unwrap();
    String::from_utf8(
        read_in(
            kernel,
            &format!("{}{name}", setting::PREFIX),
            &person(who),
            scope,
        )
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn a_config_default_beats_the_host_and_loses_to_the_person() {
    let configs = configs(policy("calm", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, None);
    let base = Stack::new()
        .set(Source::Host, "density", "cozy")
        .unwrap()
        .set(Source::Host, "spacing", "wide")
        .unwrap();
    // Nothing stated: the config's default beats the host's configuration, and the host's
    // configuration answers what the config does not default.
    assert_eq!(
        setting_of(&kernel, &prefs, ALICE, &base, "density"),
        "compact"
    );
    assert_eq!(setting_of(&kernel, &prefs, ALICE, &base, "spacing"), "wide");
    // A stated preference beats the config's default (and the host's).
    sink(&kernel, ALICE, "motion full").unwrap();
    assert_eq!(setting_of(&kernel, &prefs, ALICE, &base, "motion"), "full");
    assert_eq!(setting_of(&kernel, &prefs, BOB, &base, "motion"), "reduce");
}

/// The one exception (decided 2026-12-23): a config's default for an accessibility setting
/// applies only where the person stated nothing.
#[test]
fn a_config_default_for_an_accessibility_setting_applies_only_where_the_person_stated_none() {
    let configs = configs(policy("calm", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, None);
    let base = Stack::new();
    assert_eq!(
        setting_of(&kernel, &prefs, ALICE, &base, "motion"),
        "reduce"
    );
    sink(&kernel, ALICE, "motion full").unwrap();
    assert_eq!(setting_of(&kernel, &prefs, ALICE, &base, "motion"), "full");
    // `auto` stated is stated too.
    sink(&kernel, ALICE, "motion auto").unwrap();
    assert_eq!(setting_of(&kernel, &prefs, ALICE, &base, "motion"), "auto");
    // Bob stated nothing: the config's default.
    assert_eq!(setting_of(&kernel, &prefs, BOB, &base, "motion"), "reduce");
}

// --- policy -------------------------------------------------------------------------------

#[test]
fn policy_reads_from_the_host_configuration() {
    let p = Policy::from_toml(
        "[server]\nport = 8080\n[ui.config]\ndefault = \"calm\" # the calm one\nswitch = \"shipped\"\n",
    )
    .unwrap();
    assert_eq!(p, policy("calm", Switch::Shipped));
    assert_eq!(
        Policy::from_toml("ui.config.switch = \"off\"\n").unwrap(),
        Policy::default()
    );
    // Every TOML spelling of the same keys: an inline table, a spaced table header, quoted
    // keys, a literal string, and a `#` inside a quoted value (not a comment).
    for text in [
        "ui.config = { switch = \"shipped\", default = \"calm\" }\n",
        "[ ui.config ]\nswitch = \"shipped\"\ndefault = \"calm\"\n",
        "[\"ui\".\"config\"]\n\"switch\" = \"shipped\"\ndefault = \"calm\"\n",
        "\"ui\".config.switch = 'shipped'\nui.\"config\".default = 'calm'\n",
        "[ui]\nconfig.switch = \"shipped\"\nconfig.default = \"calm\"\n",
        "[ui.config]\nswitch = 'shipped'\ndefault = \"calm\"\n[host]\nnote = \"a # is text here\"\n",
    ] {
        assert_eq!(
            Policy::from_toml(text).unwrap(),
            policy("calm", Switch::Shipped),
            "{text}"
        );
    }
    // A `#` inside a quoted ui.config value is part of the value, so the value is refused as
    // the value it is, not cut short to a valid one.
    assert_eq!(
        Policy::from_toml("[ui.config]\nswitch = \"shipped # really\"\n")
            .unwrap_err()
            .0,
        "ui.config.switch is `off` or `shipped`, not `shipped # really`"
    );
    // Other tables and keys are the host's.
    assert_eq!(
        Policy::from_toml("[ui]\ntheme = \"dark\"\n[ui.other]\nswitch = 3\n").unwrap(),
        Policy::default()
    );
    // Refused in words: a bad value, an unknown ui.config key, a value that is not a string,
    // a ui.config that is not a table, and a file that is not TOML.
    assert!(Policy::from_toml("[ui.config]\nswitch = \"any\"\n")
        .unwrap_err()
        .0
        .contains("`off` or `shipped`"));
    assert_eq!(
        Policy::from_toml("[ui.config]\nsource = \"dir\"\n")
            .unwrap_err()
            .0,
        "`ui.config.source` is not a ui-config key (ui.config.default, ui.config.switch)"
    );
    assert_eq!(
        Policy::from_toml("[ui.config]\nswitch = true\n")
            .unwrap_err()
            .0,
        "ui.config.switch: a value is a string"
    );
    assert_eq!(
        Policy::from_toml("ui.config = \"shipped\"\n")
            .unwrap_err()
            .0,
        "ui.config is a table of `default` and `switch`"
    );
    assert!(Policy::from_toml("[ui.config\nswitch = \"off\"\n")
        .unwrap_err()
        .0
        .starts_with("the host's configuration is not TOML: "));
}

#[test]
fn an_operator_default_that_does_not_load_stops_the_host_in_words() {
    let err = Configs::new(
        &shipped(),
        &["about"],
        "home",
        "plain-home",
        Policy::default(),
    )
    .unwrap_err();
    assert_eq!(
        err.0,
        "the default ui-config `default` does not load: this host ships no config by that name \
         (it ships: bold, calm, plain)"
    );
    // A shipped default whose directory file is broken: the check at start says why.
    let dir = common::scratch("config-broken-default");
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(
        dir.join("config/calm.outline"),
        "config name=calm label=\"Calm\"\n  style name=x\n",
    )
    .unwrap();
    let configs = configs(policy("calm", Switch::Off));
    let kernel = host(&configs, &Preferences::new(), Some(&dir));
    let err = block_on(configs.check(&kernel)).unwrap_err();
    assert_eq!(
        err.0,
        "the default ui-config `calm` does not load: urn:iki:ui:config:name:calm line 2: a config carries no style or script"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn switch_off_offers_only_the_default_and_ignores_a_stored_choice() {
    let configs = configs(policy("plain", Switch::Off));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, None);
    let listing: serde_json::Value = serde_json::from_slice(
        &read_in(
            &kernel,
            config::LISTING,
            &Capability::root(),
            Scope::empty(),
        )
        .unwrap(),
    )
    .unwrap();
    let names: Vec<&str> = listing
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["plain"]);
    // A request naming another config is refused.
    assert!(matches!(
        read_in(
            &kernel,
            "urn:iki:ui:config:name:calm",
            &Capability::root(),
            Scope::empty()
        ),
        Err(Error::NotFound(_))
    ));
    // The preferences screen does not offer it, and a body naming it is refused unquoted.
    assert!(prefs.config_choices().is_empty());
    let refused = sink(&kernel, ALICE, "config calm").unwrap_err();
    assert!(!refused.to_string().contains("calm"), "{refused}");
    // The stack pins it: a stored or requested choice is ignored.
    let stack = prefs
        .stack(ALICE, Stack::new())
        .set(Source::Preference, "config", "calm")
        .unwrap()
        .set(Source::Request, "config", "calm")
        .unwrap();
    let r = stack.resolve("config").unwrap();
    assert_eq!((r.value.as_str(), r.pinned), ("plain", true));
}

#[test]
fn the_listing_offers_every_shipped_config_when_switching() {
    let configs = configs(policy("plain", Switch::Shipped));
    let kernel = host(&configs, &Preferences::new(), None);
    let listing: serde_json::Value = serde_json::from_slice(
        &read_in(
            &kernel,
            config::LISTING,
            &Capability::root(),
            Scope::empty(),
        )
        .unwrap(),
    )
    .unwrap();
    let names: Vec<&str> = listing
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["plain", "calm", "bold"]);
    assert_eq!(listing[1]["label"], "Calm");
    let one: serde_json::Value = serde_json::from_slice(
        &read_in(
            &kernel,
            "urn:iki:ui:config:name:calm",
            &Capability::root(),
            Scope::empty(),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(one["defaults"]["motion"], "reduce");
    assert_eq!(one["replaces"][0], "about");
    // Its own element and screen compile like any screen.
    let note = node_in(
        &kernel,
        "urn:iki:ui:config:name:calm:element:name:note",
        &Capability::root(),
        Scope::empty(),
    );
    assert_eq!(note.kind, "text");
    let home = node_in(
        &kernel,
        "urn:iki:ui:config:name:calm:screen:name:home",
        &Capability::root(),
        Scope::empty(),
    );
    assert_eq!(home.children[0].kind, "text");
}

// --- replacement --------------------------------------------------------------------------

#[test]
fn a_replaceable_host_screen_is_replaced_by_the_active_config() {
    let configs = configs(policy("plain", Switch::Shipped));
    let kernel = host(&configs, &Preferences::new(), None);
    // The config as a request's explicit value, in an unnamed space.
    let in_config = |c: &str| configs.request_scope(c).unwrap();
    let about = |c: &str| {
        label(&node_in(
            &kernel,
            "urn:iki:ui:screen:name:about",
            &Capability::root(),
            in_config(c),
        ))
    };
    assert_eq!(about("plain"), "Host about");
    assert_eq!(about("calm"), "Calm about");
    // `bold` replaces nothing: the host's own.
    assert_eq!(about("bold"), "Host about");
    let home = |c: &str| {
        label(&node_in(
            &kernel,
            "urn:iki:ui:screen:name:home",
            &Capability::root(),
            in_config(c),
        ))
    };
    assert_eq!(home("plain"), "Host home");
    assert_eq!(home("calm"), "Calm home");
    assert_eq!(home("bold"), "Bold home");
}

// --- switching, two people ----------------------------------------------------------------

/// Switching changes one setting and recomputes the page; two people with different choices
/// never share a cache entry: each reads through their own `Preferences::scope`.
#[test]
fn switching_refreshes_and_two_people_never_share_a_cache_entry() {
    let configs = configs(policy("plain", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, None);
    let base = configs.host(Stack::new());
    let scope = |p: &str| {
        prefs
            .scope(
                p,
                &base,
                &format!(
                    "urn:iki:space:person:{}",
                    if p == ALICE { "alice" } else { "bob" }
                ),
            )
            .unwrap()
    };
    let home = |p: &str| {
        label(&node_in(
            &kernel,
            "urn:iki:ui:screen:name:home",
            &person(p),
            scope(p),
        ))
    };
    assert_eq!(home(ALICE), "Host home");
    assert_eq!(home(BOB), "Host home");

    sink(&kernel, ALICE, "config calm").unwrap();
    sink(&kernel, BOB, "config bold\nmotion reduce").unwrap();
    assert_eq!(
        home(ALICE),
        "Calm home",
        "Alice's write recomputed her page"
    );
    assert_eq!(home(BOB), "Bold home");
    // The setting is the one thing that changed.
    let setting = |p: &str| {
        String::from_utf8(
            read_in(
                &kernel,
                "urn:iki:ui:setting:name:config",
                &person(p),
                scope(p),
            )
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(
        (setting(ALICE).as_str(), setting(BOB).as_str()),
        ("calm", "bold")
    );

    sink(&kernel, ALICE, "config bold").unwrap();
    assert_eq!(home(ALICE), "Bold home");
    sink(&kernel, BOB, "config plain").unwrap();
    assert_eq!(home(BOB), "Host home");
    assert_eq!(home(ALICE), "Bold home", "Bob's write is not Alice's");
    // A choice that is not a config here is refused, unquoted.
    let refused = sink(&kernel, ALICE, "config nope").unwrap_err();
    assert!(!refused.to_string().contains("nope"), "{refused}");
}

// --- the directory --------------------------------------------------------------------------

#[test]
fn an_edit_to_a_config_file_refreshes_an_open_page_and_a_broken_choice_falls_back() {
    let dir = common::scratch("config-edit");
    let configs = configs(policy("plain", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, Some(&dir));
    let base = configs.host(Stack::new());
    let scope = || {
        prefs
            .scope(ALICE, &base, "urn:iki:space:person:alice")
            .unwrap()
    };
    sink(&kernel, ALICE, "config calm").unwrap();
    // Read as root, which acts as Alice too: the directory is read under the caller's
    // capability, and a person's capability here holds no file read.
    let home = || {
        node_in(
            &kernel,
            "urn:iki:ui:screen:name:home",
            &Capability::root(),
            scope(),
        )
    };
    assert_eq!(label(&home()), "Calm home");

    // A directory file wins over the compiled-in config, and writing it refreshes the page.
    let edited = CALM.replace("Calm home", "Calmer home");
    let file = |bytes: &[u8]| {
        Request::new(
            Verb::Sink,
            Iri::parse(format!("{DIR}config/calm.outline")).unwrap(),
        )
        .with_arg("content", ArgRef::Inline(bytes.to_vec()))
    };
    block_on(kernel.issue(file(edited.as_bytes()), &Capability::root())).unwrap();
    assert_eq!(label(&home()), "Calmer home");

    // A stored choice that no longer loads falls back to the default and says so.
    block_on(kernel.issue(
        file(b"config name=calm label=\"Calm\"\n  script name=x\n"),
        &Capability::root(),
    ))
    .unwrap();
    let page = home();
    assert_eq!(page.children[0].kind, "status");
    assert_eq!(
        page.children[0].properties["content"],
        model::Value::Text(config::FELL_BACK.into())
    );
    assert_eq!(label(&page.children[1]), "Host home");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_stored_choice_no_longer_shipped_falls_back_with_the_note() {
    // One store: Alice chose `calm` while the host shipped it.
    let store = Preferences::new();
    let all = configs(policy("plain", Switch::Shipped));
    let before = store.clone().offering(all.clone());
    sink(&host(&all, &before, None), ALICE, "config calm").unwrap();
    // The host now ships fewer configs; her stored pair still names the one it dropped.
    let fewer = Configs::new(
        &[artifact("plain", PLAIN), artifact("bold", BOLD)],
        &["about"],
        "home",
        "plain-home",
        policy("plain", Switch::Shipped),
    )
    .unwrap();
    let prefs = store.offering(fewer.clone());
    assert_eq!(prefs.of(ALICE)["config"], "calm");
    let kernel = host(&fewer, &prefs, None);
    let base = fewer.host(Stack::new());
    // The `config` setting is her choice; the settings it would default are the default's
    // (`calm` would give `motion reduce`), and the page says it fell back.
    assert_eq!(setting_of(&kernel, &prefs, ALICE, &base, "config"), "calm");
    assert_eq!(setting_of(&kernel, &prefs, ALICE, &base, "motion"), "auto");
    let scope = prefs
        .scope(ALICE, &base, "urn:iki:space:person:alice")
        .unwrap();
    let page = node_in(
        &kernel,
        "urn:iki:ui:screen:name:home",
        &person(ALICE),
        scope,
    );
    assert_eq!(page.children[0].kind, "status");
    assert_eq!(
        page.children[0].properties["content"],
        model::Value::Text(config::FELL_BACK.into())
    );
    assert_eq!(label(&page.children[1]), "Host home");
}

#[test]
fn config_is_a_setting_with_the_library_default() {
    assert!(setting::is_setting("config"));
    assert!(!setting::is_accessibility("config"));
    assert_eq!(setting::default_of("config"), Some("default"));
}

// --- a config's own references --------------------------------------------------------------

/// A config `x` whose elements `e0 … e{n-1}` each name the next, in both written forms: a
/// chain of `n` of its own parts. In the outline, `e{i}`'s reference is on line `4 + 3i`; in
/// the s-expression, `e{i}` is form `2 + i`.
fn chain(n: usize) -> (String, String) {
    let mut outline = String::from("config name=x label=\"X\"\n");
    let mut sexpr = String::from("(config :name \"x\" :label \"X\"");
    for i in 0..n {
        let next = if i + 1 < n {
            format!("urn:iki:ui:config:name:x:element:name:e{}", i + 1)
        } else {
            String::new()
        };
        outline.push_str(&format!("  element name=e{i}\n    group label=\"E{i}\"\n"));
        if next.is_empty() {
            outline.push_str("      text content=\"end\"\n");
            sexpr.push_str(&format!(
                " (element :name \"e{i}\" (group :label \"E{i}\" (text :content \"end\")))"
            ));
        } else {
            outline.push_str(&format!("      {next}\n"));
            sexpr.push_str(&format!(
                " (element :name \"e{i}\" (group :label \"E{i}\" ({next})))"
            ));
        }
    }
    sexpr.push(')');
    (outline, sexpr)
}

#[test]
fn a_config_element_naming_itself_is_refused_at_its_line_in_both_forms() {
    let outline = "config name=x label=\"X\"\n  element name=a\n    group label=\"A\"\n      urn:iki:ui:config:name:x:element:name:a\n";
    let sexpr = "(config :name \"x\" :label \"X\" (element :name \"a\" (group :label \"A\" (urn:iki:ui:config:name:x:element:name:a))))";
    let why = "`urn:iki:ui:config:name:x:element:name:a` makes a cycle of this config's own parts: element a → element a";
    assert_eq!(
        refusal("x", outline),
        format!("urn:iki:ui:config:name:x line 4: {why}")
    );
    assert_eq!(
        refusal_sexpr("x", sexpr),
        format!("urn:iki:ui:config:name:x form 2: {why}")
    );
}

#[test]
fn a_cycle_of_a_config_s_own_parts_is_refused_at_its_line_in_both_forms() {
    // screen home → element a → element b → element a
    let outline = "\
config name=x label=\"X\"
  screen name=home
    group label=\"Home\"
      urn:iki:ui:config:name:x:element:name:a
  element name=a
    group label=\"A\"
      urn:iki:ui:config:name:x:element:name:b
  element name=b
    group label=\"B\"
      text content=\"b\"
      urn:iki:ui:config:name:x:element:name:a
";
    let sexpr = "(config :name \"x\" :label \"X\"
  (screen :name \"home\" (group :label \"Home\" (urn:iki:ui:config:name:x:element:name:a)))
  (element :name \"a\" (group :label \"A\" (urn:iki:ui:config:name:x:element:name:b)))
  (element :name \"b\" (group :label \"B\" (text :content \"b\") (urn:iki:ui:config:name:x:element:name:a))))";
    let why = "`urn:iki:ui:config:name:x:element:name:a` makes a cycle of this config's own parts: element a → element b → element a";
    assert_eq!(
        refusal("x", outline),
        format!("urn:iki:ui:config:name:x line 11: {why}")
    );
    assert_eq!(
        refusal_sexpr("x", sexpr),
        format!("urn:iki:ui:config:name:x form 4: {why}")
    );
}

#[test]
fn a_chain_of_a_config_s_own_parts_past_the_bound_is_refused_in_both_forms() {
    // The longest legal chain reads; one more part is refused at the first link.
    let (outline, sexpr) = chain(config::MAX_CHAIN);
    config::parse("x", outline.as_bytes(), config::OUTLINE).unwrap();
    config::parse("x", sexpr.as_bytes(), config::SEXPR).unwrap();
    let (outline, sexpr) = chain(config::MAX_CHAIN + 1);
    let why = format!(
        "`urn:iki:ui:config:name:x:element:name:e1` makes a chain of more than {} of this \
         config's own screens and elements, each naming the next",
        config::MAX_CHAIN
    );
    assert_eq!(
        refusal("x", &outline),
        format!("urn:iki:ui:config:name:x line 4: {why}")
    );
    assert_eq!(
        refusal_sexpr("x", &sexpr),
        format!("urn:iki:ui:config:name:x form 2: {why}")
    );
}

/// A host screen that shows one of the config's own parts under it is that part: a replaced
/// screen naming the host screen it replaces, or the entry screen naming the host's entry, is
/// a cycle, refused when the host loads the config.
#[test]
fn a_replaced_screen_naming_the_host_screen_it_replaces_is_refused() {
    let looped = |text: &'static str| {
        Configs::new(
            &[artifact("plain", PLAIN), artifact("loop", text)],
            &["about"],
            "home",
            "plain-home",
            policy("plain", Switch::Shipped),
        )
        .unwrap_err()
        .0
    };
    assert_eq!(
        looped("config name=loop label=\"Loop\"\n  replace screen=about\n  screen name=about\n    group label=\"About\"\n      urn:iki:ui:screen:name:about\n"),
        "urn:iki:ui:config:name:loop line 5: `urn:iki:ui:screen:name:about` makes a cycle of \
         this config's own parts: screen about → screen about"
    );
    assert_eq!(
        looped("config name=loop label=\"Loop\"\n  screen name=home\n    group label=\"Home\"\n      urn:iki:ui:screen:name:home\n"),
        "urn:iki:ui:config:name:loop line 4: `urn:iki:ui:screen:name:home` makes a cycle of \
         this config's own parts: screen home → screen home"
    );
    // The same screen naming a host screen that does not show it (not replaced) is a host
    // screen like any other.
    Configs::new(
        &[artifact("plain", PLAIN), artifact("loop", "config name=loop label=\"Loop\"\n  screen name=about\n    group label=\"About\"\n      urn:iki:ui:screen:name:about\n")],
        &["about"],
        "home",
        "plain-home",
        policy("plain", Switch::Shipped),
    )
    .unwrap();
}

// --- the listing, a directory file, authority --------------------------------------------

/// Write `bytes` to the directory's `config/{name}.outline` through the kernel.
fn write_file(kernel: &Kernel, name: &str, bytes: &str) {
    let r = Request::new(
        Verb::Sink,
        Iri::parse(format!("{DIR}config/{name}.outline")).unwrap(),
    )
    .with_arg("content", ArgRef::Inline(bytes.as_bytes().to_vec()));
    block_on(kernel.issue(r, &Capability::root())).unwrap();
}

fn listed(kernel: &Kernel) -> Vec<String> {
    let listing: serde_json::Value = serde_json::from_slice(
        &read_in(kernel, config::LISTING, &Capability::root(), Scope::empty()).unwrap(),
    )
    .unwrap();
    listing
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_listing_answers_the_configs_that_load() {
    let dir = common::scratch("config-listing");
    let configs = configs(policy("plain", Switch::Shipped));
    let kernel = host(&configs, &Preferences::new(), Some(&dir));
    assert_eq!(listed(&kernel), ["plain", "calm", "bold"]);
    // One choosable config's file breaks: the listing answers the others.
    write_file(
        &kernel,
        "calm",
        "config name=calm label=\"Calm\"\n  script name=x\n",
    );
    assert_eq!(listed(&kernel), ["plain", "bold"]);
    // Fixed, it is listed again: its read was the listing's dependency.
    write_file(&kernel, "calm", CALM);
    assert_eq!(listed(&kernel), ["plain", "calm", "bold"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_directory_file_replacing_a_screen_the_host_did_not_mark_is_refused_at_its_line() {
    let dir = common::scratch("config-dir-replace");
    let configs = configs(policy("plain", Switch::Shipped));
    let kernel = host(&configs, &Preferences::new(), Some(&dir));
    write_file(
        &kernel,
        "bold",
        "config name=bold label=\"Bold\"\n  replace screen=gallery\n  screen name=gallery\n    text content=\"Mine\"\n",
    );
    let refused = |iri: &str| match read_in(&kernel, iri, &Capability::root(), Scope::empty()) {
        Err(Error::InvalidArgument { detail, .. }) => detail,
        other => panic!("{iri} not refused: {other:?}"),
    };
    let want = "urn:iki:ui:config:name:bold line 2: the host does not mark the screen `gallery` replaceable";
    assert_eq!(refused("urn:iki:ui:config:name:bold"), want);
    assert_eq!(
        refused("urn:iki:ui:config:name:bold:screen:name:gallery"),
        want
    );
    // So does a directory file whose replaced screen names the host screen it replaces.
    write_file(
        &kernel,
        "calm",
        &CALM.replace(
            "text content=\"About, calmly\"",
            "urn:iki:ui:screen:name:about",
        ),
    );
    assert_eq!(
        refused("urn:iki:ui:config:name:calm"),
        "urn:iki:ui:config:name:calm line 14: `urn:iki:ui:screen:name:about` makes a cycle of \
         this config's own parts: screen about → screen about"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a config shows composes under the VIEWER's capability, and what the viewer may not
/// read is never shown: a config screen that names a resource the viewer's capability may not
/// read is REFUSED for that viewer (the kernel's own refusal), never shown without the part.
/// A viewer whose capability may read it sees it.
#[test]
fn a_config_screen_naming_what_the_viewer_may_not_read_is_refused_for_that_viewer() {
    const SECRET: &str = "urn:iki:test:secret";
    const SCOPE: &str = "urn:cap:test:secret";
    let secret = EndpointSpace::new().bind(
        ikigai_core::Exact::new(SECRET),
        fixed(json_screen("The secret")).with_description(
            ikigai_core::Description::new("fixed-screen").action(
                ikigai_core::ActionSpec::new(Verb::Source)
                    .summary("a secret screen")
                    .requires(SCOPE),
            ),
        ),
    );
    let text: &'static str = "config name=peek label=\"Peek\"\n  screen name=home\n    group label=\"Peek home\"\n      urn:iki:test:secret\n";
    let configs = Configs::new(
        &[artifact("plain", PLAIN), artifact("peek", text)],
        &["about"],
        "home",
        "plain-home",
        policy("plain", Switch::Shipped),
    )
    .unwrap();
    let kernel = common::host_with(
        None,
        vec![
            Arc::new(configs.space(DIR).unwrap()),
            Arc::new(secret),
            Arc::new(ikigai_ui::screen::screens()),
        ],
    );
    let home = |cap: &Capability| {
        read_in(
            &kernel,
            "urn:iki:ui:config:name:peek:screen:name:home",
            cap,
            Scope::empty(),
        )
    };
    // The viewer may not read it: the screen is refused, and nothing of it is answered.
    let viewer = Capability::scoped(["urn:cap:demo:ui"]);
    match home(&viewer) {
        Ok(bytes) => panic!(
            "answered to a viewer who may not read its part: {}",
            String::from_utf8_lossy(&bytes)
        ),
        Err(e) => assert!(!e.to_string().contains("The secret"), "{e}"),
    }
    // Through the host's entry screen, the same.
    let entry = read_in(
        &kernel,
        "urn:iki:ui:screen:name:home",
        &viewer,
        configs.request_scope("peek").unwrap(),
    );
    assert!(entry.is_err(), "{entry:?}");
    // A viewer whose capability may read it sees it.
    let node = model::parse(&home(&Capability::scoped([SCOPE])).unwrap()).unwrap();
    assert_eq!(label(&node), "Peek home");
    assert_eq!(label(&node.children[0]), "The secret");
}

// --- a config's setting defaults follow its source -----------------------------------------

/// The person's settings answer from the active config's SOURCE, read through the kernel:
/// an edit to the directory's file reaches a setting already read and cached in the same
/// scope, with no preference write between.
#[test]
fn an_edit_to_the_default_config_s_file_reaches_a_cached_setting() {
    let dir = common::scratch("config-setting-edit");
    let configs = configs(policy("calm", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, Some(&dir));
    let scope = prefs
        .scope(
            ALICE,
            &configs.host(Stack::new()),
            "urn:iki:space:person:alice",
        )
        .unwrap();
    // Root acts as Alice and may read the directory.
    let density = || {
        String::from_utf8(
            read_in(
                &kernel,
                "urn:iki:ui:setting:name:density",
                &Capability::root(),
                scope.clone(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(density(), "compact");
    assert_eq!(density(), "compact", "read again, from the cache");
    write_file(
        &kernel,
        "calm",
        &CALM.replace("value=\"compact\"", "value=\"cozy\""),
    );
    assert_eq!(density(), "cozy");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The same for a config that is not the default, whose only read so far is the setting: its
/// directory file's defaults apply from the first read.
#[test]
fn a_chosen_config_s_file_defaults_apply_from_the_first_setting_read() {
    let dir = common::scratch("config-setting-first");
    let configs = configs(policy("plain", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, Some(&dir));
    // The file exists before anything reads `bold`.
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(
        dir.join("config/bold.outline"),
        BOLD.replace("value=\"spacious\"", "value=\"airy\""),
    )
    .unwrap();
    sink(&kernel, ALICE, "config bold").unwrap();
    let scope = prefs
        .scope(
            ALICE,
            &configs.host(Stack::new()),
            "urn:iki:space:person:alice",
        )
        .unwrap();
    let density = || {
        String::from_utf8(
            read_in(
                &kernel,
                "urn:iki:ui:setting:name:density",
                &Capability::root(),
                scope.clone(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(density(), "airy");
    write_file(
        &kernel,
        "bold",
        &BOLD.replace("value=\"spacious\"", "value=\"roomy\""),
    );
    assert_eq!(density(), "roomy");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A chosen config whose file breaks falls back to the default for its settings and its
/// screens alike, and fixing the file brings both back, with no preference write between.
#[test]
fn a_broken_chosen_file_falls_back_for_settings_and_screens_alike() {
    let dir = common::scratch("config-setting-broken");
    let configs = configs(policy("bold", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, Some(&dir));
    sink(&kernel, ALICE, "config calm").unwrap();
    let scope = prefs
        .scope(
            ALICE,
            &configs.host(Stack::new()),
            "urn:iki:space:person:alice",
        )
        .unwrap();
    let read = |iri: &str| read_in(&kernel, iri, &Capability::root(), scope.clone()).unwrap();
    let density = || String::from_utf8(read("urn:iki:ui:setting:name:density")).unwrap();
    let home = || model::parse(&read("urn:iki:ui:screen:name:home")).unwrap();
    assert_eq!(density(), "compact");
    assert_eq!(label(&home()), "Calm home");
    write_file(
        &kernel,
        "calm",
        "config name=calm label=\"Calm\"\n  script name=x\n",
    );
    // The default's (`bold`) for both.
    assert_eq!(density(), "spacious");
    let page = home();
    assert_eq!(page.children[0].kind, "status");
    assert_eq!(label(&page.children[1]), "Bold home");
    write_file(&kernel, "calm", CALM);
    assert_eq!(density(), "compact");
    assert_eq!(label(&home()), "Calm home");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Decision 27, rule 6 (ledger #5284): a stored name this version does not know is kept by an
/// unrelated save. Alice chose a layout while the host offered configs; the host then offers
/// none (`config` is no name a person sets there), and her theme save keeps the stored `config`.
#[test]
fn a_save_keeps_a_stored_name_this_host_does_not_know() {
    let store = Preferences::new();
    let all = configs(policy("plain", Switch::Shipped));
    let offering = store.clone().offering(all.clone());
    sink(
        &host(&all, &offering, None),
        ALICE,
        "config calm\nmotion reduce",
    )
    .unwrap();
    // The same store on a host offering no configs.
    let off = configs(policy("plain", Switch::Off));
    let kernel = host(&off, &store, None);
    sink(&kernel, ALICE, "theme high-contrast").unwrap();
    let held = store.of(ALICE);
    assert_eq!(held["config"], "calm", "kept: {held:?}");
    assert_eq!(held["motion"], "reduce", "kept: {held:?}");
    assert_eq!(held["theme"], "high-contrast");
    // A body naming it there is still refused whole, and the stored set stays.
    assert!(sink(&kernel, ALICE, "config bold\nmotion auto").is_err());
    assert_eq!(store.of(ALICE), held);
    // An empty value for a known name removes only that name; the unknown one stays.
    sink(&kernel, ALICE, "motion").unwrap();
    assert_eq!(
        store.of(ALICE).into_iter().collect::<Vec<_>>(),
        [
            ("config".to_string(), "calm".to_string()),
            ("theme".to_string(), "high-contrast".to_string())
        ]
    );
}

// --- writing a config back out (ledger #5217) -------------------------------------------------

/// Write `c` in both forms, read each back, and hold it equal to `c` by `positionless`.
fn round_trips(c: &config::Config) {
    let outline = c.outline().unwrap();
    let back = config::parse(&c.name, outline.as_bytes(), config::OUTLINE)
        .unwrap_or_else(|e| panic!("{e}\n{outline}"));
    assert_eq!(back.positionless(), c.positionless(), "outline:\n{outline}");
    let sexpr = c.sexpr().unwrap();
    let back = config::parse(&c.name, sexpr.as_bytes(), config::SEXPR)
        .unwrap_or_else(|e| panic!("{e}\n{sexpr}"));
    assert_eq!(
        back.positionless(),
        c.positionless(),
        "s-expression:\n{sexpr}"
    );
}

#[test]
fn every_shipped_config_round_trips_through_both_written_forms() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/demo/config");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_string();
        let media = match path.extension().and_then(|e| e.to_str()) {
            Some("outline") => config::OUTLINE,
            Some("sexpr") => config::SEXPR,
            _ => continue,
        };
        let c = config::parse(&name, &std::fs::read(&path).unwrap(), media).unwrap();
        round_trips(&c);
        seen += 1;
    }
    assert!(seen >= 14, "the demo's seven configs in both forms: {seen}");
    for (name, text) in shipped().iter().map(|a| {
        let n = a
            .iri
            .trim_start_matches(config::PREFIX)
            .trim_end_matches(":source");
        (n.to_string(), a.bytes)
    }) {
        round_trips(&config::parse(&name, text, config::OUTLINE).unwrap());
    }
    round_trips(&config::parse("calm", CALM_SEXPR.as_bytes(), config::SEXPR).unwrap());
}

/// A config with an arrangement, replaced screens, its own elements, a deep screen, a prefix
/// table, and values holding quotes, a backslash, a line break, a tab and non-ASCII letters.
fn hard() -> String {
    let mut deep = String::new();
    for i in 0..25 {
        deep.push_str(&format!(
            "{}group label=\"level {i}\"\n",
            " ".repeat(4 + 2 * i)
        ));
    }
    deep.push_str(&format!(
        "{}text content=\"the bottom\"\n",
        " ".repeat(4 + 2 * 25)
    ));
    format!(
        "\
config name=hard label=\"Härd \\\"quoted\\\" back\\\\slash\" summary=\"Çà et là, 日本語.\"
  setting name=density value=\"compact\"
  replace screen=about
  replace screen=contact
  navigation form=rail
    group name=explore label=\"Explore — ünïcode\"
      entry name=gallery
      entry name=lenses
    group name=talk
      entry name=contact
  element name=note
    text content=\"line one\\nline two\\ttabbed \\\"q\\\" \\\\ é ß 🙂\" level=2
  element name=pair
    group label=\"Pair\"
      urn:iki:ui:config:name:hard:element:name:note
      urn:iki:ui:form:resource:urn:iki:uidemo:contact description=\"We answer\\r\\nwithin a day\"
  screen name=home
    @prefixes urn:iki:uidemo:prefixes
    group label=\"Home\"
      urn:iki:ui:config:name:hard:element:name:pair
      heading content=\"Welcome\" level=1
  screen name=about
    group label=\"About\"
      text content=bare-word
  screen name=contact
{deep}"
    )
}

#[test]
fn a_config_with_every_part_and_hard_values_round_trips_through_both_written_forms() {
    let c = config::parse("hard", hard().as_bytes(), config::OUTLINE).unwrap();
    assert!(c.navigation.is_some() && c.replaces.len() == 2 && c.elements.len() == 2);
    let note = &c.element("note").unwrap().body.root.properties[0].1.text;
    assert_eq!(note, "line one\nline two\ttabbed \"q\" \\ é ß 🙂");
    round_trips(&c);
    // And from the s-expression it writes, back again.
    let from_sexpr = config::parse("hard", c.sexpr().unwrap().as_bytes(), config::SEXPR).unwrap();
    round_trips(&from_sexpr);
}

#[test]
fn a_replacement_has_no_outline_spelling_and_is_refused_not_dropped() {
    let text = r#"(config :name "rep" :label "Rep"
  (screen :name "home" (scene :label "S" :replacement (text :content "described"))))"#;
    let c = config::parse("rep", text.as_bytes(), config::SEXPR).unwrap();
    let e = c.outline().unwrap_err().to_string();
    assert!(e.contains(":replacement"), "{e}");
    let back = config::parse("rep", c.sexpr().unwrap().as_bytes(), config::SEXPR).unwrap();
    assert_eq!(back.positionless(), c.positionless());
}

#[test]
fn the_graph_has_no_blank_node_and_names_every_node_under_the_config() {
    let c = config::parse("hard", hard().as_bytes(), config::OUTLINE).unwrap();
    let turtle = c.turtle();
    assert!(!turtle.contains("_:") && !turtle.contains('['), "{turtle}");
    for line in turtle.lines().filter(|l| l.starts_with('<')) {
        assert!(
            line.starts_with("<urn:iki:ui:config:name:hard"),
            "a subject outside the config's name: {line}"
        );
    }
    let ld = c.json_ld();
    let graph = ld["@graph"].as_array().unwrap();
    assert!(graph.iter().all(|n| n["@id"]
        .as_str()
        .unwrap()
        .starts_with("urn:iki:ui:config:name:hard")));
    let subjects = turtle.lines().filter(|l| l.starts_with('<')).count();
    assert_eq!(
        subjects,
        graph.len(),
        "Turtle and JSON-LD hold the same nodes"
    );
    assert!(turtle.contains("\"line one\\nline two\\ttabbed \\\"q\\\" \\\\ é ß 🙂\""));
}

fn face(
    kernel: &Kernel,
    iri: &str,
    cap: &Capability,
    as_: Option<&str>,
) -> Result<(String, Vec<u8>), Error> {
    let mut r = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    if let Some(a) = as_ {
        r = r.with_arg("as", ArgRef::Inline(a.as_bytes().to_vec()));
    }
    block_on(kernel.issue(r, cap)).map(|r| (r.repr_type.media_type.to_string(), r.bytes))
}

#[test]
fn a_config_answers_each_face_with_as_and_json_stays_the_default() {
    let configs = configs(policy("plain", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, None);
    let iri = "urn:iki:ui:config:name:calm";
    let me = person(ALICE);
    let calm = config::parse("calm", CALM.as_bytes(), config::OUTLINE).unwrap();
    let (t, json) = face(&kernel, iri, &me, None).unwrap();
    assert_eq!(t, config::JSON);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&json).unwrap(),
        calm.json()
    );
    assert_eq!(
        face(&kernel, iri, &me, Some("application/json")).unwrap().1,
        json
    );
    let (t, outline) = face(&kernel, iri, &me, Some("text/plain")).unwrap();
    assert!(t.starts_with("text/plain"));
    let back = config::parse("calm", &outline, config::OUTLINE).unwrap();
    assert_eq!(back.positionless(), calm.positionless());
    let (t, sexpr) = face(&kernel, iri, &me, Some(config::SEXPR)).unwrap();
    assert_eq!(t, config::SEXPR);
    let back = config::parse("calm", &sexpr, config::SEXPR).unwrap();
    assert_eq!(back.positionless(), calm.positionless());
    let (t, turtle) = face(&kernel, iri, &me, Some("text/turtle")).unwrap();
    assert_eq!(
        (t.as_str(), turtle),
        ("text/turtle", calm.turtle().into_bytes())
    );
    let (t, ld) = face(&kernel, iri, &me, Some("application/ld+json")).unwrap();
    assert_eq!(t, "application/ld+json");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&ld).unwrap(),
        calm.json_ld()
    );
}

#[test]
fn an_unknown_face_is_refused_naming_the_ones_there_are() {
    let configs = configs(policy("plain", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, None);
    let e = face(
        &kernel,
        "urn:iki:ui:config:name:calm",
        &person(ALICE),
        Some("text/html"),
    )
    .unwrap_err();
    let Error::InvalidArgument { name, detail } = &e else {
        panic!("{e:?}")
    };
    assert_eq!(name, "as");
    assert_eq!(
        detail,
        "`text/html` is not a face of urn:iki:ui:config:name:calm: it answers application/json, \
         text/plain, text/x-ikigai-ui-sexpr, text/turtle, application/ld+json"
    );
}

#[test]
fn a_caller_who_may_not_read_the_config_gets_the_same_refusal_in_every_face() {
    // The host gates calm's source behind a scope: the config is read through the kernel under
    // the caller's capability, so a caller without that scope may not read it.
    const SCOPE: &str = "urn:cap:test:calm";
    let gated = EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:config:name:calm:source"),
        ikigai_core::FnEndpoint::new("gated-calm", |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(
                ikigai_core::ReprType::new(config::OUTLINE),
                CALM.as_bytes().to_vec(),
            )
            .cacheable())
        })
        .with_description(
            ikigai_core::Description::new("gated-calm").action(
                ikigai_core::ActionSpec::new(Verb::Source)
                    .summary("calm's source, gated")
                    .requires(SCOPE),
            ),
        ),
    );
    let configs = configs(policy("plain", Switch::Shipped));
    let kernel = common::host_with(
        None,
        vec![
            Arc::new(gated),
            Arc::new(configs.space(DIR).unwrap()),
            Arc::new(ikigai_ui::screen::screens()),
        ],
    );
    let iri = "urn:iki:ui:config:name:calm";
    let nobody = person(ALICE);
    let plain = face(&kernel, iri, &nobody, None).unwrap_err();
    assert!(!plain.to_string().contains("Less at once"), "{plain}");
    let plain = plain.to_string();
    for f in config::FACES.iter().copied().chain(["text/html"]) {
        assert_eq!(
            face(&kernel, iri, &nobody, Some(f))
                .unwrap_err()
                .to_string(),
            plain,
            "{f}"
        );
    }
    // The holder of the scope reads every face.
    let holder = Capability::scoped(["urn:cap:demo:ui", SCOPE])
        .with_principal(ALICE)
        .unwrap();
    for f in config::FACES {
        face(&kernel, iri, &holder, Some(f)).unwrap();
    }
    // Under switching off, another config is not one this host offers: NotFound in every face.
    let off = self::configs(policy("plain", Switch::Off));
    let prefs = Preferences::new().offering(off.clone());
    let kernel = host(&off, &prefs, None);
    let first = face(&kernel, iri, &person(ALICE), None)
        .unwrap_err()
        .to_string();
    for f in config::FACES {
        assert_eq!(
            face(&kernel, iri, &person(ALICE), Some(f))
                .unwrap_err()
                .to_string(),
            first
        );
    }
    println!("refusal: {plain}\nnot offered: {first}");
}

#[test]
fn an_edit_to_a_config_file_ends_every_cached_face() {
    let dir = common::scratch("config-faces");
    let configs = configs(policy("plain", Switch::Shipped));
    let prefs = Preferences::new().offering(configs.clone());
    let kernel = host(&configs, &prefs, Some(&dir));
    let iri = "urn:iki:ui:config:name:calm";
    let root = Capability::root();
    let before: Vec<_> = config::FACES
        .iter()
        .map(|f| face(&kernel, iri, &root, Some(f)).unwrap().1)
        .collect();
    let edited = CALM.replace("Less at once.", "Even less at once.");
    let r = Request::new(
        Verb::Sink,
        Iri::parse(format!("{DIR}config/calm.outline")).unwrap(),
    )
    .with_arg("content", ArgRef::Inline(edited.into_bytes()));
    block_on(kernel.issue(r, &root)).unwrap();
    for (f, old) in config::FACES.iter().zip(before) {
        let (_, new) = face(&kernel, iri, &root, Some(f)).unwrap();
        assert_ne!(new, old, "{f} still answers the old file");
        assert!(
            String::from_utf8_lossy(&new).contains("Even less at once."),
            "{f}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a writer answers, its reader reads: a config the other form would write past the reader's
/// bounds (nested lists, bytes, lines) is refused in words, never answered unreadable.
#[test]
fn a_form_the_reader_would_refuse_is_refused_by_the_writer() {
    let deep = |n: usize| {
        let mut t = String::from("config name=p label=L\n  screen name=home\n");
        for i in 0..n {
            t.push_str(&format!("{}group\n", " ".repeat(4 + 2 * i)));
        }
        config::parse("p", t.as_bytes(), config::OUTLINE).unwrap()
    };
    round_trips(&deep(30));
    for n in [31, 32] {
        let c = deep(n);
        config::parse("p", c.outline().unwrap().as_bytes(), config::OUTLINE).unwrap();
        let e = c.sexpr().unwrap_err().to_string();
        assert!(
            e.contains("could not be read back") && e.contains("32 lists"),
            "{e}"
        );
    }
    let many = format!(
        "(config :name \"p\" :label \"L\" (screen :name \"home\" (group {})))",
        "(text)".repeat(5000)
    );
    let c = config::parse("p", many.as_bytes(), config::SEXPR).unwrap();
    let e = c.outline().unwrap_err().to_string();
    assert!(
        e.contains("could not be read back") && e.contains("4096 lines"),
        "{e}"
    );
}

/// The graph uses the terms the crate publishes as it publishes them: `ui:order` for a place
/// among siblings, an integer `level`, a boolean `required`, and an element's `4` and `"4"` apart.
#[test]
fn the_graph_types_its_values_as_the_model_does_and_orders_with_the_published_term() {
    let text = "config name=p label=L\n  screen name=home\n    group\n      heading content=\"4\" level=2\n      field name=n label=N required=true\n      urn:acme:ui:element:name:rating value=4 shown=\"4\"\n";
    let c = config::parse("p", text.as_bytes(), config::OUTLINE).unwrap();
    let t = c.turtle();
    let p = "urn:iki:ui:property:name:";
    for want in [
        format!("<{p}content> \"4\""),
        format!("<{p}level> 2"),
        format!("<{p}required> true"),
        format!("<{p}value> 4"),
        format!("<{p}shown> \"4\""),
        format!("<{}> 2", ikigai_ui::lens::ORDER),
    ] {
        assert!(t.contains(&want), "{want}\n{t}");
    }
    assert!(!t.contains("name:position>"), "{t}");
    let ld = c.json_ld().to_string();
    assert!(
        ld.contains(&format!("\"{p}level\":[{{\"@value\":2}}]")),
        "{ld}"
    );
}
