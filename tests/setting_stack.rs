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
            UriTemplate::parse(format!("{}{{p}}", preference::PREFIX)).unwrap(),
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

/// A Sink of `body` (`name value` lines) to `who`'s preferences, as `cap`.
fn sink(kernel: &Kernel, cap: &Capability, who: &str, body: &str) -> Result<(), Error> {
    let r = req(Verb::Sink, &preference::name(who).unwrap())
        .with_arg("content", ArgRef::Inline(body.as_bytes().to_vec()));
    issue(kernel, r, cap).map(|_| ())
}

/// A Sink of a form body to `who`'s preferences, as `cap`.
fn sink_form(kernel: &Kernel, cap: &Capability, who: &str, body: &str) -> Result<(), Error> {
    let r = req(Verb::Sink, &preference::name(who).unwrap())
        .with_arg("content", ArgRef::Inline(body.as_bytes().to_vec()))
        .with_arg(
            "content-type",
            ArgRef::Inline(b"application/x-www-form-urlencoded".to_vec()),
        );
    issue(kernel, r, cap).map(|_| ())
}

/// `who`'s value for `name` through their preferences over an empty stack.
fn value(prefs: &Preferences, who: &str, name: &str) -> String {
    prefs.stack(who, Stack::new()).resolve(name).unwrap().value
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
    let values = ["compact", "spacious", "compact", "spacious"];
    let mut stack = Stack::new();
    assert_eq!(stack.resolve("density").unwrap().value, "comfortable");
    assert_eq!(stack.resolve("density").unwrap().source, Source::Library);
    for (source, value) in order.iter().zip(values) {
        stack = stack.set(*source, "density", value).unwrap();
        let r = stack.resolve("density").unwrap();
        assert_eq!(
            (r.value.as_str(), r.source),
            (value, *source),
            "{source:?} wins"
        );
    }
    // Setting a farther source after a nearer one changes nothing.
    let stack = stack.set(Source::Host, "density", "cozy").unwrap();
    assert_eq!(stack.resolve("density").unwrap().source, Source::Request);

    // An accessibility setting: the same order, except that a value the person stated is
    // theirs, and the request fills it only where they stated none (decided 2026-12-23).
    let mut stack = Stack::new();
    assert_eq!(stack.resolve("motion").unwrap().source, Source::Library);
    for (source, value) in [
        (Source::Host, "reduce"),
        (Source::UiConfig, "full"),
        (Source::Preference, "reduce"),
    ] {
        stack = stack.set(source, "motion", value).unwrap();
        let r = stack.resolve("motion").unwrap();
        assert_eq!(
            (r.value.as_str(), r.source),
            (value, source),
            "{source:?} wins"
        );
    }
    let stack = stack.set(Source::Request, "motion", "full").unwrap();
    let r = stack.resolve("motion").unwrap();
    assert_eq!((r.value.as_str(), r.source), ("reduce", Source::Preference));
    // With nothing stated, the request is the nearest.
    let r = Stack::new()
        .set(Source::UiConfig, "motion", "reduce")
        .unwrap()
        .set(Source::Request, "motion", "full")
        .unwrap()
        .resolve("motion")
        .unwrap();
    assert_eq!((r.value.as_str(), r.source), ("full", Source::Request));
    // Closed values are refused, naming the setting and never echoing the value.
    let err = Stack::new()
        .set(Source::Host, "motion", "sideways")
        .unwrap_err();
    assert!(!err.to_string().contains("sideways"), "{err}");
    assert!(Stack::new()
        .set(Source::Library, "motion", "reduce")
        .is_err());
    assert!(Stack::new()
        .set(Source::Host, "not-a-setting", "red")
        .is_err());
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
        .set(Source::Host, "density", "compact")
        .unwrap()
        .pin("density")
        .unwrap()
        .set(Source::Preference, "density", "spacious")
        .unwrap()
        .set(Source::Request, "density", "spacious")
        .unwrap();
    let r = stack.resolve("density").unwrap();
    assert_eq!(
        (r.value.as_str(), r.source, r.pinned),
        ("compact", Source::Host, true)
    );
    let kernel = host(&Preferences::new());
    let scope = stack.scope("urn:demo:space:screen").unwrap();
    assert_eq!(
        setting_in(&kernel, scope.clone(), "density", Verb::Source).bytes,
        b"compact"
    );
    let meta =
        String::from_utf8(setting_in(&kernel, scope.clone(), "density", Verb::Meta).bytes).unwrap();
    assert!(meta.contains("Pinned"), "{meta}");
    let meta = String::from_utf8(setting_in(&kernel, scope, "motion", Verb::Meta).bytes).unwrap();
    assert!(!meta.contains("Pinned"), "{meta}");
}

#[test]
fn a_second_person_never_reads_or_writes_the_first_persons_preference() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let (alice, bob) = (person(ALICE), person(BOB));
    sink(&kernel, &alice, ALICE, "motion reduce").unwrap();
    let iri = preference::name(ALICE).unwrap();
    let mine = issue(&kernel, req(Verb::Source, &iri), &alice).unwrap();
    assert_eq!(mine.bytes, b"motion reduce\n");
    // Bob: NotFound for read, write and delete (the endpoint is existence-sensitive), and the
    // error never carries the value.
    let read = issue(&kernel, req(Verb::Source, &iri), &bob);
    assert!(matches!(&read, Err(Error::NotFound(_))), "{read:?}");
    assert!(!format!("{read:?}").contains("reduce"));
    assert!(matches!(
        sink(&kernel, &bob, ALICE, "motion auto"),
        Err(Error::NotFound(_))
    ));
    let del = issue(&kernel, req(Verb::Delete, &iri), &bob);
    assert!(matches!(del, Err(Error::NotFound(_))));
    assert_eq!(value(&prefs, ALICE, "motion"), "reduce");
    assert_eq!(value(&prefs, BOB, "motion"), "auto");
    // An invalid value names the setting, never the value, and stores nothing.
    let bad = sink(&kernel, &alice, ALICE, "motion sideways").unwrap_err();
    assert!(!format!("{bad:?}").contains("sideways"), "{bad:?}");
    assert!(format!("{bad:?}").contains("motion"), "{bad:?}");
    assert_eq!(value(&prefs, ALICE, "motion"), "reduce");
    // Alice may delete her own: every pair at once.
    issue(&kernel, req(Verb::Delete, &iri), &alice).unwrap();
    assert_eq!(value(&prefs, ALICE, "motion"), "auto");
    assert!(issue(&kernel, req(Verb::Source, &iri), &alice).is_err());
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
    // (That Bob then reads the base's values, never Alice's, is
    // `another_persons_capability_in_a_persons_scope_gets_the_base`.)
    assert!(!kernel.is_cached_in(&face(), &bob, &a));
}

#[test]
fn a_profile_applies_several_settings_and_a_single_preference_overrides_one() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let alice = person(ALICE);
    sink(&kernel, &alice, ALICE, "profile low-vision").unwrap();
    let s = prefs.stack(ALICE, Stack::new());
    for (name, value) in preference::profile("low-vision").unwrap() {
        assert_eq!(s.resolve(name).unwrap().value, value, "{name}");
    }
    assert!(preference::profile("low-vision").unwrap().len() > 1);
    sink(&kernel, &alice, ALICE, "profile low-vision\ntext-scale 200").unwrap();
    assert_eq!(value(&prefs, ALICE, "text-scale"), "200");
    assert_eq!(
        value(&prefs, ALICE, "spacing"),
        "wide",
        "the rest of the profile holds"
    );
    // The profile is served as data.
    let rep = common::source(&kernel, &format!("{}low-vision", preference::PROFILE)).unwrap();
    assert!(String::from_utf8(rep.bytes)
        .unwrap()
        .contains("text-scale 150"));
    assert!(sink(&kernel, &alice, ALICE, "profile nonesuch").is_err());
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

    sink(&kernel, &alice, ALICE, "spacing wide").unwrap();
    // The Sink's own cut: the setting is not served from cache, and the SAME scope answers
    // the new value. Every setting hangs from the one resource, so the page that read
    // `target` is recomputed too.
    assert!(!kernel.is_cached_in(&setting(), &alice, &scope));
    assert!(
        !kernel.is_cached_in(&face(), &alice, &scope),
        "the page is recomputed"
    );
    assert_eq!(read(&scope), b"wide");
    page(&scope);
    sink(&kernel, &alice, ALICE, "profile low-vision\nspacing normal").unwrap();
    assert!(!kernel.is_cached_in(&face(), &alice, &scope));
    assert_eq!(
        read(&scope),
        b"normal",
        "the single preference beats the profile"
    );
    // An empty value removes `spacing` alone (decision 27): the profile's own then holds.
    sink(&kernel, &alice, ALICE, "spacing").unwrap();
    assert_eq!(read(&scope), b"wide", "the profile's own spacing");
}

#[test]
fn the_space_is_named_by_the_id_alone() {
    let prefs = Preferences::new();
    let id = format!("urn:demo:space:screen:person:{ALICE}");
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion reduce").unwrap();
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
    let node = preference::screen(ALICE, &preference::Pairs::new()).unwrap();
    // One form, posting to the person's one preferences resource.
    assert_eq!(node.kind, "form");
    let json = serde_json::to_string(&node).unwrap();
    assert!(json.contains(&preference::name(ALICE).unwrap()));
    let label = |n: &ikigai_ui::model::Node| match n.properties.get("label") {
        Some(ikigai_ui::model::Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let prop = |n: &ikigai_ui::model::Node, p: &str| match n.properties.get(p) {
        Some(ikigai_ui::model::Value::Text(t)) => Some(t.clone()),
        _ => None,
    };
    let choices: Vec<&ikigai_ui::model::Node> = node
        .children
        .iter()
        .filter(|c| c.kind == "choice")
        .collect();
    // Each control is labeled by its setting, never by its input's name, and named by it.
    assert_eq!(
        choices.iter().map(|c| label(c)).collect::<Vec<_>>(),
        [
            "Motion",
            "Text scale (percent)",
            "Spacing",
            "Target size",
            "Theme",
            "Profile"
        ]
    );
    let names: Vec<String> = choices.iter().filter_map(|c| prop(c, "name")).collect();
    assert_eq!(names, preference::settable_names().collect::<Vec<_>>());
    for c in &choices {
        let name = prop(c, "name").unwrap();
        // "No preference" first, an empty value, then every value the setting admits.
        let first = &c.children[0];
        assert_eq!(label(first), preference::NO_PREFERENCE);
        assert_eq!(
            prop(first, "value").as_deref(),
            Some(""),
            "submits the empty string"
        );
        let values: Vec<String> = c.children[1..]
            .iter()
            .filter_map(|o| prop(o, "value"))
            .collect();
        assert_eq!(values, preference::choices(&name), "{name}");
        assert_eq!(prop(c, "value"), None, "{name}: nothing stated");
    }
    // One Save; no clear forms.
    let buttons: Vec<String> = node
        .children
        .iter()
        .filter(|c| c.kind == "button")
        .map(label)
        .collect();
    assert_eq!(buttons, ["Save preferences"]);

    // What the person stated is selected, the profile included.
    let stated = preference::parse_body(b"motion reduce\nprofile calm\n", None).unwrap();
    let node = preference::screen(ALICE, &stated).unwrap();
    let chosen: Vec<(String, Option<String>)> = node
        .children
        .iter()
        .filter(|c| c.kind == "choice")
        .map(|c| (prop(c, "name").unwrap(), prop(c, "value")))
        .collect();
    assert!(chosen.contains(&("motion".into(), Some("reduce".into()))));
    assert!(chosen.contains(&("profile".into(), Some("calm".into()))));
    assert!(chosen.contains(&("spacing".into(), None)));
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
    let invalid = |got: Result<(), Error>, what: &str| {
        let err = got.expect_err(what);
        assert!(
            matches!(err, Error::InvalidArgument { .. }),
            "{what}: {err:?}"
        );
        err
    };
    // Not a person's to set: refused without repeating any token of the body, name or value.
    for name in ["target", "viewer", "locale", "density", "not-a-setting"] {
        let err = invalid(sink(&kernel, &alice, ALICE, &format!("{name} svg")), name);
        assert!(!format!("{err:?}").contains("svg"), "{err:?}");
        assert!(!format!("{err:?}").contains(name), "{err:?}");
    }
    // A name and value swapped: the value in the name's place is never quoted.
    let err = invalid(sink(&kernel, &alice, ALICE, "reduce motion"), "swapped");
    assert!(!format!("{err:?}").contains("reduce"), "{err:?}");
    assert!(
        format!("{err:?}").contains("a name in the body is not a setting a person sets"),
        "{err:?}"
    );
    // About a known setting: named (which control is in error), the value never.
    let err = invalid(sink(&kernel, &alice, ALICE, "motion sideways"), "a value");
    assert!(format!("{err:?}").contains("`motion`"), "{err:?}");
    assert!(!format!("{err:?}").contains("sideways"), "{err:?}");
    let err = invalid(
        sink(&kernel, &alice, ALICE, "motion reduce\nmotion full"),
        "twice",
    );
    assert!(format!("{err:?}").contains("`motion`"), "{err:?}");
    assert!(!format!("{err:?}").contains("reduce"), "{err:?}");
    for theme in ikigai_ui::THEMES {
        sink(&kernel, &alice, ALICE, &format!("theme {theme}")).unwrap();
        assert_eq!(value(&prefs, ALICE, "theme"), *theme);
    }
    invalid(sink(&kernel, &alice, ALICE, "theme sepia"), "sepia");
    // An out-of-list value for each setting, and a value over the setting limit.
    for (name, _, _) in setting::ACCESS {
        let err = invalid(
            sink(&kernel, &alice, ALICE, &format!("{name} sideways")),
            name,
        );
        assert!(!format!("{err:?}").contains("sideways"));
        let long = "a".repeat(257);
        invalid(
            sink(&kernel, &alice, ALICE, &format!("{name} {long}")),
            name,
        );
    }
    // All or nothing: one bad pair stores none of the body.
    sink(&kernel, &alice, ALICE, "motion reduce").unwrap();
    invalid(
        sink(&kernel, &alice, ALICE, "spacing wide\nmotion sideways"),
        "one bad pair",
    );
    assert_eq!(value(&prefs, ALICE, "spacing"), "normal");
    assert_eq!(value(&prefs, ALICE, "motion"), "reduce");
    // Each name once.
    invalid(
        sink(&kernel, &alice, ALICE, "motion reduce\nmotion auto"),
        "twice",
    );
    // Over 1024 bytes, refused before it is parsed.
    let big = format!("motion reduce\n{}", " ".repeat(preference::MAX_BODY));
    invalid(sink(&kernel, &alice, ALICE, &big), "over the body limit");
    // A body with no pair changes nothing, never a clear: the stored set stays (decision 27,
    // rule 3; `tests/preference_merge.rs` holds the sentence it answers).
    for empty in ["", "\n\n"] {
        sink(&kernel, &alice, ALICE, empty).unwrap();
    }
    sink_form(&kernel, &alice, ALICE, "").unwrap();
    assert_eq!(value(&prefs, ALICE, "motion"), "reduce");
    // A media type preferences do not take.
    let r = req(Verb::Sink, &preference::name(ALICE).unwrap())
        .with_arg("content", ArgRef::Inline(b"{\"motion\":\"auto\"}".to_vec()))
        .with_arg("content-type", ArgRef::Inline(b"application/json".to_vec()));
    assert!(matches!(
        issue(&kernel, r, &alice),
        Err(Error::InvalidArgument { .. })
    ));
    // A form body sets the names it gives; an empty value removes that name's value.
    sink_form(&kernel, &alice, ALICE, "motion=&spacing=wide&profile=").unwrap();
    assert_eq!(value(&prefs, ALICE, "motion"), "auto");
    assert_eq!(value(&prefs, ALICE, "spacing"), "wide");
    let got = issue(
        &kernel,
        req(Verb::Source, &preference::name(ALICE).unwrap()),
        &alice,
    )
    .unwrap();
    // The theme stated earlier, which this body leaves out, stays as stored.
    assert_eq!(got.bytes, b"spacing wide\ntheme high-contrast\n");
    // The clicked submit button, which has no name, as htmx sends it: no pair, never refused.
    sink_form(&kernel, &alice, ALICE, "motion=reduce&spacing=&=").unwrap();
    assert_eq!(value(&prefs, ALICE, "motion"), "reduce");
    // A nameless field alone names nothing: nothing changes.
    sink_form(&kernel, &alice, ALICE, "=").unwrap();
    assert_eq!(value(&prefs, ALICE, "motion"), "reduce");
    // Every stored value removed: nothing is stored and Exists says so.
    sink_form(&kernel, &alice, ALICE, "spacing=&motion=&theme=").unwrap();
    assert!(issue(
        &kernel,
        req(Verb::Exists, &preference::name(ALICE).unwrap()),
        &alice
    )
    .is_err());
}

#[test]
fn a_principal_holding_name_reaches_its_own_preference() {
    let who = "urn:example:name:alice";
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let cap = person(who);
    sink(&kernel, &cap, who, "motion reduce").unwrap();
    let got = issue(
        &kernel,
        req(Verb::Source, &preference::name(who).unwrap()),
        &cap,
    )
    .unwrap();
    assert_eq!(got.bytes, b"motion reduce\n");
    assert_eq!(
        preference::parse_name(&preference::name(who).unwrap()),
        Some(who)
    );
    assert!(preference::name("not an iri").is_err());
}

#[test]
fn debug_prints_a_count_only() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion reduce").unwrap();
    let shown = format!("{prefs:?}");
    assert!(
        !shown.contains("alice") && !shown.contains("reduce"),
        "{shown}"
    );
    assert!(shown.contains('1'), "{shown}");
    // A stack holding her preferences: counts only, no value and no setting's name.
    let stack = prefs
        .stack(ALICE, Stack::new().pin("theme").unwrap())
        .set(Source::Request, "spacing", "wide")
        .unwrap();
    let shown = format!("{stack:?}");
    for word in ["reduce", "motion", "wide", "spacing", "theme", "alice"] {
        assert!(!shown.contains(word), "{word}: {shown}");
    }
    assert!(
        shown.contains("preference: 1") && shown.contains("pinned: 1"),
        "{shown}"
    );
}

fn hidden(got: &Result<Representation, Error>) -> bool {
    matches!(got, Err(Error::NotFound(_)) | Err(Error::Unresolved(_)))
}

#[test]
fn no_principal_or_two_is_not_found_on_every_verb_and_root_reads() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion reduce").unwrap();
    let iri = preference::name(ALICE).unwrap();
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
        assert!(hidden(&sink(&kernel, cap, ALICE, "motion auto").map(
            |_| Representation::new(ReprType::new("text/plain"), Vec::new())
        )));
    }
    // Exists answers the owner, and NotFound once cleared.
    issue(&kernel, req(Verb::Exists, &iri), &person(ALICE)).unwrap();
    // Root reads every preference (the module doc says so).
    let root = issue(&kernel, req(Verb::Source, &iri), &Capability::root()).unwrap();
    assert_eq!(root.bytes, b"motion reduce\n");
    issue(&kernel, req(Verb::Delete, &iri), &person(ALICE)).unwrap();
    assert!(issue(&kernel, req(Verb::Exists, &iri), &person(ALICE)).is_err());
}

#[test]
fn meta_is_the_same_for_any_person_and_reveals_none() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "motion reduce").unwrap();
    let meta = |who: &str, cap: &Capability| {
        issue(
            &kernel,
            req(Verb::Meta, &preference::name(who).unwrap()),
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
fn a_pin_holds_against_the_ui_config_and_the_request_but_never_a_persons_accessibility_value() {
    let accessibility: Vec<&str> = setting::all_names()
        .filter(|n| setting::is_accessibility(n))
        .collect();
    let mut expected: Vec<&str> = setting::ACCESS.iter().map(|(n, _, _)| *n).collect();
    expected.insert(0, "theme");
    let mut sorted = expected.clone();
    sorted.sort();
    let mut got = accessibility.clone();
    got.sort();
    assert_eq!(
        got, sorted,
        "the closed list: the ACCESS settings and theme"
    );
    for name in ["target", "viewer", "locale", "density"] {
        assert!(!setting::is_accessibility(name), "{name}");
    }

    let other = |name: &str| -> (&'static str, &'static str) {
        let values: Vec<&str> = preference::choices(name);
        (values[0], values[values.len() - 1])
    };
    for name in &accessibility {
        let (pinned_value, stated) = other(name);
        // A pin holds against the ui-config and the request.
        let base = Stack::new()
            .set(Source::Host, name, pinned_value)
            .unwrap()
            .pin(name)
            .unwrap();
        let s = base
            .clone()
            .set(Source::UiConfig, name, stated)
            .unwrap()
            .set(Source::Request, name, stated)
            .unwrap();
        let r = s.resolve(name).unwrap();
        assert_eq!(
            (r.value.as_str(), r.source, r.pinned),
            (pinned_value, Source::Host, true),
            "{name}"
        );
        // A person's stated preference beats the pin, request or not.
        let s = s.set(Source::Preference, name, stated).unwrap();
        let r = s.resolve(name).unwrap();
        assert_eq!(
            (r.value.as_str(), r.source, r.pinned),
            (stated, Source::Preference, true),
            "{name}"
        );
        // Through a person's stored preferences, too.
        let prefs = Preferences::new();
        let kernel = host(&prefs);
        sink(&kernel, &person(ALICE), ALICE, &format!("{name} {stated}")).unwrap();
        assert_eq!(
            prefs
                .stack(ALICE, base.clone())
                .resolve(name)
                .unwrap()
                .value,
            stated,
            "{name}"
        );
        assert_eq!(
            prefs.stack(BOB, base).resolve(name).unwrap().value,
            pinned_value,
            "{name}"
        );
    }

    // A profile's value beats a pin, as a person's own does.
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, &person(ALICE), ALICE, "profile low-vision").unwrap();
    let base = Stack::new()
        .pin("text-scale")
        .unwrap()
        .pin("motion")
        .unwrap();
    let s = prefs.stack(ALICE, base.clone());
    let r = s.resolve("text-scale").unwrap();
    assert_eq!((r.value.as_str(), r.source), ("150", Source::Preference));
    // `motion` is not in the profile: the pin fills it.
    let r = s.resolve("motion").unwrap();
    assert_eq!(
        (r.value.as_str(), r.source, r.pinned),
        ("auto", Source::Library, true)
    );
    // A setting that is not an accessibility setting ignores the person under a pin.
    let s = Stack::new()
        .pin("density")
        .unwrap()
        .set(Source::Preference, "density", "spacious")
        .unwrap();
    assert_eq!(s.resolve("density").unwrap().value, "comfortable");
}

/// Meta of a pinned accessibility setting says it is pinned and how, the same for every person,
/// and names no person's value, nor whether they stated one.
#[test]
fn meta_of_a_pinned_setting_names_no_persons_value() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(
        &kernel,
        &person(ALICE),
        ALICE,
        "motion reduce\ntheme high-contrast",
    )
    .unwrap();
    let base = Stack::new()
        .set(Source::Host, "theme", "dark")
        .unwrap()
        .pin("theme")
        .unwrap()
        .pin("motion")
        .unwrap();
    let meta = |who: &str, name: &str| {
        let scope = prefs
            .scope(who, &base, &format!("urn:demo:space:screen:person:{who}"))
            .unwrap();
        String::from_utf8(setting_in(&kernel, scope, name, Verb::Meta).bytes).unwrap()
    };
    for name in ["motion", "theme"] {
        let a = meta(ALICE, name);
        let b = meta(BOB, name);
        assert_eq!(a, b, "{name}");
        assert!(a.contains("Pinned"), "{a}");
        assert!(a.contains("a person's own stated value"), "{a}");
        assert!(!a.contains("reduce") && !a.contains("high-contrast"), "{a}");
        assert!(!a.contains("preference."), "{a}");
    }
    // And the value itself is the person's.
    let scope = prefs
        .scope(
            ALICE,
            &base,
            &format!("urn:demo:space:screen:person:{ALICE}"),
        )
        .unwrap();
    let r = req(Verb::Source, &format!("{}theme", setting::PREFIX));
    let got = block_on(kernel.issue_in(r, &person(ALICE), scope)).unwrap();
    assert_eq!(got.bytes, b"high-contrast");
}

/// Each of the four new settings has a row in the generated support matrix, saying for every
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

/// Contrast is asked for through the theme (`high-contrast`), never a setting of its own
/// (decided 2026-12-23): no stack, preference or profile names it.
#[test]
fn contrast_is_no_setting_and_is_asked_for_through_the_theme() {
    assert!(!setting::is_setting("contrast"));
    assert!(!preference::settable("contrast"));
    assert!(Stack::new().set(Source::Host, "contrast", "more").is_err());
    assert!(preference::parse_body(b"contrast more", None).is_err());
    for (name, text) in preference::PROFILES {
        assert!(!text.contains("contrast"), "{name}");
    }
    assert!(ikigai_ui::THEMES.contains(&"high-contrast"));
    let stated = preference::parse_body(b"theme high-contrast", None).unwrap();
    assert_eq!(
        stated.get("theme").map(String::as_str),
        Some("high-contrast")
    );
    let kernel = host(&Preferences::new());
    assert!(common::source(&kernel, &format!("{}contrast", setting::PREFIX)).is_err());
}

/// A refused write cuts nothing (ledger #5203, rework 3 point 4): the kernel cuts a write's
/// target whenever its endpoint ran, unless the endpoint says it wrote nothing. Bob's Sink and
/// Delete at Alice's name, and Alice's own refused body, leave Alice's cached page in place.
#[test]
fn a_refused_write_never_cuts_another_persons_cache() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let (alice, bob) = (person(ALICE), person(BOB));
    sink(&kernel, &alice, ALICE, "motion reduce").unwrap();
    let scope = prefs
        .scope(
            ALICE,
            &Stack::new(),
            &format!("urn:demo:space:screen:person:{ALICE}"),
        )
        .unwrap();
    let face = || req(Verb::Source, "urn:iki:ui:face:screen:plain");
    let motion = || req(Verb::Source, &format!("{}motion", setting::PREFIX));
    let warm = || {
        block_on(kernel.issue_in(face(), &alice, scope.clone())).unwrap();
        block_on(kernel.issue_in(motion(), &alice, scope.clone())).unwrap();
        assert!(kernel.is_cached_in(&face(), &alice, &scope));
        assert!(kernel.is_cached_in(&motion(), &alice, &scope));
    };
    let still = |what: &str| {
        assert!(
            kernel.is_cached_in(&face(), &alice, &scope),
            "{what}: the page"
        );
        assert!(
            kernel.is_cached_in(&motion(), &alice, &scope),
            "{what}: the setting"
        );
    };
    warm();
    assert!(matches!(
        sink(&kernel, &bob, ALICE, "motion auto"),
        Err(Error::NotFound(_))
    ));
    still("Bob's Sink");
    let del = issue(
        &kernel,
        req(Verb::Delete, &preference::name(ALICE).unwrap()),
        &bob,
    );
    assert!(matches!(del, Err(Error::NotFound(_))), "{del:?}");
    still("Bob's Delete");
    assert!(sink(&kernel, &alice, ALICE, "motion sideways").is_err());
    still("Alice's refused body");
    sink(&kernel, &alice, ALICE, "").unwrap();
    still("Alice's empty body, which changes nothing");
    // A write that stores is still cut.
    sink(&kernel, &alice, ALICE, "motion auto").unwrap();
    assert!(!kernel.is_cached_in(&face(), &alice, &scope));
}

/// A space is named by its id alone and answers cacheably, so two spaces with one id and
/// different bases serve each other's values (said on `Stack::space` and `Preferences::space`).
/// A host therefore injects a request's explicit values as a second, UNNAMED space ahead of the
/// person's: a value given once is never served to a later request without it. It never binds an
/// accessibility setting the person stated, nor one the host pins.
#[test]
fn request_values_ride_an_unnamed_space_and_are_never_served_to_a_later_request() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let alice = person(ALICE);
    sink(&kernel, &alice, ALICE, "spacing wide").unwrap();
    let id = format!("urn:demo:space:screen:person:{ALICE}");
    let base = Stack::new().pin("target-size").unwrap();
    let read = |scope: Scope, name: &str| {
        let r = req(Verb::Source, &format!("{}{name}", setting::PREFIX));
        block_on(kernel.issue_in(r, &alice, scope)).unwrap().bytes
    };
    let person_scope = || prefs.scope(ALICE, &base, &id).unwrap();
    let with_request = |values: &[(&str, &str)]| {
        person_scope().with(Arc::new(prefs.request_space(ALICE, &base, values).unwrap()))
    };
    // The person stated `spacing`: the request's value never overrides it.
    assert_eq!(
        read(with_request(&[("spacing", "normal")]), "spacing"),
        b"wide"
    );
    // The same through `setting::request_space` over the person's layered stack.
    let layered = prefs.stack(ALICE, base.clone());
    let scope = person_scope().with(Arc::new(
        setting::request_space(&layered, &[("spacing", "normal")]).unwrap(),
    ));
    assert_eq!(read(scope, "spacing"), b"wide");
    // A setting the person did not state: the request fills it.
    assert_eq!(
        read(with_request(&[("motion", "reduce")]), "motion"),
        b"reduce"
    );
    // The next request, without it, rebuilt as a host does per request: the default.
    assert_eq!(read(person_scope(), "motion"), b"auto");
    // And again with it, then without: never the request's value.
    assert_eq!(
        read(with_request(&[("motion", "reduce")]), "motion"),
        b"reduce"
    );
    assert_eq!(read(person_scope(), "motion"), b"auto");
    // A pin ignores the request: the request space does not bind it.
    assert_eq!(
        read(with_request(&[("target-size", "large")]), "target-size"),
        b"standard"
    );
    // Refused, naming the setting and never the value.
    let Err(err) = setting::request_space(&base, &[("motion", "sideways")]) else {
        panic!("an out-of-list value is refused");
    };
    assert!(!err.to_string().contains("sideways"), "{err}");

    // What the docs warn of: request values put into the BASE of a named space with the same id
    // are served to a later request whose base has none. That is why they ride an unnamed space.
    let wrong = Stack::new()
        .set(Source::Request, "density", "compact")
        .unwrap();
    let first = prefs.scope(ALICE, &wrong, &id).unwrap();
    assert_eq!(read(first, "density"), b"compact");
    let later = prefs.scope(ALICE, &Stack::new(), &id).unwrap();
    assert_eq!(
        read(later, "density"),
        b"compact",
        "served from the first space's entry"
    );
}

/// Bob's capability in Alice's scope (a host's mistake) reads the base stack, never Alice's
/// values, and never her cache entry.
#[test]
fn another_persons_capability_in_a_persons_scope_gets_the_base() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let (alice, bob) = (person(ALICE), person(BOB));
    sink(&kernel, &alice, ALICE, "motion reduce\ntheme dark").unwrap();
    let base = Stack::new().set(Source::Host, "theme", "light").unwrap();
    let scope = prefs
        .scope(
            ALICE,
            &base,
            &format!("urn:demo:space:screen:person:{ALICE}"),
        )
        .unwrap();
    let read = |cap: &Capability, name: &str| {
        let r = req(Verb::Source, &format!("{}{name}", setting::PREFIX));
        block_on(kernel.issue_in(r, cap, scope.clone()))
            .unwrap()
            .bytes
    };
    assert_eq!(read(&alice, "motion"), b"reduce");
    assert_eq!(read(&alice, "theme"), b"dark");
    // Bob, after Alice's answers are cached: the base's values.
    assert_eq!(read(&bob, "motion"), b"auto");
    assert_eq!(read(&bob, "theme"), b"light");
    // Root acts as everyone, so it reads Alice's (the module doc says the host's root reads
    // every preference).
    assert_eq!(read(&Capability::root(), "motion"), b"reduce");
}

/// Decided 2026-12-23: for an accessibility setting, neither a host's pin nor an explicit value in
/// the request overrides a value the person stated (a stored pair, `auto` included, or their
/// profile's value). A request value fills such a setting only where the person stated none.
/// Every other setting still follows the request.
#[test]
fn a_request_never_overrides_a_persons_accessibility_value() {
    let id = format!("urn:demo:space:screen:person:{ALICE}");
    // For each setting: a value to state, a different one the request gives.
    let cases = [
        ("motion", "reduce", "full"),
        ("text-scale", "150", "200"),
        ("spacing", "wide", "normal"),
        ("target-size", "large", "standard"),
        ("theme", "dark", "light"),
    ];
    for (name, _, _) in cases {
        assert!(setting::is_accessibility(name), "{name}");
    }
    for (name, mine, theirs) in cases {
        let default = setting::default_of(name).unwrap();
        // What the person states: a stored pair, their stated default (`auto` for motion and
        // theme), and the profile that gives this setting (no profile gives `theme`).
        let profile = preference::PROFILES.iter().map(|(p, _)| *p).find(|p| {
            preference::profile(p)
                .unwrap()
                .iter()
                .any(|(s, _)| *s == name)
        });
        let mut stated = vec![
            (format!("{name} {mine}"), mine),
            (format!("{name} {default}"), default),
        ];
        if let Some(p) = profile {
            let given = preference::profile(p)
                .unwrap()
                .into_iter()
                .find(|(s, _)| *s == name)
                .unwrap()
                .1;
            stated.push((format!("profile {p}"), given));
        } else {
            assert_eq!(name, "theme", "every new setting has a profile giving it");
        }
        for (body, expected) in stated {
            let request = if expected == theirs { mine } else { theirs };
            let prefs = Preferences::new();
            let kernel = host(&prefs);
            let alice = person(ALICE);
            sink(&kernel, &alice, ALICE, &body).unwrap();
            let layered = prefs.stack(ALICE, Stack::new());
            assert!(layered.states(Source::Preference, name), "{body}");
            // A `Source::Request` value in the stack.
            let r = layered
                .clone()
                .set(Source::Request, name, request)
                .unwrap()
                .resolve(name)
                .unwrap();
            assert_eq!(
                (r.value.as_str(), r.source),
                (expected, Source::Preference),
                "{body}: the stack"
            );
            // A `request_space` value, both ways a host builds it.
            for space in [
                prefs
                    .request_space(ALICE, &Stack::new(), &[(name, request)])
                    .unwrap(),
                setting::request_space(&layered, &[(name, request)]).unwrap(),
            ] {
                let scope = prefs
                    .scope(ALICE, &Stack::new(), &id)
                    .unwrap()
                    .with(Arc::new(space));
                let r = req(Verb::Source, &format!("{}{name}", setting::PREFIX));
                let got = block_on(kernel.issue_in(r, &alice, scope)).unwrap().bytes;
                assert_eq!(got, expected.as_bytes(), "{body}: the request space");
            }
        }
        // Unstated: the request fills it, in the stack and through the request space.
        let prefs = Preferences::new();
        let kernel = host(&prefs);
        let alice = person(ALICE);
        sink(
            &kernel,
            &alice,
            ALICE,
            if name == "theme" {
                "motion reduce"
            } else {
                "theme dark"
            },
        )
        .unwrap();
        let layered = prefs.stack(ALICE, Stack::new());
        assert!(!layered.states(Source::Preference, name), "{name}");
        let r = layered
            .set(Source::Request, name, theirs)
            .unwrap()
            .resolve(name)
            .unwrap();
        assert_eq!(
            (r.value.as_str(), r.source),
            (theirs, Source::Request),
            "{name}"
        );
        let scope = prefs
            .scope(ALICE, &Stack::new(), &id)
            .unwrap()
            .with(Arc::new(
                prefs
                    .request_space(ALICE, &Stack::new(), &[(name, theirs)])
                    .unwrap(),
            ));
        let r = req(Verb::Source, &format!("{}{name}", setting::PREFIX));
        let got = block_on(kernel.issue_in(r, &alice, scope)).unwrap().bytes;
        assert_eq!(
            got,
            theirs.as_bytes(),
            "{name}: unstated, the request fills it"
        );
    }

    // `density` is no accessibility setting: the request still wins over every other source.
    assert!(!setting::is_accessibility("density"));
    let r = Stack::new()
        .set(Source::Preference, "density", "compact")
        .unwrap()
        .set(Source::Request, "density", "spacious")
        .unwrap()
        .resolve("density")
        .unwrap();
    assert_eq!((r.value.as_str(), r.source), ("spacious", Source::Request));
    let base = Stack::new()
        .set(Source::Preference, "density", "compact")
        .unwrap();
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    let scope = prefs.scope(ALICE, &base, &id).unwrap().with(Arc::new(
        setting::request_space(&base, &[("density", "spacious")]).unwrap(),
    ));
    let r = req(Verb::Source, &format!("{}density", setting::PREFIX));
    let got = block_on(kernel.issue_in(r, &person(ALICE), scope))
        .unwrap()
        .bytes;
    assert_eq!(got, b"spacious");
}
