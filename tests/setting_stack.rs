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
            UriTemplate::parse(&format!("{}{{p}}:name:{{setting}}", preference::PREFIX)).unwrap(),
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
    let r = req(Verb::Sink, &preference::name(who, name))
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
        Source::Config,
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
        assert!(values.contains(&default), "{name}");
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
        req(Verb::Source, &preference::name(ALICE, "motion")),
        &alice,
    )
    .unwrap();
    assert_eq!(mine.bytes, b"reduce");
    // Bob: NotFound for read, write and delete (the endpoint is existence-sensitive), and the
    // error never carries the value.
    let read = issue(
        &kernel,
        req(Verb::Source, &preference::name(ALICE, "motion")),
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
        req(Verb::Delete, &preference::name(ALICE, "motion")),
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
        req(Verb::Delete, &preference::name(ALICE, "motion")),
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
    let root = Capability::root();
    let face = || req(Verb::Source, "urn:iki:ui:face:screen:plain");
    let a = prefs
        .stack(ALICE, Stack::new())
        .scope(&format!("urn:demo:space:screen:person:{ALICE}"))
        .unwrap();
    let b = prefs
        .stack(BOB, Stack::new())
        .scope(&format!("urn:demo:space:screen:person:{BOB}"))
        .unwrap();
    block_on(kernel.issue_in(face(), &root, a.clone())).unwrap();
    assert!(kernel.is_cached_in(&face(), &root, &a));
    assert!(
        !kernel.is_cached_in(&face(), &root, &b),
        "Bob is not served Alice's entry"
    );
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
    let before = prefs.stack(ALICE, Stack::new()).scope(&id).unwrap();
    assert_eq!(
        setting_in(&kernel, before.clone(), "spacing", Verb::Source).bytes,
        b"normal"
    );
    sink(&kernel, &alice, ALICE, "spacing", "wide").unwrap();
    let after = prefs.stack(ALICE, Stack::new()).scope(&id).unwrap();
    assert_eq!(
        setting_in(&kernel, after.clone(), "spacing", Verb::Source).bytes,
        b"wide"
    );
    // A new stack is a new space name, so the page asks afresh rather than hitting the old entry.
    let face = || req(Verb::Source, "urn:iki:ui:face:screen:plain");
    block_on(kernel.issue_in(face(), &Capability::root(), before.clone())).unwrap();
    assert!(!kernel.is_cached_in(&face(), &Capability::root(), &after));
    // The preference itself is re-read after the write.
    let now = issue(
        &kernel,
        req(Verb::Source, &preference::name(ALICE, "spacing")),
        &alice,
    )
    .unwrap();
    assert_eq!(now.bytes, b"wide");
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
        assert!(json.contains(&preference::name(ALICE, name)), "{name}");
        assert!(json.contains(default));
        for v in values {
            assert!(json.contains(v));
        }
    }
    assert_eq!(node.children.len(), setting::ACCESS.len() + 1);
    assert!(node.children.iter().all(|f| f.kind == "form"));
}
