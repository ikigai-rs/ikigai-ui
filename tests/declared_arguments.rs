//! Ledger #5353: every endpoint that reads a request argument covers it in its contract, so a
//! kernel that refuses undeclared arguments (`docs/design/undeclared-arguments.md` in
//! ikigai-core) refuses none of the requests ikigai-ui's own pages make.
//!
//! Each test below shows the read first: the answer with the argument differs from the answer
//! without it, so the endpoint reads that name. Then it asks the contract the kernel holds for
//! the same IRI whether it covers the name. A fixed name is an optional input with a datatype;
//! a name that cannot be known in advance (a lens's facet, a workspace's `select.{role}`, an
//! operation's fields) needs an open set.
mod common;

use common::lens_actions::{operations_host, CALL, INVOKE};
use futures::executor::block_on;
use ikigai_core::{ArgRef, Arguments, Capability, Iri, Kernel, Request, Verb};
use ikigai_ui::lens::actions;
use ikigai_ui::scene::EXAMPLE_GRAPH;

const ENUMERATION: &str = "http://schema.org/Enumeration";
const WORKSPACE: &str = "urn:iki:ui:workspace:person:urn:person:alice:name:item";

/// The test host with the fixture workspace bound at [`WORKSPACE`].
fn workspace_host() -> Kernel {
    use ikigai_core::{Description, EndpointSpace, Exact, FnEndpoint, ReprType, Representation};
    let atom = EndpointSpace::new().bind(
        Exact::new(WORKSPACE),
        FnEndpoint::new("test-workspace", |_: &ikigai_core::Invocation<'_>| {
            Ok(Representation::new(
                ReprType::new("application/json"),
                include_bytes!("fixtures/workspace/contacts.json").to_vec(),
            )
            .cacheable())
        })
        .with_description(
            Description::new("test-workspace")
                .verb(Verb::Source)
                .output("application/json"),
        ),
    );
    common::host_with(None, vec![std::sync::Arc::new(atom)])
}

fn answer(
    kernel: &Kernel,
    cap: &Capability,
    verb: Verb,
    target: &str,
    args: &[(&str, &str)],
) -> Result<Vec<u8>, String> {
    let mut request = Request::new(verb, Iri::parse(target).unwrap());
    for (name, value) in args {
        request = request.with_arg(*name, ArgRef::Inline(value.as_bytes().to_vec()));
    }
    block_on(kernel.issue(request, cap))
        .map(|r| r.bytes)
        .map_err(|e| e.to_string())
}

/// What the probe expects of the contract: a fixed name declared as an optional input with a
/// datatype, or a name the set must be open for, the open set's text naming `hint`.
enum Needs {
    Fixed,
    Open(&'static str),
}

/// Shows that the endpoint at `target` reads `probe` (its answer changes when `probe` is added
/// to `base`), then that its contract for `verb` covers it as `needs` says.
fn reads_and_declares(
    kernel: &Kernel,
    cap: &Capability,
    verb: Verb,
    target: &str,
    base: &[(&str, &str)],
    probe: (&str, &str),
    needs: Needs,
) {
    let without = answer(kernel, cap, verb, target, base);
    let mut with = base.to_vec();
    with.push(probe);
    let with = answer(kernel, cap, verb, target, &with);
    let name = probe.0;
    assert_ne!(
        without, with,
        "{target}: the answer does not change with `{name}`, so this endpoint does not read it"
    );
    declares(kernel, verb, target, name, needs);
}

/// Whether the contract for `verb` at `target` covers `name` as `needs` says.
fn declares(kernel: &Kernel, verb: Verb, target: &str, name: &str, needs: Needs) {
    let description = kernel
        .describe(&Iri::parse(target).unwrap())
        .unwrap_or_else(|| panic!("{target} is described"));
    let id = description.id.clone();
    let action = description
        .action_specs()
        .into_iter()
        .find(|a| a.verb == verb)
        .unwrap_or_else(|| panic!("{id} declares {verb:?}"));
    let input = action.inputs.iter().find(|i| i.name == name);
    match needs {
        Needs::Fixed => {
            let input = input.unwrap_or_else(|| {
                panic!("{id} reads `{name}` on {verb:?}, but its contract does not declare it")
            });
            assert!(!input.required, "{id}: `{name}` is optional");
            assert!(input.class.is_some(), "{id}: `{name}` has a datatype");
        }
        Needs::Open(hint) => {
            assert!(
                input.is_none(),
                "{id}: `{name}` is not a fixed name, so it is not declared as one"
            );
            match &action.arguments {
                Arguments::Open(text) => assert!(
                    text.contains(hint),
                    "{id}: the open set's text names {hint}: {text}"
                ),
                other => panic!(
                    "{id} reads `{name}`, a name it cannot know in advance, on {verb:?}, \
                     but its argument set is {other:?}"
                ),
            }
        }
    }
}

fn lensed(prefix: &str, lens: &str, resource: &str) -> String {
    format!("{prefix}lens:{lens}:resource:{resource}")
}

#[test]
fn the_lens_result_declares_its_facets() {
    let kernel = common::host(None);
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &format!("urn:iki:ui:lens:name:contact-list:focus:{EXAMPLE_GRAPH}"),
        &[],
        ("type", ENUMERATION),
        Needs::Open("facet"),
    );
    // `page` is a fixed name the open set hid (second round of #5353): the result refuses a
    // page outside 1..=1000, so the answer shows the read.
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &format!(
            "urn:iki:ui:lens:name:demo-board:focus:{}",
            ikigai_ui::lens::DEMO_GRAPH
        ),
        &[],
        ("page", "0"),
        Needs::Fixed,
    );
}

#[test]
fn the_lensed_view_declares_its_facets_and_the_dropped_set() {
    let kernel = common::host(None);
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &lensed("urn:iki:ui:view:", "contact-list", EXAMPLE_GRAPH),
        &[],
        ("type", ENUMERATION),
        Needs::Open("facet"),
    );
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &lensed("urn:iki:ui:view:", "operations", "urn:viewer:drop"),
        &[],
        ("dropped", r#"[{"iri":"urn:x:y"}]"#),
        Needs::Fixed,
    );
    // Fixed names the open set hid (second round of #5353).
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &lensed(
            "urn:iki:ui:view:",
            "demo-board",
            ikigai_ui::lens::DEMO_GRAPH,
        ),
        &[],
        ("page", "2"),
        Needs::Fixed,
    );
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &lensed("urn:iki:ui:view:", "contact-list", EXAMPLE_GRAPH),
        &[],
        // Not a selection role ([a-z0-9-]), so refused: the answer shows the read.
        ("emits", "Not a role"),
        Needs::Fixed,
    );
    // The view marks the selected terms; a value that is not one is refused.
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &lensed("urn:iki:ui:view:", "contact-list", EXAMPLE_GRAPH),
        &[],
        ("selected", "not a term"),
        Needs::Fixed,
    );
    // A lens with gestures shows the second term in its selection controls.
    let vocabulary = common::lens_actions::vocabulary(None);
    reads_and_declares(
        &vocabulary,
        &common::lens_actions::writer(),
        Verb::Source,
        &lensed(
            "urn:iki:ui:view:",
            "vocabulary",
            common::lens_actions::GRAPH,
        ),
        &[],
        ("target", "urn:other:Term"),
        Needs::Fixed,
    );
}

/// The lensed screen reads its facets from its NAME, never from the request; only the
/// operations lens reads the request's `dropped` (the form's GET field).
#[test]
fn the_lensed_screen_declares_the_dropped_set() {
    let kernel = common::host(None);
    reads_and_declares(
        &kernel,
        &Capability::root(),
        Verb::Source,
        &lensed(
            ikigai_ui::screen::SCREEN_PREFIX,
            "operations",
            "urn:viewer:drop",
        ),
        &[],
        ("dropped", r#"[{"iri":"urn:x:y"}]"#),
        Needs::Fixed,
    );
}

/// The claim named `ui-lens-title` too. It does not reproduce: the title reads the lens and
/// the resource from its name and no request argument, so no name it is sent changes it. On
/// a kernel that refuses undeclared arguments the probe is refused before the title runs, so
/// either answer holds: the same bytes, or `InvalidArgument` naming the probe.
#[test]
fn the_lens_title_reads_no_request_argument() {
    let kernel = common::host(None);
    let target = lensed(ikigai_ui::lens::TITLE, "contact-list", EXAMPLE_GRAPH);
    let issue = |args: &[(&str, &str)]| {
        let mut request = Request::new(Verb::Source, Iri::parse(&target).unwrap());
        for (name, value) in args {
            request = request.with_arg(*name, ArgRef::Inline(value.as_bytes().to_vec()));
        }
        block_on(kernel.issue(request, &Capability::root())).map(|r| r.bytes)
    };
    let plain = issue(&[]).expect("the title answers without arguments");
    for probe in [
        ("lens", "contact-graph"),
        ("type", ENUMERATION),
        ("selected", "urn:x:y"),
        ("maximize", "item"),
    ] {
        match issue(&[probe]) {
            Ok(bytes) => assert_eq!(bytes, plain, "{probe:?}"),
            Err(ikigai_core::Error::InvalidArgument { name, .. }) => {
                assert_eq!(name, probe.0, "the refusal names the argument")
            }
            Err(other) => panic!("{probe:?}: neither the same bytes nor a refusal: {other}"),
        }
    }
}

#[test]
fn the_html_face_declares_what_it_folds_into_a_lensed_screen() {
    let kernel = common::host(None);
    let cap = Capability::root();
    for target in [
        lensed("urn:iki:ui:html:screen:", "contact-list", EXAMPLE_GRAPH),
        format!(
            "{}:node:n",
            lensed("urn:iki:ui:html:screen:", "contact-list", EXAMPLE_GRAPH)
        ),
    ] {
        let lens = [("lens", "contact-list")];
        reads_and_declares(
            &kernel,
            &cap,
            Verb::Source,
            &target,
            &[],
            ("lens", "contact-graph"),
            Needs::Fixed,
        );
        reads_and_declares(
            &kernel,
            &cap,
            Verb::Source,
            &target,
            &lens,
            ("type", ENUMERATION),
            Needs::Open("facet"),
        );
        for name in ["selected", "dropped"] {
            reads_and_declares(
                &kernel,
                &cap,
                Verb::Source,
                &target,
                &[],
                (name, "urn:x:y"),
                Needs::Fixed,
            );
        }
        // `lens::fold` reads `target` in the same loop as these two, but this lens draws
        // nothing from it, so its answer cannot show the read.
        declares(&kernel, Verb::Source, &target, "target", Needs::Fixed);
        reads_and_declares(
            &kernel,
            &cap,
            Verb::Source,
            &target,
            &lens,
            // Not a selection role ([a-z0-9-]), so refused: the answer shows the read.
            ("emits", "Not a role"),
            Needs::Fixed,
        );
    }
    let board = lensed(
        "urn:iki:ui:html:screen:",
        "demo-board",
        ikigai_ui::lens::DEMO_GRAPH,
    );
    for target in [board.clone(), format!("{board}:node:n")] {
        reads_and_declares(
            &kernel,
            &cap,
            Verb::Source,
            &target,
            &[("lens", "demo-board")],
            ("page", "2"),
            Needs::Fixed,
        );
    }
}

#[test]
fn the_html_face_declares_what_it_folds_into_a_workspace_screen() {
    let kernel = workspace_host();
    let cap = Capability::root();
    let screen = format!("urn:iki:ui:html:screen:workspace:resource:{WORKSPACE}");
    for target in [screen.clone(), format!("{screen}:node:n")] {
        reads_and_declares(
            &kernel,
            &cap,
            Verb::Source,
            &target,
            &[],
            ("maximize", "list"),
            Needs::Fixed,
        );
        reads_and_declares(
            &kernel,
            &cap,
            Verb::Source,
            &target,
            &[],
            ("select.graph", "urn:x:y"),
            Needs::Open("select.{role}"),
        );
    }
}

#[test]
fn the_lens_page_declares_what_it_folds() {
    let kernel = common::host(None);
    let cap = Capability::root();
    let target = lensed("urn:demo:page:", "contact-list", EXAMPLE_GRAPH);
    reads_and_declares(
        &kernel,
        &cap,
        Verb::Source,
        &target,
        &[("lens", "contact-list")],
        ("type", ENUMERATION),
        Needs::Open("facet"),
    );
    for name in ["selected", "dropped"] {
        reads_and_declares(
            &kernel,
            &cap,
            Verb::Source,
            &target,
            &[],
            (name, "urn:x:y"),
            Needs::Fixed,
        );
    }
    declares(&kernel, Verb::Source, &target, "target", Needs::Fixed);
    reads_and_declares(
        &kernel,
        &cap,
        Verb::Source,
        &target,
        &[("lens", "contact-list")],
        // Not a selection role ([a-z0-9-]), so refused: the answer shows the read.
        ("emits", "Not a role"),
        Needs::Fixed,
    );
    reads_and_declares(
        &kernel,
        &cap,
        Verb::Source,
        &lensed("urn:demo:page:", "demo-board", ikigai_ui::lens::DEMO_GRAPH),
        &[("lens", "demo-board")],
        ("page", "2"),
        Needs::Fixed,
    );
}

#[test]
fn the_workspace_page_declares_what_it_folds() {
    let kernel = workspace_host();
    let cap = Capability::root();
    let target = format!("urn:demo:page:workspace:{WORKSPACE}");
    reads_and_declares(
        &kernel,
        &cap,
        Verb::Source,
        &target,
        &[],
        ("maximize", "list"),
        Needs::Fixed,
    );
    reads_and_declares(
        &kernel,
        &cap,
        Verb::Source,
        &target,
        &[],
        ("select.graph", "urn:x:y"),
        Needs::Open("select.{role}"),
    );
}

#[test]
fn the_operation_wrapper_declares_that_it_forwards_fields() {
    let (kernel, _) = operations_host();
    reads_and_declares(
        &kernel,
        &Capability::scoped([INVOKE]),
        Verb::Sink,
        &format!("{}{CALL}", actions::OPERATION),
        &[("person", "urn:test:Alice")],
        ("times", "3"),
        Needs::Open("field"),
    );
}

/// Task 2 of ledger #5353: the wrapper's set is open, so a kernel that refuses undeclared
/// names would let a mistyped guard through to it. The wrapper checks every name it forwards
/// against the TARGET's Sink contract (`urn:kernel:validate`'s rule, `ActionSpec::check`)
/// before it issues anything, so a name the target does not declare is refused, naming it,
/// and the target is never invoked.
#[test]
fn the_operation_wrapper_refuses_a_name_its_target_does_not_declare() {
    let (kernel, calls) = operations_host();
    let cap = Capability::scoped([INVOKE]);
    let wrapper = format!("{}{CALL}", actions::OPERATION);
    let typo = answer(
        &kernel,
        &cap,
        Verb::Sink,
        &wrapper,
        &[
            ("person", "urn:test:Alice"),
            ("times", "3"),
            ("if_digst", "sha256:00"),
        ],
    );
    let refusal = typo.expect_err("a name the target does not declare is refused");
    assert!(refusal.contains("if_digst"), "{refusal}");
    assert!(calls.lock().unwrap().is_empty(), "the target never ran");
    // The same call without the typo goes through, so the refusal was the name's.
    answer(
        &kernel,
        &cap,
        Verb::Sink,
        &wrapper,
        &[("person", "urn:test:Alice"), ("times", "3")],
    )
    .unwrap();
    assert_eq!(calls.lock().unwrap().len(), 1);
}
