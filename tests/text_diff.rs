use ikigai_ui::text_diff::{compare, MAX_BYTES, MAX_LINES};

#[test]
fn compares_lines_as_words_and_escapes_untrusted_text() {
    let diff = compare("same\nold\n", "same\n<new>\u{202e}\u{1b}").unwrap();
    let html = diff.html();
    assert!(html.contains("Same"));
    assert!(html.contains("Removed"));
    assert!(html.contains("Added"));
    assert!(html.contains("&lt;new&gt;\\u{202e}\\u{1b}"));
    assert!(html.contains("After has no final newline"));
    assert!(html.contains("<table"));
    let changes: Vec<_> = diff.rows.iter().map(|r| r.change).collect();
    assert_eq!(
        changes,
        [
            ikigai_ui::text_diff::Change::Same,
            ikigai_ui::text_diff::Change::Removed,
            ikigai_ui::text_diff::Change::Added
        ]
    );
}

#[test]
fn folds_long_unchanged_runs_and_keeps_their_text() {
    let text = "line\n".repeat(10);
    let html = compare(&text, &text).unwrap().html();
    assert!(html.contains("10 unchanged lines"));
    assert!(html.contains("<details>"));
    assert_eq!(html.matches(">line<").count(), 10);
    assert!(!compare(&"line\n".repeat(5), &"line\n".repeat(5))
        .unwrap()
        .html()
        .contains("<details>"));
    assert!(compare(&"line\n".repeat(6), &"line\n".repeat(6))
        .unwrap()
        .html()
        .contains("6 unchanged lines"));
}

#[test]
fn refuses_inputs_over_each_document_limit() {
    let bytes = "x".repeat(MAX_BYTES + 1);
    for (a, b) in [(&bytes[..], ""), ("", &bytes[..])] {
        assert!(compare(a, b)
            .unwrap_err()
            .to_string()
            .contains(&MAX_BYTES.to_string()));
    }
    let lines = "x\n".repeat(MAX_LINES + 1);
    for (a, b) in [(&lines[..], ""), ("", &lines[..])] {
        assert!(compare(a, b)
            .unwrap_err()
            .to_string()
            .contains(&MAX_LINES.to_string()));
    }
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
    assert!(run(&Capability::root()).unwrap().html().contains("secret"));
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
        .contains("UTF-8"));
}
