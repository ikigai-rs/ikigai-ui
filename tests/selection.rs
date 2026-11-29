//! Linked selection across lensed views on one screen (ledger #3942; design
//! `docs/design/workspace.md`, section 3 and decisions 8 and 9).
//!
//! A lensed view takes a request-local `selected=` set of IRIs. Every renderer marks the rows,
//! items and nodes that hold one: in words ("(selected)" after the label) and, on a face that
//! claims `urn:iki:ui:hint:role:`, as a `ui-selected` class too, so color never carries it. The
//! view says how many of the selection it holds, and on a workspace every lensed pane is given
//! the whole selection (one IRI per role), so each pane marks and counts the same set.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use futures_executor::block_on;
use ikigai_core::{
    Capability, Description, EndpointSpace, Exact, FnEndpoint, Invocation, Iri, Kernel, ReprType,
    Representation, Request, Space, Verb,
};
use ikigai_ui::lens::{DEMO_GRAPH, EXAMPLE_LOG};
use ikigai_ui::scene::EXAMPLE_GRAPH;

const EMAIL: &str = "urn:iki:ui:example:graph:contact:email";
const BUG: &str = "urn:iki:ui:example:graph:contact:bug";

fn issue(kernel: &Kernel, name: &str, args: &[(&str, &str)]) -> Result<String, ikigai_core::Error> {
    let mut req = Request::new(Verb::Source, Iri::parse(name).unwrap());
    for (k, v) in args {
        req = req.with_arg(*k, ikigai_core::ArgRef::Inline(v.as_bytes().to_vec()));
    }
    let r = block_on(kernel.issue(req, &Capability::root()))?;
    Ok(String::from_utf8(r.bytes).unwrap())
}

/// A lensed view's html with `selected` as its set (space-separated), or none.
fn lensed(kernel: &Kernel, lens: &str, focus: &str, selected: &str) -> String {
    let screen = if selected.is_empty() {
        format!("lens:{lens}:resource:{focus}")
    } else {
        let mut chosen = BTreeMap::new();
        chosen.insert("selected".to_string(), selected.to_string());
        ikigai_ui::lens::screen_name(lens, focus, &chosen)
    };
    issue(kernel, &format!("urn:iki:ui:html:screen:{screen}"), &[])
        .unwrap_or_else(|e| panic!("{lens}: {e}"))
}

/// The resources a page links through the home mapping, in order, each once.
fn linked(page: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in page.split("href=\"/ui/view/resource/").skip(1) {
        let iri = part.split('"').next().unwrap().to_string();
        if !out.contains(&iri) {
            out.push(iri);
        }
    }
    out
}

#[test]
fn a_selected_row_says_so_in_words_and_carries_the_class() {
    let kernel = common::host(None);
    let page = lensed(&kernel, "contact-table", EXAMPLE_GRAPH, EMAIL);
    // One row holds it: the class on the row, the words in the cell that links it.
    assert_eq!(
        page.matches("<tr class=\"ui-selected\">").count(),
        1,
        "{page}"
    );
    assert_eq!(page.matches(" (selected)</a>").count(), 1, "{page}");
    assert!(page.contains(&format!(">{EMAIL} (selected)</a>")), "{page}");
    // The view says how many of the selection it holds, on screen and for the shell.
    assert!(page.contains("data-ui-holds=\"1 1\""), "{page}");
    assert!(
        page.contains(&format!("holds 1 of 1 selected: {EMAIL}.")),
        "{page}"
    );
    // With no selection nothing is marked, and nothing is said about one.
    let plain = lensed(&kernel, "contact-table", EXAMPLE_GRAPH, "");
    assert!(!plain.contains("ui-selected"), "{plain}");
    assert!(!plain.contains("(selected)"), "{plain}");
    assert!(!plain.contains("data-ui-holds"), "{plain}");
}

#[test]
fn every_named_renderer_marks_what_it_holds_of_the_selection() {
    let kernel = common::host(None);
    let lenses = [
        ("contact-table", EXAMPLE_GRAPH),
        ("contact-list", EXAMPLE_GRAPH),
        ("contact-graph", EXAMPLE_GRAPH),
        ("graph", EXAMPLE_GRAPH),
        ("shacl-violations", EXAMPLE_GRAPH),
        ("asserted-vs-derived", EXAMPLE_LOG),
        ("demo-board", DEMO_GRAPH),
        ("demo-thread", DEMO_GRAPH),
        ("demo-timeline", DEMO_GRAPH),
        ("demo-tree", DEMO_GRAPH),
    ];
    for (lens, focus) in lenses {
        let plain = lensed(&kernel, lens, focus, "");
        assert!(!plain.contains("(selected)"), "{lens}: {plain}");
        // The first resource it links (past its own view's link), and one it does not show.
        let shown = linked(&plain)
            .into_iter()
            .find(|iri| iri != focus)
            .unwrap_or_else(|| panic!("{lens} links a resource: {plain}"));
        let elsewhere = "urn:test:not-in-any-answer";
        let page = lensed(&kernel, lens, focus, &format!("{shown} {elsewhere}"));
        assert!(
            page.contains(" (selected)"),
            "{lens} marks {shown} in words: {page}"
        );
        assert!(
            page.contains("ui-selected"),
            "{lens} marks {shown} for the face: {page}"
        );
        assert!(
            page.contains("data-ui-holds=\"1 2\""),
            "{lens} holds 1 of 2: {page}"
        );
        assert!(page.contains(" holds 1 of 2 selected: "), "{lens}: {page}");
        assert!(
            !page.contains(&format!("{elsewhere} (selected)")),
            "{lens}: {page}"
        );
    }
}

#[test]
fn a_node_in_a_violation_is_both_danger_and_selected() {
    let kernel = common::host(None);
    let plain = lensed(&kernel, "shacl-violations", EXAMPLE_GRAPH, "");
    let failing = linked(&plain)
        .into_iter()
        .find(|iri| iri != EXAMPLE_GRAPH)
        .unwrap();
    let page = lensed(&kernel, "shacl-violations", EXAMPLE_GRAPH, &failing);
    assert!(
        page.contains("<li class=\"ui-role-danger ui-selected\">"),
        "{page}"
    );
    assert!(
        page.contains("<tr class=\"ui-role-danger ui-selected\">"),
        "{page}"
    );
}

#[test]
fn the_focus_is_held_but_never_marked() {
    let kernel = common::host(None);
    // The view is about its focus (its heading says so): it holds it, and no row is marked for it.
    let page = lensed(&kernel, "contact-list", EXAMPLE_GRAPH, EXAMPLE_GRAPH);
    assert!(page.contains("data-ui-holds=\"1 1\""), "{page}");
    assert!(!page.contains("(selected)"), "{page}");
    assert!(!page.contains("ui-selected"), "{page}");
}

#[test]
fn a_selection_is_a_bounded_set_of_iris() {
    let kernel = common::host(None);
    let nine: Vec<String> = (0..9).map(|i| format!("urn:test:s:{i}")).collect();
    let mut chosen = BTreeMap::new();
    chosen.insert("selected".to_string(), nine.join(" "));
    let screen = ikigai_ui::lens::screen_name("contact-table", EXAMPLE_GRAPH, &chosen);
    let e = issue(&kernel, &format!("urn:iki:ui:html:screen:{screen}"), &[]).unwrap_err();
    assert!(e.to_string().contains("at most 8"), "{e}");
    assert_eq!(
        ikigai_ui::lens::selected_set("urn:a:1  urn:a:2 urn:a:1").unwrap(),
        ["urn:a:1", "urn:a:2"],
        "in order, each once"
    );
    assert!(
        ikigai_ui::lens::selected_set("urn:a:<b>").is_err(),
        "an RDF IRI"
    );
    assert!(ikigai_ui::lens::selected_set("").unwrap().is_empty());
}

#[test]
fn a_lensed_page_folds_the_requests_selected_set_into_its_screen() {
    let kernel = common::host(None);
    let mut req = Request::new(
        Verb::Source,
        Iri::parse(format!(
            "urn:demo:page:lens:contact-list:resource:{EXAMPLE_GRAPH}"
        ))
        .unwrap(),
    );
    req = req.with_arg(
        "selected",
        ikigai_core::ArgRef::Inline(format!("{EMAIL} {BUG}").into_bytes()),
    );
    let page = String::from_utf8(
        block_on(kernel.issue(req, &Capability::root()))
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(page.contains(">email (selected)</a>"), "{page}");
    assert!(page.contains(">bug (selected)</a>"), "{page}");
    assert!(page.contains("data-ui-holds=\"2 2\""), "{page}");
}

const WORKSPACE: &str = "urn:iki:ui:workspace:person:urn:person:probe:name:linked";

/// Two lensed panes over the contact graph on one screen: the list emits `part`, the table
/// follows `graph` and does not follow `part`.
const ATOM: &str = r#"{
  "label": "Linked contacts",
  "layout": {"split": "row", "children": [
    {"share": 500, "pane": "list"},
    {"share": 500, "pane": "table"}
  ]},
  "panes": {
    "list": {"label": "Contacts", "content": "lens:contact-list:resource:{graph}", "follows": "graph", "emits": "part"},
    "table": {"label": "Fields", "content": "lens:contact-table:resource:{graph}", "follows": "graph"}
  },
  "selection": {"graph": "urn:iki:ui:example:graph:contact"}
}"#;

fn workspace_host() -> Kernel {
    let atom = EndpointSpace::new().bind(
        Exact::new(WORKSPACE),
        FnEndpoint::new("test-workspace-linked", |_: &Invocation<'_>| {
            Ok(
                Representation::new(ReprType::new("application/json"), ATOM.as_bytes().to_vec())
                    .cacheable(),
            )
        })
        .with_description(
            Description::new("test-workspace-linked")
                .title("A workspace atom")
                .summary("Two lensed panes on one screen.")
                .verb(Verb::Source)
                .output("application/json"),
        ),
    );
    common::host_with(None, vec![Arc::new(atom) as Arc<dyn Space>])
}

fn workspace_html(kernel: &Kernel, select: &[(&str, &str)]) -> String {
    let selection: BTreeMap<String, String> = select
        .iter()
        .map(|(r, v)| (r.to_string(), v.to_string()))
        .collect();
    let face = ikigai_ui::workspace::face_name(WORKSPACE, &selection);
    issue(kernel, &format!("urn:iki:ui:html:screen:{face}"), &[]).unwrap()
}

/// The html of one pane's section, `#pane-{key}`.
fn pane<'a>(page: &'a str, key: &str) -> &'a str {
    let start = page
        .find(&format!("id=\"pane-{key}\""))
        .unwrap_or_else(|| panic!("no pane {key}: {page}"));
    let rest = &page[start..];
    let end = rest[1..]
        .find("id=\"pane-")
        .map(|e| e + 1)
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn every_lensed_pane_on_the_screen_marks_and_counts_the_same_selection() {
    let kernel = workspace_host();
    // `part` selects a field: the list shows it as an item, the table as a row. `graph` is the
    // focus of both, held and never marked.
    let page = workspace_html(&kernel, &[("part", EMAIL)]);
    let list = pane(&page, "list");
    let table = pane(&page, "table");
    assert!(list.contains("<li class=\"ui-selected\">"), "{list}");
    assert!(list.contains(">email (selected)</a>"), "{list}");
    assert!(table.contains("<tr class=\"ui-selected\">"), "{table}");
    assert!(
        table.contains(&format!(">{EMAIL} (selected)</a>")),
        "{table}"
    );
    for p in [list, table] {
        assert!(p.contains("data-ui-holds=\"2 2\""), "{p}");
        assert_eq!(p.matches(" (selected)</a>").count(), 1, "{p}");
    }
    // A topic is in the list's answer and not the table's: each view says what it holds.
    let page = workspace_html(&kernel, &[("part", BUG)]);
    let list = pane(&page, "list");
    let table = pane(&page, "table");
    assert!(list.contains(">bug (selected)</a>"), "{list}");
    assert!(list.contains("data-ui-holds=\"2 2\""), "{list}");
    assert!(table.contains("data-ui-holds=\"1 2\""), "{table}");
    assert!(!table.contains("(selected)"), "{table}");
    assert!(!table.contains("ui-selected"), "{table}");
}

#[test]
fn a_pane_is_given_the_whole_selection_as_its_selected_set() {
    let ws = ikigai_ui::workspace::validate(ATOM.as_bytes()).unwrap();
    let mut selection = ws.selection.clone();
    selection.insert("part".into(), EMAIL.into());
    let table = ikigai_ui::workspace::content(&ws.panes["table"], &selection).unwrap();
    let (lens, chosen, resource) =
        ikigai_ui::lens::parse_screen(table.strip_prefix("urn:iki:ui:screen:name:").unwrap())
            .unwrap()
            .unwrap();
    assert_eq!(
        (lens.as_str(), resource.as_str()),
        ("contact-table", EXAMPLE_GRAPH)
    );
    assert_eq!(
        chosen["selected"],
        format!("{EXAMPLE_GRAPH} {EMAIL}"),
        "one IRI per role, roles in order"
    );
    // A screen that is not a lens, and the operations lens, are left as they are.
    let mut other = ws.panes["table"].clone();
    other.content = "gallery".into();
    assert_eq!(
        ikigai_ui::workspace::content(&other, &selection).unwrap(),
        "urn:iki:ui:screen:name:gallery"
    );
}
