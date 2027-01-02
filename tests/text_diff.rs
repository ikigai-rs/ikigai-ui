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
    for count in [5, 6, 7, 10, 99, 100] {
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
fn counts_long_runs_with_both_document_ranges() {
    let same = "line\n".repeat(1990);
    let result = nodes(&format!("old\n{same}"), &format!("new\n{same}"));
    assert_eq!(result.len(), 3);
    assert_eq!(
        property(&result[2], "content"),
        "1,990 unchanged lines are not shown. Before lines 2 to 1,991, After lines 2 to 1,991."
    );
    let same = "line\n".repeat(101);
    let result = nodes(&same, &format!("new\n{same}"));
    assert_eq!(
        property(&result[2], "content"),
        "101 unchanged lines are not shown. Before lines 1 to 101, After lines 2 to 102."
    );
}

#[test]
fn change_limit_warns_before_the_table_and_retains_every_row() {
    for n in [499, 500, 501] {
        let diff = compare(&"x\n".repeat(n), "").unwrap();
        assert_eq!(diff.all_changes_shown(), n <= 500);
        let result = diff.nodes();
        assert_eq!(diff.rows.len(), n);
        assert_eq!(
            property(&result[0], "content"),
            format!("0 lines added, {n} removed.")
        );
        if n > 500 {
            assert_eq!(
                property(&result[1], "content"),
                "Only the first 500 of 501 lines of this comparison are shown."
            );
        }
        let table = result.last().unwrap();
        assert_eq!(table.kind, "table");
        assert_eq!(table.children.len(), 1 + n.min(500));
        assert_eq!(
            property(&table.children.last().unwrap().children[1], "content"),
            n.min(500).to_string()
        );
    }
}

#[test]
fn disclosures_share_the_budget_and_later_changes_take_priority() {
    let same = "same\n".repeat(100);
    for n in [400, 401, 500, 501] {
        let diff = compare(&format!("{same}{}", "removed\n".repeat(n)), &same).unwrap();
        assert_eq!(diff.all_changes_shown(), n <= 500);
        let result = diff.nodes();
        let context = &result[result.len() - 2];
        if n == 400 {
            assert_eq!(context.kind, ikigai_ui::html::DISCLOSURE);
            assert_eq!(context.children[0].children.len(), 101);
        } else {
            assert_eq!(
                property(context, "content"),
                "100 unchanged lines are not shown. Before lines 1 to 100, After lines 1 to 100."
            );
        }
        let table = result.last().unwrap();
        assert_eq!(table.children.len(), n.min(500) + 1);
        assert!(table.children[1..]
            .iter()
            .all(|r| property(r, "label") == "Removed"));
    }
}

#[test]
fn single_unchanged_lines_yield_to_changes_too() {
    let before = "removed\nsame\n".repeat(501);
    let after = "same\n".repeat(501);
    let diff = compare(&before, &after).unwrap();
    assert!(!diff.all_changes_shown());
    let result = diff.nodes();
    assert_eq!(
        property(&result[1], "content"),
        "Only the first 500 of 501 changed lines of this comparison are shown."
    );
    assert_eq!(
        property(&result[3], "content"),
        "1 unchanged line is not shown. Before line 2, After line 1."
    );
    assert_eq!(result.iter().filter(|n| n.kind == "table").count(), 500);
    assert!(serde_json::to_vec(&result).unwrap().len() < model::MAX_BYTES / 2);
}

#[test]
fn escaped_text_can_exceed_the_screen_even_in_one_row() {
    let diff = compare(&"\0".repeat(MAX_BYTES), "").unwrap();
    assert!(!diff.all_changes_shown());
    assert_eq!(diff.rows.len(), 1);
    let kernel = common::comparison_host(diff);
    let page = common::text(&kernel, "urn:demo:page:home", &[]);
    assert!(page.contains("The first changed line is too large to display."));
    assert!(!page.contains("<table "));
}

#[test]
fn escaped_text_budget_reserves_changes_before_context() {
    let large = "\0".repeat(90_000);
    let diff = compare(&format!("{large}\nold\n"), &format!("{large}\nnew\n")).unwrap();
    assert!(diff.all_changes_shown());
    let result = diff.nodes();
    assert_eq!(
        property(&result[1], "content"),
        "1 unchanged line is not shown. Before line 1, After line 1."
    );
    assert_eq!(result[2].children.len(), 3);

    let partial = compare("old\n", &format!("{large}\n")).unwrap();
    assert!(!partial.all_changes_shown());
    assert_eq!(
        property(&partial.nodes()[1], "content"),
        "Only the first of 2 lines of this comparison is shown."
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

#[test]
fn large_comparisons_render_on_every_face() {
    for (lines, every, drawn) in [
        (300, 50, 306),
        (1000, 100, 416), // Four disclosures of 99 lines fit beside 20 changes.
        (2000, 200, 20),
        (1000, 1, 500),
        (2000, 1, 500),
    ] {
        let document = |side: &str| {
            (1..=lines)
                .map(|i| {
                    let prefix = if i % every == 0 { side } else { "same" };
                    format!("{prefix} {i}\n")
                })
                .collect::<String>()
        };
        let diff = compare(&document("before"), &document("after")).unwrap();
        assert_eq!(diff.all_changes_shown(), every != 1);
        let kernel = common::comparison_host(diff);
        for iri in [
            "urn:demo:page:home",
            "urn:iki:ui:face:target:gpui:screen:comparison",
            "urn:iki:ui:face:target:emacs:screen:comparison",
        ] {
            let rep = common::source(&kernel, iri)
                .unwrap_or_else(|e| panic!("{lines} every {every} on {iri}: {e}"));
            let output = String::from_utf8(rep.bytes).unwrap();
            if iri == "urn:demo:page:home" {
                assert_eq!(output.matches("<th scope=\"row\"").count(), drawn);
            }
            if every >= 100 {
                assert!(output.contains(&format!("{} unchanged lines are not shown.", every - 1)));
            }
            assert!(output.contains(&format!("before {every}")));
            if every == 1 {
                assert!(output.contains("Only the first 500 of"));
                assert!(output.contains("before 500"));
                assert!(!output.contains("before 501"));
            } else {
                assert!(output.contains(&format!("after {lines}")));
            }
            assert!(
                output.contains(&format!(
                    "{} lines added, {} removed.",
                    lines / every,
                    lines / every
                )),
                "{lines} every {every} on {iri}"
            );
        }
    }
}
