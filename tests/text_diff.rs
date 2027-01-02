mod common;
#[path = "../demo/src/comparison.rs"]
mod comparison;

use ikigai_ui::{
    model::{self, Node, Value},
    text_diff::{compare, Change, MAX_BYTES, MAX_LINES, MAX_WORK},
};

fn property<'a>(node: &'a Node, key: &str) -> &'a str {
    let Value::Text(value) = &node.properties[key] else {
        panic!("expected text")
    };
    value
}

fn nodes(before: &str, after: &str) -> Vec<Node> {
    let nodes = compare(before, after).unwrap().nodes();
    for node in &nodes {
        model::validate(node).unwrap();
    }
    nodes
}

#[test]
fn numbers_follow_each_document_and_changes_are_words() {
    let diff = compare("same\nold\nend\n", "same\nnew\nmore\nend\n").unwrap();
    let positions: Vec<_> = diff
        .rows
        .iter()
        .map(|r| (r.change, r.before, r.after))
        .collect();
    assert_eq!(
        positions,
        [
            (Change::Same, Some(1), Some(1)),
            (Change::Removed, Some(2), None),
            (Change::Added, None, Some(2)),
            (Change::Added, None, Some(3)),
            (Change::Same, Some(3), Some(4)),
        ]
    );
    let result = diff.nodes();
    assert_eq!(property(&result[0], "content"), "2 lines added, 1 removed.");
    let table = &result[1];
    assert_eq!(
        property(table, "caption"),
        "Before lines 1 to 3, After lines 1 to 4"
    );
    let cells = |i: usize| {
        table.children[i]
            .children
            .iter()
            .map(|n| property(n, "content"))
            .collect::<Vec<_>>()
    };
    assert_eq!(cells(0), ["Change", "Before line", "After line", "Text"]);
    assert_eq!(cells(1), ["Same", "1", "1", "same"]);
    assert_eq!(cells(2), ["Removed", "2", "None", "old"]);
    assert_eq!(cells(3), ["Added", "None", "2", "new"]);
}

#[test]
fn demo_screen_renders_through_the_targets() {
    use ikigai_core::{EndpointSpace, Exact};
    let space = EndpointSpace::new().bind(Exact::new(comparison::SCREEN), comparison::endpoint());
    let kernel = common::host_with(None, vec![std::sync::Arc::new(space)]);
    let html = ikigai_ui::testkit::render::source(&kernel, "urn:iki:ui:html:screen:text-diff", &[])
        .unwrap();
    assert!(html.contains("<pre class=\"ui-preformatted\">\t&lt;approved&gt;</pre>"));
    assert!(html.contains("<th scope=\"col\"><p>Before line</p>"));
    assert!(html.contains("<th scope=\"row\"><p>Removed</p>"));
    assert!(html.contains("<summary>10 unchanged lines</summary>"));
    assert_eq!(html.matches("<table ").count(), 3);
    for face in ["gpui", "emacs"] {
        let rep = common::source(
            &kernel,
            &format!("urn:iki:ui:face:target:{face}:screen:text-diff"),
        )
        .unwrap();
        let json = String::from_utf8(rep.bytes).unwrap();
        assert!(
            json.contains("10 unchanged lines")
                && json.contains("Morning report")
                && json.contains("North Pier")
                && json.contains("\\t<approved>"),
            "{face}"
        );
        assert!(!json.contains(model::PREFORMATTED));
    }
}

#[test]
fn folds_six_or_more_lines_between_sibling_tables() {
    for count in [5, 6, 10] {
        let same = "line\n".repeat(count);
        let result = nodes(&format!("old\n{same}last\n"), &format!("new\n{same}end\n"));
        if count == 5 {
            assert_eq!(result.len(), 2);
            assert_eq!(result[1].children.len(), count + 5);
        } else {
            assert_eq!(
                result.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(),
                ["text", "table", ikigai_ui::html::DISCLOSURE, "table"]
            );
            assert_eq!(
                property(&result[2], "summary"),
                format!("{count} unchanged lines")
            );
            assert_eq!(result[2].children[0].children.len(), count + 1);
        }
    }
}

#[test]
fn tabs_are_literal_but_controls_bidi_and_carriage_returns_are_visible() {
    let diff = compare("  \tx\u{202e}\u{1b}\r\ny\r\n", "  \tx\ny\n").unwrap();
    assert_eq!(diff.rows[0].text, "  \tx\\u{202e}\\u{1b}\\u{d}");
    for (a, b, count) in [
        ("x\r\ny\r\n", "x\ny\n", 1),
        ("x\ny\n", "x\r\ny\r\n", 1),
        ("x\r\ny\n", "x\ny\n", 0),
        ("", "x\r\n", 0),
    ] {
        assert_eq!(
            nodes(a, b)
                .iter()
                .filter(|n| n.kind == "text"
                    && property(n, "content").contains("different line endings"))
                .count(),
            count
        );
    }
}

#[test]
fn same_empty_and_newline_only_results() {
    assert_eq!(
        property(&nodes("x\n", "x\n")[0], "content"),
        "The two documents are the same."
    );
    let empty = nodes("", "");
    assert_eq!(empty.len(), 2);
    assert_eq!(property(&empty[1], "content"), "Both documents are empty.");
    for (a, b, side) in [("x", "x\n", "Before"), ("x\n", "x", "After")] {
        let result = nodes(a, b);
        assert_eq!(result.len(), 1);
        assert_eq!(
            property(&result[0], "content"),
            format!("The only difference is that {side} has no final newline.")
        );
    }
    for (a, b, side) in [("", "x", "Before"), ("x", "", "After")] {
        let result = nodes(a, b);
        assert_eq!(property(&result[1], "content"), format!("{side} is empty."));
        assert!(property(&result[2], "content").contains("has no final newline"));
        assert_eq!(result[3].children.len(), 2);
    }
    let blank = nodes("\n", "");
    assert_eq!(
        property(&blank[2].children[1].children[3], "content"),
        "Blank line"
    );
}

#[test]
fn bounds_name_both_actual_and_allowed_sizes() {
    assert_eq!(
        (MAX_BYTES, MAX_LINES, MAX_WORK),
        (262_144, 2_000, 4_000_000)
    );
    for (unit, limit, s) in [("bytes", MAX_BYTES, "x"), ("lines", MAX_LINES, "x\n")] {
        for n in [limit - 1, limit, limit + 1] {
            let doc = s.repeat(n);
            for (a, b, side) in [(doc.as_str(), "", "Before"), ("", doc.as_str(), "After")] {
                let result = compare(a, b);
                if n <= limit {
                    assert!(result.is_ok());
                } else {
                    assert_eq!(result.unwrap_err().to_string(),format!("{side} has {n} {unit}, exceeding the limit of {limit} {unit} per document."));
                }
            }
        }
    }
}

#[test]
fn large_tables_fit_the_html_descriptor() {
    let result = nodes(&"x\n".repeat(MAX_LINES), "");
    let tables = &result[2..];
    assert!(tables
        .iter()
        .all(|t| t.kind == "table" && t.children.len() <= 1000));
    assert_eq!(
        tables.iter().map(|t| t.children.len() - 1).sum::<usize>(),
        MAX_LINES
    );
}

#[test]
fn both_sources_are_read_under_the_viewers_capability() {
    use ikigai_core::{
        Capability, Description, EndpointSpace, Exact, FnEndpoint, Invocation, Iri, Kernel,
        ReprType, Representation, Request, Space, Verb,
    };
    use std::sync::Arc;
    let endpoint = |id: &'static str, scope: &'static str, text: &'static str| {
        FnEndpoint::new(id, move |_: &Invocation<'_>| {
            Ok(Representation::new(
                ReprType::new("text/plain"),
                text.as_bytes().to_vec(),
            ))
        })
        .with_description(
            Description::new(id)
                .title(id)
                .summary(id)
                .verb(Verb::Source)
                .requires(scope)
                .output("text/plain"),
        )
    };
    let space = EndpointSpace::new()
        .bind(
            Exact::new("urn:test:before"),
            endpoint("before", "urn:cap:before", "old\n"),
        )
        .bind(
            Exact::new("urn:test:after"),
            endpoint("after", "urn:cap:after", "secret\n"),
        );
    let kernel = Kernel::new(Arc::new(space) as Arc<dyn Space>);
    let req = |iri| Request::new(Verb::Source, Iri::parse(iri).unwrap());
    let run = |cap: &Capability| {
        futures::executor::block_on(ikigai_ui::text_diff::compare_sources(
            &kernel,
            req("urn:test:before"),
            req("urn:test:after"),
            cap,
        ))
    };
    assert!(run(&Capability::root())
        .unwrap()
        .rows
        .iter()
        .any(|r| r.text == "secret"));
    assert!(run(&Capability::scoped(["urn:cap:before"])).is_err());
    assert!(run(&Capability::scoped(["urn:cap:after"])).is_err());
}

#[test]
fn boundaries_empty_lines_cr_and_newlines_are_preserved() {
    use ikigai_ui::text_diff::{Change, MAX_BYTES, MAX_LINES};
    assert!(compare("", "").unwrap().rows.is_empty());
    let d = compare("\n\r\nlast", "\n\r\nlast\n").unwrap();
    assert_eq!(d.rows.len(), 3);
    assert!(d.rows.iter().all(|r| r.change == Change::Same));
    assert_eq!(d.rows[1].text, "\\u{d}");
    assert!(d.before_missing_newline);
    assert!(!d.after_missing_newline);
    assert!(compare(&"x".repeat(MAX_BYTES), "").is_ok());
    assert!(compare(&"x\n".repeat(MAX_LINES), "").is_ok());
}

#[test]
fn source_reader_refuses_non_source_and_invalid_utf8() {
    use ikigai_core::{
        Capability, Description, EndpointSpace, Exact, FnEndpoint, Invocation, Iri, Kernel,
        ReprType, Representation, Request, Verb,
    };
    use std::sync::Arc;
    let space = EndpointSpace::new().bind(
        Exact::new("urn:test:invalid"),
        FnEndpoint::new("invalid", |_: &Invocation<'_>| {
            Ok(Representation::new(ReprType::new("text/plain"), vec![0xff]))
        })
        .with_description(
            Description::new("invalid")
                .title("invalid")
                .summary("invalid")
                .verb(Verb::Source)
                .output("text/plain"),
        ),
    );
    let space = space.bind(
        Exact::new("urn:test:valid"),
        FnEndpoint::new("valid", |_: &Invocation<'_>| {
            Ok(Representation::new(
                ReprType::new("text/plain"),
                b"valid".to_vec(),
            ))
        })
        .with_description(
            Description::new("valid")
                .title("valid")
                .summary("valid")
                .verb(Verb::Source)
                .output("text/plain"),
        ),
    );
    let kernel = Kernel::new(Arc::new(space));
    let req = |verb| Request::new(verb, Iri::parse("urn:test:invalid").unwrap());
    let call = |a, b| {
        futures::executor::block_on(ikigai_ui::text_diff::compare_sources(
            &kernel,
            a,
            b,
            &Capability::root(),
        ))
    };
    assert!(call(req(Verb::Meta), req(Verb::Source))
        .unwrap_err()
        .to_string()
        .contains("Source"));
    assert!(call(req(Verb::Source), req(Verb::Source))
        .unwrap_err()
        .to_string()
        .contains("Before is not UTF-8"));
    let valid = Request::new(Verb::Source, Iri::parse("urn:test:valid").unwrap());
    assert!(call(valid, req(Verb::Source))
        .unwrap_err()
        .to_string()
        .contains("After is not UTF-8"));
    assert!(call(req(Verb::Source), req(Verb::Meta))
        .unwrap_err()
        .to_string()
        .contains("Source"));
}
