//! A page's navigation, arranged by the active ui-config (ledger #5313): both written forms of a
//! config's `navigation` part, each refusal with its sentence, what the caller may not use is
//! absent from the data and from every form, what a config leaves out is under "More", a count
//! that cannot be read shows no number, a sum adds only counts with the same words, and the
//! current page says so in every form.

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    Capability, EndpointSpace, Error, Exact, Fallback, FnEndpoint, Invocation, Iri, Kernel,
    ReprType, Representation, Request, Space, Verb,
};
use ikigai_ui::config::{self, Configs, Policy, Switch};
use ikigai_ui::navigation::{self, Entry, Form, Navigation};
use ikigai_ui::Artifact;

const SECRET: &str = "urn:cap:test:admin";

fn host_navigation() -> Navigation {
    Navigation::new(
        &[("work", "Work"), ("help", "Help")],
        vec![
            Entry::new("dashboard", "Dashboard", "/page/dashboard", "work")
                .page("dashboard")
                .count("urn:test:count:waiting", "waiting on you"),
            Entry::new("queue", "Queue", "/page/queue", "work")
                .page("queue")
                .count("urn:test:count:queue", "waiting on you"),
            Entry::new("broken", "Broken count", "/page/broken", "work")
                .page("broken")
                .count("urn:test:count:broken", "things"),
            Entry::new("admin", "Admin", "/page/admin", "work")
                .page("admin")
                .requires(SECRET),
            Entry::new("faq", "Questions", "/page/faq", "help").page("faq"),
            Entry::new("later", "Added later", "/page/later", "help").page("later"),
        ],
    )
    .unwrap()
    .goto("Go to", "/goto", "q")
    .unwrap()
}

const BAR: &str = "config name=default label=\"Default\"\n";

fn config_source(form: &str) -> String {
    format!(
        "config name={form} label=\"{form}\"\n  navigation form={form}\n    group name=work label=\"Work\"\n      entry name=queue\n      entry name=dashboard\n      entry name=broken\n      entry name=admin\n    group name=help\n      entry name=faq\n"
    )
}

fn artifact(name: &str, source: String, media_type: &'static str) -> Artifact {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    Artifact {
        iri: leak(format!("{}{name}{}", config::PREFIX, config::SOURCE_SUFFIX)),
        id: leak(format!("test-config-{name}")),
        file: leak(format!("config/{name}.outline")),
        media_type,
        bytes: leak(source).as_bytes(),
    }
}

fn configs(select: &str) -> Configs {
    let mut shipped = vec![artifact("default", BAR.into(), config::OUTLINE)];
    for f in ["bar", "board", "rail", "place"] {
        shipped.push(artifact(f, config_source(f), config::OUTLINE));
    }
    let configs = Configs::new(
        &shipped,
        &[],
        "home",
        "home",
        Policy::new("default", Switch::Shipped).unwrap(),
    )
    .unwrap()
    .navigation(&host_navigation())
    .unwrap();
    configs.select(select).unwrap()
}

fn number(n: &'static str) -> FnEndpoint {
    FnEndpoint::new("test-count", move |_: &Invocation<'_>| {
        Ok(
            Representation::new(ReprType::new("application/json"), n.as_bytes().to_vec())
                .cacheable(),
        )
    })
}

fn kernel(select: &str) -> Kernel {
    let html = |body: &'static str| {
        FnEndpoint::new("fixed", move |_: &Invocation<'_>| {
            Ok(
                Representation::new(ReprType::new("text/html"), body.as_bytes().to_vec())
                    .cacheable(),
            )
        })
    };
    // The active config, as a host's setting space answers it (the demo's comes from a person's
    // preferences through the setting stack).
    let chosen: &'static str = Box::leak(select.to_string().into_boxed_str());
    let host = EndpointSpace::new()
        .bind(
            Exact::new(format!(
                "{}{}",
                ikigai_ui::setting::PREFIX,
                ikigai_ui::setting::CONFIG
            )),
            FnEndpoint::new("test-setting-config", move |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new(ikigai_ui::setting::MEDIA_TYPE),
                    chosen.as_bytes().to_vec(),
                )
                .cacheable())
            }),
        )
        .bind(Exact::new("urn:test:count:waiting"), number("3"))
        .bind(Exact::new("urn:test:count:queue"), number("2"))
        // Not a whole number: shown without one.
        .bind(Exact::new("urn:test:count:broken"), number("\"many\""))
        .bind(
            Exact::new("urn:test:header"),
            html("<p class=\"who\">Signed in as Ada</p>"),
        )
        .bind(
            Exact::new("urn:plain:header"),
            html("<p class=\"who\">Signed in as Ada</p>"),
        )
        .bind(
            ikigai_core::UriTemplate::parse("urn:plain:title:{name}").unwrap(),
            html("A page"),
        )
        .bind(
            ikigai_core::UriTemplate::parse("urn:plain:fragment:{name}").unwrap(),
            html("<h1>A page</h1>"),
        )
        .bind(
            ikigai_core::UriTemplate::parse("urn:test:title:{name}").unwrap(),
            html("A page"),
        )
        .bind(
            ikigai_core::UriTemplate::parse("urn:test:fragment:{name}").unwrap(),
            html("<h1>A page</h1>"),
        );
    let configs = configs(select);
    let family = ikigai_ui::Pages::new("test", "urn:test:")
        .navigation(true)
        .build()
        .unwrap();
    let plain = ikigai_ui::Pages::new("plain", "urn:plain:")
        .build()
        .unwrap();
    let spaces: Vec<Arc<dyn Space>> = vec![
        Arc::new(host),
        Arc::new(navigation::space(host_navigation(), Some(configs.clone()))),
        Arc::new(configs.space("urn:test:dir:").unwrap()),
        Arc::new(ikigai_ui::space()),
        Arc::new(family),
        Arc::new(plain),
    ];
    Kernel::new(Arc::new(Fallback::new(spaces)))
}

fn read(kernel: &Kernel, iri: &str, cap: &Capability) -> Result<String, Error> {
    block_on(kernel.issue(Request::new(Verb::Source, Iri::parse(iri).unwrap()), cap))
        .map(|r| String::from_utf8(r.bytes).unwrap())
}

fn viewer() -> Capability {
    Capability::scoped(["urn:cap:test:nothing"])
}

// --- both written forms --------------------------------------------------------------------

#[test]
fn both_written_forms_read_to_one_arrangement() {
    let outline = config::parse("rail", config_source("rail").as_bytes(), config::OUTLINE).unwrap();
    let sexpr = "(config :name \"rail\" :label \"rail\"\n  (navigation :form \"rail\"\n    (group :name \"work\" :label \"Work\"\n      (entry :name \"queue\") (entry :name \"dashboard\") (entry :name \"broken\") (entry :name \"admin\"))\n    (group :name \"help\" (entry :name \"faq\"))))";
    let datum = config::parse("rail", sexpr.as_bytes(), config::SEXPR).unwrap();
    assert_eq!(outline.positionless(), datum.positionless());
    let a = outline.navigation.as_ref().unwrap();
    assert_eq!(a.form, Form::Rail);
    assert_eq!(a.groups.len(), 2);
    assert_eq!(a.groups[1].label, None);
    // A config with no navigation part has none: the host's own order, as `bar`.
    assert_eq!(
        config::parse("default", BAR.as_bytes(), config::OUTLINE)
            .unwrap()
            .navigation,
        None
    );
}

// --- refusals, each with its sentence ------------------------------------------------------

fn refused(source: &str, media_type: &str) -> String {
    match config::parse("c", source.as_bytes(), media_type) {
        Err(Error::InvalidArgument { detail, .. }) => detail,
        other => panic!("not refused: {other:?}"),
    }
}

fn outline(body: &str) -> String {
    refused(
        &format!("config name=c label=\"C\"\n{body}"),
        config::OUTLINE,
    )
}

#[test]
fn each_refusal_of_a_config_s_navigation_names_its_line() {
    let cases: &[(&str, &str)] = &[
        (
            "  navigation form=grid\n",
            "urn:iki:ui:config:name:c line 2: `grid` is not a navigation form (bar, board, rail, place)",
        ),
        (
            "  navigation form=bar\n  navigation form=rail\n",
            "urn:iki:ui:config:name:c line 3: a config has one navigation part",
        ),
        (
            "  navigation form=bar side=left\n",
            "urn:iki:ui:config:name:c line 2: a navigation is `navigation form=…`",
        ),
        (
            "  navigation form=bar\n    entry name=faq\n",
            "urn:iki:ui:config:name:c line 3: a navigation holds groups: `group name=… label=…`",
        ),
        (
            "  navigation form=bar\n    group name=help\n      link name=faq\n",
            "urn:iki:ui:config:name:c line 4: a group holds entries: `entry name=…`",
        ),
        (
            "  navigation form=bar\n    group name=help\n      entry name=faq label=\"FAQ\"\n",
            "urn:iki:ui:config:name:c line 4: a config may not relabel an entry or change its address: an entry is `entry name=…`",
        ),
        (
            "  navigation form=bar\n    group name=help\n      entry name=faq href=\"/elsewhere\"\n",
            "urn:iki:ui:config:name:c line 4: a config may not relabel an entry or change its address: an entry is `entry name=…`",
        ),
        (
            "  navigation form=bar\n    group name=help\n      entry name=faq\n        entry name=queue\n",
            "urn:iki:ui:config:name:c line 4: an entry has nothing nested under it",
        ),
        (
            "  navigation form=bar\n    group name=help\n      entry name=Faq\n",
            "urn:iki:ui:config:name:c line 4: an entry's name is one segment of a-z, 0-9 and -",
        ),
        (
            "  navigation form=bar\n    group name=Help\n",
            "urn:iki:ui:config:name:c line 3: a group is `group name=… label=…`, its name one segment of a-z, 0-9 and -",
        ),
        (
            "  navigation form=bar\n    group name=help\n    group name=help\n",
            "urn:iki:ui:config:name:c line 4: the group `help` is declared twice",
        ),
        (
            "  navigation form=bar\n    group name=help\n      entry name=faq\n    group name=work\n      entry name=faq\n",
            "urn:iki:ui:config:name:c line 6: the entry `faq` is named twice",
        ),
        (
            "  navigation form=bar\n    group name=more label=\"More\"\n",
            "urn:iki:ui:config:name:c line 3: `more` is the group of the entries a config leaves out; name this group otherwise",
        ),
        (
            "  navigation form=bar\n    group name=help label=\"\"\n",
            "urn:iki:ui:config:name:c line 3: a group's `label` is words, with no control character",
        ),
        (
            "  navigation form=bar\n    group name=help style=\"color: red\"\n",
            "urn:iki:ui:config:name:c line 3: a config carries no style or script",
        ),
        (
            "  navigation form=bar\n    group name=help label=\"<script>x</script>\"\n",
            "urn:iki:ui:config:name:c line 3: a config carries no style or script",
        ),
        (
            "  navigation form=bar\n    group name=help requires=\"urn:cap:x\"\n",
            "urn:iki:ui:config:name:c line 3: a config declares no authority: what it shows composes under the viewer's capability",
        ),
    ];
    for (body, sentence) in cases {
        assert_eq!(outline(body), *sentence, "{body}");
    }
}

#[test]
fn the_s_expression_form_is_refused_naming_its_form() {
    let detail = refused(
        "(config :name \"c\" :label \"C\" (navigation :form \"bar\" (group :name \"help\" (entry :name \"faq\" :label \"FAQ\"))))",
        config::SEXPR,
    );
    assert_eq!(
        detail,
        "urn:iki:ui:config:name:c form 4: a config may not relabel an entry or change its address: an entry is `entry name=…`"
    );
    let detail = refused(
        "(config :name \"c\" :label \"C\" (navigation :form \"grid\"))",
        config::SEXPR,
    );
    assert_eq!(
        detail,
        "urn:iki:ui:config:name:c form 2: `grid` is not a navigation form (bar, board, rail, place)"
    );
}

fn host_refusal(source: &str) -> String {
    let shipped = [
        artifact("default", BAR.into(), config::OUTLINE),
        artifact("c", source.into(), config::OUTLINE),
    ];
    Configs::new(&shipped, &[], "home", "home", Policy::default())
        .unwrap()
        .navigation(&host_navigation())
        .unwrap_err()
        .0
}

#[test]
fn an_entry_or_an_unlabelled_group_the_host_does_not_declare_is_refused_naming_its_line() {
    assert_eq!(
        host_refusal("config name=c label=\"C\"\n  navigation form=rail\n    group name=work\n      entry name=dashboard\n      entry name=billing\n"),
        "urn:iki:ui:config:name:c line 5: the host declares no navigation entry `billing`"
    );
    assert_eq!(
        host_refusal("config name=c label=\"C\"\n  navigation form=rail\n    group name=extra\n      entry name=dashboard\n"),
        "urn:iki:ui:config:name:c line 3: the group `extra` is not one of the host's, so it has a `label`"
    );
}

#[test]
fn a_host_s_navigation_that_does_not_hold_together_is_refused_in_words() {
    let e = |groups: &[(&str, &str)], entries: Vec<Entry>| {
        Navigation::new(groups, entries).unwrap_err().0
    };
    assert_eq!(
        e(
            &[("work", "Work")],
            vec![Entry::new("a", "A", "/a", "play")]
        ),
        "navigation entry `a` is in the group `play`, which is not declared"
    );
    assert_eq!(
        e(&[("more", "More")], vec![]),
        "navigation group `more`: a group's name is one segment of a-z, 0-9 and -, and not `more`"
    );
    assert_eq!(
        e(
            &[("work", "Work")],
            vec![Entry::new("a", "A", "javascript:alert(1)", "work")]
        ),
        "navigation entry `a`: its href is a path on this origin or http(s)://"
    );
    assert_eq!(
        e(
            &[("work", "Work")],
            vec![
                Entry::new("a", "A", "/a", "work"),
                Entry::new("a", "B", "/b", "work")
            ]
        ),
        "navigation entry `a` is declared twice"
    );
}

// --- composed under the viewer's capability -------------------------------------------------

#[test]
fn an_entry_the_viewer_may_not_use_is_absent_from_the_data_and_every_form() {
    for form in ["default", "bar", "board", "rail", "place"] {
        let k = kernel(form);
        let listing = read(&k, navigation::NAVIGATION, &viewer()).unwrap();
        assert!(!listing.contains("admin"), "{form}: {listing}");
        let arranged = read(&k, &format!("{}admin", navigation::ARRANGED), &viewer()).unwrap();
        assert!(!arranged.contains("/page/admin"), "{form}: {arranged}");
        let html = read(&k, &format!("{}dashboard", navigation::HTML), &viewer()).unwrap();
        assert!(!html.contains("Admin"), "{form}: {html}");
        assert!(matches!(
            read(&k, &format!("{}admin", navigation::ENTRY), &viewer()),
            Err(Error::NotFound(_))
        ));
        // Under a capability that holds the grant, it is there.
        let admin = Capability::scoped([SECRET]);
        let html = read(&k, &format!("{}dashboard", navigation::HTML), &admin).unwrap();
        assert!(html.contains(">Admin<"), "{form}: {html}");
        assert!(read(&k, &format!("{}admin", navigation::ENTRY), &admin).is_ok());
    }
}

#[test]
fn an_entry_the_config_leaves_out_is_under_more_and_no_page_is_lost() {
    for form in ["bar", "board", "rail", "place"] {
        let k = kernel(form);
        let json: serde_json::Value = serde_json::from_str(
            &read(&k, &format!("{}later", navigation::ARRANGED), &viewer()).unwrap(),
        )
        .unwrap();
        let groups = json["groups"].as_array().unwrap();
        let last = groups.last().unwrap();
        assert_eq!(last["name"], "more", "{form}");
        assert_eq!(last["label"], "More", "{form}");
        assert_eq!(last["entries"][0]["name"], "later", "{form}");
        // Every page the viewer may use is reachable from the markup of every page.
        let html = read(&k, &format!("{}faq", navigation::HTML), &viewer()).unwrap();
        for href in [
            "/page/dashboard",
            "/page/queue",
            "/page/broken",
            "/page/faq",
            "/page/later",
        ] {
            if form == "place" && !["/page/faq"].contains(&href) {
                // `place` shows the current group's entries and the other groups' first entries;
                // each group's page then shows its entries.
                continue;
            }
            assert!(
                html.contains(&format!("href=\"{href}\"")),
                "{form} {href}: {html}"
            );
        }
    }
    // The default config has no navigation part: the host's groups and order, nothing "More".
    let json = read(
        &kernel("default"),
        &format!("{}faq", navigation::ARRANGED),
        &viewer(),
    )
    .unwrap();
    assert!(json.contains("\"form\":\"bar\""), "{json}");
    assert!(!json.contains("\"more\""), "{json}");
}

#[test]
fn place_reaches_every_page_through_its_group_s_first_entry() {
    let k = kernel("place");
    let html = read(&k, &format!("{}faq", navigation::HTML), &viewer()).unwrap();
    // The groups are links to their first entry: work → queue (the config's order), more → later.
    assert!(
        html.contains("<a class=\"ui-nav-place\" href=\"/page/queue\">"),
        "{html}"
    );
    assert!(
        html.contains("<a class=\"ui-nav-place\" href=\"/page/later\">"),
        "{html}"
    );
    assert!(
        html.contains("href=\"/page/faq\" aria-current=\"true\""),
        "{html}"
    );
    // On the queue page, the work group's entries are the second row.
    let html = read(&k, &format!("{}queue", navigation::HTML), &viewer()).unwrap();
    for href in ["/page/queue", "/page/dashboard", "/page/broken"] {
        assert!(
            html.contains(&format!("class=\"ui-nav-link\" href=\"{href}\"")),
            "{href}: {html}"
        );
    }
}

#[test]
fn a_count_that_cannot_be_read_shows_no_number_and_leaves_no_sum() {
    let k = kernel("place");
    let json: serde_json::Value = serde_json::from_str(
        &read(&k, &format!("{}queue", navigation::ARRANGED), &viewer()).unwrap(),
    )
    .unwrap();
    let work = &json["groups"][0];
    let entry = |name: &str| {
        work["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(entry("queue")["count"]["value"], 2);
    assert_eq!(entry("dashboard")["count"]["value"], 3);
    // "many" is not a whole number: no count at all, never 0.
    assert!(entry("broken")["count"].is_null());
    // The work group holds a count that could not be read: no sum, so no part of the total is
    // read as the total.
    assert!(work["sum"].is_null(), "{work}");
    let html = read(&k, &format!("{}queue", navigation::HTML), &viewer()).unwrap();
    assert!(
        html.contains("<span class=\"ui-nav-text\">Work</span></a>"),
        "{html}"
    );
    assert!(!html.contains(">0<"), "{html}");
}

#[test]
fn a_sum_of_counts_with_the_same_words_adds_them() {
    let group = navigation::Group {
        name: "g".into(),
        label: "G".into(),
        entries: vec![
            placed("a", Some((2, "waiting on you"))),
            placed("b", Some((3, "waiting on you"))),
            placed("c", None),
        ],
    };
    assert_eq!(
        group.sum(),
        Some(navigation::Shown {
            value: 5,
            words: "waiting on you".into()
        })
    );
}

#[test]
fn a_sum_of_counts_with_different_words_is_not_shown() {
    let group = navigation::Group {
        name: "g".into(),
        label: "G".into(),
        entries: vec![
            placed("a", Some((2, "waiting on you"))),
            placed("b", Some((4, "new messages"))),
        ],
    };
    assert_eq!(group.sum(), None);
}

#[test]
fn a_sum_over_a_count_that_could_not_be_read_is_not_shown() {
    // Two counts with the same words, one 3 and one unreadable: 3 would be read as the total.
    let mut unread = placed("b", Some((0, "waiting on you")));
    unread.count = None;
    let group = navigation::Group {
        name: "g".into(),
        label: "G".into(),
        entries: vec![placed("a", Some((3, "waiting on you"))), unread],
    };
    assert_eq!(group.sum(), None);
}

#[test]
fn a_sum_that_overflows_is_not_shown() {
    let group = navigation::Group {
        name: "g".into(),
        label: "G".into(),
        entries: vec![
            placed("a", Some((u64::MAX, "waiting on you"))),
            placed("b", Some((1, "waiting on you"))),
        ],
    };
    // No panic in a debug build, and no sum.
    assert_eq!(group.sum(), None);
}

fn summed(counts: &[(&str, Option<u64>)]) -> String {
    let nav = Navigation::new(
        &[("work", "Work")],
        vec![
            Entry::new("a", "A", "/a", "work").count("urn:t:a", "waiting on you"),
            Entry::new("b", "B", "/b", "work").count("urn:t:b", "waiting on you"),
            Entry::new("c", "C", "/c", "work").count("urn:t:c", "new messages"),
            Entry::new("d", "D", "/d", "work").count("urn:t:d", "new messages"),
        ],
    )
    .unwrap();
    let usable: Vec<&Entry> = nav.entries().iter().collect();
    let arrangement = config::parse(
        "rail",
        b"config name=rail label=\"Rail\"\n  navigation form=rail\n",
        config::OUTLINE,
    )
    .unwrap()
    .navigation
    .unwrap();
    let readings = counts.iter().map(|(n, v)| (n.to_string(), *v)).collect();
    let html = navigation::arrange(&nav, &usable, Some(&arrangement), "a", &readings).html();
    let start = html.find("<summary>").unwrap();
    let end = html.find("</summary>").unwrap();
    html[start..end].to_string()
}

#[test]
fn the_rail_s_summary_leaves_out_words_with_an_unreadable_or_overflowing_count() {
    // Both readable: both meanings summed.
    let all = summed(&[
        ("a", Some(3)),
        ("b", Some(1)),
        ("c", Some(2)),
        ("d", Some(0)),
    ]);
    assert!(all.contains("4 waiting on you"), "{all}");
    assert!(all.contains("2 new messages"), "{all}");
    // One "waiting on you" count unreadable: those words are left out, the others stay.
    let one = summed(&[("a", Some(3)), ("b", None), ("c", Some(2)), ("d", Some(0))]);
    assert!(!one.contains("waiting on you"), "{one}");
    assert!(one.contains("2 new messages"), "{one}");
    // An overflow is no sum either.
    let over = summed(&[
        ("a", Some(u64::MAX)),
        ("b", Some(1)),
        ("c", Some(2)),
        ("d", Some(0)),
    ]);
    assert!(!over.contains("waiting on you"), "{over}");
    assert!(over.contains("2 new messages"), "{over}");
}

fn placed(name: &str, count: Option<(u64, &str)>) -> navigation::Placed {
    navigation::Placed {
        name: name.into(),
        label: name.into(),
        href: format!("/{name}"),
        current: false,
        counted: count.is_some(),
        words: count.map(|(_, w)| w.to_string()),
        count: count.map(|(value, words)| navigation::Shown {
            value,
            words: words.into(),
        }),
    }
}

#[test]
fn the_current_page_says_so_in_every_form_in_one_landmark_named_pages() {
    for form in ["default", "bar", "board", "rail", "place"] {
        let k = kernel(form);
        let html = read(&k, &format!("{}faq", navigation::HTML), &viewer()).unwrap();
        assert_eq!(html.matches("<nav ").count(), 1, "{form}");
        assert!(html.contains("aria-label=\"Pages\""), "{form}");
        assert_eq!(
            html.matches("aria-current=\"page\"").count(),
            1,
            "{form}: {html}"
        );
        assert!(
            html.contains("href=\"/page/faq\" aria-current=\"page\""),
            "{form}: {html}"
        );
        assert!(!html.contains("<script"), "{form}");
        assert!(!html.contains("style="), "{form}");
        // Each group is a list named by the group's label.
        assert!(html.contains("aria-labelledby=\"ui-nav-group-"), "{form}");
        // The "Go to" box: in rail and place only.
        let goto = html.contains("role=\"search\"");
        assert_eq!(goto, form == "rail" || form == "place", "{form}");
    }
}

#[test]
fn no_go_to_box_is_drawn_when_the_host_declares_none() {
    let nav = Navigation::new(&[("w", "W")], vec![Entry::new("a", "A", "/a", "w")]).unwrap();
    let c = config::parse(
        "c",
        b"config name=c label=\"C\"\n  navigation form=rail\n    group name=w\n      entry name=a\n",
        config::OUTLINE,
    )
    .unwrap();
    let a = c.navigation.unwrap();
    let usable: Vec<&Entry> = nav.entries().iter().collect();
    let arranged = navigation::arrange(&nav, &usable, Some(&a), "a", &Default::default());
    assert!(!arranged.html().contains("role=\"search\""));
}

// --- the shell ------------------------------------------------------------------------------

#[test]
fn a_family_without_navigation_serves_what_it_served_and_the_host_s_block_stays_in_the_header() {
    let k = kernel("rail");
    let plain = read(&k, "urn:plain:page:faq", &viewer()).unwrap();
    assert!(!plain.contains("ui-nav"), "{plain}");
    assert!(plain.contains("</header>\n<div id=\"status\""), "{plain}");
    let with = read(&k, "urn:test:page:faq", &viewer()).unwrap();
    // The host's own block (who is signed in) is in the header, untouched; the navigation comes
    // after the header, never inside it.
    let header = with.split("</header>").next().unwrap();
    assert!(
        header.contains("<p class=\"who\">Signed in as Ada</p>"),
        "{header}"
    );
    assert!(!header.contains("ui-nav"), "{header}");
    assert!(with.contains("</header><link rel=\"stylesheet\" href=\"/ui/navigation.css\">\n<nav class=\"ui-nav ui-nav-rail\""), "{with}");
}
