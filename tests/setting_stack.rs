//! The setting stack (ledger #5203): precedence, pinning, a person's preference, profiles.
mod common;

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    ArgRef, Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation, Iri,
    Kernel, ReprType, Representation, Request, Scope, UriTemplate, Verb,
};
use ikigai_ui::preference::{self, Preferences};
use ikigai_ui::setting::{self, Source, Stack};

const ALICE: &str = "urn:person:alice";
const BOB: &str = "urn:person:bob";

fn plain() -> FnEndpoint {
    let bytes = serde_json::to_vec(&serde_json::json!({
        "kind": "group", "properties": {"label": "Plain"},
        "children": [{"kind": "text", "properties": {"content": "Hello"}}]
    }))
    .unwrap();
    FnEndpoint::new("screen", move |_: &Invocation<'_>| {
        Ok(
            Representation::new(ReprType::new(ikigai_ui::model::MEDIA_TYPE), bytes.clone())
                .cacheable(),
        )
    })
    .with_description(
        Description::new("screen")
            .title("A screen")
            .summary("A screen.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(ikigai_ui::model::MEDIA_TYPE),
    )
}

fn host(prefs: &Preferences) -> Kernel {
    let space = EndpointSpace::new()
        .bind(Exact::new("urn:iki:ui:screen:name:plain"), plain())
        .bind(
            UriTemplate::parse(format!("{}{{p}}:name:{{setting}}", preference::PREFIX)).unwrap(),
            prefs.endpoint(),
        );
    common::host_with(None, vec![Arc::new(space)])
}

fn person(p: &str) -> Capability {
    Capability::scoped(["urn:cap:demo:ui"])
        .with_principal(p)
        .unwrap()
}

fn issue(kernel: &Kernel, req: Request, cap: &Capability) -> Result<Representation, Error> {
    block_on(kernel.issue(req, cap))
}

fn req(verb: Verb, iri: &str) -> Request {
    Request::new(verb, Iri::parse(iri).unwrap())
}

fn sink(
    kernel: &Kernel,
    cap: &Capability,
    who: &str,
    name: &str,
    value: &str,
) -> Result<(), Error> {
    let r = req(Verb::Sink, &preference::name(who, name).unwrap())
        .with_arg("value", ArgRef::Inline(value.as_bytes().to_vec()));
    issue(kernel, r, cap).map(|_| ())
}

fn setting_in(kernel: &Kernel, scope: Scope, name: &str, verb: Verb) -> Representation {
    let r = req(verb, &format!("{}{name}", setting::PREFIX));
    block_on(kernel.issue_in(r, &Capability::root(), scope)).unwrap()
}

#[test]
fn each_nearer_source_wins() {
    let order = [
        Source::Host,
        Source::UiConfig,
        Source::Preference,
        Source::Request,
    ];
    let values = ["reduce", "full", "reduce", "full"];
    let mut stack = Stack::new();
    assert_eq!(stack.resolve("motion").unwrap().value, "auto");
    assert_eq!(stack.resolve("motion").unwrap().source, Source::Library);
    for (source, value) in order.iter().zip(values) {
        stack = stack.set(*source, "motion", value).unwrap();
        let r = stack.resolve("motion").unwrap();
        assert_eq!(
            (r.value.as_str(), r.source),
            (value, *source),
            "{source:?} wins"
        );
    }
    // Setting a farther source after a nearer one changes nothing.
    let stack = stack.set(Source::Host, "motion", "auto").unwrap();
    assert_eq!(stack.resolve("motion").unwrap().source, Source::Request);
    // Closed values are refused, naming the setting and never echoing the value.
    let err = Stack::new()
        .set(Source::Host, "motion", "sideways")
        .unwrap_err();
    assert!(!err.to_string().contains("sideways"), "{err}");
    assert!(Stack::new()
        .set(Source::Library, "motion", "reduce")
        .is_err());
    assert!(Stack::new().set(Source::Host, "colour", "red").is_err());
}

#[test]
fn every_new_setting_has_a_closed_list_and_a_default_that_is_in_it() {
    let kernel = host(&Preferences::new());
    for (name, default, values) in setting::ACCESS {
        assert!(values.contains(default), "{name}");
        let rep = common::source(&kernel, &format!("{}{name}", setting::PREFIX)).unwrap();
        assert_eq!(rep.bytes, default.as_bytes(), "{name}");
    }
}

#[test]
fn a_pinned_setting_ignores_a_preference_and_meta_reports_the_pin() {
    let stack = Stack::new()
        .set(Source::Host, "contrast", "standard")
        .unwrap()
        .pin("contrast")
        .unwrap()
        .set(Source::Preference, "contrast", "more")
        .unwrap()
        .set(Source::Request, "contrast", "more")
        .unwrap();
    let r = stack.resolve("contrast").unwrap();
    assert_eq!(
        (r.value.as_str(), r.source, r.pinned),
        ("standard", Source::Host, true)
    );
    let kernel = host(&Preferences::new());
    let scope = stack.scope("urn:demo:space:screen").unwrap();
    assert_eq!(
        setting_in(&kernel, scope.clone(), "contrast", Verb::Source).bytes,
        b"standard"
    );
    let meta = String::from_utf8(setting_in(&kernel, scope.clone(), "contrast", Verb::Meta).bytes)
        .unwrap();
    assert!(meta.contains("Pinned"), "{meta}");
    let meta = String::from_utf8(setting_in(&kernel, scope, "motion", Verb::Meta).bytes).unwrap();
    assert!(!meta.contains("Pinned"), "{meta}");
}

#[test]
fn a_second_person_never_reads_or_writes_the_first_persons_preference() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let (alice, bob) = (person(ALICE), person(BOB));
    sink(&kernel, &alice, ALICE, "motion", "reduce").unwrap();
    let mine = issue(
        &kernel,
        req(Verb::Source, &preference::name(ALICE, "motion").unwrap()),
        &alice,
    )
    .unwrap();
    assert_eq!(mine.bytes, b"reduce");
    // Bob: NotFound for read, write and delete (the endpoint is existence-sensitive), and the
    // error never carries the value.
    let read = issue(
        &kernel,
        req(Verb::Source, &preference::name(ALICE, "motion").unwrap()),
        &bob,
    );
    assert!(matches!(&read, Err(Error::NotFound(_))), "{read:?}");
    assert!(!format!("{read:?}").contains("reduce"));
    assert!(matches!(
        sink(&kernel, &bob, ALICE, "motion", "full"),
        Err(Error::NotFound(_))
    ));
    let del = issue(
        &kernel,
        req(Verb::Delete, &preference::name(ALICE, "motion").unwrap()),
        &bob,
    );
    assert!(matches!(del, Err(Error::NotFound(_))));
    assert_eq!(
        prefs
            .stack(ALICE, Stack::new())
            .resolve("motion")
            .unwrap()
            .value,
        "reduce"
    );
    assert_eq!(
        prefs
            .stack(BOB, Stack::new())
            .resolve("motion")
            .unwrap()
            .value,
        "auto"
    );
    // An invalid value names the setting, never the value.
    let bad = sink(&kernel, &alice, ALICE, "motion", "sideways").unwrap_err();
    assert!(!format!("{bad:?}").contains("sideways"), "{bad:?}");
    // Alice may delete her own.
    issue(
        &kernel,
        req(Verb::Delete, &preference::name(ALICE, "motion").unwrap()),
        &alice,
    )
    .unwrap();
    assert_eq!(
        prefs
            .stack(ALICE, Stack::new())
            .resolve("motion")
            .unwrap()
            .value,
        "auto"
    );
}

#[test]
fn two_peoples_screens_never_share_a_cache_entry() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let (alice, bob) = (person(ALICE), person(BOB));
    let face = || req(Verb::Source, "urn:iki:ui:face:screen:plain");
    let id = |p: &str| format!("urn:demo:space:screen:person:{p}");
    let a = prefs.scope(ALICE, &Stack::new(), &id(ALICE)).unwrap();
    let b = prefs.scope(BOB, &Stack::new(), &id(BOB)).unwrap();
    block_on(kernel.issue_in(face(), &alice, a.clone())).unwrap();
    assert!(kernel.is_cached_in(&face(), &alice, &a));
    // Each person under their own capability, in their own space: never Alice's entry.
    assert!(!kernel.is_cached_in(&face(), &bob, &b));
    // Not even if a host wrongly handed Bob Alice's space: the capability keys the entry too.
    assert!(!kernel.is_cached_in(&face(), &bob, &a));
}

#[test]
fn a_profile_applies_several_settings_and_a_single_preference_overrides_one() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let alice = person(ALICE);
    sink(&kernel, &alice, ALICE, "profile", "low-vision").unwrap();
    let s = prefs.stack(ALICE, Stack::new());
    for (name, value) in preference::profile("low-vision").unwrap() {
        assert_eq!(s.resolve(name).unwrap().value, value, "{name}");
    }
    assert!(preference::profile("low-vision").unwrap().len() > 1);
    sink(&kernel, &alice, ALICE, "text-scale", "200").unwrap();
    let s = prefs.stack(ALICE, Stack::new());
    assert_eq!(s.resolve("text-scale").unwrap().value, "200");
    assert_eq!(
        s.resolve("contrast").unwrap().value,
        "more",
        "the rest of the profile holds"
    );
    // The profile is served as data.
    let rep = common::source(&kernel, &format!("{}low-vision", preference::PROFILE)).unwrap();
    assert!(String::from_utf8(rep.bytes)
        .unwrap()
        .contains("text-scale 150"));
    assert!(sink(&kernel, &alice, ALICE, "profile", "nonesuch").is_err());
}

#[test]
fn a_write_to_a_preference_refreshes_an_open_page() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let alice = person(ALICE);
    let id = format!("urn:demo:space:screen:person:{ALICE}");
    // One scope, built once: a page held open.
    let scope = prefs.scope(ALICE, &Stack::new(), &id).unwrap();
    let read = |scope: &Scope| {
        let r = req(Verb::Source, &format!("{}spacing", setting::PREFIX));
        block_on(kernel.issue_in(r, &alice, scope.clone()))
            .unwrap()
            .bytes
    };
    assert_eq!(read(&scope), b"normal");
    let face = || req(Verb::Source, "urn:iki:ui:face:screen:plain");
    let page = |scope: &Scope| block_on(kernel.issue_in(face(), &alice, scope.clone())).unwrap();
    page(&scope);
    let setting = || req(Verb::Source, &format!("{}spacing", setting::PREFIX));
    assert!(kernel.is_cached_in(&setting(), &alice, &scope));
    assert!(kernel.is_cached_in(&face(), &alice, &scope));

    sink(&kernel, &alice, ALICE, "spacing", "wide").unwrap();
    // The Sink's own cut: the setting is not served from cache, and the SAME scope answers
    // the new value.
    assert!(!kernel.is_cached_in(&setting(), &alice, &scope));
    assert_eq!(read(&scope), b"wide");
    // The page read `target`, not `spacing`, so it stays; a profile hangs every setting,
    // so choosing one cuts the page that read `target`.
    assert!(kernel.is_cached_in(&face(), &alice, &scope));
    sink(&kernel, &alice, ALICE, "profile", "low-vision").unwrap();
    assert!(
        !kernel.is_cached_in(&face(), &alice, &scope),
        "the page is recomputed"
    );
    assert!(!kernel.is_cached_in(&setting(), &alice, &scope));
    assert_eq!(
        read(&scope),
        b"wide",
        "the single preference beats the profile"
    );
    issue(
        &kernel,
        req(Verb::Delete, &preference::name(ALICE, "spacing").unwrap()),
        &alice,
    )
    .unwrap();
    assert_eq!(read(&scope), b"wide", "the profile's own spacing");
}

#[test]
fn the_space_is_named_by_the_id_alone() {
    let prefs = Preferences::new();
    let id = format!("urn:demo:space:screen:person:{ALICE}");
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion", "reduce").unwrap();
    let live = prefs.space(ALICE, &Stack::new(), &id).unwrap();
    assert_eq!(
        ikigai_core::Space::id(&live).map(|i| i.to_string()),
        Some(id.clone())
    );
    let fixed = Stack::new()
        .set(Source::Host, "motion", "full")
        .unwrap()
        .space(&id)
        .unwrap();
    assert_eq!(
        ikigai_core::Space::id(&fixed).map(|i| i.to_string()),
        Some(id)
    );
}

#[test]
fn with_nothing_set_every_screen_renders_as_before() {
    let kernel = host(&Preferences::new());
    let root = Capability::root();
    for face in [
        "urn:iki:ui:face:screen:plain",
        "urn:iki:ui:face:target:html:screen:plain",
        "urn:iki:ui:face:target:gpui:screen:plain",
    ] {
        let plain = issue(&kernel, req(Verb::Source, face), &root).unwrap();
        let stacked = block_on(
            kernel.issue_in(
                req(Verb::Source, face),
                &root,
                Stack::new()
                    .scope("urn:demo:space:screen:person:none")
                    .unwrap(),
            ),
        )
        .unwrap();
        assert_eq!(plain.bytes, stacked.bytes, "{face}");
    }
}

#[test]
fn the_preferences_screen_is_generated_from_the_settings_contracts() {
    let node = preference::screen(ALICE, &Stack::new()).unwrap();
    let json = serde_json::to_string(&node).unwrap();
    for (name, default, values) in setting::ACCESS {
        assert!(
            json.contains(&preference::name(ALICE, name).unwrap()),
            "{name}"
        );
        assert!(json.contains(default));
        for v in *values {
            assert!(json.contains(v));
        }
    }
    // A form per setting and the profile's, and the profile's clear form; nothing else to
    // clear before a preference is set.
    assert_eq!(node.children.len(), setting::ACCESS.len() + 2);
    assert!(node.children.iter().all(|f| f.kind == "form"));
    // Each control is labeled by its setting, never by its input's name (`value`).
    let label = |n: &ikigai_ui::model::Node| match n.properties.get("label") {
        Some(ikigai_ui::model::Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let choices: Vec<String> = node
        .children
        .iter()
        .flat_map(|f| f.children.iter().filter(|c| c.kind == "choice"))
        .map(label)
        .collect();
    assert_eq!(
        choices,
        [
            "Motion",
            "Contrast",
            "Text scale (percent)",
            "Spacing",
            "Target size",
            "Profile"
        ]
    );

    // A preference the person set has a clear form; a setting the host pinned is a sentence
    // saying so, with no form that would do nothing.
    let stack = Stack::new()
        .set(Source::Preference, "motion", "reduce")
        .unwrap()
        .pin("contrast")
        .unwrap();
    let node = preference::screen(ALICE, &stack).unwrap();
    let labels: Vec<String> = node.children.iter().map(label).collect();
    assert!(labels.iter().any(|l| l == "Clear motion"), "{labels:?}");
    assert!(!labels.iter().any(|l| l == "Contrast"), "{labels:?}");
    let fixed = node
        .children
        .iter()
        .find(|c| c.kind == "text")
        .expect("the pinned setting's sentence");
    assert!(
        serde_json::to_string(fixed)
            .unwrap()
            .contains("Contrast: auto. This host fixes it"),
        "{fixed:?}"
    );
}

#[test]
fn every_profile_line_names_a_new_setting_and_one_of_its_values() {
    assert!(!preference::PROFILES.is_empty());
    for (name, text) in preference::PROFILES {
        let lines: Vec<&str> = text.lines().collect();
        assert!(!lines.is_empty(), "{name}");
        for line in lines {
            let (s, v) = line
                .split_once(' ')
                .unwrap_or_else(|| panic!("{name}: `{line}` is not `name value`"));
            let values = setting::ACCESS
                .iter()
                .find(|(n, _, _)| *n == s)
                .map(|(_, _, v)| *v)
                .unwrap_or_else(|| panic!("{name}: `{s}` is not one of the new settings"));
            assert!(values.contains(&v), "{name}: `{v}` is not a value of `{s}`");
        }
        assert_eq!(
            preference::profile(name).unwrap().len(),
            text.lines().count(),
            "{name}: no line is skipped"
        );
    }
}

#[test]
fn a_person_sets_only_what_is_theirs_to_set() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let alice = person(ALICE);
    for name in ["target", "viewer", "locale", "density"] {
        let iri = format!("{}{ALICE}:name:{name}", preference::PREFIX);
        let r = req(Verb::Sink, &iri).with_arg("value", ArgRef::Inline(b"svg".to_vec()));
        assert!(
            matches!(issue(&kernel, r, &alice), Err(Error::NotFound(_))),
            "{name}"
        );
        assert!(preference::name(ALICE, name).is_err(), "{name}");
    }
    for theme in ikigai_ui::THEMES {
        sink(&kernel, &alice, ALICE, "theme", theme).unwrap();
    }
    assert!(sink(&kernel, &alice, ALICE, "theme", "sepia").is_err());
    // An out-of-list value for each setting, and a value over the limit.
    for (name, _, _) in setting::ACCESS {
        let bad = sink(&kernel, &alice, ALICE, name, "sideways").unwrap_err();
        assert!(matches!(bad, Error::InvalidArgument { .. }), "{name}");
        assert!(!format!("{bad:?}").contains("sideways"));
        let long = "a".repeat(257);
        assert!(sink(&kernel, &alice, ALICE, name, &long).is_err(), "{name}");
    }
    // A piped value: `content` instead of `value`.
    let r = req(Verb::Sink, &preference::name(ALICE, "motion").unwrap())
        .with_arg("content", ArgRef::Inline(b"reduce\n".to_vec()));
    issue(&kernel, r, &alice).unwrap();
    assert_eq!(
        prefs
            .stack(ALICE, Stack::new())
            .resolve("motion")
            .unwrap()
            .value,
        "reduce"
    );
}

#[test]
fn a_principal_holding_name_reaches_its_own_preference() {
    let who = "urn:example:name:alice";
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let cap = person(who);
    sink(&kernel, &cap, who, "motion", "reduce").unwrap();
    let got = issue(
        &kernel,
        req(Verb::Source, &preference::name(who, "motion").unwrap()),
        &cap,
    )
    .unwrap();
    assert_eq!(got.bytes, b"reduce");
    assert_eq!(
        preference::parse_name(&preference::name(who, "motion").unwrap()),
        Some((who, "motion"))
    );
    assert!(preference::name("not an iri", "motion").is_err());
}

#[test]
fn debug_prints_a_count_only() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion", "reduce").unwrap();
    let shown = format!("{prefs:?}");
    assert!(
        !shown.contains("alice") && !shown.contains("reduce"),
        "{shown}"
    );
    assert!(shown.contains('1'), "{shown}");
}

fn hidden(got: &Result<Representation, Error>) -> bool {
    matches!(got, Err(Error::NotFound(_)) | Err(Error::Unresolved(_)))
}

#[test]
fn no_principal_or_two_is_not_found_on_every_verb_and_root_reads() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion", "reduce").unwrap();
    let iri = preference::name(ALICE, "motion").unwrap();
    let none = Capability::scoped(["urn:cap:demo:ui"]);
    let two = Capability::scoped([
        "urn:cap:demo:ui".to_string(),
        format!("urn:cap:principal:{ALICE}"),
        format!("urn:cap:principal:{BOB}"),
    ]);
    for cap in [&none, &two] {
        for verb in [Verb::Source, Verb::Exists, Verb::Delete] {
            let got = issue(&kernel, req(verb, &iri), cap);
            // The kernel's existence-sensitive collapse answers `Unresolved` for a refused
            // capability floor (no principal); the handler answers `NotFound` (two). Both
            // say the name does not exist.
            assert!(hidden(&got), "{verb:?} {got:?}");
        }
        assert!(hidden(&sink(&kernel, cap, ALICE, "motion", "full").map(
            |_| Representation::new(ReprType::new("text/plain"), Vec::new())
        )));
    }
    // Exists answers the owner, and NotFound once cleared.
    issue(&kernel, req(Verb::Exists, &iri), &person(ALICE)).unwrap();
    // Root reads every preference (the module doc says so).
    let root = issue(&kernel, req(Verb::Source, &iri), &Capability::root()).unwrap();
    assert_eq!(root.bytes, b"reduce");
    issue(&kernel, req(Verb::Delete, &iri), &person(ALICE)).unwrap();
    assert!(issue(&kernel, req(Verb::Exists, &iri), &person(ALICE)).is_err());
}

#[test]
fn meta_is_the_same_for_any_person_and_reveals_none() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion", "reduce").unwrap();
    let meta = |who: &str, cap: &Capability| {
        issue(
            &kernel,
            req(Verb::Meta, &preference::name(who, "motion").unwrap()),
            cap,
        )
        .map(|r| String::from_utf8(r.bytes).unwrap())
    };
    let a = meta(ALICE, &person(ALICE)).unwrap();
    let b = meta(BOB, &person(BOB)).unwrap();
    assert_eq!(a, b);
    assert!(
        !a.contains("alice") && !a.contains("bob") && !a.contains("reduce"),
        "{a}"
    );
    assert!(a.contains("urn:cap:principal:*"), "{a}");
}

#[test]
fn a_pin_holds_against_a_profile_and_the_ui_config() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "profile", "low-vision").unwrap();
    let base = Stack::new()
        .pin("text-scale")
        .unwrap()
        .pin("motion")
        .unwrap();
    let s = prefs.stack(ALICE, base.clone());
    assert_eq!(s.resolve("text-scale").unwrap().value, "100");
    assert_eq!(
        s.resolve("contrast").unwrap().value,
        "more",
        "unpinned: the profile"
    );
    let ui = base.set(Source::UiConfig, "motion", "reduce").unwrap();
    let r = ui.resolve("motion").unwrap();
    assert_eq!(
        (r.value.as_str(), r.source, r.pinned),
        ("auto", Source::Library, true)
    );
}

/// Each of the five new settings has a row in the generated support matrix, saying for every
/// target what it does with it (today: no face reads one; only the default holds).
#[test]
fn every_new_setting_has_a_row_in_the_support_matrix() {
    let kernel = host(&Preferences::new());
    let r = req(Verb::Source, ikigai_ui::target::SUPPORT)
        .with_arg("as", ArgRef::Inline(b"text/html".to_vec()));
    let page = String::from_utf8(issue(&kernel, r, &Capability::root()).unwrap().bytes).unwrap();
    assert!(page.contains("<caption>Every target against every accessibility setting</caption>"));
    for (name, _, _) in setting::ACCESS {
        assert!(
            page.contains(&format!("<tr><th scope=\"row\">{name}</th>")),
            "{name}: {page}"
        );
    }
    let json = issue(
        &kernel,
        req(Verb::Source, ikigai_ui::target::SUPPORT),
        &Capability::root(),
    )
    .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&json.bytes).unwrap();
    for (name, _, _) in setting::ACCESS {
        assert!(json["html"]["settings"][name].is_string(), "{name}");
        assert!(json["gpui"]["settings"][name].is_string(), "{name}");
    }
}
