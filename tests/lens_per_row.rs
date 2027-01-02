//! Bounded concurrent reads over a SELECT answer (ledger #5648).
mod common;

use futures_executor::block_on;
use ikigai_core::{
    AsyncFnEndpoint, Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation,
    InvokeFuture, Iri, Kernel, ReprType, Representation, Request, UriTemplate, Verb,
};
use ikigai_ui::lens;
use std::sync::{Arc, Mutex};

const DRIVER: &str = r#"{"renderer":"table","bound":10,"legend":"Sources"}"#;
const LIST: &str = r#"SELECT ?focus ?name ?graph WHERE {
    VALUES (?name ?graph) { ("A" <urn:probe:a>) ("B" <urn:probe:b>) ("C" <urn:probe:c>) }
} ORDER BY ?name"#;
const DETAIL: &str = r#"{"renderer":"table","bound":2,"legend":"Statuses",
    "per-row":{"lens":"sources","graph":"graph","prefix":"urn:probe:"}}"#;
const QUERY: &str = "SELECT ?focus ?status WHERE { GRAPH ?g { ?s <urn:status> ?status } }";
const RESULT: &str = "urn:iki:ui:lens:name:details:focus:urn:test:list";
const VIEW: &str = "urn:iki:ui:view:lens:details:resource:urn:test:list";
const READ: &str = "urn:cap:test:probe";
type Log = Arc<Mutex<Vec<String>>>;

fn fixed(id: &str, media: &'static str, bytes: &str) -> FnEndpoint {
    let bytes = bytes.as_bytes().to_vec();
    FnEndpoint::new(id, move |_: &Invocation<'_>| {
        Ok(Representation::new(ReprType::new(media), bytes.clone()).cacheable())
    })
    .with_description(
        Description::new(id)
            .title(id)
            .summary(id)
            .verb(Verb::Source)
            .output(media),
    )
}

fn host(driver: &str, list: &str, detail: &str, query: &str) -> (Kernel, Log) {
    host_with_failure(
        driver,
        list,
        detail,
        query,
        Arc::new(Mutex::new(String::new())),
    )
}

fn host_with_failure(
    driver: &str,
    list: &str,
    detail: &str,
    query: &str,
    failure: Arc<Mutex<String>>,
) -> (Kernel, Log) {
    let live_source = matches!(
        failure.lock().unwrap().as_str(),
        "unbound" | "missing" | "prefix"
    );
    let source_failure = failure.clone();
    let log = Log::default();
    let events = log.clone();
    let probe = AsyncFnEndpoint::new("probe", move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        let events = events.clone();
        let failure = failure.clone();
        Box::pin(async move {
            let key = inv.bindings.get("key").unwrap().to_string();
            if !inv.capability.allows(READ) {
                events.lock().unwrap().push(format!("denied {key}"));
                return Err(Error::Denied(format!("needs {READ}").into()));
            }
            events.lock().unwrap().push(format!("start {key}"));
            if key == "b" {
                match failure.lock().unwrap().as_str() {
                    "denied" => return Err(Error::Denied("denied".into())),
                    "error" => return Err(Error::Endpoint("failed".into())),
                    "non-rdf" => {
                        return Ok(Representation::new(
                            ReprType::new("text/plain"),
                            b"not RDF".to_vec(),
                        ))
                    }
                    _ => (),
                }
            }
            // Yield once so a sequential implementation is observable without a clock.
            if key == "a" {
                let mut first = true;
                std::future::poll_fn(|cx| {
                    if std::mem::take(&mut first) {
                        cx.waker().wake_by_ref();
                        std::task::Poll::Pending
                    } else {
                        std::task::Poll::Ready(())
                    }
                })
                .await;
            }
            events.lock().unwrap().push(format!("end {key}"));
            let ttl = format!(r#"<urn:probe:{key}> <urn:status> "{key} is up" ."#);
            let rep = Representation::new(ReprType::new("text/turtle"), ttl.into_bytes());
            Ok(if key == "live" { rep } else { rep.cacheable() })
        })
    })
    .with_description(
        Description::new("probe")
            .title("Probe")
            .summary("Probe")
            .verb(Verb::Source)
            .output("text/turtle"),
    );
    let mut space = EndpointSpace::new()
        .bind(
            Exact::new(format!("{}urn:test:list", lens::INSTANCE)),
            fixed("available", "application/json", r#"["details","sources"]"#),
        )
        .bind(
            Exact::new("urn:test:index"),
            fixed(
                "index",
                "text/turtle",
                r#"
                    <urn:station:b> <urn:reading> <urn:probe:b> .
                    <urn:station:a> <urn:reading> <urn:probe:a> .
                "#,
            ),
        )
        .bind(UriTemplate::parse("urn:probe:{key}").unwrap(), probe);
    for (name, body, text) in [("sources", driver, list), ("details", detail, query)] {
        let at = format!("urn:iki:ui:lens:name:{name}");
        let source = if name == "sources" && live_source {
            let initial = text.to_owned();
            let failure = source_failure.clone();
            FnEndpoint::new("live-query", move |_: &Invocation<'_>| {
                let query = if failure.lock().unwrap().is_empty() {
                    LIST
                } else {
                    &initial
                };
                Ok(Representation::new(
                    ReprType::new(lens::QUERY),
                    query.as_bytes().to_vec(),
                ))
            })
            .with_description(
                Description::new("live-query")
                    .title("Live query")
                    .summary("Live query")
                    .verb(Verb::Source)
                    .output(lens::QUERY),
            )
        } else {
            fixed(&format!("{name}-query"), lens::QUERY, text)
        };
        space = space
            .bind(Exact::new(&at), fixed(name, "application/json", body))
            .bind(Exact::new(format!("{at}:query")), source);
    }
    (common::host_with(None, vec![Arc::new(space)]), log)
}

fn issue(k: &Kernel, at: &str, cap: &Capability) -> Result<Representation, Error> {
    block_on(k.issue(Request::new(Verb::Source, Iri::parse(at).unwrap()), cap))
}

#[test]
fn only_shown_rows_run_together_and_keep_driver_order() {
    let (k, log) = host(DRIVER, LIST, DETAIL, QUERY);
    let answer = issue(&k, RESULT, &Capability::root()).unwrap();
    let rows = lens::rows(&answer.bytes, 2).unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        ["start a", "start b", "end b", "end a"]
    );
    assert!(rows.past);
    assert_eq!(rows.rows.len(), 2);
    assert_eq!(rows.rows[0]["name"], "A");
    assert_eq!(rows.rows[0]["status"], "a is up");
    assert_eq!(rows.rows[1]["name"], "B");
    assert_eq!(rows.rows[1]["status"], "b is up");
}

#[test]
fn a_cached_answer_cannot_give_another_viewer_access() {
    let (k, _) = host(DRIVER, LIST, DETAIL, QUERY);
    let holder = Capability::scoped([READ]);
    let stranger = Capability::scoped(["urn:cap:test:other"]);
    let words = |cap| String::from_utf8(issue(&k, VIEW, cap).unwrap().bytes).unwrap();
    let answer = issue(&k, RESULT, &holder).unwrap();
    assert_eq!(answer.expiry, ikigai_core::Expiry::Never);
    assert!(words(&holder).contains("a is up"));
    let denied = issue(&k, RESULT, &stranger).unwrap();
    let rows = lens::rows(&denied.bytes, 2).unwrap();
    assert!(rows.rows.iter().all(|row| row["status"] == "Not available"));
    let withheld = words(&stranger);
    assert!(
        withheld.contains("Not available") && !withheld.contains("is up"),
        "{withheld}"
    );
}

#[test]
fn the_table_and_get_form_are_in_the_initial_html() {
    let (k, _) = host(DRIVER, LIST, DETAIL, QUERY);
    let html = issue(
        &k,
        "urn:demo:page:lens:details:resource:urn%3Atest%3Alist",
        &Capability::root(),
    )
    .unwrap();
    let page = String::from_utf8(html.bytes).unwrap();
    for text in [
        "<table",
        "<caption>Statuses",
        "a is up",
        "b is up",
        "Showing the first 2",
        "<form",
        "method=\"get\"",
        r#"type="radio" name="lens" value="details" checked"#,
        r#"<button type="submit""#,
        "Show",
        r#"<a href="/ui/view/resource/urn:probe:a">urn:probe:a</a>"#,
    ] {
        assert!(page.contains(text), "missing {text}: {page}");
    }
    assert!(!page.contains("c is up"));
}

#[test]
fn empty_source_and_unmatched_rows() {
    let (k, log) = host(DRIVER, &format!("{LIST} LIMIT 0"), DETAIL, QUERY);
    let answer = issue(&k, RESULT, &Capability::root()).unwrap();
    assert!(lens::rows(&answer.bytes, 2).unwrap().rows.is_empty());
    assert!(log.lock().unwrap().is_empty());

    let (k, _) = host(
        DRIVER,
        LIST,
        DETAIL,
        &QUERY.replace("<urn:status>", "<urn:missing>"),
    );
    let answer = issue(&k, RESULT, &Capability::root()).unwrap();
    let rows = lens::rows(&answer.bytes, 2).unwrap();
    assert_eq!(rows.rows.len(), 2);
    assert_eq!(rows.rows[0]["name"], "A");
    assert!(rows.vars.contains(&"status".to_owned()));
    assert!(!rows.rows[0].contains_key("status"));
    let view = issue(&k, VIEW, &Capability::root()).unwrap();
    assert!(String::from_utf8(view.bytes).unwrap().contains("(none)"));
}

#[test]
fn invalid_declarations_are_refused() {
    for (definition, reason) in [
        (DETAIL.replace("sources", "../bad"), "source lens"),
        (
            DETAIL.replace("\"graph\":\"graph\"", "\"graph\":\"?graph\""),
            "graph variable",
        ),
        (DETAIL.replace(":2,", ":51,"), "at most 50"),
        (
            DETAIL.replace("\"per-row\"", r#""graphs":["{focus}"],"per-row""#),
            "fixed graph",
        ),
    ] {
        let e = lens::Lens::parse(definition.as_bytes(), "details").unwrap_err();
        assert!(e.to_string().contains(reason), "{e}");
    }
    lens::Lens::parse(DETAIL.replace(":2,", ":50,").as_bytes(), "details").unwrap();
}

#[test]
fn invalid_sources_or_queries_never_start_a_probe() {
    let ask = "ASK WHERE { ?s ?p ?o }";
    for (driver, list, query, reason) in [
        (DETAIL, LIST, QUERY, "another per-row"),
        (&DRIVER.replace(":10", ":1"), LIST, QUERY, "bound at least"),
        (DRIVER, ask, QUERY, "source lens must use SELECT"),
        (DRIVER, LIST, ask, "must be a SELECT"),
        (
            DRIVER,
            &LIST.replace("?graph WHERE", "WHERE"),
            QUERY,
            "project",
        ),
        (
            DRIVER,
            &LIST.replace("<urn:probe:b>", r#""urn:probe:b""#),
            QUERY,
            "graph IRI",
        ),
        (
            DRIVER,
            &LIST.replace("<urn:probe:b>", "<urn:probe:b,urn:probe:c>"),
            QUERY,
            "comma",
        ),
    ] {
        let (k, log) = host(driver, list, DETAIL, query);
        let e = issue(&k, RESULT, &Capability::root()).unwrap_err();
        assert!(e.to_string().contains(reason), "{e}");
        assert!(log.lock().unwrap().is_empty());
    }
}

#[test]
fn ambiguous_matches_and_overwritten_columns_are_refused() {
    for (query, reason) in [
        (
            "SELECT ?focus ?v WHERE { VALUES ?v { 1 2 3 } }",
            "more than one",
        ),
        (
            "SELECT ?focus ?name WHERE { VALUES ?name { 1 } }",
            "different values",
        ),
    ] {
        let (k, _) = host(DRIVER, LIST, DETAIL, query);
        let e = issue(&k, RESULT, &Capability::root()).unwrap_err();
        assert!(e.to_string().contains(reason), "{e}");
    }
}

#[test]
fn contexts_restrict_each_graph_and_the_viewers_grant() {
    use ikigai_ui::context::{self, Context};
    let driver = DRIVER.replace("\"bound\"", r#""graphs":["urn:test:index"],"bound""#);
    let (k, log) = host(&driver, LIST, DETAIL, QUERY);
    let in_context = |json: &str| {
        let c = Context::parse(json.as_bytes()).unwrap();
        let req = Request::new(Verb::Source, Iri::parse(RESULT).unwrap());
        block_on(context::issue(&k, req, &Capability::root(), &c))
    };
    let answer =
        in_context(r#"{"label":"Limited","corpus":["urn:test:index","urn:probe:a"]}"#).unwrap();
    let rows = lens::rows(&answer.bytes, 2).unwrap();
    assert_eq!(rows.rows[1]["status"], "Not available");
    assert_eq!(*log.lock().unwrap(), ["start a", "end a"]);
    log.lock().unwrap().clear();
    let answer = in_context(r#"{"label":"Restricted","scopes":["urn:cap:test:other"]}"#).unwrap();
    let rows = lens::rows(&answer.bytes, 2).unwrap();
    assert!(rows.rows.iter().all(|r| r["status"] == "Not available"));
    assert_eq!(*log.lock().unwrap(), ["denied a", "denied b"]);
    log.lock().unwrap().clear();
    in_context(r#"{"label":"Both","corpus":["urn:test:index","urn:probe:a","urn:probe:b"]}"#)
        .unwrap();
    assert_eq!(log.lock().unwrap().len(), 4);
}

#[test]
fn live_graphs_are_read_again_and_cacheable_ones_are_reused() {
    let (k, log) = host(
        DRIVER,
        &LIST.replace("urn:probe:b", "urn:probe:live"),
        DETAIL,
        QUERY,
    );
    for _ in 0..2 {
        let answer = issue(&k, RESULT, &Capability::root()).unwrap();
        assert_eq!(answer.expiry, ikigai_core::Expiry::Always);
    }
    let events = log.lock().unwrap();
    assert_eq!(events.iter().filter(|s| *s == "start live").count(), 2);
    assert_eq!(events.iter().filter(|s| *s == "start a").count(), 1);
}

#[test]
fn facets_filter_before_probing_and_counts_never_probe_other_choices() {
    let facets = |s: &str| {
        s.replace(
            "\"bound\"",
            r#""facets":[{"name":"pick","label":"Name","values":["A","B","C"]}],"bound""#,
        )
    };
    let list = LIST.replace("?name", "?pick");
    let (k, log) = host(
        &facets(DRIVER),
        &list,
        &facets(DETAIL),
        &QUERY.replace("?focus", "?focus ?pick"),
    );
    let req = Request::new(Verb::Source, Iri::parse(VIEW).unwrap())
        .with_arg("pick", ikigai_core::ArgRef::Inline(b"C".to_vec()));
    let view = block_on(k.issue(req, &Capability::root())).unwrap();
    let text = String::from_utf8(view.bytes).unwrap();
    assert!(
        text.contains("c is up") && text.contains("Selects 1 row."),
        "{text}"
    );
    assert_eq!(
        text.matches("Not counted: this lens reads only the rows shown.")
            .count(),
        2
    );
    assert_eq!(*log.lock().unwrap(), ["start c", "end c"]);
}

#[test]
fn a_map_retains_every_place_in_its_linked_text_table() {
    let list = LIST.replace("?name ?graph WHERE", "(?graph AS ?item) ?graph WHERE");
    let query = r#"SELECT ?focus ?label ?geo WHERE {
        GRAPH ?g { ?s <urn:status> ?label }
        BIND("geo:42,-71" AS ?geo)
    }"#;
    let (k, _) = host(DRIVER, &list, &DETAIL.replace("table", "map"), query);
    let html = issue(
        &k,
        "urn:iki:ui:html:screen:lens:details:resource:urn:test:list",
        &Capability::root(),
    )
    .unwrap();
    let page = String::from_utf8(html.bytes).unwrap();
    assert!(page.contains("2 places drawn on the map"), "{page}");
    assert!(page.contains("aria-hidden=\"true\" focusable=\"false\""));
    let (_, table) = page.split_once("<table").unwrap();
    for key in ["a", "b"] {
        assert!(
            table.contains(&format!(
                "<a href=\"/ui/view/resource/urn:probe:{key}\">{key} is up</a>"
            )),
            "{table}"
        );
    }
}

#[test]
fn a_present_only_source_cannot_supply_a_historical_answer() {
    use ikigai_ui::context::{self, Context};
    let detail = DETAIL.replace("\"bound\"", r#""as-of":"at","bound""#);
    let (k, log) = host(DRIVER, LIST, &detail, QUERY);
    let ctx = Context::parse(br#"{"label":"Past","as-of":"2026-03-01T00:00:00Z"}"#).unwrap();
    let req = Request::new(Verb::Source, Iri::parse(RESULT).unwrap());
    let e = block_on(context::issue(&k, req, &Capability::root(), &ctx)).unwrap_err();
    assert!(e.to_string().contains("not shown as of"), "{e}");
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn a_large_source_with_its_own_limit_still_stops_at_fifty() {
    let values = (0..200)
        .map(|i| format!("<urn:probe:{i:03}>"))
        .collect::<Vec<_>>()
        .join(" ");
    let list = format!(
        "SELECT ?focus ?graph WHERE {{ VALUES ?graph {{ {values} }} }} ORDER BY ?graph LIMIT 200"
    );
    let (k, log) = host(
        &DRIVER.replace(":10", ":50"),
        &list,
        &DETAIL.replace(":2,", ":50,"),
        QUERY,
    );
    let answer = issue(&k, RESULT, &Capability::root()).unwrap();
    let rows = lens::rows(&answer.bytes, 50).unwrap();
    assert!(rows.past);
    assert_eq!(rows.rows.len(), 50);
    assert_eq!(rows.rows[49]["status"], "049 is up");
    let events = log.lock().unwrap();
    assert_eq!(events.len(), 100);
    assert!(!events.iter().any(|e| e.contains("050")));
}

#[test]
fn a_denied_source_starts_no_detail_reads() {
    let driver = DRIVER.replace("\"bound\"", r#""graphs":["urn:probe:index"],"bound""#);
    let (k, log) = host(&driver, LIST, DETAIL, QUERY);
    let stranger = Capability::scoped(["urn:cap:test:other"]);
    let answer = issue(&k, VIEW, &stranger).unwrap();
    let words = String::from_utf8(answer.bytes).unwrap();
    assert!(
        words.contains("withheld") && !words.contains("is up"),
        "{words}"
    );
    assert_eq!(*log.lock().unwrap(), ["denied index"]);
}

#[test]
fn windowed_renderers_report_the_actual_number_of_probes() {
    let list = LIST.replace(
        "?focus ?name ?graph",
        "?focus (?name AS ?label) (?graph AS ?item) ?graph",
    );
    for renderer in ["thread", "board", "tree", "timeline"] {
        let (k, log) = host(DRIVER, &list, &DETAIL.replace("table", renderer), QUERY);
        let answer = issue(&k, VIEW, &Capability::root()).unwrap();
        let text = String::from_utf8(answer.bytes).unwrap();
        assert!(
            text.contains("Showing the first 2 result rows"),
            "{renderer}: {text}"
        );
        assert!(!text.contains("urn:probe:c"), "{renderer}: {text}");
        assert_eq!(log.lock().unwrap().len(), 4);
    }
}

#[test]
fn a_catalog_can_project_computed_graph_iris_and_keep_typed_bindings() {
    let driver = DRIVER.replace("\"bound\"", r#""graphs":["urn:test:index"],"bound""#);
    let list = r#"SELECT ?focus ?station (IRI(CONCAT("urn:iki:ui:lens:turtle:",STR(?reading))) AS ?graph) WHERE {
        GRAPH <urn:test:index> { ?station <urn:reading> ?reading }
    } ORDER BY ?station"#;
    let detail = DETAIL.replace("urn:probe:", "urn:iki:ui:lens:turtle:");
    let (k, _) = host(&driver, list, &detail, QUERY);
    let answer = issue(&k, RESULT, &Capability::scoped([READ])).unwrap();
    let doc: serde_json::Value = serde_json::from_slice(&answer.bytes).unwrap();
    let first = &doc["results"]["bindings"][0];
    assert_eq!(
        first["station"],
        serde_json::json!({"type":"uri","value":"urn:station:a"})
    );
    assert_eq!(first["status"]["type"], "literal");
    assert_eq!(first["status"]["value"], "a is up");
}

#[test]
fn unavailable_row_keeps_other_rows_and_is_not_cached() {
    use ikigai_ui::context::{self, Context};
    let driver = DRIVER.replace("\"bound\"", r#""graphs":["urn:test:index"],"bound""#);
    let (k, _) = host(&driver, LIST, DETAIL, QUERY);
    let c = Context::parse(br#"{"label":"Limited","corpus":["urn:test:index","urn:probe:a"]}"#)
        .unwrap();
    let req = Request::new(Verb::Source, Iri::parse(RESULT).unwrap());
    let answer = block_on(context::issue(&k, req, &Capability::root(), &c)).unwrap();
    assert_eq!(answer.expiry, ikigai_core::Expiry::Always);
    let rows = lens::rows(&answer.bytes, 2).unwrap();
    assert_eq!(rows.rows[0]["status"], "a is up");
    assert_eq!(rows.rows[1]["status"], "Not available");
}

#[test]
fn per_row_requires_a_delimited_prefix() {
    assert!(lens::Lens::parse(
        DETAIL.replace(",\"prefix\":\"urn:probe:\"", "").as_bytes(),
        "details"
    )
    .is_err());
    let invalid = DETAIL.replace("urn:probe:", "urn:probe");
    assert!(lens::Lens::parse(invalid.as_bytes(), "details").is_err());
}

#[test]
fn source_context_refusal_is_shown_in_words() {
    use ikigai_ui::context::{self, Context};
    let driver = DRIVER.replace("\"bound\"", r#""graphs":["urn:test:index"],"bound""#);
    let (k, _) = host(&driver, LIST, DETAIL, QUERY);
    let c = Context::parse(br#"{"label":"Other","corpus":["urn:probe:a"]}"#).unwrap();
    let req = Request::new(Verb::Source, Iri::parse(VIEW).unwrap());
    let rep = block_on(context::issue(&k, req, &Capability::root(), &c)).unwrap();
    assert!(String::from_utf8(rep.bytes)
        .unwrap()
        .contains("Sources: not shown"));
}

#[test]
fn a_facet_missing_from_the_source_is_refused_only_when_chosen() {
    let detail = DETAIL.replace(
        "\"bound\"",
        r#""facets":[{"name":"pick","label":"Pick","values":["A"]}],"bound""#,
    );
    let (k, _) = host(DRIVER, LIST, &detail, QUERY);
    issue(&k, RESULT, &Capability::root()).unwrap();
    let req = Request::new(Verb::Source, Iri::parse(RESULT).unwrap())
        .with_arg("pick", ikigai_core::ArgRef::Inline(b"A".to_vec()));
    let e = block_on(k.issue(req, &Capability::root()))
        .unwrap_err()
        .to_string();
    assert!(e.contains("details") && e.contains("sources"), "{e}");
}

#[test]
fn refusal_identifies_lens_and_graph() {
    let (k, _) = host(
        DRIVER,
        LIST,
        DETAIL,
        "SELECT ?focus ?v WHERE { VALUES ?v { 1 2 } }",
    );
    let e = issue(&k, RESULT, &Capability::root())
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("Statuses") && e.contains("details") && e.contains("urn:probe:a"),
        "{e}"
    );
    let (k, _) = host(
        DRIVER,
        LIST,
        DETAIL,
        "SELECT ?focus ?name WHERE { VALUES ?name { 1 } }",
    );
    let e = issue(&k, RESULT, &Capability::root())
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("Statuses") && e.contains("details") && e.contains("urn:probe:a"),
        "{e}"
    );
    let list = LIST.replace("<urn:probe:b>", "<urn:probe:b,urn:probe:c>");
    let (k, _) = host(DRIVER, &list, DETAIL, QUERY);
    let e = issue(&k, RESULT, &Capability::root())
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("Statuses") && e.contains("details") && e.contains("urn:probe:b,urn:probe:c"),
        "{e}"
    );
}

#[test]
fn each_unreadable_graph_keeps_its_row_and_recovers() {
    for cause in ["denied", "error", "non-rdf", "unbound", "missing", "prefix"] {
        let failure = Arc::new(Mutex::new(cause.to_owned()));
        let list = match cause {
            "unbound" => LIST.replace("<urn:probe:b>", "UNDEF"),
            "missing" => LIST.replace("<urn:probe:b>", "<urn:missing:graph>"),
            "prefix" => LIST.replace("<urn:probe:b>", "<urn:other:b>"),
            _ => LIST.to_owned(),
        };
        let detail = DETAIL
            .replace(":2,", ":3,")
            .replace("\"urn:probe:\"", "[\"urn:probe:\",\"urn:missing:\"]");
        let (k, log) = host_with_failure(DRIVER, &list, &detail, QUERY, failure.clone());
        let result = issue(&k, RESULT, &Capability::root()).unwrap();
        assert_eq!(result.expiry, ikigai_core::Expiry::Always, "{cause}");
        let rows = lens::rows(&result.bytes, 3).unwrap();
        assert_eq!(rows.rows[0]["status"], "a is up", "{cause}");
        assert_eq!(rows.rows[1]["status"], "Not available", "{cause}");
        assert_eq!(rows.rows[2]["status"], "c is up", "{cause}");
        let html = String::from_utf8(issue(&k, VIEW, &Capability::root()).unwrap().bytes).unwrap();
        assert!(
            html.contains("1 of 3 rows could not be read."),
            "{cause}: {html}"
        );
        if cause != "unbound" {
            assert!(!html.contains("(none)"), "{cause}: {html}");
        }
        if cause == "prefix" {
            assert!(!log.lock().unwrap().iter().any(|e| e.contains("other")));
        }
        *failure.lock().unwrap() = String::new();
        let recovered = issue(&k, RESULT, &Capability::root()).unwrap();
        assert_eq!(
            lens::rows(&recovered.bytes, 3).unwrap().rows[1]["status"],
            "b is up",
            "{cause}"
        );
        let recovered_view =
            String::from_utf8(issue(&k, VIEW, &Capability::root()).unwrap().bytes).unwrap();
        assert!(
            recovered_view.contains("b is up") && !recovered_view.contains("Not available"),
            "{cause}: {recovered_view}"
        );
    }
}

#[test]
fn source_instant_refusal_is_shown_in_words() {
    use ikigai_ui::context::{self, Context};
    let detail = DETAIL.replace("\"bound\"", r#""as-of":"at","bound""#);
    let (k, _) = host(DRIVER, LIST, &detail, QUERY);
    let c = Context::parse(br#"{"label":"Past","as-of":"2026-03-01T00:00:00Z"}"#).unwrap();
    let req = Request::new(Verb::Source, Iri::parse(VIEW).unwrap());
    let rep = block_on(context::issue(&k, req, &Capability::root(), &c)).unwrap();
    assert!(String::from_utf8(rep.bytes)
        .unwrap()
        .contains("Sources: not shown as of"));
}

#[test]
fn own_result_cannot_be_a_row_graph() {
    let list = LIST.replace("urn:probe:b", RESULT);
    let detail = DETAIL.replace(
        "\"urn:probe:\"",
        "[\"urn:probe:\",\"urn:iki:ui:lens:name:\"]",
    );
    let (k, _) = host(DRIVER, &list, &detail, QUERY);
    let answer = issue(&k, RESULT, &Capability::root()).unwrap();
    assert_eq!(
        lens::rows(&answer.bytes, 2).unwrap().rows[1]["status"],
        "Not available"
    );
}

#[test]
fn injected_context_scopes_also_narrow_row_reads() {
    use ikigai_ui::context::{self, Context};
    let (k, log) = host(DRIVER, LIST, DETAIL, QUERY);
    let c = Context::parse(br#"{"label":"Restricted","scopes":["urn:cap:test:other"]}"#).unwrap();
    let req = Request::new(Verb::Source, Iri::parse(RESULT).unwrap());
    let rep = block_on(k.issue_in(req, &Capability::root(), context::scope(&c))).unwrap();
    assert!(lens::rows(&rep.bytes, 2)
        .unwrap()
        .rows
        .iter()
        .all(|r| r["status"] == "Not available"));
    assert_eq!(*log.lock().unwrap(), ["denied a", "denied b"]);
}

#[test]
fn unavailable_fills_a_shared_but_unbound_source_column() {
    let list = LIST.replace("?name ?graph WHERE", "?name ?graph ?status WHERE");
    let failure = Arc::new(Mutex::new("denied".to_owned()));
    let (k, _) = host_with_failure(DRIVER, &list, DETAIL, QUERY, failure);
    let answer = issue(&k, RESULT, &Capability::root()).unwrap();
    assert_eq!(
        lens::rows(&answer.bytes, 2).unwrap().rows[1]["status"],
        "Not available"
    );
}

#[test]
fn a_row_outside_the_corpus_is_unavailable_and_recovers_in_a_broader_context() {
    use ikigai_ui::context::{self, Context};
    let driver = DRIVER.replace("\"bound\"", r#""graphs":["urn:test:index"],"bound""#);
    let (k, log) = host(&driver, LIST, &DETAIL.replace(":2,", ":3,"), QUERY);
    let read = |corpus: &str| {
        let c = Context::parse(corpus.as_bytes()).unwrap();
        let req = Request::new(Verb::Source, Iri::parse(RESULT).unwrap());
        block_on(context::issue(&k, req, &Capability::root(), &c)).unwrap()
    };
    let partial =
        read(r#"{"label":"Limited","corpus":["urn:test:index","urn:probe:a","urn:probe:c"]}"#);
    assert_eq!(partial.expiry, ikigai_core::Expiry::Always);
    let rows = lens::rows(&partial.bytes, 3).unwrap().rows;
    assert_eq!(
        [&rows[0]["status"], &rows[1]["status"], &rows[2]["status"]],
        ["a is up", "Not available", "c is up"]
    );
    assert!(!log.lock().unwrap().iter().any(|s| s.ends_with(" b")));
    let recovered = read(
        r#"{"label":"Broad","corpus":["urn:test:index","urn:probe:a","urn:probe:b","urn:probe:c"]}"#,
    );
    assert_eq!(
        lens::rows(&recovered.bytes, 3).unwrap().rows[1]["status"],
        "b is up"
    );
}

/// `SELECT *` projects no name in its text, so a readable row's answer names the columns.
#[test]
fn a_select_star_detail_still_marks_an_unavailable_row() {
    let failure = Arc::new(Mutex::new("denied".to_owned()));
    let star =
        "SELECT * WHERE { { SELECT ?focus ?status WHERE { GRAPH ?g { ?s <urn:status> ?status } } } }";
    let (k, _) = host_with_failure(DRIVER, LIST, DETAIL, star, failure);
    let answer = issue(&k, RESULT, &Capability::root()).unwrap();
    let rows = lens::rows(&answer.bytes, 2).unwrap().rows;
    assert_eq!(
        [&rows[0]["status"], &rows[1]["status"]],
        ["a is up", "Not available"]
    );
}

const SWITCHES: &str = r#"{"renderer":"table","bound":2,"legend":"Statuses",
    "large":{"rows":1,"renderer":"list"},
    "per-row":{"lens":"sources","graph":"graph","prefix":"urn:probe:"}}"#;
const ITEMS: &str = r#"SELECT ?focus ?group ?item ?label ?graph WHERE {
    VALUES (?group ?item ?label ?graph) {
        ("All" <urn:item:a> "A" <urn:probe:a>) ("All" <urn:item:b> "B" <urn:probe:b>)
        ("All" <urn:item:c> "C" <urn:probe:c>) }
} ORDER BY ?label"#;

// A `large` rule counts the rows the lens read, so it starts no further graph read, and its
// template may use the source lens's columns (ledger #5648, #5649).
#[test]
fn a_large_answer_switches_renderer_without_more_reads() {
    let (k, log) = host(DRIVER, ITEMS, SWITCHES, QUERY);
    let rep = issue(&k, VIEW, &Capability::root()).unwrap();
    let page = String::from_utf8(rep.bytes.to_vec()).unwrap();
    assert!(
        page.contains(
            "This answer has more than 2 rows, so it is shown as a list instead of a table."
        ),
        "{page}"
    );
    let started: Vec<String> = log
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.starts_with("start"))
        .cloned()
        .collect();
    assert_eq!(started, ["start a", "start b"]);
}

#[test]
fn a_large_answer_with_an_unreadable_row_says_both() {
    let (k, _) = host_with_failure(
        DRIVER,
        ITEMS,
        SWITCHES,
        QUERY,
        Arc::new(Mutex::new("denied".into())),
    );
    let rep = issue(&k, VIEW, &Capability::root()).unwrap();
    let page = String::from_utf8(rep.bytes.to_vec()).unwrap();
    assert!(page.contains("1 of 2 rows could not be read."), "{page}");
    assert!(
        page.contains("shown as a list instead of a table."),
        "{page}"
    );
}

#[test]
fn a_large_rule_a_per_row_lens_can_never_meet_is_refused() {
    let (k, log) = host(
        DRIVER,
        ITEMS,
        &SWITCHES.replace(r#""rows":1"#, r#""rows":3"#),
        QUERY,
    );
    let e = issue(&k, VIEW, &Capability::root())
        .unwrap_err()
        .to_string();
    assert!(e.contains("can never be passed"), "{e}");
    // Neither the lens nor its source projects the list's columns.
    let (k, _) = host(DRIVER, LIST, SWITCHES, QUERY);
    let e = issue(&k, VIEW, &Capability::root())
        .unwrap_err()
        .to_string();
    assert!(e.contains("needs the query to project"), "{e}");
    assert!(log.lock().unwrap().is_empty());
}

// A per-row lens over no source rows has an empty answer like any other (ledger #5657).
#[test]
fn an_empty_source_says_the_lenss_own_sentence() {
    let (k, log) = host(
        DRIVER,
        &LIST.replace("ORDER BY", "LIMIT 0 #"),
        &DETAIL.replace(r#""bound":2"#, r#""bound":2,"empty":"No sources yet.""#),
        QUERY,
    );
    let rep = issue(&k, VIEW, &Capability::root()).unwrap();
    let page = String::from_utf8(rep.bytes.to_vec()).unwrap();
    assert!(page.contains("No sources yet."), "{page}");
    assert!(log.lock().unwrap().is_empty());
}
