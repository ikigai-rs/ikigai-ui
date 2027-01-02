//! Lensed views issued in a named context (ledger #3943): an as-of instant, a narrowed
//! principal and a corpus, turned into corridors by the host ([`ikigai_ui::context`]).
//!
//! The first test is the reproduction: on main before #3943, a host corridor binding an as-of
//! context changed nothing, and a lens over a graph showed the present ("second", dated June,
//! in a context as of March).

mod common;

use std::sync::Arc;

use futures_executor::block_on;
use ikigai_core::{
    Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation, Iri, Kernel,
    ReprType, Representation, Request, Scope, Space, Verb,
};
use ikigai_ui::context::{self, Context};
use ikigai_ui::model::{Node, Value};

const EVENTS: &str = "urn:host:graph:events";
const OTHER: &str = "urn:host:graph:other";
const EVENTS_READ: &str = "urn:cap:host:events:read";
const ELSE: &str = "urn:cap:host:else";
const PREFIX: &str = "PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>\n";

fn fixed(id: &str, media: &'static str, bytes: String) -> FnEndpoint {
    FnEndpoint::new(id, move |_: &Invocation<'_>| {
        Ok(Representation::new(
            ReprType::new(media),
            bytes.clone().into_bytes(),
        ))
    })
    .with_description(
        Description::new(id)
            .title(id)
            .summary(id)
            .verb(Verb::Source)
            .output(media),
    )
}

fn lens(space: EndpointSpace, name: &str, lens: String, query: String) -> EndpointSpace {
    space
        .bind(
            Exact::new(format!("urn:iki:ui:lens:name:{name}")),
            fixed(name, "application/json", lens),
        )
        .bind(
            Exact::new(format!("urn:iki:ui:lens:name:{name}:query")),
            fixed(name, "application/sparql-query", query),
        )
}

/// Two events, one in January and one in June, in an append-only graph only a holder of
/// [`EVENTS_READ`] reads; and a lens over it that reads only the present (`present`), one that
/// declares its as-of variable (`history`), and one over another graph (`elsewhere`).
fn host() -> Kernel {
    let events = "<urn:e:1> <http://www.w3.org/2000/01/rdf-schema#label> \"first\" ; <urn:host:at> \"2026-01-01T00:00:00Z\"^^<http://www.w3.org/2001/XMLSchema#dateTime> .\n\
                  <urn:e:2> <http://www.w3.org/2000/01/rdf-schema#label> \"second\" ; <urn:host:at> \"2026-06-01T00:00:00Z\"^^<http://www.w3.org/2001/XMLSchema#dateTime> .";
    let space = lens(
        EndpointSpace::new(),
        "present",
        format!(r#"{{"renderer": "table", "bound": 10, "legend": "Events now", "graphs": ["{EVENTS}"]}}"#),
        format!("{PREFIX}SELECT ?focus ?label WHERE {{ GRAPH <{EVENTS}> {{ ?e rdfs:label ?label }} }} ORDER BY ?label"),
    );
    let space = lens(
        space,
        "history",
        format!(r#"{{"renderer": "table", "bound": 10, "legend": "Events", "empty": "No events for {{focus}} in {{context}} as of {{as-of}}.", "graphs": ["{EVENTS}"], "as-of": "asOf"}}"#),
        format!("{PREFIX}SELECT ?focus ?asOf ?label WHERE {{ GRAPH <{EVENTS}> {{ ?e rdfs:label ?label ; <urn:host:at> ?at }} FILTER (COALESCE(?at <= ?asOf, true)) }} ORDER BY ?label"),
    );
    let space = lens(
        space,
        "elsewhere",
        format!(r#"{{"renderer": "table", "bound": 10, "legend": "Elsewhere", "graphs": ["{OTHER}"], "as-of": "asOf"}}"#),
        format!("{PREFIX}SELECT ?focus ?asOf ?label WHERE {{ GRAPH <{OTHER}> {{ ?e rdfs:label ?label }} }}"),
    );
    let space = space
        .bind(
            Exact::new(EVENTS),
            FnEndpoint::new("events", move |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new("text/turtle"),
                    events.as_bytes().to_vec(),
                ))
            })
            .with_description(
                Description::new("events")
                    .title("Events")
                    .summary("An append-only graph.")
                    .verb(Verb::Source)
                    .requires(EVENTS_READ)
                    .output("text/turtle"),
            ),
        )
        .bind(
            Exact::new(OTHER),
            fixed(
                "other",
                "text/turtle",
                "<urn:o:1> <http://www.w3.org/2000/01/rdf-schema#label> \"other\" .".into(),
            ),
        );
    let space = lens(
        space,
        "tight",
        format!(r#"{{"renderer": "table", "bound": 1, "legend": "Tight", "graphs": ["{EVENTS}"], "as-of": "asOf"}}"#),
        format!("{PREFIX}SELECT ?focus ?asOf ?label WHERE {{ GRAPH <{EVENTS}> {{ ?e rdfs:label ?label }} }} ORDER BY ?label"),
    );
    let space = lens(
        space,
        "blank",
        format!(r#"{{"renderer": "table", "bound": 10, "legend": "Blank", "graphs": ["{EVENTS}"], "as-of": "asOf"}}"#),
        format!("{PREFIX}SELECT ?focus ?asOf ?b ?label WHERE {{ GRAPH <{EVENTS}> {{ ?e rdfs:label ?label }} BIND (BNODE() AS ?b) }} ORDER BY ?label"),
    );
    common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>])
}

fn view_request(lens: &str) -> Request {
    Request::new(
        Verb::Source,
        Iri::parse(format!("urn:iki:ui:view:lens:{lens}:resource:{EVENTS}")).unwrap(),
    )
}

fn node(rep: Representation) -> Node {
    serde_json::from_slice(&rep.bytes).expect("a model node")
}

fn in_context(
    kernel: &Kernel,
    lens: &str,
    viewer: &Capability,
    c: &Context,
) -> Result<Node, Error> {
    block_on(context::issue(kernel, view_request(lens), viewer, c)).map(node)
}

fn now(kernel: &Kernel, lens: &str, viewer: &Capability) -> Node {
    node(block_on(kernel.issue(view_request(lens), viewer)).unwrap())
}

fn said(n: &Node, out: &mut Vec<String>) {
    if let Some(Value::Text(s)) = n.properties.get("content") {
        out.push(s.clone());
    }
    for c in &n.children {
        said(c, out);
    }
}

fn words(n: &Node) -> String {
    let mut out = Vec::new();
    said(n, &mut out);
    out.join(" | ")
}

fn has_table(n: &Node) -> bool {
    n.kind == "table" || n.children.iter().any(has_table)
}

fn ctx(json: &str) -> Context {
    Context::parse(json.as_bytes()).unwrap()
}

fn viewer() -> Capability {
    Capability::scoped([EVENTS_READ, ELSE])
}

#[test]
fn a_lens_that_declares_no_as_of_variable_refuses_an_as_of_context_in_words() {
    let kernel = host();
    // The reproduction, as a host would have written it: a corridor binding the context.
    let corridor = EndpointSpace::new()
        .named(Iri::parse("urn:host:context:march").unwrap())
        .bind(
            Exact::new(context::IN_FORCE),
            fixed(
                "ctx",
                "application/json",
                r#"{"label": "March", "as-of": "2026-03-01T00:00:00Z"}"#.into(),
            ),
        );
    let scope = Scope::empty().with(Arc::new(corridor) as Arc<dyn Space>);
    let n = node(block_on(kernel.issue_in(view_request("present"), &viewer(), scope)).unwrap());
    let said = words(&n);
    assert!(
        !said.contains("second") && !said.contains("first"),
        "the present was shown: {said}"
    );
    assert!(!has_table(&n), "never a renderer in place of the refusal");
    assert!(
        said.contains("not shown as of 2026-03-01T00:00:00Z"),
        "{said}"
    );
    assert!(
        said.contains("In the context “March”: as of 2026-03-01T00:00:00Z."),
        "{said}"
    );

    // The result itself refuses too, so nothing reads the present under an as-of context.
    let march = ctx(r#"{"label": "March", "as-of": "2026-03-01T00:00:00Z"}"#);
    let result = Request::new(
        Verb::Source,
        Iri::parse(format!("urn:iki:ui:lens:name:present:focus:{EVENTS}")).unwrap(),
    );
    let e = block_on(context::issue(&kernel, result, &viewer(), &march)).unwrap_err();
    assert!(
        matches!(&e, Error::InvalidArgument { name, .. } if name == "context"),
        "{e:?}"
    );

    // Outside any context, the same lens shows the present, and says no context.
    let n = now(&kernel, "present", &viewer());
    let said = words(&n);
    assert!(said.contains("first") && said.contains("second"), "{said}");
    assert!(!said.contains("In the context"), "{said}");
}

#[test]
fn a_lens_that_declares_its_as_of_variable_shows_what_was_there_at_the_instant() {
    let kernel = host();
    let march = ctx(r#"{"label": "March", "as-of": "2026-03-01T01:00:00+01:00"}"#);
    // The instant is held as UTC.
    assert_eq!(march.as_of.as_deref(), Some("2026-03-01T00:00:00Z"));
    let n = in_context(&kernel, "history", &viewer(), &march).unwrap();
    let said = words(&n);
    assert!(said.contains("first"), "{said}");
    assert!(!said.contains("second"), "June is after March: {said}");
    assert!(said.contains("as of 2026-03-01T00:00:00Z"), "{said}");
    // The present is its own cached answer, never the as-of one, and the other way around.
    let said = words(&now(&kernel, "history", &viewer()));
    assert!(said.contains("first") && said.contains("second"), "{said}");
    let said = words(&in_context(&kernel, "history", &viewer(), &march).unwrap());
    assert!(!said.contains("second"), "{said}");
    // A later instant shows both.
    let july = ctx(r#"{"label": "July", "as-of": "2026-07-01T00:00:00Z"}"#);
    let said = words(&in_context(&kernel, "history", &viewer(), &july).unwrap());
    assert!(said.contains("first") && said.contains("second"), "{said}");
}

#[test]
fn a_narrowed_principal_is_only_ever_an_attenuation_of_the_viewers_grant() {
    let kernel = host();
    // Narrowed to a grant that does not read the events: withheld, said in words.
    let narrowed = ctx(&format!(
        r#"{{"label": "As a reader of else", "scopes": ["{ELSE}"]}}"#
    ));
    let n = in_context(&kernel, "present", &viewer(), &narrowed).unwrap();
    let said = words(&n);
    assert!(said.contains("withheld"), "{said}");
    assert!(!said.contains("second"), "{said}");
    assert!(
        said.contains(&format!("read under 1 of your scopes ({ELSE})")),
        "{said}"
    );
    // Narrowed to the events' own grant: shown.
    let reader = ctx(&format!(
        r#"{{"label": "As an events reader", "scopes": ["{EVENTS_READ}"]}}"#
    ));
    let said = words(&in_context(&kernel, "present", &viewer(), &reader).unwrap());
    assert!(said.contains("second"), "{said}");

    // A context naming a grant the viewer does not hold is refused, never a wider read.
    let only_else = Capability::scoped([ELSE]);
    let e = in_context(&kernel, "present", &only_else, &reader).unwrap_err();
    assert!(matches!(e, Error::Denied(_)), "{e:?}");
    // Another principal is refused the same way: a context cannot change who the viewer is.
    let alice = Capability::scoped([ELSE])
        .with_principal("urn:person:alice")
        .unwrap();
    let as_bob = ctx(r#"{"label": "As Bob", "scopes": ["urn:cap:principal:urn:person:bob"]}"#);
    assert!(matches!(as_bob.capability(&alice), Err(Error::Denied(_))));
    let as_alice =
        ctx(r#"{"label": "As Alice", "scopes": ["urn:cap:principal:urn:person:alice"]}"#);
    assert_eq!(
        as_alice.capability(&alice).unwrap().principal(),
        Some("urn:person:alice")
    );
    // An exclusion only narrows, so it is always admitted.
    let excluding = ctx(r#"{"label": "Without", "scopes": ["urn:cap:host:-events"]}"#);
    assert!(excluding.capability(&only_else).is_ok());

    // Even a host that injects the corridor under the viewer's WHOLE grant gets the narrowing
    // where the lens reads: the lens attenuates its own reads to the context's scopes.
    let n = node(
        block_on(kernel.issue_in(
            view_request("present"),
            &viewer(),
            context::scope(&narrowed),
        ))
        .unwrap(),
    );
    let said = words(&n);
    assert!(
        said.contains("withheld") && !said.contains("second"),
        "{said}"
    );
}

#[test]
fn a_corpus_narrows_the_graphs_a_lens_reads() {
    let kernel = host();
    let over_events = ctx(&format!(
        r#"{{"label": "Events only", "corpus": ["{EVENTS}"]}}"#
    ));
    let said = words(&in_context(&kernel, "present", &viewer(), &over_events).unwrap());
    assert!(said.contains("second"), "{said}");
    assert!(said.contains(&format!("over 1 graph ({EVENTS})")), "{said}");
    // A lens whose graphs are not in the corpus runs nothing and says so.
    let n = in_context(&kernel, "elsewhere", &viewer(), &over_events).unwrap();
    let said = words(&n);
    assert!(!has_table(&n) && !said.contains("other"), "{said}");
    assert!(said.contains("is in the context's corpus"), "{said}");
}

#[test]
fn every_part_of_a_context_together() {
    let kernel = host();
    let all = ctx(&format!(
        r#"{{"label": "Spring audit", "as-of": "2026-03-01T00:00:00Z", "scopes": ["{EVENTS_READ}"], "corpus": ["{EVENTS}"]}}"#
    ));
    let said = words(&in_context(&kernel, "history", &viewer(), &all).unwrap());
    assert!(said.contains("first") && !said.contains("second"), "{said}");
    assert!(
        said.contains(&format!(
            "In the context “Spring audit”: as of 2026-03-01T00:00:00Z; read under 1 of your scopes ({EVENTS_READ}); over 1 graph ({EVENTS})."
        )),
        "{said}"
    );
}

#[test]
fn the_operations_view_refuses_an_as_of_context() {
    let kernel = host();
    let march = ctx(r#"{"label": "March", "as-of": "2026-03-01T00:00:00Z"}"#);
    let said = words(&in_context(&kernel, "operations", &Capability::root(), &march).unwrap());
    assert!(
        said.contains("Operations: not shown as of 2026-03-01T00:00:00Z"),
        "{said}"
    );
}

#[test]
fn a_lensed_view_in_a_region_keeps_its_context() {
    // A workspace pane is a region: the lensed view it references is read in the screen's
    // space, where the corridor is, and the context in force passes inside it.
    let view = format!("urn:iki:ui:view:lens:present:resource:{EVENTS}");
    let screen = serde_json::json!({"kind": "group", "properties": {"label": "Panes"}, "children": [
        {"kind": "region", "properties": {"label": "Events", "allow": view}, "children": [
            {"kind": "reference", "properties": {"resource": view, "fallback": "Events withheld"}}
        ]}
    ]});
    let bytes = serde_json::to_string(&screen).unwrap();
    let space = EndpointSpace::new().bind(
        Exact::new("urn:iki:ui:screen:name:panes"),
        fixed("panes", ikigai_ui::model::MEDIA_TYPE, bytes),
    );
    let kernel = {
        // The events host, plus the screen.
        let base = host();
        drop(base);
        let mut spaces: Vec<Arc<dyn Space>> = vec![Arc::new(space)];
        spaces.push(Arc::new(host_space_for_region()));
        common::host_with(None, spaces)
    };
    let march = ctx(r#"{"label": "March", "as-of": "2026-03-01T00:00:00Z"}"#);
    let face = Request::new(
        Verb::Source,
        Iri::parse("urn:iki:ui:face:target:html:screen:panes").unwrap(),
    );
    let html = String::from_utf8(
        block_on(context::issue(&kernel, face, &viewer(), &march))
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(
        html.contains("not shown as of 2026-03-01T00:00:00Z"),
        "{html}"
    );
    assert!(!html.contains("second"), "{html}");
}

/// The same lenses and graphs as [`host`], as a space.
fn host_space_for_region() -> EndpointSpace {
    lens(
        EndpointSpace::new(),
        "present",
        format!(r#"{{"renderer": "table", "bound": 10, "legend": "Events now", "graphs": ["{EVENTS}"]}}"#),
        format!("{PREFIX}SELECT ?focus ?label WHERE {{ GRAPH <{EVENTS}> {{ ?e rdfs:label ?label }} }}"),
    )
    .bind(
        Exact::new(EVENTS),
        fixed(
            "events",
            "text/turtle",
            "<urn:e:2> <http://www.w3.org/2000/01/rdf-schema#label> \"second\" .".into(),
        ),
    )
}

#[test]
fn a_context_is_closed_and_bounded() {
    for bad in [
        r#"{"label": "x", "as-of": "yesterday"}"#,
        r#"{"label": "x", "when": "2026-03-01T00:00:00Z"}"#,
        r#"{"label": ""}"#,
        r#"{"label": "x", "scopes": []}"#,
        r#"{"label": "x", "scopes": ["urn:cap:host:*"]}"#,
        r#"{"label": "x", "scopes": ["not an iri"]}"#,
        r#"{"label": "x", "corpus": []}"#,
    ] {
        let e = Context::parse(bad.as_bytes()).unwrap_err();
        assert!(matches!(e, Error::InvalidArgument { .. }), "{bad}: {e:?}");
    }
    let e = Context::parse(br#"{"label": "x", "when": "now"}"#).unwrap_err();
    assert!(e.to_string().contains("when"), "names the field: {e}");
    // Two contexts never share a corridor's name; one context always has the same one.
    let a = ctx(r#"{"label": "x", "as-of": "2026-03-01T00:00:00Z"}"#);
    let b = ctx(r#"{"label": "x", "as-of": "2026-03-01T00:00:01Z"}"#);
    assert_ne!(a.space_name(), b.space_name());
    assert_eq!(
        a.space_name(),
        ctx(r#"{"as-of": "2026-03-01T01:00:00+01:00", "label": "x"}"#).space_name()
    );
    assert!(a.space_name().as_str().starts_with(context::SPACE_PREFIX));
}

#[test]
fn a_lens_as_of_variable_is_a_variable_not_the_focus() {
    let kernel = common::host_with(
        None,
        vec![Arc::new(lens(
            EndpointSpace::new(),
            "bad",
            r#"{"renderer": "table", "bound": 1, "legend": "Bad", "as-of": "focus"}"#.into(),
            "SELECT ?focus WHERE { }".into(),
        )) as Arc<dyn Space>],
    );
    let e = block_on(kernel.issue(view_request("bad"), &Capability::root())).unwrap_err();
    assert!(matches!(e, Error::InvalidArgument { .. }), "{e:?}");
}

#[test]
fn a_lens_diff_is_a_result_with_explicit_changes() {
    let kernel = host();
    let before = ctx(r#"{"label":"March","as-of":"2026-03-01T00:00:00Z"}"#);
    let after = ctx(r#"{"label":"July","as-of":"2026-07-01T00:00:00Z"}"#);
    let result = block_on(context::diff(
        &kernel,
        view_result_request("history"),
        &viewer(),
        &before,
        &after,
        "label",
    ))
    .unwrap();
    let rows = ikigai_ui::lens::rows(&result.bytes, 100).unwrap();
    assert_eq!(rows.rows.len(), 2);
    let added = rows.rows.iter().find(|r| r["label"] == "second").unwrap();
    assert_eq!(added["change"], "Added");
    assert_eq!(added["role"], "added");
    assert_eq!(added["key"], "second");
    assert_eq!(added["before"], "None");
    assert_eq!(
        added["after"],
        "focus: urn:host:graph:events; asOf: 2026-07-01T00:00:00Z; label: second"
    );
    let changed = rows.rows.iter().find(|r| r["label"] == "first").unwrap();
    assert_eq!(changed["change"], "Changed");
    assert_eq!(changed["key"], "first");
    assert_eq!(
        changed["before"],
        "focus: urn:host:graph:events; asOf: 2026-03-01T00:00:00Z; label: first"
    );
    assert_eq!(
        changed["after"],
        "focus: urn:host:graph:events; asOf: 2026-07-01T00:00:00Z; label: first"
    );
    assert!(changed["beforeJson"].contains("2026-03-01"));
    assert!(changed["afterJson"].contains("2026-07-01"));
    assert_eq!(
        &rows.vars[..3],
        ["key", "change", "role"].map(String::from).as_slice()
    );
    let reverse = block_on(context::diff(
        &kernel,
        view_result_request("history"),
        &viewer(),
        &after,
        &before,
        "label",
    ))
    .unwrap();
    let reverse = ikigai_ui::lens::rows(&reverse.bytes, 100).unwrap();
    assert!(reverse
        .rows
        .iter()
        .any(|r| r["change"] == "Removed" && r["label"] == "second"));
}

fn view_result_request(lens: &str) -> Request {
    Request::new(
        Verb::Source,
        Iri::parse(format!("urn:iki:ui:lens:name:{lens}:focus:{EVENTS}")).unwrap(),
    )
}

#[test]
fn a_diff_refuses_ambiguous_keys_and_withheld_results() {
    let kernel = host();
    let july = ctx(r#"{"label":"July","as-of":"2026-07-01T00:00:00Z"}"#);
    let duplicate = block_on(context::diff(
        &kernel,
        view_result_request("history"),
        &viewer(),
        &july,
        &july,
        "asOf",
    ));
    assert!(
        matches!(duplicate, Err(Error::InvalidArgument { name, detail }) if name == "diff" && detail.contains("duplicate key"))
    );
    let narrowed = ctx(r#"{"label":"Restricted","scopes":["urn:cap:host:else"]}"#);
    let denied = block_on(context::diff(
        &kernel,
        view_result_request("history"),
        &viewer(),
        &july,
        &narrowed,
        "label",
    ));
    assert!(
        denied.is_err(),
        "a withheld answer must not become an empty result"
    );
}

fn diff_of(
    lens: &str,
    before: &Context,
    after: &Context,
    key: &str,
) -> Result<Representation, Error> {
    block_on(context::diff(
        &host(),
        view_result_request(lens),
        &viewer(),
        before,
        after,
        key,
    ))
}

fn refused_by_diff(r: Result<Representation, Error>, why: &str) {
    assert!(
        matches!(&r, Err(Error::InvalidArgument { name, detail }) if name == "diff" && detail.contains(why)),
        "{r:?}"
    );
}

#[test]
fn a_diff_refuses_a_lens_answer_past_its_bound() {
    let march = ctx(r#"{"label":"March","as-of":"2026-03-01T00:00:00Z"}"#);
    let july = ctx(r#"{"label":"July","as-of":"2026-07-01T00:00:00Z"}"#);
    refused_by_diff(
        diff_of("tight", &march, &july, "label"),
        "exceeds its bound",
    );
}

#[test]
fn a_diff_refuses_an_as_of_context_on_a_lens_without_an_as_of_variable() {
    let march = ctx(r#"{"label":"March","as-of":"2026-03-01T00:00:00Z"}"#);
    let plain = ctx(r#"{"label":"Plain"}"#);
    for (before, after) in [(&march, &plain), (&plain, &march)] {
        let r = diff_of("present", before, after, "label");
        assert!(
            matches!(&r, Err(Error::InvalidArgument { name, .. }) if name == "context"),
            "the present was compared under an as-of context: {r:?}"
        );
    }
}

#[test]
fn a_diff_refuses_a_blank_node_key() {
    let march = ctx(r#"{"label":"March","as-of":"2026-03-01T00:00:00Z"}"#);
    let july = ctx(r#"{"label":"July","as-of":"2026-07-01T00:00:00Z"}"#);
    refused_by_diff(diff_of("blank", &march, &july, "b"), "never a blank node");
}

#[test]
fn empty_sentence_uses_the_answers_context() {
    let kernel = host();
    let before = ctx(r#"{"label":"Winter","as-of":"2025-12-01T01:00:00+01:00"}"#);
    let n = in_context(&kernel, "history", &viewer(), &before).unwrap();
    assert!(!has_table(&n));
    assert!(
        words(&n)
            .contains("No events for urn:host:graph:events in Winter as of 2025-12-01T00:00:00Z."),
        "{n:?}"
    );

    let later = ctx(r#"{"label":"Spring","as-of":"2026-03-01T00:00:00Z"}"#);
    let n = in_context(&kernel, "history", &viewer(), &later).unwrap();
    assert!(has_table(&n) && !words(&n).contains("No events"));

    let denied = in_context(&kernel, "history", &Capability::scoped([ELSE]), &before).unwrap();
    assert!(words(&denied).contains("withheld") && !words(&denied).contains("No events"));

    let outside = ctx(
        r#"{"label":"Other","as-of":"2025-12-01T00:00:00Z","corpus":["urn:host:graph:other"]}"#,
    );
    let refused = in_context(&kernel, "history", &viewer(), &outside).unwrap();
    assert!(words(&refused).contains("context's corpus") && !words(&refused).contains("No events"));
}
