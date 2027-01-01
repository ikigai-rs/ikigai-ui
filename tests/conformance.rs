//! The module recipe as one test: ikigai-conformance walks every endpoint the test host binds
//! (ikigai-ui's, a page family, and the demo app's fixtures) and reports every violation at
//! once.
//!
//! - The artifacts, the palettes, the theme chooser, the header chooser and the token stylesheet are cacheable: the artifacts mark
//!   their answers cacheable and take the directory read's threads, and the stylesheet and the
//!   pages are compositions, cacheable while every part is.
//! - `space()` is self-named `urn:iki:space:ui`; `pages(family, base)` is anonymous, because
//!   its doors are the host's names, and the host names it.
//! - BODIES (conformance 0.12.0) compares each `Source`'s `invoke` and `invoke_body` in the
//!   module space, so the suite gets the same root `Arc` the kernel was built from, and the
//!   report must leave nothing unprobed, so that wiring cannot silently fall off. No argument
//!   here is declared `reads_body`, so BODY-INPUTS has nothing to probe and no content store
//!   is needed.

mod common;
#[path = "common/knowledge_conformance.rs"]
mod knowledge_conformance;

use std::sync::Arc;

use ikigai_conformance::{Check, Expected, Fixture, Suite};
use ikigai_core::Verb;

#[test]
fn conforms() {
    let probe = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:lens:name:action-probe"),
        ikigai_core::FnEndpoint::new("test-action-probe", |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(ikigai_core::ReprType::new("application/json"),
                br#"{"renderer":"table","bound":10,"legend":"Probe","actions":{"extend":{"graph":"urn:probe:graph"},"connect":{"graph":"urn:probe:graph"}}}"#.to_vec()).cacheable())
        }).with_description(ikigai_core::Description::new("test-action-probe").title("Probe").summary("Gesture configuration for conformance.").verb(Verb::Source).output("application/json")));
    let atom = ikigai_core::EndpointSpace::new()
        .bind(
            // A workspace over the example lenses, whose panes resolve, for the workspace page.
            ikigai_core::Exact::new("urn:iki:ui:workspace:person:urn:person:probe:name:contacts"),
            ikigai_core::FnEndpoint::new(
                "test-workspace-contacts",
                |_: &ikigai_core::Invocation<'_>| {
                    Ok(ikigai_core::Representation::new(
                        ikigai_core::ReprType::new("application/json"),
                        include_bytes!("fixtures/workspace/contacts.json").to_vec(),
                    )
                    .cacheable())
                },
            )
            .with_description(
                ikigai_core::Description::new("test-workspace-contacts")
                    .title("A workspace atom")
                    .summary("A workspace over the example lenses, for conformance.")
                    .verb(Verb::Source)
                    .output("application/json"),
            ),
        )
        .bind(
            ikigai_core::Exact::new("urn:iki:ui:workspace:person:urn:person:probe:name:probe"),
            ikigai_core::FnEndpoint::new(
                "test-workspace-atom",
                |_: &ikigai_core::Invocation<'_>| {
                    Ok(ikigai_core::Representation::new(
                        ikigai_core::ReprType::new("application/json"),
                        include_bytes!("fixtures/workspace/item.json").to_vec(),
                    )
                    .cacheable())
                },
            )
            .with_description(
                ikigai_core::Description::new("test-workspace-atom")
                    .title("A workspace atom")
                    .summary("The fixture workspace, for conformance.")
                    .verb(Verb::Source)
                    .output("application/json"),
            ),
        );
    // A person's preferences (ledger #5203), bound as a host binds them, holding one pair of the
    // probe person's so every verb has something to answer for them.
    let prefs = ikigai_ui::preference::Preferences::new();
    let preference = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::UriTemplate::parse(format!("{}{{p}}", ikigai_ui::preference::PREFIX)).unwrap(),
        prefs.endpoint(),
    );
    let root = common::root(
        None,
        vec![
            Arc::new(common::form_models()),
            Arc::new(probe),
            Arc::new(atom),
            Arc::new(preference),
        ],
    );
    let kernel = common::kernel(root.clone());
    let probe_person = "urn:person:probe";
    let as_probe = ikigai_core::Capability::scoped(["urn:cap:demo:ui"])
        .with_principal(probe_person)
        .unwrap();
    let seed = ikigai_core::Request::new(
        Verb::Sink,
        ikigai_core::Iri::parse(ikigai_ui::preference::name(probe_person).unwrap()).unwrap(),
    )
    .with_arg(
        "content",
        ikigai_core::ArgRef::Inline(b"motion reduce\n".to_vec()),
    );
    futures::executor::block_on(kernel.issue(seed, &as_probe)).expect("the probe's preference");
    let pages = Arc::new(common::demo_pages());
    let mut suite = Suite::new()
        .pure("test-action-probe")
        .pure("ui-lens-operations")
        .pure("test-workspace-atom")
        .pure("test-workspace-contacts")
        .fixture(
            Fixture::new("ui-page-workspace-demo", Verb::Source).binding(
                "iri",
                "urn:iki:ui:workspace:person:urn:person:probe:name:contacts",
            ),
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
        .pure("ui-profile-name")
        // The preference endpoint, probed as its own person: every verb, the setting `motion`.
        .fixture(
            Fixture::new("ui-preference", Verb::Source)
                .binding("p", probe_person)
                .capability(as_probe.clone()),
        )
        .fixture(Fixture::new("ui-preference", Verb::Exists).capability(as_probe.clone()))
        .fixture(
            Fixture::new("ui-preference", Verb::Sink)
                .arg("content", "motion reduce\n")
                .capability(as_probe.clone()),
        )
        // Existence-sensitive (ledger #5203): under no grants the kernel's floor refuses every
        // verb and collapses the refusal to `Unresolved`, so no caller learns a preference
        // exists. ikigai-conformance 0.16.0 expects a typed `Denied` there.
        // A person's value is read fresh, never served from the cache.
        .live("ui-preference")
        .opt_out_check(
            "ui-preference",
            Check::Bodies,
            "live by decision (a person's current value, read fresh), so two independent \
             calls cannot establish that invoke and invoke_body agree; its Source reads no \
             body. tests/setting_stack.rs reads the value back after each Sink and Delete.",
        )
        .opt_out_check(
            "ui-preference",
            Check::Outputs,
            "waived per endpoint, as the suite waives, but needed for Delete alone: Delete \
             takes no content, so the pipeline probe cannot fire it (unwaived, the run says \
             `unprobed: ui-preference delete OUTPUTS`). Source (text/plain), Sink (text/html) \
             and Exists are probed by the fixtures above and pass unwaived. \
             tests/setting_stack.rs a_second_person_never_reads_or_writes_the_first_persons_preference \
             deletes as the owner and reads the default back.",
        )
        .opt_out_check(
            "ui-preference",
            Check::Enforced,
            "existence-sensitive: the kernel collapses its capability floor's refusal to \
             Unresolved, never Denied. tests/setting_stack.rs \
             no_principal_or_two_is_not_found_on_every_verb_and_root_reads proves the floor \
             (no principal: Unresolved) and the handler (two principals: NotFound) on every \
             verb, and a_second_person_never_reads_or_writes_the_first_persons_preference the per-person check.",
        )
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
    // The lenses' data is compiled in: pure, cacheable constants (ledger #3518).
    for id in [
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
    // ikigai-sparql's endpoints, bound so the lenses run on a real store: a query each over the
    // contact graph, so the answer's golden thread hangs on its source.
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
        // Any resource's Turtle face as a lens source (ledger #5647): the demo graph's.
        .fixture(
            Fixture::new("ui-lens-turtle", Verb::Source)
                .binding("iri", ikigai_ui::lens::DEMO_GRAPH),
        )
        // A kernel readout as a lens source (ledger #4775): explain, about a kernel name. It is
        // live: each read issues the readout again. Its gate is the readout's own (inspect for all but actions), not one scope.
        .fixture(Fixture::new("ui-lens-readout", Verb::Source).binding("readout", "cache"))
        .fixture(
            Fixture::new("ui-lens-readout-subject", Verb::Source)
                .binding("readout", "explain")
                .binding("iri", "urn:kernel:actions"),
        )
        .live("ui-lens-readout")
        .live("ui-lens-readout-subject");
    for id in ["ui-lens-readout", "ui-lens-readout-subject"] {
        suite = suite.opt_out_check(
            id,
            Check::Enforced,
            "It reads urn:kernel:{readout} through the invocation, so it inherits that \
             readout's gate (urn:cap:kernel:inspect for all but actions): no single static \
             scope describes every readout. tests/debug.rs proves a caller without inspect \
             is refused for the cache and answered for actions.",
        );
        suite = suite.opt_out_check(
            id,
            Check::Bodies,
            "A kernel readout is live and never cached (ledger #4775): two reads may differ, so \
             method agreement cannot be established by comparing them.",
        );
    }
    suite = suite.namespace("urn:iki:ui:example:graph:log:");
    for id in ["reason-closure", "reason-inferred"] {
        suite = suite.opt_out_check(
            id,
            Check::Resolves,
            "ikigai-reason answers its non-Turtle faces through urn:rdf:transrept, which this \
             host does not bind: the asserted-vs-derived lens reads only its Turtle face, which \
             tests/lens.rs resolves against the real reasoner (ledger #3521)",
        );
    }
    let suite = suite
        .fixture(Fixture::new("ui-palette", Verb::Source).binding("name", "light"))
        .fixture(Fixture::new("ui-renderer", Verb::Source).binding("name", "table"))
        .fixture(Fixture::new("ui-home", Verb::Source).binding("iri", common::CONTACT))
        .fixture(Fixture::new("ui-lens-resource", Verb::Source).binding("iri", common::CONTACT))
        // Lenses (ledger #3518): the example lenses run on a real urn:sparql:select over the
        // contact graph (ikigai-sparql, bound in tests/common).
        .fixture(
            Fixture::new("ui-lens-result", Verb::Source)
                .binding("lens", "contact-table")
                .binding("iri", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .fixture(
            Fixture::new("ui-screen-lens", Verb::Source)
                .binding("lens", "contact-list")
                .binding("iri", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .fixture(
            Fixture::new("ui-view-lens", Verb::Source)
                .binding("lens", "demo-board")
                .binding("iri", ikigai_ui::lens::DEMO_GRAPH),
        )
        // A lens query as a resource (ledger #3530): the preparer is pure over its `content`,
        // and a lens's prepared form is cached, threaded from its query's source.
        .fixture(Fixture::new("ui-lens-prepare", Verb::Source).arg(
            "content",
            "SELECT ?focus ?s WHERE { GRAPH ?focus { ?s ?p ?o } }",
        ))
        .pure("ui-lens-prepare")
        .cacheable("ui-lens-prepare")
        .fixture(Fixture::new("ui-lens-prepared", Verb::Source).binding("lens", "contact-table"))
        .cacheable("ui-lens-prepared")
        .fixture(Fixture::new("ui-theme-chooser", Verb::Source).binding("theme", "dark"))
        .fixture(
            Fixture::new("ui-chooser", Verb::Source)
                .binding("family", "demo")
                .binding("theme", "dark"),
        )
        .fixture(Fixture::new("ui-page-demo", Verb::Source).binding("name", "home"))
        // A lensed view as a page in the shell (ledger #3538), and its title.
        .fixture(
            Fixture::new("ui-page-lens-demo", Verb::Source)
                .binding("lens", "contact-list")
                .binding("iri", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .fixture(
            Fixture::new("ui-lens-title", Verb::Source)
                .binding("lens", "contact-list")
                .binding("iri", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .fixture(Fixture::new("demo-title", Verb::Source).binding("name", "home"))
        .fixture(Fixture::new("demo-fragment", Verb::Source).binding("name", "home"))
        .fixture(Fixture::new("ui-kind-name", Verb::Source).binding("kind", "heading"))
        .fixture(Fixture::new("ui-example-kind", Verb::Source).binding("kind", "nav"))
        .fixture(Fixture::new("ui-form-resource", Verb::Source).binding("iri", common::CONTACT))
        .fixture(
            Fixture::new("ui-form-openapi", Verb::Source)
                .binding("doc", common::OPENAPI)
                .binding("op", "contact"),
        )
        .cacheable("ui-form-resource")
        .cacheable("ui-form-openapi")
        .pure("demo-openapi")
        .pure("ui-renderer")
        .pure("demo-contact")
        .cacheable("demo-contact")
        .cacheable("demo-openapi")
        .fixture(Fixture::new("ui-target-name", Verb::Source).binding("name", "html"))
        .fixture(
            Fixture::new("ui-face-target-screen", Verb::Source)
                .binding("target", "gpui")
                .binding("screen", "gallery"),
        )
        // Settings and structural nodes (ledger #3361): the screen-space face reads its target
        // from the setting; with no screen space injected, the root's default answers.
        .fixture(Fixture::new("ui-face-screen", Verb::Source).binding("screen", "gallery"))
        .fixture(Fixture::new("ui-setting-name", Verb::Source).binding("name", "target"))
        .fixture(Fixture::new("ui-structure-name", Verb::Source).binding("name", "reference"))
        .fixture(Fixture::new("ui-example-structure", Verb::Source).binding("name", "region"))
        .pure("ui-face-screen")
        .cacheable("ui-face-screen")
        .pure("ui-setting-name")
        .fixture(
            Fixture::new("ui-layout-graph", Verb::Source)
                .binding("graph", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .fixture(
            Fixture::new("ui-scene-graph", Verb::Source)
                .binding("graph", ikigai_ui::scene::EXAMPLE_GRAPH),
        )
        .pure("ui-shape-scene")
        // Accessibility acceptance criteria (ledger #3541): compiled-in data, its vocabulary
        // the graph the shape serves.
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
        .cacheable("ui-criterion-element")
        .cacheable("ui-criterion")
        .pure("ui-shape-criterion")
        .cacheable("ui-shape-criterion")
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
        .pure("ui-example-graph")
        .cacheable("ui-setting-name")
        .pure("ui-structure-name")
        .cacheable("ui-structure-name")
        .pure("ui-example-structure")
        .cacheable("ui-example-structure")
        // The html target (ledger #3355): every view reads the screen through the kernel.
        .fixture(Fixture::new("ui-html-screen", Verb::Source).binding("screen", "gallery"))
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
                .binding("node", "n.1.2"),
        )
        .fixture(Fixture::new("ui-template-kind", Verb::Source).binding("kind", "table"))
        // The outline compiler (ledger #3365): an outline of one kind and one reference.
        .fixture(Fixture::new("ui-outline-compile", Verb::Source).arg(
            "content",
            "group label=Probe\n  urn:iki:ui:example:kind:heading content=Probed",
        ))
        // The s-expression front end (ledger #3367): the same screen as a datum.
        .fixture(Fixture::new("ui-sexpr-compile", Verb::Source).arg(
            "content",
            "(group :label \"Probe\" (urn:iki:ui:example:kind:heading :content \"Probed\"))",
        ))
        .cacheable("ui-sexpr-compile")
        .pure("ui-html-empty")
        .cacheable("ui-html-empty")
        .cacheable("ui-template-kind")
        .cacheable("ui-html-screen")
        .cacheable("ui-html-node")
        .cacheable("ui-html-child")
        .cacheable("ui-html-property")
        .cacheable("ui-html-model")
        // Descriptors are file-backed artifacts; support and faces are pure projections.
        .pure("ui-support")
        .pure("ui-face-target-screen")
        .cacheable("ui-target-name")
        .cacheable("ui-support")
        .cacheable("ui-face-target-screen")
        .cacheable("ui-kind")
        .pure("ui-kind")
        .cacheable("ui-kind-name")
        .pure("ui-kind-name")
        .cacheable("ui-example-kind")
        .pure("ui-example-kind")
        .cacheable("ui-context")
        .pure("ui-context")
        .cacheable("ui-screen-gallery")
        .cacheable("ui-outline-compile")
        .cacheable("ui-prefixes")
        .pure("ui-prefixes")
        // Custom elements (ledger #3358): the definitions are file-backed artifacts and the
        // elements screen is compiled in; html and the face expand them through the kernel.
        .fixture(Fixture::new("ui-element-name", Verb::Source).binding("name", "rating"))
        .cacheable("ui-element-name")
        .pure("ui-screen-elements")
        .cacheable("ui-screen-elements")
        .cacheable("ui-htmx")
        .cacheable("ui-shell-js")
        .cacheable("ui-template-shell")
        .cacheable("ui-template-tokens")
        .cacheable("ui-tokens-css")
        .pure("ui-palette")
        .cacheable("ui-palette")
        .pure("ui-theme-chooser")
        .cacheable("ui-theme-chooser")
        .cacheable("ui-chooser")
        .cacheable("ui-page-demo")
        .pure("ui-head-demo")
        .cacheable("ui-head-demo")
        .pure("demo-header")
        .pure("demo-title")
        .pure("demo-fragment")
        .namespace("urn:iki:ui:token:")
        // The node kinds and their properties are this crate's own,
        // documented in `ikigai_ui::model` and shipped as the kinds' shapes (ledger #3352).
        .namespace("urn:iki:ui:kind:")
        .namespace("urn:iki:ui:property:")
        // This crate's own custom elements (ledger #3358), urn:iki:ui:element:name:{name}.
        .namespace("urn:iki:ui:element:")
        // The structural nodes, reference and region (ledger #3361): the shapes are this crate's.
        .namespace("urn:iki:ui:structure:")
        // The choice presentation hints (ledger #3537), this crate's own, documented at
        // `ikigai_ui::model::CHOICE_HINTS` and `RADIO`.
        .namespace("urn:iki:ui:hint:choice:")
        .namespace("urn:iki:ui:hint:group:")
        // Demo-only discussion/task vocabulary documented in assets/lens/demo.ttl.
        .namespace("urn:iki:ui:example:lenses:")
        .self_named_space("ui", ikigai_ui::space)
        .host_named_space("ikigai_ui::pages(family, base)", pages)
        // Since core 0.2.5 a root exact alias is a view of its own (ledger #2513): listed, and
        // described by its target's contract under the VIEW'S NAME, so its id is the IRI
        // core gives it. `pages` cannot choose that id, and the header door is an IRI on
        // purpose (UI conventions D8: the shell composes `urn:iki:ui:header:{family}`).
        .opt_out_check(
            "urn:iki:ui:header:demo",
            Check::Names,
            "a root view's id is its IRI, set by ikigai-core 0.2.5+ (ledger #2513), not by \
             this module; the door is the shell's header name (D8)",
        )
        // The seal answers nothing on purpose (ledger #3354): every name it holds is NotFound,
        // so no other module answers under `urn:iki:ui:kind:`.
        .opt_out_check(
            "ui-kind-seal",
            Check::Outputs,
            "the seal serves nothing by design: every name under urn:iki:ui:kind: that is not \
             a kind's is NotFound here, so no later module answers it",
        )
        .opt_out_check(
            "ui-kind-seal",
            Check::Resolves,
            "the seal resolves nothing by design: NotFound is its answer (ledger #3354)",
        )
        // The form fixtures' resources are models, read by Meta; their Sink is never fired.
        .opt_out_check(
            "demo-contact",
            Check::Outputs,
            "a test model: the form reads its contract (Meta); its Sink is never fired",
        )
        .opt_out_check(
            "demo-contact",
            Check::Pipeline,
            "a test model of a form's resource: a form posts its fields as named arguments, \
             not one `content`; it is never a pipeline stage",
        )
        .opt_out_check(
            "demo-contact-flat",
            Check::Outputs,
            "a test model: the form reads its contract (Meta); its Sink is never fired",
        )
        .opt_out_check(
            "demo-contact-flat",
            Check::Pipeline,
            "a test model of a form's resource: a form posts its fields as named arguments, \
             not one `content`; it is never a pipeline stage",
        )
        .opt_out_check(
            "demo-contact-urn",
            Check::Outputs,
            "a test model: the form reads its contract (Meta); tests/door.rs fires its Sink \
             through a door, which records the name it was sent",
        )
        .opt_out_check(
            "demo-contact-urn",
            Check::Pipeline,
            "a test model of a form's resource: a form posts its fields as named arguments, \
             not one `content`; it is never a pipeline stage",
        )
        // A screen program runs on the host's `urn:lisp:eval` (ikigai-lisp), which this module
        // issues and never binds; tests/sexpr.rs runs it against the real eval.
        .opt_out_check(
            "ui-lisp-compile",
            Check::Resolves,
            "its program runs on urn:lisp:eval, the host's ikigai-lisp, which this module does \
             not bind; tests/sexpr.rs resolves it against the real eval",
        )
        .opt_out_check(
            "ui-lisp-compile",
            Check::Required,
            "its missing-input probe needs urn:lisp:eval, which the host binds \
             (tests/sexpr.rs)",
        )
        .opt_out_check(
            "ui-lisp-compile",
            Check::Outputs,
            "its output is probed only through urn:lisp:eval, which the host binds \
             (tests/sexpr.rs)",
        )
        .body_space(root);
    // Every argument an endpoint reads during the walk, for the check below (ledger #5353).
    let (report, reads) = ikigai_ui::testkit::arguments::record(|| suite.run_blocking(&kernel));
    println!("{report}");
    report.assert_clean_with(&Expected::new().nothing_unprobed());
    // The walk reaches every endpoint the host binds; each argument one of them read is one
    // its contract covers, so a new endpoint reading a name it does not declare fails here.
    assert!(!reads.is_empty(), "the walk recorded the arguments it read");
    let uncovered = ikigai_ui::testkit::arguments::uncovered(&kernel, &reads);
    assert!(
        uncovered.is_empty(),
        "read but not covered by the reader's contract:\n{}",
        uncovered.join("\n")
    );
    assert_eq!(ikigai_core::space_iri("ui").as_str(), ikigai_ui::SPACE_ID);
    for id in [
        "ui-htmx",
        "ui-shell-js",
        "ui-template-shell",
        "ui-template-tokens",
        "ui-tokens-css",
        "ui-palette",
        "ui-theme-chooser",
        "ui-chooser",
        "ui-page-demo",
        "ui-head-demo",
        "ui-kind",
        "ui-kind-name",
        "ui-example-kind",
        "ui-context",
        "ui-screen-gallery",
        "ui-outline-compile",
        "ui-sexpr-compile",
        "ui-lisp-compile",
        "ui-prefixes",
        "ui-screen-gallery-source",
        "ui-form-resource",
        "ui-form-openapi",
        "ui-kind-seal",
        "ui-target-name",
        "ui-support",
        "ui-face-target-screen",
        "ui-face-screen",
        "ui-setting-name",
        "ui-preference",
        "ui-structure-name",
        "ui-example-structure",
        "ui-element-name",
        "ui-screen-elements",
    ] {
        assert!(
            report.to_string().contains(id),
            "the walk saw `{id}`: {report}"
        );
    }
}
