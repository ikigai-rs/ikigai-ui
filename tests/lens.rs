//! Lenses (ledger #3518) through a real `urn:sparql:select` (ikigai-sparql), over the demo's
//! contact graph: one lensed view per renderer, the bound respected and said, a withheld graph
//! said in words, and an update refused before anything runs.

mod common;

use std::sync::Arc;

use futures_executor::block_on;
use ikigai_core::{
    Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation, Iri, ReprType,
    Representation, Request, Space, Verb,
};
use ikigai_ui::model::{Node, Value};
use ikigai_ui::scene::EXAMPLE_GRAPH;

fn view_iri(lens: &str, iri: &str) -> String {
    format!("urn:iki:ui:view:lens:{lens}:resource:{iri}")
}

fn view(
    kernel: &ikigai_core::Kernel,
    lens: &str,
    iri: &str,
    cap: &Capability,
) -> Result<Node, Error> {
    let r = block_on(kernel.issue(
        Request::new(Verb::Source, Iri::parse(view_iri(lens, iri)).unwrap()),
        cap,
    ))?;
    Ok(serde_json::from_slice(&r.bytes).expect("a model node"))
}

fn all<'a>(n: &'a Node, kind: &str, out: &mut Vec<&'a Node>) {
    if n.kind == kind {
        out.push(n);
    }
    for c in &n.children {
        all(c, kind, out);
    }
}

fn of<'a>(n: &'a Node, kind: &str) -> Vec<&'a Node> {
    let mut out = Vec::new();
    all(n, kind, &mut out);
    out
}

fn text(v: &Value) -> String {
    match v {
        Value::Text(s) => s.clone(),
        other => format!("{other:?}"),
    }
}

fn said(n: &Node) -> String {
    of(n, "text")
        .iter()
        .map(|t| text(&t.properties["content"]))
        .collect::<Vec<_>>()
        .join(" | ")
}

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

/// A host's lens `name`, placed ahead of ikigai-ui's.
fn lens(space: EndpointSpace, name: &str, lens: &str, query: &str) -> EndpointSpace {
    space
        .bind(
            Exact::new(format!("urn:iki:ui:lens:name:{name}")),
            fixed(
                &format!("host-lens-{name}"),
                "application/json",
                lens.into(),
            ),
        )
        .bind(
            Exact::new(format!("urn:iki:ui:lens:name:{name}:query")),
            fixed(
                &format!("host-lens-{name}-query"),
                "application/sparql-query",
                query.into(),
            ),
        )
}

const SECRET: &str = "urn:host:graph:secret";
const SECRET_READ: &str = "urn:cap:host:secret:read";

fn host_lenses() -> EndpointSpace {
    let space = lens(
        EndpointSpace::new(),
        "two",
        r#"{"renderer": "graph", "bound": 2, "legend": "Two nodes", "graphs": ["urn:iki:ui:example:graph:contact"]}"#,
        "PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>\nSELECT ?focus ?node ?label WHERE { GRAPH ?focus { ?node rdfs:label ?label } } ORDER BY ?label",
    );
    let space = lens(
        space,
        "secret",
        r#"{"renderer": "table", "bound": 5, "legend": "The secret", "graphs": ["{focus}"]}"#,
        "SELECT ?focus ?s WHERE { GRAPH ?focus { ?s ?p ?o } }",
    );
    let space = lens(
        space,
        "writer",
        r#"{"renderer": "table", "bound": 5, "legend": "A writer"}"#,
        "DELETE WHERE { ?s ?p ?o }",
    );
    space.bind(
        Exact::new(SECRET),
        FnEndpoint::new("host-secret", |_: &Invocation<'_>| {
            Ok(Representation::new(
                ReprType::new("text/turtle"),
                b"<urn:a> <urn:b> <urn:c> .".to_vec(),
            ))
        })
        .with_description(
            Description::new("host-secret")
                .title("A secret graph")
                .summary("A graph only a holder of its capability reads.")
                .verb(Verb::Source)
                .requires(SECRET_READ)
                .output("text/turtle"),
        ),
    )
}

fn host() -> ikigai_core::Kernel {
    common::host_with(None, vec![Arc::new(host_lenses()) as Arc<dyn Space>])
}

#[test]
fn the_table_lens_shows_each_field_of_the_contact_graph() {
    let n = view(
        &common::host(None),
        "contact-table",
        EXAMPLE_GRAPH,
        &Capability::root(),
    )
    .unwrap();
    let tables = of(&n, "table");
    assert_eq!(tables.len(), 1, "{n:?}");
    // A header and one row per field: email, message, name, topic.
    let rows = of(tables[0], "group");
    assert_eq!(rows.len(), 1 + 4, "{n:?}");
    let header: Vec<String> = of(rows[0], "text")
        .iter()
        .map(|t| text(&t.properties["content"]))
        .collect();
    assert_eq!(
        header,
        ["field", "name", "required"],
        "the focus is not a column"
    );
    // Every rendered node keeps its IRI: a field cell links through the home mapping.
    let links: Vec<String> = of(tables[0], "link")
        .iter()
        .map(|l| text(&l.properties["href"]))
        .collect();
    assert!(
        links
            .iter()
            .any(|h| h.contains("example%3Agraph%3Acontact%3Aemail")
                || h.contains("example:graph:contact:email")),
        "{links:?}"
    );
    // The chooser offers the graph's own lenses, then `graph`.
    let options: Vec<String> = of(&n, "option")
        .iter()
        .map(|o| text(&o.properties["value"]))
        .collect();
    assert_eq!(
        options,
        [
            "contact-graph",
            "contact-table",
            "contact-list",
            "contact-dashboard",
            "shacl-violations",
            "graph"
        ]
    );
}

#[test]
fn the_list_lens_groups_by_type() {
    let n = view(
        &common::host(None),
        "contact-list",
        EXAMPLE_GRAPH,
        &Capability::root(),
    )
    .unwrap();
    let labels: Vec<String> = of(&n, "list")
        .iter()
        .map(|l| text(&l.properties["label"]))
        .collect();
    assert_eq!(labels[1..], ["Fields", "Topics"], "{labels:?}");
    assert_eq!(
        of(&n, "link").len(),
        1 + 4 + 3,
        "the own view, four fields, three topics"
    );
}

#[test]
fn the_graph_lens_is_a_scene_with_the_selection_as_links() {
    for name in ["contact-graph", "graph"] {
        let n = view(
            &common::host(None),
            name,
            EXAMPLE_GRAPH,
            &Capability::root(),
        )
        .unwrap();
        let scene = of(&n, "scene");
        assert_eq!(scene.len(), 1, "{name}");
        assert!(
            scene[0].replacement.is_some(),
            "{name}: a scene says itself in words"
        );
        let selection = of(&n, "list");
        assert_eq!(
            of(selection[0], "link").len(),
            8,
            "{name}: the graph's eight labeled nodes"
        );
    }
}

#[test]
fn past_its_bound_a_lens_shows_the_first_rows_and_says_so() {
    let n = view(&host(), "two", EXAMPLE_GRAPH, &Capability::root()).unwrap();
    assert_eq!(of(of(&n, "list")[0], "link").len(), 2);
    let words = said(&n);
    assert!(words.contains("first 2"), "{words}");
}

#[test]
fn a_withheld_graph_is_said_in_words() {
    let host = host();
    let cap = Capability::scoped(["urn:cap:nothing"]);
    let n = view(&host, "secret", SECRET, &cap).unwrap();
    let words = said(&n);
    assert!(words.contains("withheld"), "{words}");
    assert!(of(&n, "table").is_empty(), "never an empty renderer");
    // The holder of the capability reads it.
    let n = view(&host, "secret", SECRET, &Capability::root()).unwrap();
    assert_eq!(of(&n, "table").len(), 1, "{n:?}");
}

#[test]
fn an_update_is_refused_before_it_runs() {
    let e = view(&host(), "writer", EXAMPLE_GRAPH, &Capability::root()).unwrap_err();
    assert!(matches!(e, Error::InvalidArgument { .. }), "{e:?}");
}

/// The scene a lensed view's `scene` node names, read as the page would read it.
fn scene_of(kernel: &ikigai_core::Kernel, n: &Node) -> ikigai_ui::scene::Scene {
    let scene = of(n, "scene")[0];
    let datum = text(&scene.properties["datum"]);
    let r = block_on(kernel.issue(
        Request::new(Verb::Source, Iri::parse(datum).unwrap()),
        &Capability::root(),
    ))
    .unwrap();
    let s: ikigai_ui::scene::Scene = serde_json::from_slice(&r.bytes).unwrap();
    ikigai_ui::scene::validate(&s).unwrap();
    s
}

const TOPICS: &str = "PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>
PREFIX schema: <http://schema.org/>
CONSTRUCT { ?field schema:valueReference ?topic . ?field rdfs:label ?f . ?topic rdfs:label ?t }
WHERE { GRAPH ?focus { ?field schema:valueReference ?topic . ?field rdfs:label ?f . ?topic rdfs:label ?t } }";

#[test]
fn a_construct_lens_draws_exactly_its_result() {
    let host = common::host_with(
        None,
        vec![Arc::new(lens(
            EndpointSpace::new(),
            "topics",
            r#"{"renderer": "graph", "bound": 10, "legend": "The topics", "graphs": ["urn:iki:ui:example:graph:contact"]}"#,
            TOPICS,
        )) as Arc<dyn Space>],
    );
    let n = view(&host, "topics", EXAMPLE_GRAPH, &Capability::root()).unwrap();
    let scene = scene_of(&host, &n);
    // The scene is the lens's result: the topic field and its three topics, no more.
    let ids: Vec<&str> = scene.nodes.iter().map(|n| n.id.as_str()).collect();
    let c = |s: &str| format!("urn:iki:ui:example:graph:contact:{s}");
    assert_eq!(
        ids,
        [c("bug"), c("other"), c("question"), c("topic")],
        "{scene:?}"
    );
    let labels: Vec<&str> = scene.nodes.iter().map(|n| n.label.as_str()).collect();
    assert_eq!(labels, ["bug", "other", "question", "topic"]);
    assert_eq!(scene.edges.len(), 3, "{:?}", scene.edges);
    assert!(scene
        .edges
        .iter()
        .all(|e| e.from == c("topic") && e.label == "valueReference"));
    // The selection is the same nodes, as links.
    let selection = of(&n, "list");
    let links: Vec<String> = of(selection[0], "link")
        .iter()
        .map(|l| text(&l.properties["label"]))
        .collect();
    assert_eq!(links, ["bug", "other", "question", "topic"]);
    // The replacement names every edge of it: from, edge, to.
    let replacement = of(&n, "scene")[0].replacement.as_deref().unwrap();
    let rows: Vec<Vec<String>> = of(replacement, "group")
        .iter()
        .filter(|g| g.children.len() == 3)
        .map(|g| {
            of(g, "text")
                .iter()
                .map(|t| text(&t.properties["content"]))
                .collect()
        })
        .collect();
    assert_eq!(
        rows,
        [
            ["From", "Edge", "To"],
            ["topic", "valueReference", "bug"],
            ["topic", "valueReference", "other"],
            ["topic", "valueReference", "question"],
        ],
        "{replacement:?}"
    );
}

fn view_with(
    kernel: &ikigai_core::Kernel,
    lens: &str,
    iri: &str,
    args: &[(&str, &str)],
) -> Result<Node, Error> {
    let mut req = Request::new(Verb::Source, Iri::parse(view_iri(lens, iri)).unwrap());
    for (k, v) in args {
        req = req.with_arg(*k, ikigai_core::ArgRef::Inline(v.as_bytes().to_vec()));
    }
    let r = block_on(kernel.issue(req, &Capability::root()))?;
    Ok(serde_json::from_slice(&r.bytes).expect("a model node"))
}

const ENUMERATION: &str = "http://schema.org/Enumeration";

/// Ledger #3531: a facet's value is bound into the query as a term, and changes the result.
#[test]
fn a_facet_changes_the_result_and_is_its_own_cached_result() {
    let host = common::host(None);
    let all = view_with(&host, "contact-list", EXAMPLE_GRAPH, &[]).unwrap();
    let topics = view_with(
        &host,
        "contact-list",
        EXAMPLE_GRAPH,
        &[("type", ENUMERATION)],
    )
    .unwrap();
    let lists = |n: &Node| -> Vec<String> {
        of(n, "list")
            .iter()
            .map(|l| text(&l.properties["label"]))
            .collect()
    };
    assert_eq!(lists(&all)[1..], ["Fields", "Topics"]);
    assert_eq!(lists(&topics)[1..], ["Topics"], "{topics:?}");
    // The facets are checkboxes, the chosen one checked, in a GET form.
    let boxes = of(&topics, "field");
    assert_eq!(boxes.len(), 2);
    assert!(boxes
        .iter()
        .all(|f| text(&f.properties["input"]) == "checkbox"));
    let checked: Vec<String> = boxes
        .iter()
        .filter(|f| f.hint.contains_key(ikigai_ui::lens::CHECKED))
        .map(|f| text(&f.properties["value"]))
        .collect();
    assert_eq!(checked, [ENUMERATION]);
    assert!(said(&topics).contains("Showing only"), "{}", said(&topics));
    // Each combination is its own result resource, cacheable, and answers its own rows.
    let result = |args: &[(&str, &str)]| {
        let mut req = Request::new(
            Verb::Source,
            Iri::parse(format!(
                "urn:iki:ui:lens:name:contact-list:focus:{EXAMPLE_GRAPH}"
            ))
            .unwrap(),
        );
        for (k, v) in args {
            req = req.with_arg(*k, ikigai_core::ArgRef::Inline(v.as_bytes().to_vec()));
        }
        block_on(host.issue(req, &Capability::root())).unwrap()
    };
    let (a, b) = (result(&[]), result(&[("type", ENUMERATION)]));
    assert!(a.expiry == ikigai_core::Expiry::Never && b.expiry == ikigai_core::Expiry::Never);
    assert_ne!(a.bytes, b.bytes);
    assert_eq!(b.bytes, result(&[("type", ENUMERATION)]).bytes);
}

#[test]
fn a_facet_value_outside_its_allowed_set_is_refused() {
    let host = common::host(None);
    for args in [
        &[("type", "http://schema.org/Person")][..],
        &[("type", "} ; DROP ALL")][..],
        &[("colour", "red")][..],
    ] {
        let e = view_with(&host, "contact-list", EXAMPLE_GRAPH, args).unwrap_err();
        assert!(
            matches!(e, Error::InvalidArgument { .. }),
            "{args:?}: {e:?}"
        );
    }
}

fn resource_view(kernel: &ikigai_core::Kernel, iri: &str) -> Node {
    let r = block_on(kernel.issue(
        Request::new(
            Verb::Source,
            Iri::parse(format!("urn:iki:ui:view:resource:{iri}")).unwrap(),
        ),
        &Capability::root(),
    ))
    .unwrap();
    serde_json::from_slice(&r.bytes).unwrap()
}

#[test]
fn a_resource_with_lenses_offers_them_and_one_without_does_not() {
    let host = common::host(None);
    let n = resource_view(&host, EXAMPLE_GRAPH);
    let choices = of(&n, "choice");
    let lenses: Vec<&&Node> = choices
        .iter()
        .filter(|c| text(&c.properties["name"]) == "lens")
        .collect();
    assert_eq!(lenses.len(), 1, "{n:?}");
    let options: Vec<String> = of(lenses[0], "option")
        .iter()
        .map(|o| text(&o.properties["value"]))
        .collect();
    assert_eq!(
        options,
        [
            "contact-graph",
            "contact-table",
            "contact-list",
            "contact-dashboard",
            "shacl-violations",
            "graph"
        ]
    );
    let form = of(&n, "form")
        .into_iter()
        .find(|f| text(&f.properties["label"]) == "Lenses")
        .unwrap();
    // It opens the lens as a page in the shell (ledger #3538), the IRI one segment.
    assert_eq!(
        text(&form.properties["action"]),
        "/lens/name/contact-graph/resource/urn%3Aiki%3Aui%3Aexample%3Agraph%3Acontact"
    );
    // A resource that declares no lenses is offered none.
    let other = resource_view(&host, "urn:iki:ui:example:graph:contact:email");
    assert!(
        of(&other, "choice")
            .iter()
            .all(|c| text(&c.properties["name"]) != "lens"),
        "{other:?}"
    );
}

fn html(kernel: &ikigai_core::Kernel, screen: &str, args: &[(&str, &str)]) -> String {
    let mut req = Request::new(
        Verb::Source,
        Iri::parse(format!("urn:iki:ui:html:screen:{screen}")).unwrap(),
    );
    for (k, v) in args {
        req = req.with_arg(*k, ikigai_core::ArgRef::Inline(v.as_bytes().to_vec()));
    }
    let r = block_on(kernel.issue(req, &Capability::root())).unwrap();
    String::from_utf8(r.bytes).unwrap()
}

/// Whether a checkbox in `page` starts checked (the lens chooser's radios are not checkboxes).
fn checked_box(page: &str) -> bool {
    page.split("<input ")
        .skip(1)
        .map(|tag| &tag[..tag.find('>').unwrap()])
        .any(|tag| tag.contains("type=\"checkbox\"") && tag.contains(" checked"))
}

/// The html face opens a lensed view, and its form's parameters pick another lens and facets.
#[test]
fn a_lensed_view_has_an_html_route() {
    let host = common::host(None);
    let screen = format!("lens:contact-list:resource:{EXAMPLE_GRAPH}");
    let page = html(&host, &screen, &[]);
    assert!(page.contains("type=\"checkbox\""), "{page}");
    assert!(page.contains("name=\"lens\""), "{page}");
    assert!(
        page.contains(">Topics<") || page.contains("Topics"),
        "{page}"
    );
    assert!(!checked_box(&page), "{page}");
    let page = html(
        &host,
        &screen,
        &[("lens", "contact-list"), ("type", ENUMERATION)],
    );
    assert!(checked_box(&page), "{page}");
    assert!(page.contains("Showing only"), "{page}");
    let page = html(&host, &screen, &[("lens", "contact-table")]);
    assert!(
        page.contains("The contact service&#x27;s fields") || page.contains("fields"),
        "{page}"
    );
    assert!(!page.contains("type=\"checkbox\""), "{page}");
}

/// The radio buttons of the choice named `name` in `page`, as (value, checked).
fn radios(page: &str, name: &str) -> Vec<(String, bool)> {
    page.split("<input ")
        .skip(1)
        .map(|tag| &tag[..tag.find('>').unwrap()])
        .filter(|tag| tag.contains("type=\"radio\"") && tag.contains(&format!("name=\"{name}\"")))
        .map(|tag| {
            let value = tag.split("value=\"").nth(1).unwrap();
            let value = value[..value.find('"').unwrap()].to_string();
            (value, tag.contains(" checked"))
        })
        .collect()
}

/// The lens chooser is one radio group (ledger #3537): a fieldset with its legend, a radio per
/// lens, the shown lens checked, and no select. Native radios move with the arrow keys.
#[test]
fn a_lensed_views_chooser_is_radio_buttons_in_a_fieldset() {
    let host = common::host(None);
    let screen = format!("lens:contact-list:resource:{EXAMPLE_GRAPH}");
    let page = html(&host, &screen, &[]);
    assert!(page.contains("<fieldset"), "{page}");
    assert!(page.contains(">Lens</legend>"), "{page}");
    assert!(!page.contains("<select"), "{page}");
    let lenses = radios(&page, "lens");
    assert_eq!(
        lenses,
        [
            ("contact-graph".to_string(), false),
            ("contact-table".to_string(), false),
            ("contact-list".to_string(), true),
            ("contact-dashboard".to_string(), false),
            ("shacl-violations".to_string(), false),
            ("graph".to_string(), false),
        ],
        "{page}"
    );
    // Each radio has its own label, tied by id.
    for (value, _) in &lenses {
        assert!(page.contains(&format!(">{value}</label>")), "{page}");
    }
    let page = html(&host, &screen, &[("lens", "contact-table")]);
    let checked: Vec<String> = radios(&page, "lens")
        .into_iter()
        .filter(|(_, c)| *c)
        .map(|(v, _)| v)
        .collect();
    assert_eq!(checked, ["contact-table"], "{page}");
}

/// A resource's own view offers its lenses the same way: the chooser carries the hint, and
/// the html face draws it as radios.
#[test]
fn a_resource_views_lens_chooser_is_radio_buttons() {
    let host = common::host(None);
    let n = resource_view(&host, EXAMPLE_GRAPH);
    let form = of(&n, "form")
        .into_iter()
        .find(|f| text(&f.properties["label"]) == "Lenses")
        .unwrap()
        .clone();
    let chooser = of(&form, "choice")[0];
    assert_eq!(
        chooser.hint.get(ikigai_ui::model::RADIO),
        Some(&ikigai_ui::model::Hint::Plain(Value::Text("radio".into()))),
        "{chooser:?}"
    );
    let bytes = serde_json::to_vec(&form).unwrap();
    let screen = EndpointSpace::new().bind(
        Exact::new("urn:iki:ui:screen:name:resource-lenses"),
        fixed(
            "resource-lenses",
            "application/json",
            String::from_utf8(bytes).unwrap(),
        ),
    );
    let host = common::host_with(None, vec![Arc::new(screen) as Arc<dyn Space>]);
    let page = html(&host, "resource-lenses", &[]);
    assert!(page.contains(">Lens</legend>"), "{page}");
    assert!(!page.contains("<select"), "{page}");
    assert_eq!(
        radios(&page, "lens"),
        [
            ("contact-graph".to_string(), true),
            ("contact-table".to_string(), false),
            ("contact-list".to_string(), false),
            ("contact-dashboard".to_string(), false),
            ("shacl-violations".to_string(), false),
            ("graph".to_string(), false),
        ],
        "{page}"
    );
}

/// An html descriptor that does not claim the choice hints keeps the select.
#[test]
fn a_face_that_does_not_claim_the_hint_keeps_the_select() {
    let dir = common::scratch("choice-unclaimed");
    std::fs::create_dir_all(dir.join("target")).unwrap();
    let mut descriptor: serde_json::Value =
        serde_json::from_slice(include_bytes!("../assets/target/html.json")).unwrap();
    descriptor.as_object_mut().unwrap().remove("hints");
    std::fs::write(
        dir.join("target/html.json"),
        serde_json::to_vec(&descriptor).unwrap(),
    )
    .unwrap();
    let host = common::host(Some(&dir));
    let screen = format!("lens:contact-list:resource:{EXAMPLE_GRAPH}");
    let page = html(&host, &screen, &[]);
    assert!(page.contains("<select"), "{page}");
    assert!(
        page.contains("<option value=\"contact-list\" selected>"),
        "{page}"
    );
    assert!(radios(&page, "lens").is_empty(), "{page}");
    assert!(!page.contains("<fieldset"), "{page}");
}

fn page(
    kernel: &ikigai_core::Kernel,
    iri: &str,
    args: &[(&str, &str)],
) -> Result<String, ikigai_core::Error> {
    let mut req = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    for (k, v) in args {
        req = req.with_arg(*k, ikigai_core::ArgRef::Inline(v.as_bytes().to_vec()));
    }
    let r = block_on(kernel.issue(req, &Capability::root()))?;
    Ok(String::from_utf8(r.bytes).unwrap())
}

/// A lensed view is a full page in the shell (ledger #3538): title, theme chooser, status
/// region, tokens.css, shell.js and scene-renderer.js, so the graph lens's canvas draws.
#[test]
fn a_lensed_view_is_a_page_in_the_shell() {
    let host = common::host(None);
    // As the door gives it: the IRI percent-encoded as one segment.
    let encoded = ikigai_ui::lens::html_href("contact-graph", EXAMPLE_GRAPH, &Default::default());
    let rest = encoded
        .strip_prefix("/lens/name/contact-graph/resource/")
        .unwrap();
    let iri = format!("urn:demo:page:lens:contact-graph:resource:{rest}");
    let p = page(&host, &iri, &[("theme", "dark")]).unwrap();
    for shell in [
        "<!doctype html>",
        "data-theme=\"dark\"",
        "<link rel=\"stylesheet\" href=\"/ui/tokens.css\">",
        "<script src=\"/ui/shell.js\"></script>",
        "<script src=\"/ui/scene-renderer.js\" defer></script>",
        "<header>",
        "<div id=\"status\" role=\"status\" aria-live=\"polite\"></div>",
        "<main id=\"main\" tabindex=\"-1\">",
        "name=\"theme\"",
    ] {
        assert!(p.contains(shell), "{shell} not in {p}");
    }
    let title = p
        .split("<title>")
        .nth(1)
        .unwrap()
        .split("</title>")
        .next()
        .unwrap();
    assert!(title.ends_with(&format!(": {EXAMPLE_GRAPH}")), "{title}");
    assert!(
        !title.starts_with("contact-graph"),
        "the legend, not the name: {title}"
    );
    // The lensed view itself, its scene among it.
    let main = p
        .split("<main id=\"main\" tabindex=\"-1\">")
        .nth(1)
        .unwrap();
    assert!(main.contains("<canvas"), "{main}");
    assert!(main.contains("name=\"lens\""), "{main}");
    // Unencoded, the same page.
    let plain = page(
        &host,
        &format!("urn:demo:page:lens:contact-graph:resource:{EXAMPLE_GRAPH}"),
        &[("theme", "dark")],
    )
    .unwrap();
    assert_eq!(plain, p);
    // The view's own form (no action) submits to the page: lens= and facets pick another.
    let list = page(
        &host,
        &iri,
        &[("lens", "contact-list"), ("type", ENUMERATION)],
    )
    .unwrap();
    assert!(list.contains("<main id=\"main\""), "{list}");
    assert!(list.contains(" checked"), "{list}");
    assert!(list.contains("Showing only"), "{list}");
    // A resource that is no single IRI, or a lens that is no name, is refused.
    for bad in [
        "urn:demo:page:lens:contact-graph:resource:urn%3Ax%3Fy",
        "urn:demo:page:lens:contact-graph:resource:urn%3Ax%23y",
        "urn:demo:page:lens:contact-graph:resource:not%20an%20iri",
    ] {
        assert!(
            matches!(
                page(&host, bad, &[]),
                Err(ikigai_core::Error::InvalidArgument { .. })
            ),
            "{bad}"
        );
    }
    // A family that did not turn lenses on serves no lensed page.
    let plain_family = ikigai_core::Kernel::new(Arc::new(ikigai_core::Fallback::new(vec![
        Arc::new(ikigai_ui::space()),
        Arc::new(ikigai_ui::Pages::new("x", "urn:x:").build().unwrap()),
    ])));
    assert!(page(
        &plain_family,
        &format!("urn:x:page:lens:graph:resource:{EXAMPLE_GRAPH}"),
        &[]
    )
    .is_err());
}

#[test]
fn stage_two_named_renderers_are_available_over_demo_queries() {
    let kernel = common::host(None);
    for name in ["thread", "board", "tree", "timeline"] {
        let n = view(
            &kernel,
            &format!("demo-{name}"),
            ikigai_ui::lens::DEMO_GRAPH,
            &Capability::root(),
        )
        .unwrap_or_else(|e| panic!("{name} lens must render: {e}"));
        assert!(
            !of(&n, "link").is_empty(),
            "{name} retains linked selections"
        );
    }
}

fn labeled<'a>(n: &'a Node, label: &str) -> &'a Node {
    fn find<'a>(n: &'a Node, label: &str) -> Option<&'a Node> {
        if n.properties.get("label").is_some_and(|v| text(v) == label) {
            return Some(n);
        }
        n.children.iter().find_map(|c| find(c, label))
    }
    find(n, label).unwrap_or_else(|| panic!("missing {label}: {n:?}"))
}

fn labels(n: &Node) -> Vec<String> {
    of(n, "link")
        .iter()
        .map(|n| text(&n.properties["label"]))
        .collect()
}

fn demo_view(kernel: &ikigai_core::Kernel, name: &str, args: &[(&str, &str)]) -> Node {
    let mut req = Request::new(
        Verb::Source,
        Iri::parse(view_iri(name, ikigai_ui::lens::DEMO_GRAPH)).unwrap(),
    );
    for (k, v) in args {
        req = req.with_arg(*k, ikigai_core::ArgRef::Inline(v.as_bytes().to_vec()));
    }
    let rep = block_on(kernel.issue(req, &Capability::root())).unwrap();
    serde_json::from_slice(&rep.bytes).unwrap()
}

#[test]
fn a_long_thread_keeps_its_root_first_and_last_replies_and_participants() {
    let n = demo_view(&common::host(None), "demo-thread", &[]);
    let threads = labeled(&n, "Threads");
    let links = labels(threads);
    assert!(links.contains(&"How should we render results?".into()));
    assert!(links.contains(&"Use named templates".into()));
    assert!(links.contains(&"Ready for review".into()));
    assert!(!links.contains(&"Keep the links".into()));
    assert!(said(threads).contains("4 replies"));
    let mut participants = labels(labeled(&n, "Participants"));
    participants.sort();
    assert_eq!(participants, ["Ada", "Brian"]);
    assert_eq!(
        labels(labeled(&n, "Selection: resources in this answer")).len(),
        6
    );
}

#[test]
fn board_columns_page_and_a_facet_is_bound_as_a_term() {
    let host = common::host(None);
    let first = demo_view(&host, "demo-board", &[]);
    let second = demo_view(&host, "demo-board", &[("page", "2")]);
    let first_todo = labels(labeled(&first, "Todo"));
    let second_todo = labels(labeled(&second, "Todo"));
    assert!(first_todo.contains(&"Thread renderer".into()));
    assert!(!first_todo.contains(&"Timeline renderer".into()));
    assert!(second_todo.contains(&"Timeline renderer".into()));
    assert!(!second_todo.contains(&"Thread renderer".into()));
    assert!(said(labeled(&second, "Todo")).contains("Page 2 of 2; 4 cards"));
    assert!(labels(labeled(&second, "Doing")).is_empty());
    let filtered = demo_view(
        &host,
        "demo-board",
        &[("onlyStatus", "Todo"), ("page", "2")],
    );
    assert_eq!(
        labels(labeled(&filtered, "Selection: resources in this answer")).len(),
        4
    );
    assert!(!format!("{filtered:?}").contains("Review accessibility"));
    let screen = format!("lens:demo-board:resource:{}", ikigai_ui::lens::DEMO_GRAPH);
    let page = html(
        &host,
        &screen,
        &[
            ("lens", "demo-board"),
            ("page", "2"),
            ("onlyStatus", "Todo"),
        ],
    );
    assert!(page.contains("Page 2 of 2"));
    assert!(checked_box(&page));
    assert!(page.contains("name=\"page\""));
    assert!(
        !page.contains("hx-get="),
        "lens GET controls navigate the page"
    );
    assert!(page.contains("ui-columns"));
    assert!(page.contains("Timeline renderer"));
}

#[test]
fn a_tree_counts_all_descendants_and_discloses_its_display_bound() {
    let n = demo_view(&common::host(None), "demo-tree", &[]);
    let tree = labeled(&n, "Hierarchy");
    assert!(said(tree).contains("5 descendants in this answer"));
    assert!(said(tree).contains("3 descendants in this answer"));
    assert!(said(tree).contains("Hierarchy bound reached"));
    assert_eq!(
        labels(labeled(&n, "Selection: resources in this answer")).len(),
        6
    );
}

#[test]
fn timeline_days_and_rows_follow_time() {
    let n = demo_view(&common::host(None), "demo-timeline", &[]);
    assert_eq!(
        labels(labeled(&n, "2026-11-10")),
        [
            "How should we render results?",
            "Use named templates",
            "Keep the links"
        ]
    );
    assert_eq!(
        labels(labeled(&n, "2026-11-11")),
        [
            "Group the work by status",
            "Ready for review",
            "A second discussion"
        ]
    );
}

#[test]
fn every_structured_renderer_says_when_its_graph_is_withheld() {
    let mut space = host_lenses();
    for renderer in ["thread", "board", "tree", "timeline", "map"] {
        space = lens(
            space,
            &format!("secret-{renderer}"),
            &format!(
                r#"{{"renderer":"{renderer}","bound":3,"legend":"Private","graphs":["{SECRET}"]}}"#
            ),
            "SELECT ?focus ?item WHERE { GRAPH ?focus { ?item ?p ?o } }",
        );
    }
    let kernel = common::host_with(None, vec![Arc::new(space)]);
    for renderer in ["thread", "board", "tree", "timeline", "map"] {
        let n = view(
            &kernel,
            &format!("secret-{renderer}"),
            SECRET,
            &Capability::scoped(std::iter::empty::<&str>()),
        )
        .unwrap();
        assert!(said(&n).contains("withheld"), "{renderer}: {n:?}");
    }
}

#[test]
fn lensed_page_links_round_trip_for_native_navigation() {
    use ikigai_ui::lens::{html_href, screen_from_href, screen_name, Selection};
    let chosen = Selection::from([
        ("page".into(), "2".into()),
        ("onlyStatus".into(), "Todo".into()),
    ]);
    let href = html_href("demo-board", ikigai_ui::lens::DEMO_GRAPH, &chosen);
    assert_eq!(
        screen_from_href(&href).unwrap(),
        screen_name("demo-board", ikigai_ui::lens::DEMO_GRAPH, &chosen)
    );
    for bad in [
        "https://evil.example",
        "/lens/name/../resource/urn:x",
        "/lens/name/tree/resource/%zz",
        "/lens/name/tree/resource/urn:x%3Fy",
    ] {
        assert!(screen_from_href(bad).is_err(), "{bad}");
    }
}

#[test]
fn every_structured_selection_and_related_iri_uses_the_home_mapping() {
    let homes = EndpointSpace::new().bind(
        Exact::new(ikigai_ui::lens::HOME_TABLE),
        fixed(
            "demo-homes",
            "application/json",
            r#"[{"prefix":"urn:iki:ui:example:lenses:","href":"https://example.com/resources/"}]"#
                .into(),
        ),
    );
    let kernel = common::host_with(None, vec![Arc::new(homes)]);
    for name in ["demo-thread", "demo-board", "demo-tree", "demo-timeline"] {
        let n = demo_view(&kernel, name, &[]);
        let selection = labeled(&n, "Selection: resources in this answer");
        assert!(of(selection, "link")
            .iter()
            .all(|n| text(&n.properties["href"]).starts_with("https://example.com/resources/")));
        for link in of(&n, "link").into_iter().filter(|l| {
            text(&l.properties["label"]).starts_with("Assignee:")
                || text(&l.properties["label"]).starts_with("Related:")
        }) {
            assert!(text(&link.properties["href"]).starts_with("https://example.com/resources/"));
        }
    }
}

// Lenses 3 (ledger #3520): a lens whose renderer is `construct` builds the UI model itself.

/// The rendered view's body: the node after the lensed view's heading, link and form.
fn body(n: &Node) -> &Node {
    n.children.last().expect("the renderer's node")
}

#[test]
fn a_construct_lens_builds_the_dashboard_as_the_model() {
    let n = view(
        &common::host(None),
        "contact-dashboard",
        EXAMPLE_GRAPH,
        &Capability::root(),
    )
    .unwrap();
    let board = body(&n);
    assert_eq!(board.kind, "group", "{board:?}");
    assert_eq!(text(&board.properties["label"]), "At a glance");
    // Children in their stated order: the table, then the line under it.
    let kinds: Vec<&str> = board.children.iter().map(|c| c.kind.as_str()).collect();
    assert_eq!(kinds, ["table", "text"]);
    let table = &board.children[0];
    let rows: Vec<Vec<String>> = table
        .children
        .iter()
        .map(|g| {
            g.children
                .iter()
                .map(|c| {
                    text(
                        c.properties
                            .get("content")
                            .unwrap_or_else(|| &c.properties["label"]),
                    )
                })
                .collect()
        })
        .collect();
    assert_eq!(
        rows,
        [
            ["Type", "Count"],
            ["Enumeration", "3"],
            ["PropertyValueSpecification", "4"],
            ["Service", "1"],
        ],
        "the header first, then the rows by IRI: {table:?}"
    );
    assert_eq!(text(&table.children[0].properties["header"]), "column");
    // Every rendered type keeps its IRI and links through the home mapping.
    let hrefs: Vec<String> = of(table, "link")
        .iter()
        .map(|l| text(&l.properties["href"]))
        .collect();
    assert_eq!(
        hrefs,
        [
            ikigai_ui::view::href("http://schema.org/Enumeration"),
            ikigai_ui::view::href("http://schema.org/PropertyValueSpecification"),
            ikigai_ui::view::href("http://schema.org/Service"),
        ]
    );
    assert_eq!(
        text(&board.children[1].properties["content"]),
        "3 of 4 fields are required."
    );
}

/// A host whose lens `name` is a `construct` over `query`, bound `bound`.
fn construct_host(name: &str, bound: usize, query: &str) -> ikigai_core::Kernel {
    let mut space = lens(
        EndpointSpace::new(),
        name,
        &format!(
            r#"{{"renderer": "construct", "bound": {bound}, "legend": "Built", "graphs": ["{{focus}}"]}}"#
        ),
        query,
    );
    space = space.bind(
        Exact::new(SECRET),
        FnEndpoint::new("host-secret", |_: &Invocation<'_>| {
            Ok(Representation::new(
                ReprType::new("text/turtle"),
                b"<urn:a> <urn:b> <urn:c> .".to_vec(),
            ))
        })
        .with_description(
            Description::new("host-secret")
                .title("A secret graph")
                .summary("A graph only a holder of its capability reads.")
                .verb(Verb::Source)
                .requires(SECRET_READ)
                .output("text/turtle"),
        ),
    );
    common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>])
}

const PREFIXES: &str =
    "PREFIX kind: <urn:iki:ui:kind:name:>\nPREFIX ui: <urn:iki:ui:property:name:>\n";
/// The store refuses a binding its query never names, so each names the focus.
const FOCUS: &str = "OPTIONAL { GRAPH ?focus { ?focus ?seen ?it } }";

#[test]
fn a_constructed_model_is_validated_as_any_screen_is() {
    // A heading with no level, a kind that is not one, a property the context does not name,
    // a link whose href is script, a table whose child is not a group, two roots, a cycle: each
    // is a screen no screen could be, refused, never shown.
    for (what, template) in [
        ("a missing required property", "<urn:x:h> a kind:heading ; ui:content \"Hi\" ."),
        ("not a kind", "<urn:x:h> a <urn:x:widget> ; ui:content \"Hi\" ."),
        ("an unnamed predicate", "<urn:x:h> a kind:text ; ui:content \"Hi\" ; <urn:x:p> \"x\" ."),
        ("an unsafe href", "<urn:x:h> a kind:link ; ui:label \"Go\" ; ui:href \"javascript:alert(1)\" ."),
        ("a wrong child", "<urn:x:t> a kind:table ; ui:caption \"T\" ; ui:child <urn:x:c> . <urn:x:c> a kind:text ; ui:content \"c\" ."),
        ("two roots", "<urn:x:a> a kind:text ; ui:content \"a\" . <urn:x:b> a kind:text ; ui:content \"b\" ."),
        ("a cycle", "<urn:x:r> a kind:list ; ui:label \"r\" . <urn:x:a> a kind:list ; ui:label \"a\" ; ui:child <urn:x:b> . <urn:x:b> a kind:list ; ui:label \"b\" ; ui:child <urn:x:a> ."),
        ("a shared child", "<urn:x:r> a kind:list ; ui:label \"r\" ; ui:child <urn:x:a>, <urn:x:b> . <urn:x:a> a kind:list ; ui:label \"a\" ; ui:child <urn:x:c> . <urn:x:b> a kind:list ; ui:label \"b\" ; ui:child <urn:x:c> . <urn:x:c> a kind:text ; ui:content \"c\" ."),
        ("a child not constructed", "<urn:x:r> a kind:list ; ui:label \"r\" ; ui:child <urn:x:gone> ."),
    ] {
        let q = format!("{PREFIXES}CONSTRUCT {{ {template} }} WHERE {{ {FOCUS} }}");
        let e = view(&construct_host("bad", 20, &q), "bad", EXAMPLE_GRAPH, &Capability::root())
            .unwrap_err();
        assert!(
            matches!(&e, Error::InvalidArgument { name, .. } if name == "construct" || name == "model"),
            "{what}: {e:?}"
        );
    }
    // The same vocabulary, well formed, is shown: a heading's level is its integer.
    let q = format!("{PREFIXES}CONSTRUCT {{ <urn:x:h> a kind:heading ; ui:content \"Hi\" ; ui:level 3 . }} WHERE {{ {FOCUS} }}");
    let n = view(
        &construct_host("ok", 20, &q),
        "ok",
        EXAMPLE_GRAPH,
        &Capability::root(),
    )
    .unwrap();
    assert_eq!(body(&n).kind, "heading");
    assert_eq!(body(&n).properties["level"], Value::Number(3));
}

#[test]
fn past_its_bound_a_construct_lens_shows_nothing_and_says_so() {
    let q = format!(
        "{PREFIXES}CONSTRUCT {{ <urn:x:r> a kind:list ; ui:label \"r\" ; ui:child ?i . ?i a kind:text ; ui:content ?o }}
         WHERE {{ {FOCUS} VALUES ?o {{ \"a\" \"b\" \"c\" \"d\" }} BIND(IRI(CONCAT(\"urn:x:i:\", ?o)) AS ?i) }}"
    );
    let n = view(
        &construct_host("many", 3, &q),
        "many",
        EXAMPLE_GRAPH,
        &Capability::root(),
    )
    .unwrap();
    let words = said(&n);
    assert!(
        words.contains("constructed 5 nodes") && words.contains("bound of 3"),
        "{words}"
    );
    assert!(of(&n, "list").is_empty(), "whole or not at all: {n:?}");
    // Within its bound, the whole model.
    let n = view(
        &construct_host("many", 5, &q),
        "many",
        EXAMPLE_GRAPH,
        &Capability::root(),
    )
    .unwrap();
    let list = body(&n);
    let items: Vec<String> = list
        .children
        .iter()
        .map(|c| text(&c.properties["content"]))
        .collect();
    assert_eq!(items, ["a", "b", "c", "d"]);
}

#[test]
fn a_construct_lens_over_a_withheld_graph_says_so_in_words() {
    let q = format!("{PREFIXES}CONSTRUCT {{ ?s a kind:text ; ui:content \"seen\" }} WHERE {{ GRAPH ?focus {{ ?s ?p ?o }} }}");
    let host = construct_host("peek", 10, &q);
    let n = view(
        &host,
        "peek",
        SECRET,
        &Capability::scoped(["urn:cap:nothing"]),
    )
    .unwrap();
    assert!(said(&n).contains("withheld"), "{}", said(&n));
    let n = view(&host, "peek", SECRET, &Capability::root()).unwrap();
    assert_eq!(text(&body(&n).properties["content"]), "seen");
}

#[test]
fn a_construct_lens_is_a_construct_and_read_only() {
    for q in [
        "SELECT ?s WHERE { ?s ?p ?o }",
        "DELETE WHERE { ?s ?p ?o }",
        "PREFIX kind: <urn:iki:ui:kind:name:>\nCONSTRUCT { ?s a kind:text } WHERE { SERVICE <http://evil.example/sparql> { ?s ?p ?o } }",
    ] {
        let e = view(&construct_host("odd", 10, q), "odd", EXAMPLE_GRAPH, &Capability::root())
            .unwrap_err();
        assert!(matches!(e, Error::InvalidArgument { .. }), "{q}: {e:?}");
    }
}

// Lenses 4 (ledger #3521): SHACL violations, and asserted beside derived.

const ROLE: &str = ikigai_ui::model::ROLE;

fn role(n: &Node) -> Option<&'static str> {
    ikigai_ui::model::role(n)
}

fn label(n: &Node) -> String {
    text(&n.properties["label"])
}

/// A table's rows past its header, each as its cells' words.
fn rows(table: &Node) -> Vec<(&Node, Vec<String>)> {
    table
        .children
        .iter()
        .skip(1)
        .map(|row| {
            let cells = row
                .children
                .iter()
                .map(|c| match c.kind.as_str() {
                    "link" => label(c),
                    _ => text(&c.properties["content"]),
                })
                .collect();
            (row, cells)
        })
        .collect()
}

#[test]
fn the_shacl_lens_marks_each_failing_node_by_the_danger_role_and_in_words() {
    let n = view(
        &common::host(None),
        "shacl-violations",
        EXAMPLE_GRAPH,
        &Capability::root(),
    )
    .unwrap();
    // The table form: one row per failure, each in the danger role AND saying what failed.
    let tables = of(&n, "table");
    assert_eq!(tables.len(), 1, "{n:?}");
    let rows = rows(tables[0]);
    let mut nodes: Vec<&str> = rows.iter().map(|(_, c)| c[0].as_str()).collect();
    nodes.sort();
    // `topic` says nothing of being required; its three topics have no description. The
    // fields that conform (name, email, message) are not here.
    assert_eq!(nodes, ["bug", "other", "question", "topic"], "{rows:?}");
    for (row, cells) in &rows {
        assert_eq!(role(row), Some("danger"), "{row:?}");
        assert_eq!(cells[1], "Violation", "the severity, in words: {cells:?}");
    }
    let topic = rows.iter().find(|(_, c)| c[0] == "topic").unwrap();
    assert_eq!(topic.1[2], "The field does not say whether it is required.");
    assert_eq!(
        topic.1[3], "A field says whether it is required",
        "the shape it failed"
    );
    assert_eq!(topic.1[4], "http://schema.org/valueRequired");
    // Every rendered node keeps its IRI: the node and the shape link through the home mapping.
    let links: Vec<String> = of(tables[0], "link")
        .iter()
        .map(|l| text(&l.properties["href"]))
        .collect();
    assert!(
        links
            .iter()
            .any(|h| h.contains("contact%3Atopic") || h.contains("contact:topic")),
        "{links:?}"
    );
    assert!(
        links.iter().any(|h| h.contains("TopicDescribed")),
        "the shape links too: {links:?}"
    );
    // The graph form: a scene of the failing nodes beside the same nodes as links, each in the
    // danger role, saying its severity, its message and its shape.
    assert_eq!(of(&n, "scene").len(), 1, "{n:?}");
    let list = of(&n, "list")
        .into_iter()
        .find(|l| label(l) == "Failing nodes")
        .expect("the failing nodes as a list");
    assert_eq!(list.children.len(), 4);
    for item in &list.children {
        assert_eq!(item.kind, "link");
        assert_eq!(role(item), Some("danger"));
        let words = label(item);
        assert!(words.starts_with("Violation: "), "{words}");
        assert!(words.contains("Shape: "), "{words}");
    }
    // The scene draws exactly those nodes, each labeled with its severity.
    let scene = scene_of(&common::host(None), &n);
    assert_eq!(scene.nodes.len(), 4, "{scene:?}");
    assert!(scene
        .nodes
        .iter()
        .all(|s| s.label.starts_with("Violation: ")));
    // Each severity is a checkbox, bound into the query as a term.
    let severities: Vec<String> = of(&n, "field")
        .iter()
        .filter(|f| text(&f.properties["name"]) == "severity")
        .map(|f| text(&f.properties["value"]))
        .collect();
    assert_eq!(
        severities,
        [
            "http://www.w3.org/ns/shacl#Violation",
            "http://www.w3.org/ns/shacl#Warning",
            "http://www.w3.org/ns/shacl#Info"
        ]
    );
}

#[test]
fn a_severity_facet_keeps_only_that_severity() {
    let host = common::host(None);
    let violations = view_with(
        &host,
        "shacl-violations",
        EXAMPLE_GRAPH,
        &[("severity", "http://www.w3.org/ns/shacl#Violation")],
    )
    .unwrap();
    assert_eq!(rows(of(&violations, "table")[0]).len(), 4);
    // The subset validator reports every failure as a violation: there are no warnings, and the
    // lens says so in words rather than drawing an empty table.
    let warnings = view_with(
        &host,
        "shacl-violations",
        EXAMPLE_GRAPH,
        &[("severity", "http://www.w3.org/ns/shacl#Warning")],
    )
    .unwrap();
    assert!(of(&warnings, "table").is_empty(), "{warnings:?}");
    assert!(
        said(&warnings).contains("found nothing"),
        "{}",
        said(&warnings)
    );
}

#[test]
fn a_withheld_graph_is_said_in_words_by_the_shacl_lens_too() {
    let shapes = EndpointSpace::new().bind(
        Exact::new(format!("urn:iki:ui:lens:shapes:{SECRET}")),
        fixed(
            "host-secret-shapes",
            "text/turtle",
            "@prefix sh: <http://www.w3.org/ns/shacl#> . <urn:s> a sh:NodeShape ; sh:targetNode <urn:a> ; sh:property [ sh:path <urn:z> ; sh:minCount 1 ] .".into(),
        ),
    );
    let host = common::host_with(
        None,
        vec![
            Arc::new(host_lenses()) as Arc<dyn Space>,
            Arc::new(shapes) as Arc<dyn Space>,
        ],
    );
    let n = view(
        &host,
        "shacl-violations",
        SECRET,
        &Capability::scoped(["urn:cap:nothing"]),
    )
    .unwrap();
    assert!(said(&n).contains("withheld"), "{}", said(&n));
    assert!(of(&n, "table").is_empty(), "never an empty renderer");
    // Its holder sees the one failure.
    let n = view(&host, "shacl-violations", SECRET, &Capability::root()).unwrap();
    assert_eq!(rows(of(&n, "table")[0]).len(), 1, "{n:?}");
}

#[test]
fn the_asserted_vs_derived_lens_draws_asserted_solid_and_derived_dashed_and_says_which() {
    let log = ikigai_ui::lens::EXAMPLE_LOG;
    let n = view(
        &common::host(None),
        "asserted-vs-derived",
        log,
        &Capability::root(),
    )
    .unwrap();
    // The legend says, in words, what each line means.
    let legend = of(&n, "list")
        .into_iter()
        .find(|l| label(l) == "Legend")
        .expect("a legend");
    let marks: Vec<_> = legend.children.iter().map(role).collect();
    assert_eq!(marks, [Some("asserted"), Some("derived")]);
    assert!(said(legend).contains("Solid rule: asserted"));
    assert!(said(legend).contains("Dashed rule: derived"));
    let rows = rows(of(&n, "table")[0]);
    // Every row has a role, and its last cell says the same split in words.
    for (row, cells) in &rows {
        let how = &cells[3];
        match role(row) {
            Some("asserted") => assert_eq!(how, "asserted"),
            Some("derived") => assert!(how.starts_with("derived: "), "{how}"),
            other => panic!("a row with no role: {other:?} {cells:?}"),
        }
    }
    let find = |subject: &str, property: &str, value: &str| {
        rows.iter()
            .find(|(_, c)| c[0] == subject && c[1] == property && c[2] == value)
            .map(|(r, c)| (role(r), c[3].clone()))
    };
    // The entries are asserted.
    assert_eq!(
        find("entry 1, the contact form opened", "type", "Entry"),
        Some((Some("asserted"), "asserted".into()))
    );
    // OWL 2 RL derives each entry a prov:Entity, from the asserted axiom: derived only.
    assert_eq!(
        find("entry 1, the contact form opened", "type", "Entity"),
        Some((Some("derived"), "derived: OWL 2 RL entails it".into())),
        "{rows:?}"
    );
    // PROV-O records the summary as derived from the entries, each named.
    let summary: Vec<_> = rows
        .iter()
        .filter(|(_, c)| c[0] == "summary, one message today" && c[1] == "label")
        .map(|(r, c)| (role(r), c[3].as_str()))
        .collect();
    assert_eq!(summary.len(), 1, "one row per triple: {summary:?}");
    assert_eq!(summary[0].0, Some("derived"));
    for entry in ["entry-1", "entry-2"] {
        assert!(
            summary[0]
                .1
                .contains(&format!("urn:iki:ui:example:graph:log:{entry}")),
            "{summary:?}"
        );
    }
    // OWL RL's own axioms about its vocabulary are not shown as the graph's.
    assert!(rows
        .iter()
        .all(|(_, c)| !c[0].starts_with("http://www.w3.org/2002/07/owl#")));
    // Nothing the graph asserts is drawn as derived by reasoning.
    assert!(find("entry 1, the contact form opened", "type", "Entry")
        .is_some_and(|(r, _)| r == Some("asserted")));
}

#[test]
fn a_role_the_query_leaves_empty_is_no_hint() {
    // `tidy` drops a hint that fills to nothing: only the query marks a row.
    let template = serde_json::json!({"kind": "list", "properties": {"label": "L"}, "children": [
        {"repeat": "rows", "each": {"kind": "text", "hint": {ROLE: "{?role}"}, "properties": {"content": "{?x}"}}}
    ]});
    let rows = ikigai_ui::lens::Rows {
        vars: vec!["x".into(), "role".into()],
        rows: vec![
            [
                ("x".to_string(), "a".to_string()),
                ("role".to_string(), "danger".to_string()),
            ]
            .into(),
            [("x".to_string(), "b".to_string())].into(),
        ],
        past: false,
    };
    let fill = ikigai_ui::lens::Fill {
        lens: "l",
        legend: "L",
        focus: "urn:x",
        bound: 5,
        page: 1,
        rows: &rows,
        edges: &Default::default(),
        home: &Default::default(),
    };
    let n = ikigai_ui::lens::expand(&template, &fill).unwrap();
    assert_eq!(role(&n.children[0]), Some("danger"));
    assert!(n.children[1].hint.is_empty(), "{:?}", n.children[1]);
}

#[test]
fn the_html_face_draws_each_role_as_a_class_beside_its_words() {
    let host = common::host(None);
    let page = html(
        &host,
        &format!("lens:shacl-violations:resource:{EXAMPLE_GRAPH}"),
        &[],
    );
    // Four failures, each a danger row in the table and a danger item in the list.
    assert_eq!(
        page.matches("<tr class=\"ui-role-danger\">").count(),
        4,
        "{page}"
    );
    assert_eq!(
        page.matches("<li class=\"ui-role-danger\">").count(),
        4,
        "{page}"
    );
    assert!(page.contains(">Violation: topic. The field does not say whether it is required. Shape: A field says whether it is required.</a>"), "{page}");
    let page = html(
        &host,
        &format!(
            "lens:asserted-vs-derived:resource:{}",
            ikigai_ui::lens::EXAMPLE_LOG
        ),
        &[],
    );
    assert!(
        page.contains("<li class=\"ui-role-asserted\"><p>Solid rule: asserted"),
        "{page}"
    );
    assert!(
        page.contains("<li class=\"ui-role-derived\"><p>Dashed rule: derived"),
        "{page}"
    );
    assert!(page.contains("<tr class=\"ui-role-derived\">"), "{page}");
    assert!(page.contains("<tr class=\"ui-role-asserted\">"), "{page}");
    // The header row plays no role.
    assert!(
        page.contains("<tr><th scope=\"col\"><p>Subject</p></th>"),
        "{page}"
    );
}

const KNOWLEDGE: &str = "urn:iki:ui:example:knowledge:";

#[test]
fn knowledge_lenses_show_cited_evidence() {
    use ikigai_ui::lens::{html_href, screen_name, Selection};
    use scraper::{Html, Selector};

    let kernel = common::host(None);
    let cap = Capability::root();
    let read = |name, resource| {
        let iri = format!("{KNOWLEDGE}{resource}");
        view(&kernel, name, &iri, &cap).unwrap_or_else(|err| panic!("{name} for {iri}: {err}"))
    };

    let answer = read("answer", "answer");
    let statements = of(&answer, "list")[0];
    assert_eq!(statements.children.len(), 3);
    let first = &statements.children[0];
    assert!(said(first).contains("The ferry runs daily."));
    assert!(said(first).contains("Ferries run daily."));
    assert!(said(&statements.children[1]).contains("The ferry leaves from Pier 2."));
    assert!(said(&statements.children[1]).contains("Daily service from Pier 2."));
    assert!(said(&statements.children[2])
        .contains("1 claim was removed: no passage it cited supports it."));
    let passage_href = html_href(
        "passage",
        &format!("{KNOWLEDGE}answer#claim-1"),
        &Selection::new(),
    );
    assert!(of(first, "link").iter().any(|link| {
        text(&link.properties["href"]) == passage_href
            && text(&link.properties["label"]) == "Cited characters 11–29"
    }));
    let claim = read("passage", "answer#claim-1");
    let cited = of(&claim, "text")
        .into_iter()
        .find(|node| ikigai_ui::model::role(node) == Some("cited"))
        .unwrap();
    assert_eq!(text(&cited.properties["content"]), "Ferries run daily.");

    let abstained = read("answer", "abstain");
    assert!(said(&abstained).contains("Abstained. The topic linked to nothing you may read"));
    assert!(said(&abstained).contains("2 claims were removed"));
    assert_eq!(of(&abstained, "list").len(), 1);

    let passage = read("passage", "passage-a");
    assert!(
        said(&passage).contains("⚓ Schedule\n | Ferries run daily. |  Holiday hours may vary.")
    );
    let cited = of(&passage, "text")
        .into_iter()
        .find(|node| ikigai_ui::model::role(node) == Some("cited"))
        .unwrap();
    assert_eq!(text(&cited.properties["content"]), "Ferries run daily.");
    let revision = format!("{KNOWLEDGE}timetable-v2");
    assert!(of(&passage, "link")
        .iter()
        .any(|link| text(&link.properties["href"]) == ikigai_ui::view::href(&revision)));

    let revision_view = format!("{}{revision}", ikigai_ui::view::RESOURCE);
    let revision_node: Node =
        serde_json::from_slice(&common::source(&kernel, &revision_view).unwrap().bytes).unwrap();
    assert!(said(&revision_node).contains("Holiday hours may vary."));

    let whole = read("passage", "passage-b");
    let sections = of(&whole, "list")[0];
    assert_eq!(sections.children.len(), 1);
    assert_eq!(
        text(&sections.children[0].properties["label"]),
        "Cited range"
    );

    let passage_screen = screen_name(
        "passage",
        &format!("{KNOWLEDGE}passage-a"),
        &Selection::new(),
    );
    let passage_html = Html::parse_fragment(&html(&kernel, &passage_screen, &[]));
    let marked = passage_html
        .select(&Selector::parse("mark").unwrap())
        .collect::<Vec<_>>();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].text().collect::<String>(), "Ferries run daily.");
    assert!(passage_html
        .root_element()
        .text()
        .collect::<String>()
        .contains("Cited range"));

    let entity = read("entity-card", "entity");
    let lists = of(&entity, "list");
    assert_eq!(text(&lists[0].properties["label"]), "Accepted facts");
    assert!(said(lists[0]).contains("Daily service from Pier 2."));
    assert!(!said(&entity).contains("Service runs hourly."));
    assert_eq!(text(&lists[1].properties["label"]), "Neighborhood");
    assert_eq!(text(&of(lists[1], "link")[0].properties["label"]), "Pier 2");
    assert!(of(&entity, "scene").is_empty());
    let graph = read("entity-neighborhood", "entity");
    assert!(of(&graph, "scene")[0].replacement.is_some());

    let disagreement = read("disagreement-list", "disagreements");
    let table = of(&disagreement, "table")[0];
    assert_eq!(table.children.len(), 3);
    let cells = &table.children[1].children;
    assert_eq!(cells.len(), 2);
    assert_eq!(said(&cells[0]), "“Ferries run daily.” | Authority rank: 1");
    assert_eq!(
        said(&cells[1]),
        "“Ferries run on weekdays.” | Authority rank: 3"
    );
    assert_eq!(
        said(&table.children[2].children[0]),
        "“Daily service from Pier 2.” | Authority rank: 2"
    );
    let single = read("disagreement-list", "disagreement-a");
    assert_eq!(of(&single, "table")[0].children.len(), 2);
}

#[test]
fn a_passage_uses_the_callers_graph_and_leaves_mismatched_text_unmarked() {
    let config =
        r#"{"renderer":"passage","legend":"Passage","bound":10,"graphs":["urn:host:passage"]}"#;
    let graph = r#"
        @prefix oa: <http://www.w3.org/ns/oa#> .
        @prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
        <urn:host:annotation> a oa:Annotation ; oa:hasTarget [
            oa:hasSource <urn:host:revision> ;
            oa:hasSelector [ a oa:TextQuoteSelector ; oa:exact "old" ],
                           [ a oa:TextPositionSelector ; oa:start 0 ; oa:end 3 ]
        ] .
        <urn:host:revision> rdf:value "new wording" .
    "#;
    let space = EndpointSpace::new()
        .bind(
            Exact::new("urn:iki:ui:lens:name:passage"),
            fixed("host-passage-lens", "application/json", config.into()),
        )
        .bind(
            Exact::new("urn:host:passage"),
            fixed("host-passage", "text/turtle", graph.into()),
        );
    let kernel = common::host_with(None, vec![Arc::new(space)]);
    let passage = view(
        &kernel,
        "passage",
        "urn:host:annotation",
        &Capability::root(),
    )
    .unwrap();
    assert!(said(&passage).contains("The selectors do not agree with this revision."));
    assert!(said(&passage).contains("new wording"));
    assert!(of(&passage, "text")
        .iter()
        .all(|node| ikigai_ui::model::role(node).is_none()));
}

/// The keyed answer IRI ikigai-knowledge gives the topic `oxigraph` over the corpus `work`
/// since edd24e5 (ledger #4926): `urn:knowledge:trail:corpus:{c}:topic:{digest}`, `{digest}`
/// the hex BLAKE3 of the topic text.
const KEYED_TRAIL: &str = "urn:knowledge:trail:corpus:work:topic:\
    146d67ca5190b4895fe4645efcbb31609b05b8a0a6e9fca83796e8c9f17a3c68";

/// ikigai-knowledge's own decision trail, its keyed answer for `topic=oxigraph` with
/// `as=text/turtle`, as its tests answer it (ledger #3915, #4926), through the answer lens
/// focused on that keyed IRI, and its first claim's passage over the ledger comment it cites.
#[test]
fn a_real_decision_trail_renders_through_the_answer_lens() {
    use scraper::Html;

    const TRAIL: &str = KEYED_TRAIL;
    let ledger = r#"
        @prefix ledger: <https://ikigai-rs.dev/ns/ledger#> .
        <urn:iki:ledger:default:comment:4a> ledger:body
            "Decided: we adopt oxigraph, since it already backs ikigai-store." .
    "#;
    let lens = |renderer: &str| {
        format!(
            r#"{{"renderer":"{renderer}","legend":"Decision trail","bound":30,"graphs":["urn:host:trail","urn:host:ledger"]}}"#
        )
    };
    let space = |turtle: &'static str| {
        EndpointSpace::new()
            .bind(
                Exact::new("urn:iki:ui:lens:name:answer"),
                fixed("host-answer-lens", "application/json", lens("answer")),
            )
            .bind(
                Exact::new("urn:iki:ui:lens:name:passage"),
                fixed("host-passage-lens", "application/json", lens("passage")),
            )
            .bind(
                Exact::new("urn:host:trail"),
                fixed("host-trail", "text/turtle", turtle.into()),
            )
            .bind(
                Exact::new("urn:host:ledger"),
                fixed("host-ledger", "text/turtle", ledger.into()),
            )
    };
    let cap = Capability::root();

    let kernel = common::host_with(
        None,
        vec![Arc::new(space(include_str!(
            "fixtures/knowledge-trail-work.ttl"
        )))],
    );
    let answer = view(&kernel, "answer", TRAIL, &cap).unwrap();
    let statements = of(&answer, "list")[0];
    assert_eq!(statements.children.len(), 3, "{}", said(&answer));
    let first = said(&statements.children[0]);
    assert!(first.contains("Brian decided to adopt oxigraph, on the item's first comment."));
    assert!(first.contains("“we adopt oxigraph, since it already backs ikigai-store”"));
    assert!(of(&statements.children[0], "link")
        .iter()
        .any(|link| { text(&link.properties["label"]) == "Cited characters 9–63" }));
    assert!(of(&statements.children[0], "link")
        .iter()
        .any(|link| { text(&link.properties["label"]) == "urn:iki:ledger:default:comment:4a" }));
    let second = said(&statements.children[1]);
    assert!(second.contains("The migration of old graphs is still open."));
    assert!(of(&statements.children[1], "link")
        .iter()
        .any(|link| { text(&link.properties["label"]) == "Cited characters 12–56" }));
    assert!(said(&statements.children[2])
        .contains("3 claims were removed: no passage it cited supports it."));
    let page = Html::parse_fragment(&html(
        &kernel,
        &ikigai_ui::lens::screen_name("answer", TRAIL, &ikigai_ui::lens::Selection::new()),
        &[],
    ));
    let words = page.root_element().text().collect::<String>();
    assert!(words.contains("Brian decided to adopt oxigraph"), "{words}");

    let first_claim =
        format!("{TRAIL}#claim-340ca50e0f665d6e2a9c829a963aff715c6284b7b65e2e7a190a3a61aca0a975-1");
    let passage = view(&kernel, "passage", &first_claim, &cap).unwrap();
    let cited = of(&passage, "text")
        .into_iter()
        .find(|node| ikigai_ui::model::role(node) == Some("cited"))
        .unwrap();
    assert_eq!(
        text(&cited.properties["content"]),
        "we adopt oxigraph, since it already backs ikigai-store"
    );
    assert_eq!(
        said(&passage),
        "Cited offsets 9–63 (end exclusive) | Decided:  | \
         we adopt oxigraph, since it already backs ikigai-store | ."
    );

    let kernel = common::host_with(
        None,
        vec![Arc::new(space(include_str!(
            "fixtures/knowledge-trail-abstained.ttl"
        )))],
    );
    let abstained = view(&kernel, "answer", TRAIL, &cap).unwrap();
    assert!(
        said(&abstained).contains("Abstained."),
        "{}",
        said(&abstained)
    );
    assert!(said(&abstained).contains("2 claims were removed"));
    assert_eq!(of(&abstained, "list").len(), 1, "no citations");
}

/// The answer lens over a keyed-subject trail (ledger #4936): focused on the keyed answer IRI it
/// renders each claim, in its `n` order and not its claim digest's; focused on the unkeyed
/// `urn:knowledge:trail:corpus:{c}` it renders no claim, since no claim is named under it.
#[test]
fn the_answer_lens_reads_the_keyed_trail_answer_in_claim_order() {
    let real = include_str!("fixtures/knowledge-trail-work.ttl");
    // The same answer with its two claims numbered the other way round, so the claim whose
    // digest sorts first is the second.
    let swapped = real
        .replace("a975-1", "a975-#")
        .replace("e605-2", "e605-1")
        .replace("a975-#", "a975-2");
    let answer = |turtle: String, focus: &str| {
        let space = EndpointSpace::new()
            .bind(
                Exact::new("urn:iki:ui:lens:name:answer"),
                fixed(
                    "host-answer-lens",
                    "application/json",
                    r#"{"renderer":"answer","legend":"Decision trail","bound":30,"graphs":["urn:host:trail"]}"#
                        .into(),
                ),
            )
            .bind(
                Exact::new("urn:host:trail"),
                fixed("host-trail", "text/turtle", turtle),
            );
        let kernel = common::host_with(None, vec![Arc::new(space)]);
        view(&kernel, "answer", focus, &Capability::root()).unwrap()
    };
    let claims = |n: &Node| -> Vec<String> {
        of(n, "list")
            .first()
            .map(|list| list.children.iter().map(said).collect())
            .unwrap_or_default()
    };

    let keyed = answer(real.into(), KEYED_TRAIL);
    let got = claims(&keyed);
    assert_eq!(got.len(), 3, "{}", said(&keyed));
    assert!(
        got[0].contains("Brian decided to adopt oxigraph"),
        "{got:?}"
    );
    assert!(
        got[1].contains("The migration of old graphs is still open."),
        "{got:?}"
    );
    assert!(got[2].contains("3 claims were removed"), "{got:?}");

    let swapped = answer(swapped, KEYED_TRAIL);
    let got = claims(&swapped);
    assert_eq!(got.len(), 3, "{}", said(&swapped));
    assert!(
        got[0].contains("The migration of old graphs is still open."),
        "{got:?}"
    );
    assert!(
        got[1].contains("Brian decided to adopt oxigraph"),
        "{got:?}"
    );

    let unkeyed = answer(real.into(), "urn:knowledge:trail:corpus:work");
    assert!(
        claims(&unkeyed).iter().all(|c| !c.contains("oxigraph")),
        "{}",
        said(&unkeyed)
    );
}

// The map renderer (ledger #3887): points and regions from `geo:` URIs and WKT literals, with a
// table of the same rows, the same links, as its accessible equivalent.

fn map_screen() -> String {
    format!("lens:demo-map:resource:{}", ikigai_ui::lens::DEMO_GRAPH)
}

/// The table's rows: (place, where in words, coordinates as given, href).
fn map_rows(n: &Node) -> Vec<(String, String, String, String)> {
    let table = of(n, "table")[0];
    table.children[1..]
        .iter()
        .map(|row| {
            let link = &row.children[0];
            (
                text(&link.properties["label"]),
                text(&row.children[1].properties["content"]),
                text(&row.children[2].properties["content"]),
                link.properties.get("href").map(text).unwrap_or_default(),
            )
        })
        .collect()
}

/// The description of each facet checkbox, by its value: its live count in words.
fn counts(n: &Node) -> Vec<(String, Option<String>)> {
    of(n, "field")
        .iter()
        .filter(|f| text(&f.properties["input"]) == "checkbox")
        .map(|f| {
            (
                text(&f.properties["value"]),
                f.properties.get("description").map(text),
            )
        })
        .collect()
}

/// The hrefs of the map's places in the html, in order.
fn map_hrefs(page: &str) -> Vec<String> {
    page.split("<a class=\"ui-map-place\" href=\"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].replace("&amp;", "&"))
        .collect()
}

#[test]
fn a_map_lens_is_a_table_of_its_places_said_in_words() {
    let n = demo_view(&common::host(None), "demo-map", &[]);
    let rows = map_rows(&n);
    let places: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(
        places,
        [
            "Archive (address only)",
            "Office",
            "Park",
            "River walk",
            "Station"
        ]
    );
    assert_eq!(rows[1].1, "A point at 48.2082° N, 16.3738° E");
    assert_eq!(rows[4].1, "A point at 48.1855° N, 16.3755° E", "a geo: URI");
    assert!(
        rows[2].1.starts_with("A region from 48.21° N"),
        "{}",
        rows[2].1
    );
    assert!(
        rows[3].1.starts_with("A line of 3 positions"),
        "{}",
        rows[3].1
    );
    assert!(
        rows[0].1.starts_with("Not on the map: "),
        "the row is kept and says why"
    );
    assert_eq!(rows[4].2, "geo:48.1855,16.3755", "the coordinates as given");
    for r in &rows {
        assert!(!r.3.is_empty(), "every place links: {r:?}");
    }
}

#[test]
fn the_html_map_links_each_place_where_its_row_links() {
    let host = common::host(None);
    let page = html(&host, &map_screen(), &[]);
    let model = demo_view(&host, "demo-map", &[]);
    let drawn: Vec<String> = map_rows(&model)
        .into_iter()
        .filter(|r| !r.1.starts_with("Not on the map"))
        .map(|r| r.3)
        .collect();
    assert_eq!(
        map_hrefs(&page),
        drawn,
        "the map selects what the rows select"
    );
    for href in &drawn {
        assert!(
            page.contains(&format!("<a href=\"{}\">", href.replace('&', "&amp;"))),
            "the table links {href} too"
        );
    }
    assert!(page.contains("<figure class=\"ui-map\">"));
    assert!(page.contains("4 places drawn on the map"));
    assert!(page.contains("1 row has no coordinates the map can draw"));
    // The map is aria-hidden and takes no tab stop; the table, linked from its caption, is the
    // way in.
    assert!(page.contains("aria-hidden=\"true\" focusable=\"false\""));
    assert_eq!(
        page.matches("tabindex=\"-1\"").count(),
        drawn.len(),
        "every map link is out of the tab order"
    );
    let id = page
        .split("<a class=\"ui-map-text\" href=\"#")
        .nth(1)
        .map(|s| &s[..s.find('"').unwrap()])
        .unwrap();
    let table_at = page
        .find(&format!("id=\"{id}\""))
        .expect("the table's container");
    assert!(page[table_at..].contains("<table class=\"ui-table\">"));
    assert!(
        !page.contains("<image"),
        "no base map unless the host configures one"
    );
    assert!(
        !page.contains("http://") && !page.contains("https://"),
        "no third-party URL"
    );
}

fn tiles_host(config: &str) -> ikigai_core::Kernel {
    common::host_with(
        None,
        vec![Arc::new(EndpointSpace::new().bind(
            Exact::new(ikigai_ui::map::TILES),
            fixed("host-map-tiles", "application/json", config.into()),
        ))],
    )
}

#[test]
fn the_base_map_is_the_hosts_configured_tiles() {
    let page = html(
        &tiles_host(
            r#"{"template": "/tiles/{z}/{x}/{y}.png", "attribution": "Demo tiles", "max_zoom": 16}"#,
        ),
        &map_screen(),
        &[],
    );
    let tiles = page
        .matches("<image class=\"ui-map-tile\" href=\"/tiles/")
        .count();
    assert!(
        (1..=ikigai_ui::map::MAX_TILES).contains(&tiles),
        "{tiles}: {page}"
    );
    assert!(page.contains("Base map: Demo tiles."));
    // A template off this origin is refused, said in words, and the places are still drawn.
    let page = html(
        &tiles_host(
            r#"{"template": "https://tiles.example.org/{z}/{x}/{y}.png", "attribution": "x"}"#,
        ),
        &map_screen(),
        &[],
    );
    assert!(!page.contains("<image") && !page.contains("tiles.example.org"));
    assert!(page.contains("No base map: urn:iki:ui:map:tiles: the template"));
    assert_eq!(map_hrefs(&page).len(), 4);
}

#[test]
fn a_face_that_does_not_claim_the_map_hints_keeps_the_table() {
    let dir = common::scratch("map-unclaimed");
    std::fs::create_dir_all(dir.join("target")).unwrap();
    let mut descriptor: serde_json::Value =
        serde_json::from_slice(include_bytes!("../assets/target/html.json")).unwrap();
    descriptor["hints"]
        .as_array_mut()
        .unwrap()
        .retain(|h| h != "urn:iki:ui:hint:map:");
    std::fs::write(
        dir.join("target/html.json"),
        serde_json::to_vec(&descriptor).unwrap(),
    )
    .unwrap();
    let page = html(&common::host(Some(&dir)), &map_screen(), &[]);
    assert!(!page.contains("<svg") && !page.contains("ui-map"), "{page}");
    assert!(page.contains("A point at 48.2082° N, 16.3738° E"), "{page}");
}
#[test]
fn session_trail_exposes_recorded_call_details_in_time_order() {
    let n = demo_view(&common::host(None), "demo-session", &[]);
    let words = said(&n);
    for detail in [
        "read",
        "ok",
        "125",
        "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "write",
        "refused",
        "30",
        "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    ] {
        assert!(words.contains(detail), "missing {detail}: {words}");
    }
    assert!(words.find("read").unwrap() < words.find("write").unwrap());
}

#[test]
fn session_html_contains_the_text_equivalent_without_a_live_region() {
    let host = common::host(None);
    let screen = format!("lens:demo-session:resource:{}", ikigai_ui::lens::DEMO_GRAPH);
    let page = html(&host, &screen, &[]);
    assert!(page.contains("Arguments digest:"));
    assert!(page.contains("urn:log:tool:name:read"));
    assert!(!page.contains("fixture-secret-args"));
    assert!(!page.contains("fixture-secret-result"));
    assert!(
        !page.contains("aria-live"),
        "session activity must stay quiet: {page}"
    );
}

/// Ledger #3945: each facet value says how many rows it would select, counted by the lens's
/// own query with that value bound, so the count is the rows choosing it shows.
#[test]
fn each_facet_value_says_how_many_rows_it_selects() {
    let host = common::host(None);
    let all = view_with(&host, "shacl-violations", EXAMPLE_GRAPH, &[]).unwrap();
    assert_eq!(
        counts(&all),
        [
            (
                "http://www.w3.org/ns/shacl#Violation".into(),
                Some("Selects 4 rows.".into())
            ),
            (
                "http://www.w3.org/ns/shacl#Warning".into(),
                Some("Selects no rows.".into())
            ),
            (
                "http://www.w3.org/ns/shacl#Info".into(),
                Some("Selects no rows.".into())
            ),
        ]
    );
    // A value already chosen keeps its count, and the others say what choosing them instead
    // would select: the facet's own choice is replaced, never added to.
    let board = demo_view(
        &host,
        "demo-board",
        &[("onlyStatus", "Todo"), ("page", "2")],
    );
    let unchosen = demo_view(&host, "demo-board", &[]);
    assert_eq!(counts(&board), counts(&unchosen));
    let said: Vec<Option<String>> = counts(&board).into_iter().map(|(_, d)| d).collect();
    assert_eq!(
        said,
        [
            Some("Selects 4 rows.".into()),
            Some("Selects 1 row.".into()),
            Some("Selects 1 row.".into())
        ],
        "{board:?}"
    );
}

/// Ledger #3945: a count is read under the caller's capability, so a value over what the
/// caller may not read is never counted, and the holder sees its count.
#[test]
fn a_facet_over_what_the_caller_may_not_read_is_never_counted() {
    let space = lens(
        host_lenses(),
        "secret-faceted",
        r#"{"renderer": "table", "bound": 5, "legend": "The secret, by object", "graphs": ["{focus}"], "facets": [{"name": "object", "label": "Only this object", "variable": "o", "type": "uri", "values": ["urn:c", "urn:d"]}]}"#,
        "SELECT ?focus ?s ?o WHERE { GRAPH ?focus { ?s ?p ?o } }",
    );
    let kernel = common::host_with(None, vec![Arc::new(space)]);
    let n = view(
        &kernel,
        "secret-faceted",
        SECRET,
        &Capability::scoped(["urn:cap:nothing"]),
    )
    .unwrap();
    assert!(said(&n).contains("withheld"), "{}", said(&n));
    for (value, description) in counts(&n) {
        let d = description.unwrap_or_default();
        assert!(
            !d.contains("Selects"),
            "{value}: counted without the grant: {d}"
        );
        assert!(d.contains("Not counted"), "{value}: {d}");
    }
    let n = view(&kernel, "secret-faceted", SECRET, &Capability::root()).unwrap();
    assert_eq!(
        counts(&n),
        [
            ("urn:c".into(), Some("Selects 1 row.".into())),
            ("urn:d".into(), Some("Selects no rows.".into()))
        ]
    );
}

/// A host whose lens `counted` reads the graph `urn:host:graph:counted` through `graph`, and
/// how many times the graph was read, so a test sees each request a render makes.
fn counted_host(
    values: usize,
    graph: impl Fn(usize) -> Result<Representation, Error> + Send + Sync + 'static,
) -> (ikigai_core::Kernel, Arc<std::sync::atomic::AtomicUsize>) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let reads = Arc::new(AtomicUsize::new(0));
    let seen = reads.clone();
    // Up to 32 values a facet, over the object, then the predicate, then the subject.
    let values: Vec<String> = (0..values).map(|i| format!("\"urn:v{i}\"")).collect();
    let facets: Vec<String> = values
        .chunks(32)
        .zip(["o", "p", "s"])
        .map(|(vs, var)| {
            format!(
                r#"{{"name": "only_{var}", "label": "Only this {var}", "variable": "{var}", "type": "uri", "values": [{}]}}"#,
                vs.join(", ")
            )
        })
        .collect();
    let space = lens(
        EndpointSpace::new(),
        "counted",
        &format!(
            r#"{{"renderer": "table", "bound": 5, "legend": "Counted", "graphs": ["{{focus}}"], "facets": [{}]}}"#,
            facets.join(", ")
        ),
        "SELECT ?focus ?s ?p ?o WHERE { GRAPH ?focus { ?s ?p ?o } }",
    )
    .bind(
        Exact::new("urn:host:graph:counted"),
        FnEndpoint::new("host-counted", move |_: &Invocation<'_>| {
            graph(seen.fetch_add(1, Ordering::SeqCst))
        })
        .with_description(
            Description::new("host-counted")
                .title("A counted graph")
                .summary("A graph that says how often it is read.")
                .verb(Verb::Source)
                .output("text/turtle"),
        ),
    );
    (
        common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]),
        reads,
    )
}

fn turtle() -> Result<Representation, Error> {
    Ok(Representation::new(
        ReprType::new("text/turtle"),
        b"<urn:a> <urn:b> <urn:v0> .".to_vec(),
    ))
}

/// Ledger #3945 (hub review of PR 111): a count that fails for any reason but a denial never
/// fails the view the result already rendered; the value says it could not be counted.
#[test]
fn a_count_that_fails_leaves_the_view_rendered_and_says_so() {
    // A render reads the graph twice for the result itself; every count's read after them fails.
    let (kernel, _) = counted_host(2, |n| {
        if n < 2 {
            turtle()
        } else {
            Err(Error::Endpoint("the store ran past its time budget".into()))
        }
    });
    let n = view(
        &kernel,
        "counted",
        "urn:host:graph:counted",
        &Capability::root(),
    )
    .unwrap();
    assert_eq!(of(&n, "table").len(), 1, "the result rendered: {n:?}");
    assert_eq!(
        counts(&n),
        [
            (
                "urn:v0".into(),
                Some("Not counted: the count could not be read.".into())
            ),
            (
                "urn:v1".into(),
                Some("Not counted: the count could not be read.".into())
            ),
        ]
    );
}

/// Ledger #3945 (hub review of PR 111): when the result itself is denied, nothing is counted
/// and no count is asked for: each value says so without a request.
#[test]
fn a_denied_result_issues_no_count_requests() {
    let denied = |values| {
        let (kernel, reads) = counted_host(values, |_| {
            Err(Error::Denied("needs urn:cap:host:counted".into()))
        });
        let n = view(
            &kernel,
            "counted",
            "urn:host:graph:counted",
            &Capability::root(),
        )
        .unwrap();
        (n, reads.load(std::sync::atomic::Ordering::SeqCst))
    };
    let (one, alone) = denied(1);
    let (n, reads) = denied(3);
    assert!(said(&n).contains("withheld"), "{}", said(&n));
    // A count would be one more read of the graph each: three values read what one does.
    assert_eq!(
        reads, alone,
        "the values were counted: {reads} reads, not {alone}"
    );
    assert_eq!(counts(&one).len(), 1);
    for (value, d) in counts(&n) {
        assert_eq!(
            d.as_deref(),
            Some("Not counted: you may not read what this lens reads."),
            "{value}"
        );
    }
}

/// Ledger #3945 (hub review of PR 111): a render counts at most 64 facet values; the rest
/// say why they were not counted.
#[test]
fn a_render_counts_at_most_64_facet_values() {
    let (kernel, _) = counted_host(70, |_| turtle());
    let n = view(
        &kernel,
        "counted",
        "urn:host:graph:counted",
        &Capability::root(),
    )
    .unwrap();
    let said: Vec<String> = counts(&n).into_iter().map(|(_, d)| d.unwrap()).collect();
    assert_eq!(said.len(), 70);
    assert_eq!(said[0], "Selects 1 row.");
    assert!(
        said[1..64].iter().all(|d| d == "Selects no rows."),
        "{said:?}"
    );
    assert!(
        said[64..]
            .iter()
            .all(|d| d == "Not counted: too many facet values to count."),
        "{said:?}"
    );
}

#[test]
fn empty_sentence_fills_only_chosen_facets_once_as_text() {
    let space = lens(
        host_lenses(),
        "alerts",
        r#"{"renderer":"table","bound":5,"legend":"Alerts","graphs":["{focus}"],
            "facets":[{"name":"since","label":"Since","values":["08:00","<b>{focus}</b>"]}],
            "empty":"{legend} ({lens}): nothing since {facet:since}."}"#,
        "SELECT ?focus ?s ?since WHERE { GRAPH ?focus { ?s <urn:missing> ?since } }",
    )
    .bind(
        Exact::new(format!("urn:iki:ui:lens:instance:{SECRET}")),
        fixed("alert-lenses", "application/json", r#"["alerts"]"#.into()),
    );
    let kernel = common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]);
    let n = view(&kernel, "alerts", SECRET, &Capability::root()).unwrap();
    assert_eq!(
        said(&n),
        format!("Alerts: the query found nothing for {SECRET}.")
    );
    let n = view_with(&kernel, "alerts", SECRET, &[("since", "08:00")]).unwrap();
    assert_eq!(body(&n).kind, "text");
    assert_eq!(
        text(&body(&n).properties["content"]),
        "Alerts (alerts): nothing since 08:00."
    );
    assert!(of(&n, "table").is_empty());
    let page = html(
        &kernel,
        &format!("lens:alerts:resource:{SECRET}"),
        &[("lens", "alerts"), ("since", "<b>{focus}</b>")],
    );
    assert!(
        page.contains("Alerts (alerts): nothing since &lt;b&gt;{focus}&lt;/b&gt;."),
        "{page}"
    );
    assert!(!page.contains("<b>"));
    assert!(
        checked_box(&page) && page.contains("method=\"get\"") && page.contains(">Show</button>"),
        "{page}"
    );
    assert!(matches!(
        view_with(&kernel, "alerts", SECRET, &[("since", "forged")]),
        Err(Error::InvalidArgument { .. })
    ));
}

#[test]
fn empty_sentence_for_graphs_and_constructed_models_keeps_denials_distinct() {
    let query = "CONSTRUCT { ?s ?p ?o } WHERE { GRAPH ?focus { ?s ?p ?o } FILTER(false) }";
    let default = construct_host("missing", 5, query);
    let n = view(&default, "missing", SECRET, &Capability::root()).unwrap();
    assert_eq!(
        said(&n),
        format!("Built: the query constructed nothing for {SECRET}.")
    );

    for renderer in ["graph", "construct"] {
        let space = lens(
            host_lenses(),
            "missing",
            &format!(
                r#"{{"renderer":"{renderer}","bound":5,"legend":"Alerts","graphs":["{{focus}}"],"empty":"No alerts."}}"#
            ),
            query,
        );
        let kernel = common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]);
        let n = view(
            &kernel,
            "missing",
            SECRET,
            &Capability::scoped([SECRET_READ]),
        )
        .unwrap();
        assert_eq!(said(&n), "No alerts.");
        assert!(of(&n, "scene").is_empty());
        let n = view(
            &kernel,
            "missing",
            SECRET,
            &Capability::scoped(["urn:cap:nothing"]),
        )
        .unwrap();
        assert!(
            said(&n).contains("withheld") && !said(&n).contains("No alerts."),
            "{n:?}"
        );
    }
}

#[test]
fn empty_sentence_does_not_replace_a_false_answer_or_a_malformed_result() {
    let space = lens(
        host_lenses(),
        "ask",
        r#"{"renderer":"table","bound":5,"legend":"Alerts","graphs":["{focus}"],"empty":"No alerts."}"#,
        "ASK WHERE { GRAPH ?focus { ?s <urn:missing> ?o } }",
    );
    let kernel = common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]);
    let n = view(&kernel, "ask", SECRET, &Capability::root()).unwrap();
    assert_eq!(of(&n, "table").len(), 1);
    assert!(
        said(&n).contains("no") && !said(&n).contains("No alerts."),
        "{n:?}"
    );
    assert!(
        matches!(ikigai_ui::lens::rows(br#"{"results":{}}"#, 5), Err(Error::InvalidArgument { name, .. }) if name == "result")
    );
}

#[test]
fn empty_sentence_refuses_bad_templates_and_limits_expansion() {
    for template in [
        " ",
        "{",
        "}",
        "{}",
        "{?row}",
        "{facet:unknown}",
        "{scopes}",
        "{focus}{bad}",
    ] {
        let data =
            serde_json::json!({"renderer":"table","bound":5,"legend":"Alerts","empty":template});
        let error =
            ikigai_ui::lens::Lens::parse(data.to_string().as_bytes(), "alerts").unwrap_err();
        assert!(
            matches!(error, Error::InvalidArgument { name, detail } if name == "lens" && detail.contains("empty")),
            "{template}"
        );
    }
    let data = serde_json::json!({"renderer":"table","bound":5,"legend":"x".repeat(1024),"graphs":["{focus}"],"empty":"{legend}".repeat(65)});
    let space = lens(
        host_lenses(),
        "large",
        &data.to_string(),
        "SELECT ?focus ?s WHERE { GRAPH ?focus { ?s <urn:missing> ?o } }",
    );
    let kernel = common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]);
    assert!(
        matches!(view(&kernel, "large", SECRET, &Capability::root()), Err(Error::InvalidArgument { name, detail }) if name == "lens" && detail.contains("too large"))
    );
}

#[test]
fn a_large_answer_uses_the_declared_table_and_explains_why() {
    let space = lens(EndpointSpace::new(), "adaptive",
        r#"{"renderer":"graph","large":{"nodes":2,"edges":5,"renderer":"table"},"bound":4,"legend":"Nodes"}"#,
        "SELECT ?focus ?node ?label WHERE { VALUES (?node ?label) { (<urn:a> 'A') (<urn:b> 'B') (<urn:c> 'C') } }");
    let kernel = common::host_with(None, vec![Arc::new(space)]);
    let n = view(&kernel, "adaptive", EXAMPLE_GRAPH, &Capability::root()).unwrap();
    assert!(of(&n, "scene").is_empty());
    assert_eq!(of(&n, "table").len(), 1);
    assert!(said(&n)
        .contains("This answer has 3 nodes, so it is shown as a table instead of a drawing."));
}

fn adaptive(definition: serde_json::Value, query: &str) -> ikigai_core::Kernel {
    let space = lens(host_lenses(), "adaptive", &definition.to_string(), query);
    common::host_with(None, vec![Arc::new(space)])
}

#[test]
fn row_limits_and_display_bounds_are_independent() {
    for (limit, bound) in [(3, 6), (6, 3), (3, 3)] {
        for count in 0..=7 {
            let values = (1..=count)
                .map(|i| format!("(<urn:{i}> 'Row {i}' 'Group')"))
                .collect::<String>();
            let kernel = adaptive(serde_json::json!({
                "renderer":"list", "bound":bound, "legend":"Results",
                "large":{"rows":limit, "renderer":"table"}
            }), &format!("SELECT ?focus ?item ?label ?group WHERE {{ VALUES (?item ?label ?group) {{ {values} }} }} ORDER BY ?item"));
            let n = view(&kernel, "adaptive", EXAMPLE_GRAPH, &Capability::root()).unwrap();
            let words = said(&n);
            assert_eq!(of(&n, "table").len(), usize::from(count > limit), "{words}");
            assert_eq!(words.contains("This answer has"), count > limit, "{words}");
            assert_eq!(
                words.contains("Showing the first"),
                count > bound,
                "{words}"
            );
            assert_eq!(words.contains("found nothing"), count == 0);
            if count > limit {
                let size = if count > bound.max(limit) {
                    format!("more than {}", bound.max(limit))
                } else {
                    count.to_string()
                };
                assert!(
                    words.contains(&format!(
                        "This answer has {size} rows, so it is shown as a table instead of a list."
                    )),
                    "{words}"
                );
                assert_eq!(of(&n, "table")[0].children.len(), 1 + count.min(bound));
            }
        }
    }
}

#[test]
fn graph_limits_count_distinct_nodes_and_every_edge_before_display_truncation() {
    for edges in 1..=3 {
        let pairs = (1..=edges)
            .map(|i| format!("<urn:{i}> "))
            .collect::<String>();
        for (node_limit, edge_limit, unit) in [(3, 10, "nodes"), (10, 2, "edges")] {
            let kernel = adaptive(serde_json::json!({
                "renderer":"graph", "bound":2, "legend":"Links",
                "large":{"nodes":node_limit, "edges":edge_limit, "renderer":"table"}
            }), &format!("CONSTRUCT {{ ?focus <urn:p> ?to }} WHERE {{ VALUES ?focus {{ <{EXAMPLE_GRAPH}> }} VALUES ?to {{ {pairs} }} }}"));
            let n = view(&kernel, "adaptive", EXAMPLE_GRAPH, &Capability::root()).unwrap();
            if edges == 3 {
                let count = if unit == "nodes" { 4 } else { 3 };
                assert!(
                    said(&n).contains(&format!("This answer has {count} {unit},")),
                    "{}",
                    said(&n)
                );
                assert_eq!(of(&n, "table")[0].children.len(), 3);
                assert!(said(&n).contains("Showing the first 2"));
            } else {
                assert!(!said(&n).contains("This answer has"));
                let scene = of(&n, "scene")[0];
                assert_eq!(
                    of(scene.replacement.as_ref().unwrap(), "table")[0]
                        .children
                        .len(),
                    edges + 1
                );
            }
        }
    }
}

#[test]
fn select_graph_counts_only_drawn_nodes_and_respects_query_limit() {
    for (limit, expected) in [(3, false), (4, true)] {
        let kernel = adaptive(serde_json::json!({
            "renderer":"graph", "bound":5, "legend":"Nodes",
            "large":{"nodes":1, "renderer":"table"}
        }), &format!("SELECT ?focus ?node ?label WHERE {{ VALUES (?node ?label) {{ (<urn:a> 'A') (<urn:a> 'B') ('literal' 'C') (<urn:b> 'D') }} }} ORDER BY ?label LIMIT {limit}"));
        let n = view(&kernel, "adaptive", EXAMPLE_GRAPH, &Capability::root()).unwrap();
        assert_eq!(said(&n).contains("This answer has 2 nodes,"), expected);
        assert_eq!(of(&n, "scene").is_empty(), expected);
    }
}

#[test]
fn a_denied_answer_never_reveals_its_size_or_the_switch() {
    let kernel = adaptive(
        serde_json::json!({
            "renderer":"graph", "bound":5, "legend":"Private", "graphs":["{focus}"],
            "large":{"nodes":1, "renderer":"table"}
        }),
        "CONSTRUCT { ?s ?p ?o } WHERE { GRAPH ?focus { ?s ?p ?o } }",
    );
    let allowed = view(&kernel, "adaptive", SECRET, &Capability::root()).unwrap();
    assert!(said(&allowed).contains("This answer has 2 nodes,"));
    let denied = view(
        &kernel,
        "adaptive",
        SECRET,
        &Capability::scoped(["urn:cap:nothing"]),
    )
    .unwrap();
    assert!(said(&denied).contains("withheld"));
    assert!(!said(&denied).contains("This answer"));
    assert!(of(&denied, "table").is_empty() && of(&denied, "scene").is_empty());
}

#[test]
fn incompatible_renderers_are_refused_when_loading_the_prepared_lens() {
    for (renderer, missing) in [
        ("map", "?geo"),
        ("graph", "?node"),
        ("unknown", "unknown template"),
    ] {
        let kernel = adaptive(
            serde_json::json!({
                "renderer":"table", "bound":4, "legend":"Results",
                "large":{"rows":4, "renderer":renderer}
            }),
            "SELECT ?focus ?item (STR(?geo) AS ?label) WHERE { ?node <urn:p> ?geo }",
        );
        let error = common::source(&kernel, "urn:iki:ui:lens:name:adaptive:prepared")
            .unwrap_err()
            .to_string();
        for part in ["adaptive", renderer, missing] {
            assert!(error.contains(part), "{error}");
        }
    }
}

#[test]
fn a_compatible_second_template_accepts_aliases_and_all_targets_keep_the_choice() {
    let kernel = adaptive(serde_json::json!({
        "renderer":"table", "bound":4, "legend":"Items",
        "large":{"rows":1, "renderer":"list"}
    }), "SELECT ?focus ?item ('Names' AS ?group) (STR(?item) AS ?label) WHERE { VALUES ?item { <urn:a> <urn:b> } }");
    let screen = format!("lens:adaptive:resource:{EXAMPLE_GRAPH}");
    let why = "This answer has 2 rows, so it is shown as a list instead of a table.";
    for target in ikigai_ui::target::NAMES {
        let r = common::source(
            &kernel,
            &format!("urn:iki:ui:face:target:{target}:screen:{screen}"),
        )
        .unwrap();
        let model = ikigai_ui::model::parse(&r.bytes).unwrap();
        assert!(said(&model).contains(why), "{target}");
        assert!(of(&model, "table").is_empty());
        // A text target may project a list to a group. Both links survive.
        for item in ["urn:a", "urn:b"] {
            assert!(
                of(&model, "link")
                    .iter()
                    .any(|link| text(&link.properties["label"]) == item),
                "{target}"
            );
        }
    }
    let page = html(&kernel, &screen, &[]);
    assert!(page.contains(why) && page.contains("<ul"));
    assert!(!page.contains("aria-live") && !page.contains("data-ui-announce"));
}

#[test]
fn a_board_chosen_by_size_keeps_its_own_paging_and_facets() {
    let mut definition: serde_json::Value =
        serde_json::from_str(include_str!("../assets/lens/demo-board.json")).unwrap();
    definition["renderer"] = "table".into();
    definition["large"] = serde_json::json!({"rows":3, "renderer":"board"});
    let kernel = adaptive(definition, include_str!("../assets/lens/demo-board.rq"));
    let result = |status| {
        view_with(
            &kernel,
            "adaptive",
            ikigai_ui::lens::DEMO_GRAPH,
            &[("onlyStatus", status), ("page", "2")],
        )
        .unwrap()
    };
    let board = result("Todo");
    assert!(said(&board)
        .contains("This answer has 4 rows, so it is shown as a board instead of a table."));
    assert!(said(labeled(&board, "Todo")).contains("Page 2 of 2; 4 cards"));
    let has_page = |n| {
        of(n, "field")
            .iter()
            .any(|field| text(&field.properties["name"]) == "page")
    };
    assert!(has_page(&board));
    let table = result("Doing");
    assert!(!has_page(&table));
    assert_eq!(of(&table, "table").len(), 1);
    assert!(!said(&table).contains("This answer has"));
}

/// A facet's count is of the answer the view would show: one too large for a drawing is still
/// counted when the lens shows it as a table.
#[test]
fn a_facet_counts_an_answer_too_large_to_draw() {
    let nodes = (0..600).map(|i| format!("<urn:{i}> ")).collect::<String>();
    let kernel = adaptive(
        serde_json::json!({
            "renderer":"graph", "bound":5, "legend":"Links",
            "large":{"nodes":50, "renderer":"table"},
            "facets":[{"name":"kind", "label":"Kind", "variable":"kind", "type":"uri",
                       "values":["urn:k"]}]
        }),
        &format!(
            "CONSTRUCT {{ ?focus <urn:p> ?to }} WHERE {{ VALUES ?focus {{ <{EXAMPLE_GRAPH}> }} \
             VALUES ?kind {{ <urn:k> }} VALUES ?to {{ {nodes} }} }}"
        ),
    );
    let n = view(&kernel, "adaptive", EXAMPLE_GRAPH, &Capability::root()).unwrap();
    assert!(
        said(&n).contains("This answer has 601 nodes,"),
        "{}",
        said(&n)
    );
    let said: Vec<_> = counts(&n).into_iter().map(|(_, d)| d.unwrap()).collect();
    assert_eq!(said, ["Selects more than 5 rows."]);
}
