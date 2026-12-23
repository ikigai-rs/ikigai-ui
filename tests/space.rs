//! A screen is a space (ledger #3361): settings answered by the space a screen runs in, regions
//! that narrow what their children reach, and write-only fields.
mod common;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation, Iri, Kernel,
    ReprType, Representation, Request, Scope, Verb,
};
use ikigai_ui::{model, setting};

const SECRET: &str = "4111 1111 1111 1111";
const SCOPE: &str = "urn:cap:demo:card:read";

fn model_endpoint(id: &'static str, body: serde_json::Value) -> FnEndpoint {
    let bytes = serde_json::to_vec(&body).unwrap();
    FnEndpoint::new(id, move |_: &Invocation<'_>| {
        Ok(Representation::new(ReprType::new(model::MEDIA_TYPE), bytes.clone()).cacheable())
    })
    .with_description(
        Description::new(id)
            .title(id)
            .summary("A test model.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(model::MEDIA_TYPE),
    )
}

/// The card number, readable only under [`SCOPE`]; `reached` counts every entry.
fn card(reached: Arc<AtomicU32>) -> FnEndpoint {
    let bytes = serde_json::to_vec(&serde_json::json!({
        "kind": "text", "properties": {"content": SECRET}
    }))
    .unwrap();
    FnEndpoint::new("demo-card", move |inv: &Invocation<'_>| {
        reached.fetch_add(1, Ordering::SeqCst);
        if !inv.capability.allows(SCOPE) {
            return Err(Error::Denied(format!("{SCOPE} is needed").into()));
        }
        Ok(Representation::new(ReprType::new(model::MEDIA_TYPE), bytes.clone()).cacheable())
    })
    .with_description(
        Description::new("demo-card")
            .title("A card number")
            .summary("Sensitive.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(model::MEDIA_TYPE),
    )
}

fn reference(iri: &str, fallback: &str) -> serde_json::Value {
    serde_json::json!({"kind": "reference", "properties": {"resource": iri, "fallback": fallback}})
}

/// `urn:demo:ui:element:name:peek`: an element whose expansion references the card.
fn peek() -> FnEndpoint {
    let bytes = serde_json::to_vec(&serde_json::json!({
        "arguments": [],
        "expansion": {"kind": "group", "properties": {"label": "Peek"}, "children": [
            reference("urn:demo:card", "Peek withheld")
        ]}
    }))
    .unwrap();
    FnEndpoint::new("demo-peek", move |_: &Invocation<'_>| {
        Ok(Representation::new(ReprType::new("application/json"), bytes.clone()).cacheable())
    })
    .with_description(
        Description::new("demo-peek")
            .title("A peeking element")
            .summary("An element whose expansion reads the card.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output("application/json"),
    )
}

const PEEK: &str = "urn:demo:ui:element:name:peek";

fn host(screens: Vec<(&'static str, serde_json::Value)>, reached: Arc<AtomicU32>) -> Kernel {
    let mut space = EndpointSpace::new()
        .bind(Exact::new("urn:demo:card"), card(reached))
        .bind(Exact::new(PEEK), peek())
        .bind(
            Exact::new("urn:demo:greeting"),
            model_endpoint(
                "greeting",
                serde_json::json!({"kind": "text", "properties": {"content": "Hello"}}),
            ),
        );
    for (name, body) in screens {
        space = space.bind(
            Exact::new(format!("urn:iki:ui:screen:name:{name}")),
            model_endpoint("screen", body),
        );
    }
    common::host_with(None, vec![Arc::new(space)])
}

fn face(kernel: &Kernel, iri: &str, capability: &Capability) -> Result<Representation, Error> {
    block_on(kernel.issue(
        Request::new(Verb::Source, Iri::parse(iri).unwrap()),
        capability,
    ))
}

fn plain_screen() -> serde_json::Value {
    serde_json::json!({"kind": "group", "properties": {"label": "Plain"}, "children": [
        {"kind": "heading", "properties": {"content": "Plain", "level": 1}},
        {"kind": "table", "properties": {"caption": "T"}, "children": [
            {"kind": "group", "properties": {"label": "r"}, "children": [
                {"kind": "text", "properties": {"content": "cell"}}
            ]}
        ]}
    ]})
}

// --- settings ----------------------------------------------------------------------------

#[test]
fn settings_default_in_the_root_and_a_screen_space_answers_ahead_of_it() {
    let kernel = host(vec![("plain", plain_screen())], Arc::default());
    for (name, default) in setting::DEFAULTS {
        let rep = common::source(&kernel, &format!("{}{name}", setting::PREFIX)).unwrap();
        assert_eq!(rep.bytes, default.as_bytes(), "{name}");
    }
    assert!(matches!(
        common::source(&kernel, "urn:iki:ui:setting:name:colour"),
        Err(Error::NotFound(_))
    ));
    let scope = setting::scope("urn:demo:space:screen:dark", &[("theme", "dark")]).unwrap();
    let theme = Request::new(
        Verb::Source,
        Iri::parse("urn:iki:ui:setting:name:theme").unwrap(),
    );
    let rep = block_on(kernel.issue_in(theme, &Capability::root(), scope)).unwrap();
    assert_eq!(rep.bytes, b"dark");

    // A screen space is checked when the host builds it.
    assert!(setting::screen_space("urn:demo:s", &[("colour", "red")]).is_err());
    assert!(setting::screen_space("urn:demo:s", &[("theme", "a"), ("theme", "b")]).is_err());
    assert!(setting::screen_space("urn:demo:s", &[("theme", "")]).is_err());
    assert!(setting::screen_space("not an iri", &[]).is_err());
}

#[test]
fn the_screen_face_reads_its_target_from_the_screen_space_and_each_space_caches_apart() {
    let kernel = host(vec![("plain", plain_screen())], Arc::default());
    let root = Capability::root();
    let request = || {
        Request::new(
            Verb::Source,
            Iri::parse("urn:iki:ui:face:screen:plain").unwrap(),
        )
    };
    let html = setting::scope("urn:demo:space:screen:html", &[("target", "html")]).unwrap();
    let gpui = setting::scope("urn:demo:space:screen:gpui", &[("target", "gpui")]).unwrap();

    let in_html = block_on(kernel.issue_in(request(), &root, html.clone())).unwrap();
    let in_gpui = block_on(kernel.issue_in(request(), &root, gpui.clone())).unwrap();
    // Each is the face its target's name gives.
    let by_name = |t: &str| {
        common::source(&kernel, &format!("urn:iki:ui:face:target:{t}:screen:plain"))
            .unwrap()
            .bytes
    };
    assert_eq!(in_html.bytes, by_name("html"));
    assert_eq!(in_gpui.bytes, by_name("gpui"));
    assert_ne!(
        in_html.bytes, in_gpui.bytes,
        "the two targets project apart"
    );

    // Two screen spaces, two cache entries, neither served to the other or to the root.
    assert!(kernel.is_cached_in(&request(), &root, &html));
    assert!(kernel.is_cached_in(&request(), &root, &gpui));
    let again = block_on(kernel.issue_in(request(), &root, gpui.clone())).unwrap();
    assert_eq!(again.bytes, in_gpui.bytes);
    // With no screen space, the root's default target (html) answers, under its own key.
    let plain = block_on(kernel.issue(request(), &root)).unwrap();
    assert_eq!(plain.bytes, in_html.bytes);
    assert!(kernel.is_cached_in(&request(), &root, &Scope::empty()));
    // Each entry stays keyed on the capability's fingerprint too.
    let other = Capability::scoped(["urn:cap:demo:other"]);
    assert!(!kernel.is_cached_in(&request(), &other, &gpui));
}

#[test]
fn a_screen_space_naming_no_target_is_refused() {
    let kernel = host(vec![("plain", plain_screen())], Arc::default());
    let scope = setting::scope("urn:demo:space:screen:svg", &[("target", "svg")]).unwrap();
    let request = Request::new(
        Verb::Source,
        Iri::parse("urn:iki:ui:face:screen:plain").unwrap(),
    );
    let err = block_on(kernel.issue_in(request, &Capability::root(), scope)).unwrap_err();
    assert!(matches!(err, Error::NotFound(_)), "{err}");
}

// --- regions -----------------------------------------------------------------------------

fn region(
    allow: &str,
    scopes: Option<&str>,
    children: Vec<serde_json::Value>,
) -> serde_json::Value {
    let mut properties = serde_json::json!({"label": "Payment"});
    if !allow.is_empty() {
        properties["allow"] = allow.into();
    }
    if let Some(s) = scopes {
        properties["scopes"] = s.into();
    }
    serde_json::json!({"kind": "region", "properties": properties, "children": children})
}

fn screen(children: Vec<serde_json::Value>) -> serde_json::Value {
    serde_json::json!({"kind": "group", "properties": {"label": "Account"}, "children": children})
}

fn element(kind: &str) -> serde_json::Value {
    serde_json::json!({"kind": kind, "properties": {"fallback": "A peek"}})
}

#[test]
fn a_custom_element_inside_a_region_is_refused_when_it_reads_outside_it() {
    let reached = Arc::new(AtomicU32::new(0));
    let kernel = host(
        vec![
            // The element outside every region: it reads the card under the caller's grant.
            ("open", screen(vec![element(PEEK)])),
            // The same element inside a region that allows its definition but not the card.
            (
                "narrow",
                screen(vec![region(PEEK, None, vec![element(PEEK)])]),
            ),
            // A region that allows the card too.
            (
                "allowed",
                screen(vec![region(
                    &format!("{PEEK} urn:demo:card"),
                    None,
                    vec![element(PEEK)],
                )]),
            ),
        ],
        reached.clone(),
    );
    let wide = Capability::scoped([SCOPE]);

    let open = face(&kernel, "urn:iki:ui:face:target:html:screen:open", &wide).unwrap();
    assert!(String::from_utf8_lossy(&open.bytes).contains(SECRET));

    let before = reached.load(Ordering::SeqCst);
    // Even under ROOT authority: the card is not in the region's space, so it is unresolvable
    // there, and the card's endpoint is never entered.
    for capability in [&wide, &Capability::root()] {
        let err = face(
            &kernel,
            "urn:iki:ui:face:target:html:screen:narrow",
            capability,
        )
        .unwrap_err();
        assert!(
            matches!(&err, Error::Unresolved(t) if t.as_str() == "urn:demo:card"),
            "{err}"
        );
        // The html face composes the same way.
        let err = face(&kernel, "urn:iki:ui:html:screen:narrow", capability).unwrap_err();
        assert!(matches!(err, Error::Unresolved(_)), "{err}");
    }
    assert_eq!(
        reached.load(Ordering::SeqCst),
        before,
        "the card was never entered"
    );

    // Allowed, it resolves under the caller's grant, and the region becomes its group.
    let allowed = face(&kernel, "urn:iki:ui:face:target:html:screen:allowed", &wide).unwrap();
    let node = model::parse(&allowed.bytes).unwrap();
    assert_eq!(node.children[0].kind, "group");
    assert_eq!(
        node.children[0].properties["label"],
        model::Value::Text("Payment".into())
    );
    assert!(String::from_utf8_lossy(&allowed.bytes).contains(SECRET));
}

#[test]
fn an_element_definition_outside_a_region_is_unresolved_inside_it() {
    let kernel = host(
        vec![(
            "bare",
            screen(vec![region("urn:demo:greeting", None, vec![element(PEEK)])]),
        )],
        Arc::default(),
    );
    let err = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:bare",
        &Capability::root(),
    )
    .unwrap_err();
    assert!(
        matches!(&err, Error::Unresolved(t) if t.as_str() == PEEK),
        "{err}"
    );
}

#[test]
fn a_region_reads_under_its_attenuated_scopes_and_withholds_what_they_do_not_grant() {
    let kernel = host(
        vec![
            (
                "scoped",
                screen(vec![region(
                    "urn:demo:card urn:demo:greeting",
                    Some("urn:cap:demo:greeting:read"),
                    vec![
                        reference("urn:demo:greeting", "No greeting"),
                        reference("urn:demo:card", "Card number withheld"),
                    ],
                )]),
            ),
            (
                "granted",
                screen(vec![region(
                    "urn:demo:card",
                    Some(SCOPE),
                    vec![reference("urn:demo:card", "Card number withheld")],
                )]),
            ),
        ],
        Arc::default(),
    );
    // The caller holds the card's scope, but the region names only the greeting's: inside it
    // the card is withheld, and nothing of it is in the bytes.
    let wide = Capability::scoped([SCOPE, "urn:cap:demo:greeting:read"]);
    let scoped = face(&kernel, "urn:iki:ui:face:target:html:screen:scoped", &wide).unwrap();
    let text = String::from_utf8_lossy(&scoped.bytes);
    assert!(
        text.contains("Hello") && text.contains("Card number withheld"),
        "{text}"
    );
    assert!(!text.contains(SECRET), "{text}");
    let request = Request::new(
        Verb::Source,
        Iri::parse("urn:iki:ui:face:target:html:screen:scoped").unwrap(),
    );
    assert!(
        !kernel.is_cached(&request, &wide),
        "a face that withheld is not cached"
    );

    // A region whose scopes the caller holds reads under them.
    let granted = face(&kernel, "urn:iki:ui:face:target:html:screen:granted", &wide).unwrap();
    assert!(String::from_utf8_lossy(&granted.bytes).contains(SECRET));
    // Asking for a scope the caller lacks does not bring it.
    let narrow = Capability::scoped(["urn:cap:demo:other"]);
    let none = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:granted",
        &narrow,
    )
    .unwrap();
    assert!(!String::from_utf8_lossy(&none.bytes).contains(SECRET));
}

#[test]
fn a_region_inherits_the_screen_settings_and_nests_bounded() {
    // A screen that references the target setting's model would be odd; read the setting
    // through a reference-free route instead: a region allowing nothing still sees the
    // settings, because the face reads them for it.
    let mut inner = region(
        "",
        None,
        vec![serde_json::json!({"kind": "text", "properties": {"content": "deep"}})],
    );
    for _ in 0..ikigai_ui::region::MAX_DEPTH {
        inner = region("", None, vec![inner]);
    }
    let kernel = host(
        vec![
            (
                "one",
                screen(vec![region(
                    "",
                    None,
                    vec![serde_json::json!({"kind": "text", "properties": {"content": "inside"}})],
                )]),
            ),
            ("deep", screen(vec![inner])),
        ],
        Arc::default(),
    );
    let one = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:one",
        &Capability::root(),
    )
    .unwrap();
    assert!(String::from_utf8_lossy(&one.bytes).contains("inside"));
    // Composed twice, the same region is the same narrowed space: cached.
    let request = Request::new(
        Verb::Source,
        Iri::parse("urn:iki:ui:face:target:html:screen:one").unwrap(),
    );
    assert!(kernel.is_cached(&request, &Capability::root()));
    let err = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:deep",
        &Capability::root(),
    )
    .unwrap_err();
    assert!(matches!(err, Error::InvalidArgument { .. }), "{err}");
}

/// A region passes inside the settings a screen runs under (`setting::NAMES`) and no more:
/// every name it passes is read when the region is composed, so each one is a name the
/// screen's cache entry hangs from. The accessibility settings (ledger #5203) are read by the
/// setting stack and the preferences screen, not inside a region; passing them too added five
/// dependency edges to every narrowed composition, and the kernel debugger's cache pane, which
/// lists those edges, went past its SPARQL time budget on the macOS runner.
#[test]
fn a_region_hangs_from_the_screen_settings_and_not_the_accessibility_settings() {
    let kernel = host(
        vec![(
            "one",
            screen(vec![region(
                "",
                None,
                vec![serde_json::json!({"kind": "text", "properties": {"content": "inside"}})],
            )]),
        )],
        Arc::default(),
    );
    let iri = "urn:iki:ui:face:target:html:screen:one";
    let request = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    face(&kernel, iri, &Capability::root()).unwrap();
    assert!(kernel.is_cached(&request, &Capability::root()));
    for (name, _, _) in ikigai_ui::setting::ACCESS {
        kernel.cut(format!("{}{name}", ikigai_ui::setting::PREFIX).as_str());
        assert!(
            kernel.is_cached(&request, &Capability::root()),
            "a region screen hangs from the {name} setting"
        );
    }
    kernel.cut(format!("{}theme", ikigai_ui::setting::PREFIX).as_str());
    assert!(
        !kernel.is_cached(&request, &Capability::root()),
        "a region screen no longer hangs from the theme it reads"
    );
}

#[test]
fn regions_are_validated() {
    let bad = [
        serde_json::json!({"kind": "region", "properties": {"allow": "urn:a"}}),
        serde_json::json!({"kind": "region", "properties": {"label": "R", "allow": "not-an-iri"}}),
        serde_json::json!({"kind": "region", "properties": {"label": "R", "scopes": " "}}),
        serde_json::json!({"kind": "region", "properties": {"label": "R", "content": "x"}}),
        serde_json::json!({"kind": "region", "properties": {"label": "R"},
            "replacement": {"kind": "text", "properties": {"content": "x"}}}),
        serde_json::json!({"kind": "region", "properties": {"label": "R", "allow":
            (0..=ikigai_ui::region::MAX_ALLOW).map(|i| format!("urn:a:{i}")).collect::<Vec<_>>().join(" ")}}),
    ];
    for node in bad {
        let bytes = serde_json::to_vec(&node).unwrap();
        assert!(
            matches!(model::parse(&bytes), Err(Error::InvalidArgument { .. })),
            "{node}"
        );
    }
}

// --- write-only fields -------------------------------------------------------------------

#[test]
fn a_write_only_field_sinks_to_its_own_resource_and_holds_no_value() {
    let field = serde_json::json!({"kind": "field", "properties": {
        "label": "Card number", "name": "card", "resource": "urn:demo:card"
    }});
    let kernel = host(
        vec![
            ("pay", screen(vec![field.clone()])),
            (
                "nested",
                screen(vec![
                    serde_json::json!({"kind": "form", "properties": {"label": "F"}, "children": [field.clone()]}),
                ]),
            ),
        ],
        Arc::default(),
    );
    let wide = Capability::scoped([SCOPE]);
    let rep = face(&kernel, "urn:iki:ui:face:target:html:screen:pay", &wide).unwrap();
    let node = model::parse(&rep.bytes).unwrap();
    let form = &node.children[0];
    assert_eq!(form.kind, "form");
    assert_eq!(
        form.properties["resource"],
        model::Value::Text("urn:demo:card".into())
    );
    assert_eq!(form.properties["verb"], model::Value::Text("sink".into()));
    assert_eq!(form.children[0].kind, "field");
    assert_eq!(
        form.children[0].properties["input"],
        model::Value::Text("password".into())
    );
    assert!(!form.children[0].properties.contains_key("value"));
    assert_eq!(form.children[1].kind, "button");
    // Its resource is never read: the card's number is not in the screen, even under a grant
    // that may read it.
    assert!(!String::from_utf8_lossy(&rep.bytes).contains(SECRET));

    // In html: its own form, posting to the resource through the submit rule, no value.
    let html = face(&kernel, "urn:iki:ui:html:screen:pay", &wide).unwrap();
    let html = String::from_utf8(html.bytes).unwrap();
    assert!(
        html.contains("action=\"/resolution/iri/urn%3Ademo%3Acard\""),
        "{html}"
    );
    assert!(html.contains("type=\"password\""), "{html}");
    assert!(html.contains("value=\"\""), "{html}");
    assert!(!html.contains(SECRET), "{html}");

    // One inside another form is refused, and one holding a value is not a model.
    let err = face(&kernel, "urn:iki:ui:face:target:html:screen:nested", &wide).unwrap_err();
    assert!(matches!(err, Error::InvalidArgument { .. }), "{err}");
    let mut valued = field;
    valued["properties"]["value"] = "4111".into();
    assert!(model::parse(&serde_json::to_vec(&valued).unwrap()).is_err());
}

// --- structural shapes and the context ----------------------------------------------------

#[test]
fn the_structural_shapes_and_examples_are_served_and_the_context_names_them() {
    let kernel = host(Vec::new(), Arc::default());
    for structure in &model::STRUCTURES {
        let shape = common::source(
            &kernel,
            &format!("{}{}", model::STRUCTURE_PREFIX, structure.name),
        )
        .unwrap();
        assert_eq!(shape.bytes, structure.shape.as_bytes());
        let example = common::source(
            &kernel,
            &format!("urn:iki:ui:example:structure:{}", structure.name),
        )
        .unwrap();
        let node = model::parse(&example.bytes).unwrap();
        assert_eq!(node.kind, structure.name);
    }
    assert!(matches!(
        common::source(&kernel, "urn:iki:ui:structure:name:script"),
        Err(Error::NotFound(_))
    ));
    let context: serde_json::Value = serde_json::from_str(model::CONTEXT).unwrap();
    assert_eq!(
        context["@context"]["reference"],
        "urn:iki:ui:structure:name:reference"
    );
    assert_eq!(
        context["@context"]["region"],
        "urn:iki:ui:structure:name:region"
    );
    assert_eq!(
        context["@context"]["resource"],
        "urn:iki:ui:property:name:resource"
    );
    assert_eq!(
        context["@context"]["fallback"],
        "urn:iki:ui:property:name:fallback"
    );
}

#[test]
fn an_outline_writes_a_reference_and_a_region() {
    let source = "group label=Account\n  reference resource=urn:demo:card fallback=\"Card withheld\"\n  region label=Payment allow=urn:demo:greeting\n    text content=Inside\n";
    let request = Request::new(
        Verb::Source,
        Iri::parse(ikigai_ui::screen::COMPILER).unwrap(),
    )
    .with_arg(
        "content",
        ikigai_core::ArgRef::Inline(source.as_bytes().to_vec()),
    );
    let kernel = host(Vec::new(), Arc::default());
    let rep = block_on(kernel.issue(request, &Capability::root())).unwrap();
    let node = model::parse(&rep.bytes).unwrap();
    assert_eq!(node.children[0].kind, "reference");
    assert_eq!(node.children[1].kind, "region");
    assert_eq!(node.children[1].children[0].kind, "text");
}

/// A host whose screen `outlined` is the outline `source`, not a model.
fn outlined(source: &'static str, reached: Arc<AtomicU32>) -> Kernel {
    let space = EndpointSpace::new()
        .bind(Exact::new("urn:demo:card"), card(reached))
        .bind(
            Exact::new("urn:iki:ui:screen:name:outlined:source"),
            FnEndpoint::new("outline", move |_: &Invocation<'_>| {
                Ok(
                    Representation::new(ReprType::new("text/plain"), source.as_bytes().to_vec())
                        .cacheable(),
                )
            })
            .with_description(
                Description::new("outline")
                    .title("An outline")
                    .summary("A test outline.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output("text/plain"),
            ),
        );
    common::host_with(
        None,
        vec![Arc::new(space), Arc::new(ikigai_ui::screen::screens())],
    )
}

#[test]
fn an_outline_reference_inside_a_region_does_not_read_outside_it() {
    // A reference LINE is read when the outline compiles, in the screen's space and under the
    // caller's whole grant. Inside a region it would splice what the region may not read.
    let reached = Arc::new(AtomicU32::new(0));
    let kernel = outlined(
        "group label=\"Account\"\n  region label=\"Payment\" allow=\"urn:demo:greeting\"\n    urn:demo:card\n",
        reached.clone(),
    );
    let wide = Capability::scoped([SCOPE]);
    for capability in [&wide, &Capability::root()] {
        let face = face(
            &kernel,
            "urn:iki:ui:face:target:html:screen:outlined",
            capability,
        );
        if let Ok(rep) = &face {
            assert!(
                !String::from_utf8_lossy(&rep.bytes).contains(SECRET),
                "the region's interior read the card outside it"
            );
        }
        assert!(
            matches!(face, Err(Error::InvalidArgument { .. })),
            "{face:?}"
        );
    }
    assert_eq!(
        reached.load(Ordering::SeqCst),
        0,
        "the card was never entered"
    );
    // The s-expression front end compiles through the same step.
    let datum = "(group :label \"Account\" (region :label \"Payment\" :allow \"urn:demo:greeting\" (urn:demo:card)))";
    let request = Request::new(
        Verb::Source,
        Iri::parse(ikigai_ui::sexpr::COMPILER).unwrap(),
    )
    .with_arg(
        "content",
        ikigai_core::ArgRef::Inline(datum.as_bytes().to_vec()),
    );
    let err = block_on(kernel.issue(request, &Capability::root())).unwrap_err();
    assert!(matches!(err, Error::InvalidArgument { .. }), "{err}");
    assert_eq!(
        reached.load(Ordering::SeqCst),
        0,
        "the card was never entered"
    );

    // Under scopes that do not grant the card, it is not read under the caller's grant either.
    let kernel = outlined(
        "group label=\"Account\"\n  region label=\"Payment\" allow=\"urn:demo:card\" scopes=\"urn:cap:demo:other\"\n    urn:demo:card\n",
        Arc::default(),
    );
    let face = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:outlined",
        &wide,
    );
    if let Ok(rep) = &face {
        assert!(!String::from_utf8_lossy(&rep.bytes).contains(SECRET));
    }
}

// --- audit (ledger #3525, part A) --------------------------------------------------------

#[test]
fn a_host_corridor_name_is_not_read_inside_a_region_that_does_not_allow_it() {
    // A host serves the screen in a scope whose corridor binds more than the settings: the
    // card. A region that allows only the greeting must not reach it.
    let reached = Arc::new(AtomicU32::new(0));
    let kernel = host(
        vec![(
            "corridor",
            screen(vec![region(
                "urn:demo:greeting",
                Some("urn:cap:demo:greeting:read"),
                vec![reference("urn:demo:card", "Card number withheld")],
            )]),
        )],
        Arc::default(),
    );
    let corridor = EndpointSpace::new().bind(Exact::new("urn:demo:card"), card(reached.clone()));
    let scope = Scope::empty().with(Arc::new(corridor));
    let request = Request::new(
        Verb::Source,
        Iri::parse("urn:iki:ui:face:target:html:screen:corridor").unwrap(),
    );
    let wide = Capability::scoped([SCOPE, "urn:cap:demo:greeting:read"]);
    let face = block_on(kernel.issue_in(request, &wide, scope));
    if let Ok(rep) = &face {
        assert!(
            !String::from_utf8_lossy(&rep.bytes).contains(SECRET),
            "the region read the card through the host's corridor"
        );
    }
    assert_eq!(
        reached.load(Ordering::SeqCst),
        0,
        "the card was never entered"
    );
}

#[test]
fn a_name_a_host_corridor_answers_inside_a_region_is_read_under_the_region_scopes() {
    // The region allows the card but names scopes that do not grant it; the host's corridor
    // answers the card ahead of the region's space, and must see the attenuated grant.
    let reached = Arc::new(AtomicU32::new(0));
    let kernel = host(
        vec![(
            "corridor",
            screen(vec![region(
                "urn:demo:card",
                Some("urn:cap:demo:other"),
                vec![reference("urn:demo:card", "Card number withheld")],
            )]),
        )],
        Arc::default(),
    );
    let corridor = EndpointSpace::new().bind(Exact::new("urn:demo:card"), card(reached));
    let scope = Scope::empty().with(Arc::new(corridor));
    let request = Request::new(
        Verb::Source,
        Iri::parse("urn:iki:ui:face:target:html:screen:corridor").unwrap(),
    );
    let wide = Capability::scoped([SCOPE, "urn:cap:demo:other"]);
    let rep = block_on(kernel.issue_in(request, &wide, scope)).unwrap();
    let text = String::from_utf8_lossy(&rep.bytes);
    assert!(!text.contains(SECRET), "{text}");
    assert!(text.contains("Card number withheld"), "{text}");
}

#[test]
fn a_nested_region_reads_only_what_the_outer_allows_under_both_scopes() {
    let kernel = host(
        vec![
            // The inner region allows the card; the outer does not.
            (
                "wider",
                screen(vec![region(
                    "urn:demo:greeting",
                    None,
                    vec![region(
                        "urn:demo:card",
                        None,
                        vec![reference("urn:demo:card", "Card number withheld")],
                    )],
                )]),
            ),
            // Both allow it; the outer's scopes grant it, the inner's do not.
            (
                "narrower",
                screen(vec![region(
                    "urn:demo:card",
                    Some(SCOPE),
                    vec![region(
                        "urn:demo:card",
                        Some("urn:cap:demo:other"),
                        vec![reference("urn:demo:card", "Card number withheld")],
                    )],
                )]),
            ),
        ],
        Arc::default(),
    );
    let wide = Capability::scoped([SCOPE, "urn:cap:demo:other"]);
    let err = face(&kernel, "urn:iki:ui:face:target:html:screen:wider", &wide).unwrap_err();
    assert!(
        matches!(&err, Error::Unresolved(t) if t.as_str() == "urn:demo:card"),
        "{err}"
    );
    let rep = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:narrower",
        &wide,
    )
    .unwrap();
    let text = String::from_utf8_lossy(&rep.bytes);
    assert!(!text.contains(SECRET), "{text}");
    assert!(text.contains("Card number withheld"), "{text}");
}

/// FINDING (ledger #3525, part A), reported, not fixed: a region pre-reads each name it allows
/// in the SCREEN's space, so a generated view it allows (`urn:iki:ui:view:resource:{iri}`)
/// nests into every resource `{iri}`'s data links to, read there under the region's grant
/// (the caller's whole grant when it names no scopes), whether the region allows it or not.
/// Confining a composite name's own reads is a design change to the region's reach; this
/// test is the reproduction, and fails today. Run it with `--ignored`.
#[test]
#[ignore = "ledger #3525 finding: a view a region allows reads linked resources outside it"]
fn a_generated_view_inside_a_region_reads_no_linked_resource_the_region_does_not_allow() {
    fn json(id: &'static str, body: serde_json::Value, gate: Option<&'static str>) -> FnEndpoint {
        let bytes = serde_json::to_vec(&body).unwrap();
        FnEndpoint::new(id, move |inv: &Invocation<'_>| {
            if let Some(g) = gate {
                if !inv.capability.allows(g) {
                    return Err(Error::Denied(format!("{g} is needed").into()));
                }
            }
            Ok(Representation::new(ReprType::new("application/json"), bytes.clone()).cacheable())
        })
        .with_description(
            Description::new(id)
                .title(id)
                .summary("Test data.")
                .verb(Verb::Source)
                .verb(Verb::Meta)
                .output("application/json"),
        )
    }
    let body = serde_json::to_vec(&screen(vec![region(
        "urn:iki:ui:view:resource:urn:demo:profile",
        None,
        vec![reference(
            "urn:iki:ui:view:resource:urn:demo:profile",
            "Profile withheld",
        )],
    )]))
    .unwrap();
    let space = EndpointSpace::new()
        .bind(
            Exact::new("urn:demo:profile"),
            json(
                "profile",
                serde_json::json!({"name": "Ann", "card": {"@id": "urn:demo:wallet"}}),
                None,
            ),
        )
        .bind(
            Exact::new("urn:demo:wallet"),
            json("wallet", serde_json::json!({"number": SECRET}), Some(SCOPE)),
        )
        .bind(
            Exact::new("urn:iki:ui:screen:name:linked"),
            FnEndpoint::new("screen", move |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new(model::MEDIA_TYPE),
                    body.clone(),
                ))
            })
            .with_description(
                Description::new("screen")
                    .title("screen")
                    .summary("A test model.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output(model::MEDIA_TYPE),
            ),
        );
    let kernel = common::host_with(None, vec![Arc::new(space)]);
    let rep = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:linked",
        &Capability::scoped([SCOPE]),
    );
    let text = match &rep {
        Ok(r) => String::from_utf8_lossy(&r.bytes).to_string(),
        Err(e) => format!("ERR {e}"),
    };
    assert!(
        !text.contains(SECRET),
        "the region's view read urn:demo:wallet, which it does not allow"
    );
}

/// Ledger #3536: a face reads a `scene`'s datum after composition, where the region is only a
/// group; so composition holds the datum to the region. Not allowed: refused, never entered.
/// Allowed but not granted by the region's scopes: the scene is its replacement.
#[test]
fn a_scene_inside_a_region_is_held_to_it() {
    const DATUM: &str = "urn:iki:ui:scene:graph:urn:demo:card";
    let scene = serde_json::json!({"kind": "scene", "properties": {"label": "Cards", "datum": DATUM},
        "replacement": {"kind": "text", "properties": {"content": "Scene withheld"}}});
    let reached = Arc::new(AtomicU32::new(0));
    let mut space = EndpointSpace::new().bind(Exact::new(DATUM), card(reached.clone()));
    for (name, body) in [
        (
            "narrow",
            region("urn:demo:greeting", None, vec![scene.clone()]),
        ),
        (
            "scoped",
            region(
                DATUM,
                Some("urn:cap:demo:greeting:read"),
                vec![scene.clone()],
            ),
        ),
    ] {
        space = space.bind(
            Exact::new(format!("urn:iki:ui:screen:name:{name}")),
            model_endpoint("screen", screen(vec![body])),
        );
    }
    // Ahead of the library's own scene endpoint, which would read `urn:demo:card` as a graph.
    let kernel = common::kernel(Arc::new(ikigai_core::Fallback::new(vec![
        Arc::new(space),
        common::root(None, vec![]),
    ])));
    for target in ["html", "gpui"] {
        let err = face(
            &kernel,
            &format!("urn:iki:ui:face:target:{target}:screen:narrow"),
            &Capability::root(),
        )
        .unwrap_err();
        assert!(
            matches!(&err, Error::Unresolved(t) if t.as_str() == DATUM),
            "{err}"
        );
    }
    assert_eq!(reached.load(Ordering::SeqCst), 0, "the datum was entered");
    let scoped = face(
        &kernel,
        "urn:iki:ui:face:target:html:screen:scoped",
        &Capability::scoped([SCOPE]),
    )
    .unwrap();
    let body = String::from_utf8_lossy(&scoped.bytes);
    assert!(!body.contains(DATUM), "{body}");
    assert!(body.contains("Scene withheld"), "{body}");
}
