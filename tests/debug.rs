//! The debugger as data (ledger #4775): six lenses over the kernel's readouts and the `debug`
//! workspace, every pane read under the caller's capability, live.

mod common;

use std::sync::Arc;
use std::time::Instant;

use futures_executor::block_on;
use ikigai_core::{ArgRef, Capability, Iri, Request, Space, Verb};
use ikigai_ui::model::{Node, Value};

const CONTACT: &str = "urn:iki:ui:example:graph:contact";

fn host() -> (ikigai_core::Kernel, String) {
    let (space, iri) = ikigai_ui::debug::mount("urn:person:test", CONTACT).unwrap();
    (
        common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]),
        iri,
    )
}

fn source(k: &ikigai_core::Kernel, iri: &str, cap: &Capability) -> ikigai_core::Representation {
    block_on(k.issue(Request::new(Verb::Source, Iri::parse(iri).unwrap()), cap))
        .unwrap_or_else(|e| panic!("{iri}: {e}"))
}

fn view(k: &ikigai_core::Kernel, lens: &str, iri: &str, cap: &Capability) -> Node {
    let r = source(
        k,
        &format!("urn:iki:ui:view:lens:{lens}:resource:{iri}"),
        cap,
    );
    serde_json::from_slice(&r.bytes).unwrap()
}

fn words(n: &Node, out: &mut Vec<String>) {
    for v in n.properties.values() {
        if let Value::Text(s) = v {
            out.push(s.clone());
        }
    }
    for c in &n.children {
        words(c, out);
    }
}

fn said(n: &Node) -> String {
    let mut out = Vec::new();
    words(n, &mut out);
    out.join(" | ")
}

fn panes() -> [(&'static str, String); 6] {
    [
        ("kernel-space", "urn:kernel:topology".into()),
        ("kernel-catalog", "urn:kernel:catalog".into()),
        ("kernel-action", "urn:kernel:actions".into()),
        ("kernel-cache", "urn:kernel:cache".into()),
        ("kernel-dependent", CONTACT.into()),
        ("kernel-explain", CONTACT.into()),
    ]
}

#[test]
fn every_pane_answers_for_a_caller_with_inspect() {
    let (k, _) = host();
    // Something in the cache for the cache and dependents panes to show.
    source(&k, CONTACT, &Capability::root());
    for (lens, iri) in panes() {
        let n = view(&k, lens, &iri, &Capability::root());
        let s = said(&n);
        assert!(!s.contains("withheld"), "{lens}: {s}");
        assert!(!s.contains("found nothing"), "{lens}: {s}");
    }
    let explain = said(&view(&k, "kernel-explain", CONTACT, &Capability::root()));
    assert!(explain.contains("answered"), "{explain}");
    let cache = said(&view(
        &k,
        "kernel-cache",
        "urn:kernel:cache",
        &Capability::root(),
    ));
    assert!(cache.contains(CONTACT) && cache.contains("live"), "{cache}");
}

#[test]
fn a_caller_without_inspect_sees_the_scope_and_still_its_actions() {
    let (k, _) = host();
    let cap = Capability::scoped(["urn:cap:uidemo:nothing"]);
    for (lens, iri) in panes() {
        let s = said(&view(&k, lens, &iri, &cap));
        if lens == "kernel-action" {
            assert!(!s.contains("withheld"), "{lens}: {s}");
            assert!(s.contains("Source"), "{lens}: {s}");
        } else {
            assert!(
                s.contains("withheld") && s.contains("urn:cap:kernel:inspect"),
                "{lens}: {s}"
            );
        }
    }
}

#[test]
fn the_source_form_refuses_what_is_not_a_readout() {
    let (k, _) = host();
    for (bad, says) in [
        (
            "urn:iki:ui:lens:readout:name:uncached",
            "`uncached` is not a kernel readout a lens reads",
        ),
        (
            "urn:iki:ui:lens:readout:name:cut",
            "`cut` is not a kernel readout a lens reads",
        ),
        (
            "urn:iki:ui:lens:readout:name:explain",
            "urn:kernel:explain needs a subject, passed as `target`",
        ),
        (
            "urn:iki:ui:lens:readout:name:cache:subject:urn:a",
            "urn:kernel:cache takes no subject",
        ),
    ] {
        let e = block_on(k.issue(
            Request::new(Verb::Source, Iri::parse(bad).unwrap()),
            &Capability::root(),
        ))
        .err()
        .unwrap_or_else(|| panic!("{bad} answered"));
        assert!(e.to_string().contains(says), "{bad}: {e}");
    }
}

#[test]
fn the_readout_source_is_never_cacheable() {
    let (k, _) = host();
    for at in [
        "urn:iki:ui:lens:readout:name:actions",
        "urn:iki:ui:lens:readout:name:cache",
        "urn:iki:ui:lens:readout:name:explain:subject:urn:kernel:actions",
    ] {
        let r = source(&k, at, &Capability::root());
        assert_eq!(r.expiry, ikigai_core::Expiry::Always, "{at}");
    }
}

#[test]
fn a_focus_holding_a_graph_separator_is_refused_not_joined() {
    // urn:sparql:* splits `graph=` on comma, space, newline and tab, and a comma is legal in an
    // IRI: `{focus}` in `graphs` must never smuggle a second graph in. On the debugger's lenses
    // and on an existing one (asserted-vs-derived names `{focus}` and a resource made from it).
    let (k, _) = host();
    let forged = "urn:a,urn:probe:forged";
    for (lens, legend, graph) in [
        (
            "kernel-explain",
            "How the name resolves",
            format!("urn:iki:ui:lens:readout:name:explain:subject:{forged}"),
        ),
        (
            "kernel-dependent",
            "What a cut would recompute",
            format!("urn:iki:ui:lens:readout:name:dependents:subject:{forged}"),
        ),
        (
            "asserted-vs-derived",
            "Asserted beside derived",
            forged.to_string(),
        ),
    ] {
        let at = format!("urn:iki:ui:view:lens:{lens}:resource:urn:a,urn:probe:forged");
        let e = block_on(k.issue(
            Request::new(Verb::Source, Iri::parse(&at).unwrap()),
            &Capability::root(),
        ))
        .err()
        .unwrap_or_else(|| panic!("{lens}: a forged graph list answered"));
        assert_eq!(
            e.to_string(),
            format!(
                "invalid argument `graph`: {legend}: the graph `{graph}` holds a comma, which \
                 separates graphs in a `graph=` list, so this lens cannot read it as one graph."
            ),
            "{lens}"
        );
    }
}

#[test]
fn panes_are_live_never_a_cached_composite() {
    let (k, _) = host();
    let root = Capability::root();
    let cache_view = "urn:iki:ui:view:lens:kernel-cache:resource:urn:kernel:cache";
    let t = Instant::now();
    let before = String::from_utf8(source(&k, cache_view, &root).bytes).unwrap();
    let first = t.elapsed();
    // A read the pane did not make: the next read of the pane shows it.
    let probe = "urn:iki:ui:lens:instance:urn:iki:ui:example:graph:contact";
    source(&k, probe, &root);
    let t = Instant::now();
    let after = String::from_utf8(source(&k, cache_view, &root).bytes).unwrap();
    let second = t.elapsed();
    println!("kernel-cache pane read: before {first:?}, after {second:?}");
    assert!(
        !before.contains(probe) && after.contains(probe),
        "the pane is live"
    );
    // Nothing over a readout is held in the cache.
    let cache = block_on(
        k.issue(
            Request::new(Verb::Source, Iri::parse("urn:kernel:cache").unwrap())
                .with_arg("as", ArgRef::Inline(b"text/turtle".to_vec())),
            &root,
        ),
    )
    .unwrap();
    let cache = String::from_utf8(cache.bytes).unwrap();
    for line in cache.lines().filter(|l| l.contains("ik:resolvedFrom")) {
        assert!(
            !line.contains("readout")
                && !line.contains("kernel-cache:focus")
                && !line.contains("view:lens:kernel-cache"),
            "{line}"
        );
    }
}

#[test]
fn the_debug_workspace_composes_with_six_landmarks() {
    let (k, iri) = host();
    let n: Node = serde_json::from_slice(
        &source(
            &k,
            &format!("urn:iki:ui:screen:workspace:{iri}"),
            &Capability::root(),
        )
        .bytes,
    )
    .unwrap();
    let s = said(&n);
    for label in [
        "Spaces",
        "Actions",
        "Catalog",
        "Cache",
        "Explain",
        "Dependents",
    ] {
        assert!(s.contains(label), "{label}: {s}");
    }
}

#[derive(Default)]
struct Seen(std::sync::Mutex<Vec<ikigai_core::TraceEvent>>);

impl ikigai_core::Tracer for Seen {
    fn record(&self, event: ikigai_core::TraceEvent) {
        self.0.lock().unwrap().push(event);
    }
}

/// The debug workspace's HTML face, as the demo's page names it.
fn page(iri: &str) -> String {
    let face = ikigai_ui::workspace::face_name(iri, &Default::default());
    format!("urn:iki:ui:html:screen:{face}")
}

/// One render of the debug workspace's HTML as root, and how many times each readout source
/// ([`ikigai_ui::lens::READOUT`]) ran while it rendered, by readout. Ledger #4775, fix 2 of the
/// review: at 49d34be one render ran explain 112 times, dependents 105 and actions 270, because
/// every node and property of the page read and composed the whole screen again.
fn render_counting(k: &ikigai_core::Kernel, iri: &str) -> (String, Vec<(&'static str, usize)>) {
    let seen = Arc::new(Seen::default());
    k.set_tracer(seen.clone());
    let html = String::from_utf8(source(k, &page(iri), &Capability::root()).bytes).unwrap();
    k.clear_tracer();
    let seen = seen.0.lock().unwrap();
    let counts = ikigai_ui::lens::READOUTS
        .iter()
        .map(|(readout, _)| {
            let n = seen
                .iter()
                .filter(|e| {
                    let rest = e.target.strip_prefix(ikigai_ui::lens::READOUT);
                    rest.is_some_and(|r| r == *readout || r.starts_with(&format!("{readout}:")))
                })
                .count();
            (*readout, n)
        })
        .collect();
    (html, counts)
}

#[test]
fn one_html_render_reads_each_readout_once_per_pane() {
    let (k, iri) = host();
    let (html, counts) = render_counting(&k, &iri);
    for heading in [
        "Spaces",
        "Actions",
        "Catalog",
        "Cache",
        "Explain",
        "Dependents",
    ] {
        assert!(html.contains(&format!(">{heading}</h")), "{heading}");
    }
    // One read per readout per pane that names it in `graphs`: actions is named by the action
    // pane and by the catalog, which joins it for each endpoint's door.
    let expected = [
        ("topology", 1),
        ("catalog", 1),
        ("actions", 2),
        ("cache", 1),
        ("dependents", 1),
        ("explain", 1),
    ];
    assert_eq!(counts, expected, "readout runs in one html render");
}

/// The part of a workspace page that is pane `key`: from its section to the next pane's.
fn pane<'a>(html: &'a str, key: &str) -> &'a str {
    let at = html
        .find(&format!("id=\"pane-{key}\""))
        .unwrap_or_else(|| panic!("no pane {key}"));
    let end = html[at + 1..]
        .find("class=\"ui-group ui-pane\"")
        .map_or(html.len(), |e| at + 1 + e);
    &html[at..end]
}

/// The lensed view a following pane shows: the resource its "alone" link names.
fn pane_focus(html: &str, key: &str, lens: &str) -> String {
    let p = pane(html, key);
    let marker = format!("<a href=\"/lens/name/{lens}/resource/");
    let at = p
        .find(&marker)
        .unwrap_or_else(|| panic!("{key}: no lensed view"));
    let rest = &p[at + marker.len()..];
    let end = rest.find(['?', '"']).unwrap();
    unpct(&rest[..end])
}

fn unpct(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn page_html(k: &ikigai_core::Kernel, iri: &str, selected: Option<&str>) -> String {
    let selection = selected
        .map(|s| [("name".to_string(), s.to_string())].into_iter().collect())
        .unwrap_or_default();
    let face = ikigai_ui::workspace::face_name(iri, &selection);
    let at = format!("urn:iki:ui:html:screen:{face}");
    String::from_utf8(source(k, &at, &Capability::root()).bytes).unwrap()
}

#[test]
fn mount_starts_the_selection_where_the_host_says() {
    for selected in ["urn:kernel:catalog", CONTACT] {
        let (space, iri) = ikigai_ui::debug::mount("urn:person:test", selected).unwrap();
        let k = common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]);
        let html = page_html(&k, &iri, None);
        assert_eq!(pane_focus(&html, "explain", "kernel-explain"), selected);
        assert_eq!(pane_focus(&html, "dependent", "kernel-dependent"), selected);
    }
}

#[test]
fn the_emitting_panes_offer_names_and_the_following_panes_follow_them() {
    let (k, iri) = host();
    // Something in the cache for the cache and dependents panes to list.
    source(&k, CONTACT, &Capability::root());
    let html = page_html(&k, &iri, None);
    for key in ["action", "catalog", "cache", "dependent"] {
        assert!(
            pane(&html, key).contains("data-ui-select=\"name\""),
            "{key} emits no `name` selection"
        );
    }
    // Select a name in the action pane: the link it offers sets `select.name`.
    let actions = pane(&html, "action");
    let marker = "?select.name=";
    let picked = actions
        .match_indices(marker)
        .map(|(at, _)| {
            let rest = &actions[at + marker.len()..];
            unpct(&rest[..rest.find(['#', '&', '"']).unwrap()])
        })
        .find(|n| n == "urn:kernel:cut")
        .expect("the action pane offers urn:kernel:cut");
    assert_ne!(pane_focus(&html, "explain", "kernel-explain"), picked);
    let after = page_html(&k, &iri, Some(&picked));
    assert_eq!(pane_focus(&after, "explain", "kernel-explain"), picked);
    assert_eq!(pane_focus(&after, "dependent", "kernel-dependent"), picked);
}

#[test]
fn explain_says_which_required_scopes_the_caller_holds_and_lacks() {
    // A resource whose declaration requires a scope.
    let secret = "urn:probe:secret";
    let scope = "urn:cap:probe:secret";
    let guarded = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new(secret),
        ikigai_core::FnEndpoint::new("probe-secret", |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(
                ikigai_core::ReprType::new("text/plain"),
                b"hush".to_vec(),
            ))
        })
        .with_description(
            ikigai_core::Description::new("probe-secret")
                .title("A secret")
                .summary("Requires a scope.")
                .verb(Verb::Source)
                .requires(scope)
                .output("text/plain"),
        ),
    );
    let (space, _) = ikigai_ui::debug::mount("urn:person:test", CONTACT).unwrap();
    let k = common::host_with(
        None,
        vec![
            Arc::new(space) as Arc<dyn Space>,
            Arc::new(guarded) as Arc<dyn Space>,
        ],
    );
    let inspect = "urn:cap:kernel:inspect";
    let lacked = said(&view(
        &k,
        "kernel-explain",
        secret,
        &Capability::scoped([inspect]),
    ));
    let held = said(&view(
        &k,
        "kernel-explain",
        secret,
        &Capability::scoped([inspect, scope]),
    ));
    for (words, says, not) in [
        (&lacked, "lacked by the caller", "held by the caller"),
        (&held, "held by the caller", "lacked by the caller"),
    ] {
        assert!(
            words.contains("scope required") && words.contains(scope),
            "{words}"
        );
        assert!(words.contains(says) && !words.contains(not), "{words}");
    }
}

#[test]
fn the_dependents_pane_lists_only_what_hangs_from_the_selected_name() {
    let (k, _) = host();
    let root = Capability::root();
    source(&k, CONTACT, &root);
    // A cached answer that does not hang from the contact graph.
    let other = "urn:iki:ui:template:kind:text";
    source(&k, other, &root);
    let cache = said(&view(&k, "kernel-cache", "urn:kernel:cache", &root));
    assert!(cache.contains(other) && cache.contains(CONTACT), "{cache}");
    let deps = said(&view(&k, "kernel-dependent", CONTACT, &root));
    assert!(deps.contains(CONTACT), "{deps}");
    assert!(!deps.contains(other), "{deps}");
}

/// The review of 9a818e6: past the bound a live page rendered node by node, the path that read
/// the debug workspace for minutes as root and overflowed a 2 MiB stack in a debug build. Now
/// it is refused in words. The bound is 64 on a mounted face; here a face that holds at most
/// one page, already full (bound 0), and one that holds one (bound 1), so the same page is
/// refused past the bound and renders within it.
#[test]
fn a_live_page_past_the_bound_is_refused_in_words_not_rendered_node_by_node() {
    let (space, iri) = ikigai_ui::debug::mount("urn:person:test", CONTACT).unwrap();
    let space: Arc<dyn Space> = Arc::new(space);
    for (bound, renders) in [(0, false), (1, true)] {
        let root = Arc::new(ikigai_core::Fallback::new(vec![
            Arc::new(ikigai_ui::space_rendering_at_most(bound)) as Arc<dyn Space>,
            Arc::new(common::demo_pages()),
            space.clone(),
            Arc::new(common::demo_app()),
            Arc::new(ikigai_ui::lens::examples()),
            Arc::new(ikigai_sparql::space()),
        ]));
        let k = common::kernel(root);
        let started = Instant::now();
        let got = block_on(k.issue(
            Request::new(Verb::Source, Iri::parse(page(&iri)).unwrap()),
            &Capability::root(),
        ));
        let took = started.elapsed();
        match (renders, got) {
            (false, Err(e)) => {
                assert_eq!(
                    e.to_string(),
                    format!(
                        "retry later: {bound} pages of a live screen are rendering on this face \
                         now, the most it renders at once; try again when one has finished"
                    )
                );
                assert!(
                    took.as_secs() < 30,
                    "refused at once, not after a node-by-node render: {took:?}"
                );
            }
            (true, Ok(rep)) => {
                assert!(String::from_utf8_lossy(&rep.bytes).contains(">Actions</h"));
            }
            (_, got) => panic!("bound {bound}: {:?}", got.map(|r| r.bytes.len())),
        }
    }
}

/// `render-` is the html face's (the review of 9a818e6): a page so named is refused in words
/// where pages are declared, as a screen so named is by the face.
#[test]
fn a_page_or_screen_named_render_is_refused_in_words() {
    let (space, _) = ikigai_ui::debug::mount("urn:person:test", CONTACT).unwrap();
    // The screen compiler, which a host places last, where an outline declares a screen.
    let k = common::host_with(
        None,
        vec![
            Arc::new(space) as Arc<dyn Space>,
            Arc::new(ikigai_ui::screen::screens()),
        ],
    );
    for iri in [
        "urn:demo:page:render-0",
        "urn:iki:ui:screen:name:render-0",
        "urn:iki:ui:html:screen:render-0",
    ] {
        let e = block_on(k.issue(
            Request::new(Verb::Source, Iri::parse(iri).unwrap()),
            &Capability::root(),
        ))
        .expect_err(iri);
        assert!(
            e.to_string()
                .contains("`render-0`: a name beginning `render-` is reserved"),
            "{iri}: {e}"
        );
    }
}

/// The cache readout's Turtle as root: what the cache pane reads, whole.
fn cache_turtle(k: &ikigai_core::Kernel) -> String {
    let rep = block_on(
        k.issue(
            Request::new(Verb::Source, Iri::parse("urn:kernel:cache").unwrap())
                .with_arg("as", ArgRef::Inline(b"text/turtle".to_vec())),
            &Capability::root(),
        ),
    )
    .unwrap();
    String::from_utf8(rep.bytes).unwrap()
}

/// `query` over the cache readout, as the cache pane runs it, as SPARQL results JSON.
fn over_cache(k: &ikigai_core::Kernel, query: &str) -> serde_json::Value {
    let rep = block_on(
        k.issue(
            Request::new(Verb::Source, Iri::parse("urn:sparql:select").unwrap())
                .with_arg("query", ArgRef::Inline(query.as_bytes().to_vec()))
                .with_arg(
                    "graph",
                    ArgRef::Inline(b"urn:iki:ui:lens:readout:name:cache".to_vec()),
                ),
            &Capability::root(),
        ),
    )
    .unwrap();
    serde_json::from_slice(&rep.bytes).unwrap()
}

/// The axe site's debugger pages (ledger #5240) read a cache of what the debugger itself reads.
/// They were written from the kernel every other page was, and the cache pane, which reads the
/// whole cache, read 1,976 entries hanging from 95,902 names there: past the store's 5,000 ms
/// budget in the voiceover job's debug build. Counted, not timed, so it cannot flake.
#[test]
fn the_axe_sites_debugger_reads_a_cache_of_its_own() {
    let (space, iri) =
        ikigai_ui::debug::mount("urn:person:demo", ikigai_ui::scene::EXAMPLE_GRAPH).unwrap();
    let k = common::debug_site(vec![Arc::new(space) as Arc<dyn Space>]).unwrap();
    let html = page_html(&k, &iri, None);
    // The cache pane still has the selected name to show, marked.
    let cache = pane(&html, "cache");
    assert!(
        cache.contains(&format!("{} (live", ikigai_ui::scene::EXAMPLE_GRAPH)),
        "{cache}"
    );
    let turtle = cache_turtle(&k);
    let entries = turtle.matches(" a ik:CacheEntry").count();
    let edges = turtle.matches("ik:hangsFrom").count();
    println!("after the debug page: {entries} entries, {edges} hangsFrom edges");
    assert!(entries <= 200, "{entries} cache entries");
    assert!(edges <= 1_000, "{edges} hangsFrom edges");
}

/// The cache pane's query before ledger #5240: every entry joined to every name it hangs from,
/// then all of it sorted, for the first 101 rows.
const CACHE_QUERY_BEFORE: &str = r#"PREFIX ik: <https://ikigai-rs.dev/ns#>
SELECT ?focus ?group ?item ?label WHERE {
  GRAPH <urn:iki:ui:lens:readout:name:cache> {
    ?entry a ik:CacheEntry ; ik:resolvedFrom ?item ; ik:entryState ?state ;
           ik:mediaType ?type ; ik:hangsFrom ?thread .
  }
  BIND(STRAFTER(STR(?thread), "urn:ikigai:thread:") AS ?group)
  BIND(CONCAT(STR(?item), " (", ?state, ", ", ?type, ")") AS ?label)
} ORDER BY ?group STR(?item)
LIMIT 101"#;

/// The cache pane's query joins only the first 101 names' entries (ledger #5240), and over a
/// cache with more names than that answers the rows the whole join sorted answered.
#[test]
fn the_cache_query_joins_only_the_first_names_and_answers_the_same_rows() {
    let (k, iri) = host();
    for (name, _, _) in common::PAGES {
        for theme in ikigai_ui::THEMES {
            common::text(&k, &format!("urn:demo:page:{name}"), &[("theme", theme)]);
        }
    }
    page_html(&k, &iri, None);
    let turtle = cache_turtle(&k);
    let names: std::collections::BTreeSet<&str> = turtle
        .lines()
        .filter_map(|l| l.trim().strip_prefix("ik:hangsFrom <"))
        .collect();
    assert!(
        names.len() > 101,
        "only {} names: the cut is not reached",
        names.len()
    );
    let query = ikigai_ui::debug::LENSES
        .iter()
        .find(|(name, _, _)| *name == "kernel-cache")
        .unwrap()
        .2;
    // Its own LIMIT is the lens's bound and one more, and its subquery reads that many names.
    let lens: serde_json::Value = serde_json::from_str(
        ikigai_ui::debug::LENSES
            .iter()
            .find(|(name, _, _)| *name == "kernel-cache")
            .unwrap()
            .1,
    )
    .unwrap();
    let limit = format!("LIMIT {}", lens["bound"].as_u64().unwrap() + 1);
    assert_eq!(query.matches(&limit).count(), 2, "{query}");
    let after = over_cache(&k, query);
    let rows = after["results"]["bindings"].as_array().unwrap();
    assert_eq!(rows.len(), 101);
    let before = over_cache(&k, CACHE_QUERY_BEFORE);
    let before = before["results"]["bindings"].as_array().unwrap();
    // The same rows in the same order of name and item. Rows tied on both (one name read
    // under two arguments) may come in either order from either query, so they are compared
    // as a set.
    let key = |r: &serde_json::Value| (r["group"].to_string(), r["item"].to_string());
    assert_eq!(
        rows.iter().map(key).collect::<Vec<_>>(),
        before.iter().map(key).collect::<Vec<_>>()
    );
    let mut a: Vec<String> = rows.iter().map(|r| r.to_string()).collect();
    let mut b: Vec<String> = before.iter().map(|r| r.to_string()).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b);
}
