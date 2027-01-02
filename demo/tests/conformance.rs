//! The module recipe over the demo's own endpoints (ledger #3356): ArgSpecs, declared
//! capabilities enforced, no blank nodes. ikigai-ui's own are the root crate's
//! `tests/conformance.rs`; here they are the fixtures the demo's fragments read.

#[path = "../../tests/common/knowledge_conformance.rs"]
mod knowledge_conformance;

use std::sync::Arc;

use ikigai_conformance::{Check, Fixture, Suite};
use ikigai_core::Verb;

#[test]
fn conforms() {
    let store: ikigai_ui_demo::Store = Arc::default();
    store.lock().unwrap().push(ikigai_ui_demo::Submission {
        id: 1,
        ..ikigai_ui_demo::validate(&[
            ("name".into(), "Ada".into()),
            ("email".into(), "ada@example.org".into()),
            ("topic".into(), "question".into()),
            ("message".into(), "Hi".into()),
        ])
        .unwrap()
    });
    let probe = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:lens:name:action-probe"),
        ikigai_core::FnEndpoint::new("test-action-probe", |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(ikigai_core::ReprType::new("application/json"),
                br#"{"renderer":"table","bound":10,"legend":"Probe","actions":{"extend":{"graph":"urn:probe:graph"},"connect":{"graph":"urn:probe:graph"}}}"#.to_vec()).cacheable())
        }).with_description(ikigai_core::Description::new("test-action-probe").title("Probe").summary("Gesture configuration for conformance.").verb(Verb::Source).output("application/json")));
    let atom = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:workspace:person:urn:person:probe:name:probe"),
        ikigai_core::FnEndpoint::new("test-workspace-atom", |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(
                ikigai_core::ReprType::new("application/json"),
                include_bytes!("../../tests/fixtures/workspace/item.json").to_vec(),
            )
            .cacheable())
        })
        .with_description(
            ikigai_core::Description::new("test-workspace-atom")
                .title("A workspace atom")
                .summary("The fixture workspace, for conformance.")
                .verb(Verb::Source)
                .output("application/json"),
        ),
    );
    let root: Arc<dyn ikigai_core::Space> = Arc::new(ikigai_core::Fallback::new(vec![
        Arc::new(probe),
        Arc::new(atom),
        // Switching on (ledger #5204), so every config's own screens and elements answer.
        ikigai_ui_demo::root_with(
            store,
            &ikigai_ui_demo::Host::new(
                ikigai_ui::config::Policy::new("default", ikigai_ui::config::Switch::Shipped)
                    .unwrap(),
            )
            .unwrap(),
        ),
    ]));
    let kernel = ikigai_ui_demo::kernel(root.clone());
    // The demo person's preferences (ledger #5203), holding one pair so every verb has
    // something to answer for them; probed as that person.
    let as_person = ikigai_core::Capability::scoped(Vec::<String>::new())
        .with_principal(ikigai_ui_demo::PERSON)
        .unwrap();
    let seed = ikigai_core::Request::new(
        Verb::Sink,
        ikigai_core::Iri::parse(ikigai_ui::preference::name(ikigai_ui_demo::PERSON).unwrap())
            .unwrap(),
    )
    .with_arg(
        "content",
        ikigai_core::ArgRef::Inline(b"motion reduce\n".to_vec()),
    );
    futures::executor::block_on(kernel.issue(seed, &as_person)).expect("the person's preference");
    let mut suite = Suite::new()
        .fixture(
            Fixture::new("ui-preference", Verb::Source)
                .binding("p", ikigai_ui_demo::PERSON)
                .capability(as_person.clone()),
        )
        .fixture(Fixture::new("ui-preference", Verb::Exists).capability(as_person.clone()))
        .fixture(
            Fixture::new("ui-preference", Verb::Sink)
                .arg("content", "motion=reduce")
                .arg("content-type", "application/x-www-form-urlencoded")
                .capability(as_person.clone()),
        )
        // As in ikigai-ui's tests/conformance.rs: live by decision, existence-sensitive.
        .live("ui-preference")
        .opt_out_check(
            "ui-preference",
            Check::Bodies,
            "live by decision (a person's current value, read fresh); its Source reads no \
             body. ikigai-ui's tests/setting_stack.rs reads the value back after each write.",
        )
        .opt_out_check(
            "ui-preference",
            Check::Outputs,
            "waived per endpoint, as the suite waives, but needed for Delete alone: Delete \
             takes no content, so the pipeline probe cannot fire it (ikigai-ui's \
             tests/conformance.rs, unwaived, says `unprobed: ui-preference delete OUTPUTS`). \
             Source, Sink and Exists are probed by the fixtures above. ikigai-ui's \
             tests/setting_stack.rs deletes as the owner and reads the default back.",
        )
        .opt_out_check(
            "ui-preference",
            Check::Enforced,
            "existence-sensitive: the kernel collapses its capability floor's refusal to \
             Unresolved, never Denied. ikigai-ui's tests/setting_stack.rs \
             no_principal_or_two_is_not_found_on_every_verb_and_root_reads proves both answers.",
        )
        .pure("test-action-probe")
        .pure("ui-lens-operations")
        .pure("test-workspace-atom")
        // The header chooser with the layout link (ledger #5204): fixed markup per theme.
        .pure("uidemo-chooser")
        // Two fixed public sample documents, with no backing store.
        .pure("uidemo-comparison-screen")
        // The host's declared navigation (ledger #5313): fixed host data, filtered by the
        // caller's capability, which the kernel's cache keys on.
        .pure("ui-navigation")
        .pure("ui-navigation-entry")
        .fixture(Fixture::new("ui-navigation-entry", Verb::Source).binding("e", "gallery"))
        // The ui-configs (ledger #5204): a config, and a screen and an element of the configs
        // that have them.
        .fixture(Fixture::new("ui-config", Verb::Source).binding("c", "default"))
        .fixture(
            Fixture::new("ui-config-screen", Verb::Source)
                .binding("c", "compact")
                .binding("part", "home"),
        )
        .fixture(
            Fixture::new("ui-config-element", Verb::Source)
                .binding("c", "simplified")
                .binding("part", "step"),
        )
        .fixture(
            Fixture::new("ui-page-workspace-uidemo", Verb::Source)
                .binding("iri", ikigai_ui_demo::WORKSPACE),
        )
        .fixture(Fixture::new("ui-workspace-title", Verb::Source).binding(
            "rest",
            "resource:urn:iki:ui:workspace:person:urn:person:probe:name:probe",
        ))
        .fixture(Fixture::new("ui-workspace-screen", Verb::Source).binding(
            "iri",
            "urn:iki:ui:workspace:person:urn:person:probe:name:probe",
        ))
        .fixture(Fixture::new("ui-workspace-face", Verb::Source).binding(
            "rest",
            "resource:urn:iki:ui:workspace:person:urn:person:probe:name:probe",
        ))
        .pure("ui-shape-workspace")
        .cacheable("test-action-probe")
        .cacheable("ui-lens-extend")
        .cacheable("ui-lens-connect");
    for id in ["ui-lens-extend", "ui-lens-connect"] {
        suite = suite.fixture(Fixture::new(id,Verb::Source).binding("lens","action-probe"))
            .opt_out_check(id,Check::Pipeline,"Gestures receive named generated-form fields, not a pipeline content body. tests/lens_actions.rs fires both against a real graph-scoped store.")
            .opt_out_check(id,Check::Outputs,"Source definitions are checked by the fixture and tests/lens_actions.rs; named-field Sink outputs are exercised against the real store there, rather than the conformance pipeline probe.");
    }
    suite = suite
        .opt_out_check("ui-lens-operation",Check::Enforced,"This forwarding Sink inherits the chosen operation's dynamic authority; no single static scope describes every target. tests/lens_actions.rs proves capability filtering and refusal after attenuation before invoke.")
        .opt_out_check("ui-lens-operation",Check::Outputs,"This forwarding Sink's output is its target's. tests/lens_actions.rs invokes a real target through the pre-flight wrapper and verifies refused calls never reach it.");

    // Lenses (ledger #3518): their data is compiled-in constants, and the example lenses run
    // on the real urn:sparql:* the demo binds over the contact graph.
    for id in [
        "ui-renderer",
        "ui-lens-graph",
        "ui-lens-graph-query",
        "ui-lens-contact-graph",
        "ui-lens-contact-graph-query",
        "ui-lens-contact-table",
        "ui-lens-contact-table-query",
        "ui-lens-contact-part",
        "ui-lens-contact-part-query",
        "ui-lens-contact-list",
        "ui-lens-contact-list-query",
        "ui-lens-contact-dashboard",
        "ui-lens-contact-dashboard-query",
        "ui-lens-instance-contact",
        "ui-lens-demo-thread",
        "ui-lens-demo-thread-query",
        "ui-lens-demo-board",
        "ui-lens-demo-board-query",
        "ui-lens-demo-tree",
        "ui-lens-demo-tree-query",
        "ui-lens-demo-timeline",
        "ui-lens-demo-timeline-query",
        "ui-lens-demo-map",
        "ui-lens-demo-map-query",
        "ui-lens-demo-session",
        "ui-lens-demo-session-query",
        "ui-lens-demo-graph",
        "ui-lens-demo-instance",
        // Lenses 4 (ledger #3521).
        "ui-lens-shacl-violations",
        "ui-lens-shacl-violations-query",
        "ui-lens-asserted-vs-derived",
        "ui-lens-asserted-vs-derived-query",
        "ui-lens-shapes-contact",
        "ui-example-graph-log",
        "ui-lens-instance-log",
    ] {
        suite = suite.pure(id);
    }
    suite = knowledge_conformance::register(suite);
    for (id, query) in [
        ("sparql-select", "SELECT * WHERE { ?s ?p ?o } LIMIT 1"),
        ("sparql-ask", "ASK { ?s ?p ?o }"),
        (
            "sparql-construct",
            "CONSTRUCT { ?s ?p ?o } WHERE { ?s ?p ?o } LIMIT 1",
        ),
        ("sparql-describe", "DESCRIBE <urn:iki:uidemo:contact>"),
    ] {
        suite = suite.fixture(
            Fixture::new(id, Verb::Source)
                .arg("query", query)
                .arg("graph", ikigai_ui::scene::EXAMPLE_GRAPH),
        );
    }
    // ikigai-shacl's and ikigai-reason's endpoints, bound so the SHACL and asserted-vs-derived
    // lenses join a real report and real entailments (ledger #3521); and the two graphs the
    // lenses name, over the example graphs. The example log segment's terms are its own.
    suite = suite
        .fixture(
            Fixture::new("shacl-validate", Verb::Source)
                .arg("data", "<urn:a> <urn:b> <urn:c> .")
                .arg("shapes", ikigai_ui::lens::EXAMPLE_SHAPES),
        )
        .pure("shacl-validate")
        .fixture(
            Fixture::new("reason-closure", Verb::Source).arg("graph", ikigai_ui::lens::EXAMPLE_LOG),
        )
        .fixture(
            Fixture::new("reason-inferred", Verb::Source)
                .arg("graph", ikigai_ui::lens::EXAMPLE_LOG),
        )
        .fixture(
            Fixture::new("ui-lens-report", Verb::Source)
                .binding("iri", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .fixture(
            Fixture::new("ui-lens-inferred", Verb::Source)
                .binding("iri", ikigai_ui::lens::EXAMPLE_LOG),
        )
        .namespace("urn:iki:ui:example:graph:log:");
    for id in ["reason-closure", "reason-inferred"] {
        suite = suite.opt_out_check(
            id,
            Check::Resolves,
            "ikigai-reason answers its non-Turtle faces through urn:rdf:transrept, which this \
             host does not bind: the asserted-vs-derived lens reads only its Turtle face, which \
             tests/lens.rs resolves against the real reasoner (ledger #3521)",
        );
    }
    // The kernel debugger (ledger #4775): its lenses, queries and workspace are compiled-in
    // constants; the readout source is live and inherits each readout's own gate.
    for (name, _, _) in ikigai_ui::debug::LENSES {
        suite = suite
            .pure(format!("ui-lens-{name}"))
            .pure(format!("ui-lens-{name}-query"));
    }
    suite = suite
        .pure("ui-workspace-debug")
        // Any resource's Turtle face as a lens source (ledger #5647): the demo graph's.
        .fixture(
            Fixture::new("ui-lens-turtle", Verb::Source)
                .binding("iri", ikigai_ui::lens::DEMO_GRAPH),
        )
        .fixture(Fixture::new("ui-lens-readout", Verb::Source).binding("readout", "cache"))
        .fixture(
            Fixture::new("ui-lens-readout-subject", Verb::Source)
                .binding("readout", "explain")
                .binding("iri", "urn:kernel:actions"),
        )
        .live("ui-lens-readout")
        .live("ui-lens-readout-subject");
    for id in ["ui-lens-readout", "ui-lens-readout-subject"] {
        suite = suite
            .opt_out_check(
                id,
                Check::Enforced,
                "It reads urn:kernel:{readout} through the invocation, so it inherits that \
                 readout's gate (urn:cap:kernel:inspect for all but actions): no single static \
                 scope describes every readout. tests/debug.rs proves it.",
            )
            .opt_out_check(
                id,
                Check::Bodies,
                "A kernel readout is live and never cached: two reads may differ.",
            );
    }
    for id in ["ui-lens-result", "ui-view-lens"] {
        suite = suite.fixture(
            Fixture::new(id, Verb::Source)
                .binding("lens", "contact-table")
                .binding("iri", ikigai_ui::scene::EXAMPLE_GRAPH),
        );
    }
    let report = suite
        .fixture(Fixture::new("ui-renderer", Verb::Source).binding("name", "table"))
        .fixture(Fixture::new("uidemo-title", Verb::Source).binding("name", "gallery"))
        .fixture(Fixture::new("uidemo-fragment", Verb::Source).binding("name", "contact"))
        .fixture(Fixture::new("uidemo-submission-id", Verb::Source).binding("id", "1"))
        .fixture(Fixture::new("uidemo-contact", Verb::Sink).arg(
            "content",
            "name=Ada&email=ada%40example.org&topic=question&message=Hi",
        ))
        // The workspace's Sinks (ledger #3952): a revert to version 1 is always accepted; an
        // edit is made against the latest version, which each accepted edit moves on.
        .fixture(
            Fixture::new("uidemo-workspace-revert", Verb::Sink)
                .binding("name", "contacts")
                .arg("content", "to-version=1"),
        )
        .opt_out_check(
            "uidemo-workspace-edit",
            Check::Resolves,
            "An edit names the version it was made against (if-version) and each accepted edit \
             moves the latest on, so no fixed body is accepted twice. demo/tests/door.rs posts \
             real edits through the door and reads every version back.",
        )
        // Another person's partition (ledger #3954): its Sinks need that person's write, which
        // this host never grants, so the demo's viewer copies instead and the owner's atom is
        // never written. demo/tests/door.rs posts to them and sees the refusal.
        .opt_out_check(
            "uidemo-shared-edit",
            Check::Resolves,
            "Needs the owner's write (urn:cap:ui:workspace:write:person:urn:person:alice), which \
             no grant here holds: demo/tests/door.rs checks it is refused and nothing written.",
        )
        .opt_out_check(
            "uidemo-shared-revert",
            Check::Resolves,
            "Needs the owner's write, which no grant here holds: demo/tests/door.rs checks it.",
        )
        // A copy writes version 1 of a new name each time it is called (ledger #3954).
        .fixture(
            Fixture::new("uidemo-workspace-copy", Verb::Sink)
                .binding("who", "urn:person:alice")
                .binding("name", "contacts")
                .arg("content", "label=Probe"),
        )
        // A saved version is never rewritten (ledger #4483): each `n` answers the same atom for
        // as long as it exists.
        .fixture(
            Fixture::new("uidemo-workspace-version", Verb::Source)
                .binding("who", "urn:person:demo")
                .binding("name", "contacts")
                .binding("n", "1"),
        )
        .pure("uidemo-workspace-version")
        .fixture(
            Fixture::new("uidemo-workspace", Verb::Source)
                .binding("who", "urn:person:demo")
                .binding("name", "contacts"),
        )
        // The addable list is a compiled-in constant.
        .fixture(
            Fixture::new("uidemo-workspace-addable", Verb::Source)
                .binding("who", "urn:person:demo")
                .binding("name", "contacts"),
        )
        .pure("uidemo-workspace-addable")
        // The selection workspace (ledger #3955) is a compiled-in atom, at its bare name and its
        // one saved version.
        .pure("uidemo-selection-workspace")
        .pure("uidemo-selection-workspace-version")
        .fixture(Fixture::new("ui-page-uidemo", Verb::Source).binding("name", "gallery"))
        .pure("uidemo-header")
        .pure("uidemo-nav-script")
        .pure("uidemo-title")
        // The gallery image: compiled-in bytes.
        .pure("uidemo-img")
        // ikigai-ui's own endpoints, with the fixtures and markings its tests/conformance.rs
        // gives them.
        .fixture(
            Fixture::new("ui-form-resource", Verb::Source).binding("iri", ikigai_ui_demo::CONTACT),
        )
        .fixture(Fixture::new("ui-html-screen", Verb::Source).binding("screen", "gallery"))
        .fixture(Fixture::new("ui-screen-name", Verb::Source).binding("screen", "contact"))
        .pure("uidemo-example-rating")
        .fixture(Fixture::new("ui-outline-compile", Verb::Source).arg(
            "content",
            "group label=Probe\n  urn:iki:ui:example:kind:heading content=Probed",
        ))
        // A lens query as a resource (ledger #3530): the preparer is pure over its `content`.
        .fixture(Fixture::new("ui-lens-prepare", Verb::Source).arg(
            "content",
            "SELECT ?focus ?s WHERE { GRAPH ?focus { ?s ?p ?o } }",
        ))
        .fixture(Fixture::new("ui-lens-prepared", Verb::Source).binding("lens", "contact-table"))
        .fixture(Fixture::new("ui-sexpr-compile", Verb::Source).arg(
            "content",
            "(group :label \"Probe\" (urn:iki:ui:example:kind:heading :content \"Probed\"))",
        ))
        .fixture(
            Fixture::new("ui-html-node", Verb::Source)
                .binding("screen", "gallery")
                .binding("node", "n.1"),
        )
        .fixture(
            Fixture::new("ui-html-child", Verb::Source)
                .binding("screen", "gallery")
                .binding("node", "n.3"),
        )
        .fixture(
            Fixture::new("ui-html-property", Verb::Source)
                .binding("screen", "gallery")
                .binding("node", "n.0")
                .binding("property", "label"),
        )
        // The composed node every html view of it reads (ledger #4483).
        .fixture(
            Fixture::new("ui-html-model", Verb::Source)
                .binding("screen", "gallery")
                .binding("node", "n.1"),
        )
        .fixture(
            Fixture::new("ui-face-target-screen", Verb::Source)
                .binding("target", "gpui")
                .binding("screen", "gallery"),
        )
        .opt_out_check(
            "ui-lisp-compile",
            Check::Resolves,
            "this host binds no urn:lisp:eval (ikigai-lisp); the root crate's tests/sexpr.rs \
             resolves it against the real eval",
        )
        .opt_out_check(
            "ui-form-openapi",
            Check::Resolves,
            "this host binds no OpenAPI document; the root crate's conformance test resolves it",
        )
        .opt_out_check(
            "ui-kind-seal",
            Check::Resolves,
            "the seal resolves nothing by design: NotFound is its answer (ledger #3354)",
        )
        .opt_out_check(
            "ui-kind-seal",
            Check::Outputs,
            "the seal serves nothing by design",
        )
        .opt_out_check(
            "urn:iki:ui:header:uidemo",
            Check::Names,
            "a root view's id is its IRI, set by ikigai-core (ledger #2513)",
        )
        .pure("ui-lens-prepare")
        .pure("ui-palette")
        .pure("ui-theme-chooser")
        .pure("ui-kind")
        .pure("ui-kind-name")
        .pure("ui-example-kind")
        .pure("ui-context")
        .pure("ui-prefixes")
        .pure("ui-screen-elements")
        .pure("ui-html-empty")
        .pure("ui-head-uidemo")
        .pure("ui-support")
        .pure("ui-face-target-screen")
        .fixture(Fixture::new("ui-face-screen", Verb::Source).binding("screen", "gallery"))
        .pure("ui-face-screen")
        .pure("ui-setting-name")
        // A profile is compiled in (`include_str!`), so its answer is a pure function of its
        // name. If profiles ever load from a host's files, the endpoint must `depends_on` the
        // file instead.
        .pure("ui-profile-name")
        .pure("ui-structure-name")
        .pure("ui-example-structure")
        // The embedded 3D scene (ledger #3514), as ikigai-ui's tests/conformance.rs registers it.
        .fixture(
            Fixture::new("ui-layout-graph", Verb::Source)
                .binding("graph", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .fixture(
            Fixture::new("ui-scene-graph", Verb::Source)
                .binding("graph", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .pure("ui-shape-scene")
        .pure("ui-example-graph")
        // Accessibility acceptance criteria (ledger #3541), as ikigai-ui's tests/conformance.rs
        // registers them: compiled-in data, its vocabulary the graph the shape serves.
        .fixture(
            Fixture::new("ui-criterion", Verb::Source)
                .binding("kind", "field")
                .binding("target", "html"),
        )
        .pure("ui-criterion")
        .fixture(
            Fixture::new("ui-criterion-element", Verb::Source)
                .binding("element", "meter")
                .binding("target", "gpui"),
        )
        .pure("ui-criterion-element")
        .pure("ui-shape-criterion")
        .vocabulary(ikigai_ui::criterion::SHAPE)
        // Terms used by the fictional trail, declared by ikigai-log's published vocabulary.
        .vocabulary(
            r#"@prefix log: <https://ikigai-rs.dev/ns/log#> .
            @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
            @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
            log:ToolCall a rdfs:Class .
            log:session a rdf:Property .
            log:calledTool a rdf:Property .
            log:outcome a rdf:Property .
            log:durationMs a rdf:Property .
            log:argumentsDigest a rdf:Property .
            log:argumentsText a rdf:Property .
            log:resultText a rdf:Property ."#,
        )
        // ikigai-ui's own vocabularies, as its tests/conformance.rs registers them.
        .namespace("urn:iki:ui:token:")
        .namespace("urn:iki:ui:kind:")
        .namespace("urn:iki:ui:property:")
        .namespace("urn:iki:ui:element:")
        // The structural nodes, reference and region (ledger #3361): the shapes are this crate's.
        .namespace("urn:iki:ui:structure:")
        // The choice presentation hints (ledger #3537).
        .namespace("urn:iki:ui:hint:choice:")
        .namespace("urn:iki:ui:example:lenses:")
        .body_space(root)
        .run_blocking(&kernel);
    println!("{report}");
    report.assert_clean();
}
