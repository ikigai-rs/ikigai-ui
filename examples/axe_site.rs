//! Write the demo pages and the UI artifacts as a static site for axe:
//! `cargo run --example axe_site -- <dir>`. CI's axe job runs this, then
//! `.github/workflows/axe.yml` serves the directory and checks every page in it.

#[path = "../tests/common/mod.rs"]
mod common;

use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: cargo run --example axe_site -- <dir>")?,
    );
    // A workspace (ledger #3950) over screens the demo already has, so axe covers the layout
    // hints' html face (a split, a tab list, panes as sections) in light, dark and more
    // contrast; and a stacked split inside the row, so both splitters' orientations are
    // covered (ledger #3951).
    let atom = serde_json::json!({
        "label": "Contacts workspace",
        "layout": {"split": "row", "children": [
            {"share": 400, "pane": "list"},
            {"share": 600, "split": "column", "children": [
                {"share": 600, "tabs": ["graph", "dashboard"], "active": "graph"},
                {"share": 400, "pane": "table"}
            ]}
        ]},
        "panes": {
            "list": {"label": "Contacts", "content": "lens:contact-list:resource:{graph}", "follows": "graph"},
            "graph": {"label": "Graph", "content": "lens:contact-list:resource:{graph}", "follows": "graph"},
            "dashboard": {"label": "Dashboard", "content": "lens:contact-dashboard:resource:{graph}", "follows": "graph"},
            "table": {"label": "Table", "content": "lens:contact-table:resource:{graph}", "follows": "graph"}
        },
        "selection": {"graph": ikigai_ui::scene::EXAMPLE_GRAPH}
    });
    let atom = serde_json::to_vec(&atom)?;
    let workspace = "urn:iki:ui:workspace:person:urn:person:demo:name:contacts";
    let atoms = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new(workspace),
        ikigai_core::FnEndpoint::new(
            "axe-workspace-atom",
            move |_: &ikigai_core::Invocation<'_>| {
                Ok(ikigai_core::Representation::new(
                    ikigai_core::ReprType::new("application/json"),
                    atom.clone(),
                )
                .cacheable())
            },
        )
        .with_description(
            ikigai_core::Description::new("axe-workspace-atom")
                .title("A workspace atom")
                .summary("The axe site's workspace.")
                .verb(ikigai_core::Verb::Source)
                .output("application/json"),
        ),
    );
    // The kernel debugger (ledger #4775): its six panes over this host's own readouts.
    let (debugger, debug_workspace) =
        ikigai_ui::debug::mount("urn:person:demo", ikigai_ui::scene::EXAMPLE_GRAPH)?;
    // The preferences screen (ledger #5203): one form, a setting and a profile the person chose
    // and the rest at "No preference".
    let stated = ikigai_ui::preference::parse_body(b"motion reduce\nprofile calm\n", None)?;
    let preferences =
        serde_json::to_vec(&ikigai_ui::preference::screen("urn:person:demo", &stated)?)?;
    let preferences = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:screen:name:preferences"),
        ikigai_core::FnEndpoint::new(
            "axe-preferences-screen",
            move |_: &ikigai_core::Invocation<'_>| {
                Ok(ikigai_core::Representation::new(
                    ikigai_core::ReprType::new(ikigai_ui::model::MEDIA_TYPE),
                    preferences.clone(),
                )
                .cacheable())
            },
        )
        .with_description(
            ikigai_core::Description::new("axe-preferences-screen")
                .title("The preferences screen")
                .summary("The axe site's preferences screen.")
                .verb(ikigai_core::Verb::Source)
                .output(ikigai_ui::model::MEDIA_TYPE),
        ),
    );
    // A form kept after a 412 (ledger #5655): the person's values, what is stored now under
    // each field that differs, "Use my version" and "Start again". Three checkboxes share a
    // name, a PIN is never sent back, and "Use my version" is the button that was pressed.
    let settings: ikigai_ui::model::Node = serde_json::from_value(serde_json::json!({
        "kind": "form",
        "properties": {"label": "Settings", "action": "/settings", "method": "post",
                       "resource": "urn:iki:demo:settings", "verb": "sink"},
        "children": [
            {"kind": "field", "properties": {"label": "Name", "name": "name", "value": "Old"}},
            {"kind": "choice", "properties": {"label": "Size", "name": "size", "value": "s"},
             "children": [
                {"kind": "option", "properties": {"label": "Small", "value": "s"}},
                {"kind": "option", "properties": {"label": "Large", "value": "l"}}]},
            {"kind": "field", "properties": {"label": "Red", "name": "tag",
                                             "input": "checkbox", "value": "red"}},
            {"kind": "field", "properties": {"label": "Green", "name": "tag",
                                             "input": "checkbox", "value": "green"}},
            {"kind": "field", "properties": {"label": "Blue", "name": "tag",
                                             "input": "checkbox", "value": "blue"}},
            {"kind": "field", "properties": {"label": "PIN", "name": "pin",
                                             "input": "password"}},
            {"kind": "field", "properties": {"label": "Version", "name": "version",
                                             "input": "hidden", "value": "v1"}},
            {"kind": "button", "properties": {"label": "Publish", "name": "op",
                                              "value": "publish"}},
            {"kind": "button", "properties": {"label": "Draft", "name": "op", "value": "draft"}}
        ]
    }))?;
    let pair = |n: &str, v: &str| (n.to_string(), v.to_string());
    let kept = serde_json::to_vec(&ikigai_ui::conflict::kept(
        &settings,
        &[
            pair("name", "Mine"),
            pair("size", "l"),
            pair("tag", "green"),
            pair("pin", "1234"),
            pair("version", "v1"),
            pair("op", "draft"),
        ],
        &[
            pair("name", "Theirs"),
            pair("size", "s"),
            pair("tag", "red"),
            pair("tag", "green"),
            pair("pin", "9999"),
            pair("version", "v2"),
        ],
        ikigai_ui::conflict::Version::Field("version"),
        "/kept.html",
        None,
    )?)?;
    let kept = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:screen:name:kept"),
        ikigai_core::FnEndpoint::new("axe-kept-screen", move |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(
                ikigai_core::ReprType::new(ikigai_ui::model::MEDIA_TYPE),
                kept.clone(),
            )
            .cacheable())
        })
        .with_description(
            ikigai_core::Description::new("axe-kept-screen")
                .title("A form kept after a 412")
                .summary("The axe site's form answered 412, the person's values kept.")
                .verb(ikigai_core::Verb::Source)
                .output(ikigai_ui::model::MEDIA_TYPE),
        ),
    );
    // A per-row result with one readable graph and one unavailable graph.
    fn fixture(
        id: &'static str,
        media: &'static str,
        text: &'static str,
    ) -> ikigai_core::FnEndpoint {
        use ikigai_core::{Description, FnEndpoint, Invocation, ReprType, Representation, Verb};
        FnEndpoint::new(id, move |_: &Invocation<'_>| {
            Ok(Representation::new(ReprType::new(media), text.as_bytes().to_vec()).cacheable())
        })
        .with_description(
            Description::new(id)
                .title(id)
                .summary(id)
                .verb(Verb::Source)
                .output(media),
        )
    }
    let per_row = ikigai_core::EndpointSpace::new()
        .bind(ikigai_core::Exact::new("urn:iki:ui:lens:name:axe-sources"), fixture("axe-sources", "application/json", r#"{"renderer":"table","bound":2,"legend":"Sources"}"#))
        .bind(ikigai_core::Exact::new("urn:iki:ui:lens:name:axe-sources:query"), fixture("axe-sources-query", ikigai_ui::lens::QUERY, r#"SELECT ?focus ?name ?graph WHERE { VALUES (?name ?graph) { ("Available" <urn:axe:graph:good>) ("Unavailable" <urn:axe:graph:missing>) } } ORDER BY ?name"#))
        .bind(ikigai_core::Exact::new("urn:iki:ui:lens:name:axe-details"), fixture("axe-details", "application/json", r#"{"renderer":"table","bound":2,"legend":"Readings","per-row":{"lens":"axe-sources","graph":"graph","prefix":"urn:axe:graph:"}}"#))
        .bind(ikigai_core::Exact::new("urn:iki:ui:lens:name:axe-details:query"), fixture("axe-details-query", ikigai_ui::lens::QUERY, "SELECT ?focus ?status WHERE { GRAPH ?g { ?s <urn:status> ?status } }"))
        .bind(ikigai_core::Exact::new("urn:axe:graph:good"), fixture("axe-good", "text/turtle", "<urn:axe:good> <urn:status> \"Ready\" ."));
    let spaces: Vec<std::sync::Arc<dyn ikigai_core::Space>> = vec![
        std::sync::Arc::new(atoms),
        std::sync::Arc::new(debugger),
        std::sync::Arc::new(preferences),
        std::sync::Arc::new(kept),
        std::sync::Arc::new(per_row),
    ];
    let kernel = common::host_with(None, spaces.clone());
    // The debugger's pages are written from a kernel of their own over the same spaces (ledger
    // #5240), whose cache holds what the debugger itself reads: the cache pane reads the whole
    // cache, and this kernel's, after every page above, was 1,976 entries hanging from 95,902
    // names, a read that ran past the store's 5 s budget in a debug build.
    let debug_kernel = common::debug_site(spaces)?;
    let mut files: Vec<(String, String, Vec<u8>)> = Vec::new();
    // The assets, at the paths the shell links them by (the door's route-table entry:
    // /ui/x is urn:iki:ui:x).
    for iri in [
        "urn:iki:ui:htmx",
        "urn:iki:ui:shell.js",
        "urn:iki:ui:scene-renderer.js",
        ikigai_ui::TOKENS_CSS,
        ikigai_ui::BASE_CSS,
        ikigai_ui::navigation::CSS,
    ] {
        let rep = common::source(&kernel, iri)?;
        let path = format!("/{}", iri.trim_start_matches("urn:iki:").replace(':', "/"));
        files.push((path, rep.repr_type.media_type, rep.bytes));
    }
    // The demo family's own stylesheet, which every demo page links from its head.
    files.push((
        common::DEMO_CSS_PATH.to_string(),
        "text/css".to_string(),
        common::DEMO_CSS.as_bytes().to_vec(),
    ));
    // Every demo page in every theme.
    for (name, _, _) in common::PAGES {
        for theme in ikigai_ui::THEMES {
            let page = ikigai_ui::testkit::render::source(
                &kernel,
                &format!("urn:demo:page:{name}"),
                &[("theme", theme)],
            )?;
            files.push((
                format!("/{name}-{theme}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
    }
    // The gallery through the html target's templates (ledger #3355), in the demo shell, so axe
    // covers every kind, a table with header cells and a form; and the custom elements (ledger
    // #3358), expanded by the html target, the same way.
    let about = ikigai_ui::testkit::render::source(&kernel, "urn:demo:page:about", &[])?;
    let (head, rest) = about
        .split_once("<main id=\"main\" tabindex=\"-1\">")
        .expect("the shell's main");
    let (_, tail) = rest.split_once("</main>").expect("the shell's main");
    for (screen, title) in [
        ("gallery", "Gallery"),
        ("elements", "Elements"),
        ("preferences", "Preferences"),
        ("kept", "Settings changed elsewhere"),
    ] {
        let body = ikigai_ui::testkit::render::source(
            &kernel,
            &format!("urn:iki:ui:html:screen:{screen}"),
            &[],
        )?;
        let page = format!(
            "{head}<main id=\"main\" tabindex=\"-1\">\n<h1>{title}</h1>\n{body}\n</main>{tail}"
        );
        files.push((
            format!("/{screen}.html"),
            common::HTML.to_string(),
            page.into_bytes(),
        ));
    }
    let per_row_body = ikigai_ui::testkit::render::source(
        &kernel,
        "urn:iki:ui:html:screen:lens:axe-details:resource:urn:axe:resource",
        &[],
    )?;
    assert!(
        per_row_body.contains("1 of 2 rows could not be read.")
            && per_row_body.contains("Not available")
    );
    let page = format!("{head}<main id=\"main\" tabindex=\"-1\"><h1>Per-row readings</h1>{per_row_body}</main>{tail}");
    files.push((
        "/per-row.html".into(),
        common::HTML.into(),
        page.into_bytes(),
    ));
    // Each of the demo host's four ui-configs' entry screens (ledger #5204), so axe checks the
    // arrangements a person may switch to, `simplified` (its step counter, its own element) and
    // `focus` among them. The configs are the demo's own files, their contact form pointed at
    // this host's contact service; they are read from a kernel of their own, each config asked for as a
    // request's explicit value in an unnamed space ([`ikigai_ui::config::Configs::request_scope`]).
    {
        let names = ["default", "compact", "simplified", "focus"];
        let sources = [
            include_str!("../demo/config/default.outline"),
            include_str!("../demo/config/compact.outline"),
            include_str!("../demo/config/simplified.outline"),
            include_str!("../demo/config/focus.outline"),
        ];
        let shipped: Vec<ikigai_ui::Artifact> = names
            .iter()
            .zip(sources)
            .map(|(name, text)| ikigai_ui::Artifact {
                iri: Box::leak(
                    format!("{}{name}:source", ikigai_ui::config::PREFIX).into_boxed_str(),
                ),
                id: "axe-config",
                file: Box::leak(format!("config/{name}.outline").into_boxed_str()),
                media_type: ikigai_ui::config::OUTLINE,
                bytes: Box::leak(
                    text.replace("urn:iki:uidemo:contact", common::CONTACT_URN)
                        .into_bytes()
                        .into_boxed_slice(),
                ),
            })
            .collect();
        let configs = ikigai_ui::config::Configs::new(
            &shipped,
            &["contact"],
            "home",
            "gallery",
            ikigai_ui::config::Policy::new("default", ikigai_ui::config::Switch::Shipped)?,
        )?;
        let config_kernel = common::host_with(
            None,
            vec![
                std::sync::Arc::new(configs.space("urn:iki:ui:dir:")?),
                std::sync::Arc::new(common::form_models()),
            ],
        );
        for name in names {
            // The choice as a request's explicit value, in an unnamed space.
            let scope = configs.request_scope(name)?;
            let at = ikigai_core::Iri::parse("urn:iki:ui:html:screen:home")?;
            let body = futures::executor::block_on(config_kernel.issue_in(
                ikigai_core::Request::new(ikigai_core::Verb::Source, at),
                &ikigai_core::Capability::scoped([common::CONTACT_WRITE]),
                scope,
            ))?;
            let body = String::from_utf8(body.bytes)?;
            let label = configs.compiled(name).map(|c| c.label).unwrap_or_default();
            let page = format!(
                "{head}<main id=\"main\" tabindex=\"-1\">\n<h1>Home: {label}</h1>\n{body}\n</main>{tail}"
            );
            files.push((
                format!("/config-{name}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
        // A preview (ledger #5534): `focus` as someone holding only the contact write, its
        // form shown unsendable and its line the page's one level-1 heading, so axe checks it.
        {
            let writer =
                ikigai_ui::config::GrantSet::new("writer", "Writer", &[common::CONTACT_WRITE])?;
            let previewing = configs.grants(vec![writer])?;
            let preview_kernel = common::host_with(
                None,
                vec![
                    std::sync::Arc::new(previewing.space("urn:iki:ui:dir:")?),
                    std::sync::Arc::new(common::form_models()),
                ],
            );
            let screen = ikigai_ui::config::preview_name("focus", "writer").replace(':', "%3a");
            let at = ikigai_core::Iri::parse(format!("urn:iki:ui:html:screen:{screen}"))?;
            let body = futures::executor::block_on(preview_kernel.issue(
                ikigai_core::Request::new(ikigai_core::Verb::Source, at),
                &ikigai_core::Capability::scoped([common::CONTACT_WRITE]),
            ))?;
            let body = String::from_utf8(body.bytes)?;
            let page = format!("{head}<main id=\"main\" tabindex=\"-1\">\n{body}\n</main>{tail}");
            files.push((
                "/config-focus-preview.html".to_string(),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
        // The inventory (ledger #5533): what a config here may use, as a page, so axe checks
        // its sections and every entry's disclosure under every media setting.
        let with_inventory = configs.inventory(
            ikigai_ui::inventory::Inventory::new()
                .element("urn:iki:ui:element:name:card", "Card")?
                .element("urn:iki:ui:element:name:meter", "Meter")?
                .lens(
                    "contact-list",
                    ikigai_ui::scene::EXAMPLE_GRAPH,
                    "Contact list",
                )?,
        );
        let inventory_kernel = common::host_with(
            None,
            vec![std::sync::Arc::new(
                with_inventory.space("urn:iki:ui:dir:")?,
            )],
        );
        let body = ikigai_ui::testkit::render::source(
            &inventory_kernel,
            ikigai_ui::inventory::INVENTORY,
            &[],
        )?;
        let page = format!(
            "{head}<main id=\"main\" tabindex=\"-1\">\n<h1>What a layout may use</h1>\n{body}\n</main>{tail}"
        );
        files.push((
            "/inventory.html".to_string(),
            common::HTML.to_string(),
            page.into_bytes(),
        ));
    }
    // The page navigation in each of its four forms (ledger #5313), the demo's three shipped
    // arrangements and the default `bar`, over the demo host's declared pages, two with a count,
    // the contact page current: so axe checks every form under every media setting.
    {
        use ikigai_ui::navigation::{arrange, Entry, Navigation};
        let nav = Navigation::new(
            &[("explore", "Explore"), ("talk", "Talk to us")],
            vec![
                Entry::new("gallery", "Gallery", "/page/gallery", "explore").page("gallery"),
                Entry::new("elements", "Elements", "/page/elements", "explore").page("elements"),
                Entry::new("lenses", "Lenses", "/page/lenses", "explore")
                    .page("lenses")
                    .count("urn:iki:uidemo:count:name:lens", "lenses to try"),
                Entry::new("workspace", "Workspace", "/workspace/demo", "explore")
                    .page("workspace"),
                Entry::new("contact", "Contact", "/page/contact", "talk")
                    .page("contact")
                    .count("urn:iki:uidemo:count:name:message", "messages received"),
                Entry::new("support", "Support", "/page/support", "talk").page("support"),
            ],
        )?
        .goto("Go to", "/goto", "q")?;
        let counts: std::collections::BTreeMap<String, Option<u64>> = [
            ("lenses".to_string(), Some(6)),
            ("contact".to_string(), Some(2)),
        ]
        .into();
        let usable: Vec<&Entry> = nav.entries().iter().collect();
        for (form, source) in [
            ("bar", None),
            ("board", Some(include_str!("../demo/config/board.outline"))),
            ("rail", Some(include_str!("../demo/config/rail.outline"))),
            ("place", Some(include_str!("../demo/config/place.outline"))),
        ] {
            let arrangement = match source {
                Some(text) => {
                    ikigai_ui::config::parse(form, text.as_bytes(), ikigai_ui::config::OUTLINE)?
                        .navigation
                }
                None => None,
            };
            let markup = arrange(&nav, &usable, arrangement.as_ref(), "contact", &counts).html();
            let head = head.replacen("</header>", &format!("</header>{markup}"), 1);
            let page = format!(
                "{head}<main id=\"main\" tabindex=\"-1\">\n<h1>Navigation: {form}</h1>\n<p>The page navigation in the {form} form.</p>\n</main>{tail}"
            );
            files.push((
                format!("/navigation-{form}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
    }
    // The workspace through the html face: its own heading is the page's h1.
    {
        let screen = ikigai_ui::workspace::face_name(workspace, &Default::default());
        let body = ikigai_ui::testkit::render::source(
            &kernel,
            &format!("urn:iki:ui:html:screen:{screen}"),
            &[],
        )?;
        // base.css carries the layout's own rules (the split, the tabs, the splitter, ledger
        // #3951), which the demo's stylesheet does not.
        let head = head.replace(
            "</head>",
            "<link rel=\"stylesheet\" href=\"/ui/base.css\"></head>",
        );
        let page = format!("{head}<main id=\"main\" tabindex=\"-1\">\n{body}\n</main>{tail}");
        files.push((
            "/workspace.html".to_string(),
            common::HTML.to_string(),
            page.into_bytes(),
        ));
    }
    // The debugger's workspace, as root (every pane answers) and as a viewer without
    // `urn:cap:kernel:inspect` (five panes say they are withheld and name the scope).
    for (file, cap) in [
        ("/debug.html", ikigai_core::Capability::root()),
        (
            "/debug-withheld.html",
            ikigai_core::Capability::scoped(["urn:cap:uidemo:nothing"]),
        ),
    ] {
        let screen = ikigai_ui::workspace::face_name(&debug_workspace, &Default::default());
        let at = ikigai_core::Iri::parse(format!("urn:iki:ui:html:screen:{screen}"))?;
        let body = futures::executor::block_on(debug_kernel.issue(
            ikigai_core::Request::new(ikigai_core::Verb::Source, at),
            &cap,
        ))?;
        let body = String::from_utf8(body.bytes)?;
        let head = head.replace(
            "</head>",
            "<link rel=\"stylesheet\" href=\"/ui/base.css\"></head>",
        );
        let page = format!("{head}<main id=\"main\" tabindex=\"-1\">\n{body}\n</main>{tail}");
        files.push((
            file.to_string(),
            common::HTML.to_string(),
            page.into_bytes(),
        ));
    }
    // A lensed view as a page in the shell (ledger #3538), the graph lens over the example
    // graph, in light and dark, so axe covers the lens chooser, the facets' form and a scene;
    // and the dashboard a `construct` lens builds as the model itself (ledger #3520).
    for lens in ["contact-graph", "contact-dashboard"] {
        for theme in ["light", "dark"] {
            let page = ikigai_ui::testkit::render::source(
                &kernel,
                &format!(
                    "urn:demo:page:lens:{lens}:resource:{}",
                    ikigai_ui::scene::EXAMPLE_GRAPH
                ),
                &[("theme", theme)],
            )?;
            files.push((
                format!("/lens-{lens}-{theme}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
    }
    // The same graph with a smaller drawing limit. Keep both real responses for
    // the live redraw and script-off keyboard checks in shell-smoke.mjs.
    let adaptive = ikigai_core::EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:lens:name:contact-graph"),
        ikigai_core::FnEndpoint::new("axe-large-graph", |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(
                ikigai_core::ReprType::new("application/json"),
                serde_json::json!({
                    "renderer": "graph", "legend": "The contact service as a graph",
                    "bound": 20, "graphs": [ikigai_ui::scene::EXAMPLE_GRAPH],
                    "large": {"nodes": 2, "renderer": "table"}
                })
                .to_string()
                .into_bytes(),
            ))
        })
        .with_description(
            ikigai_core::Description::new("axe-large-graph")
                .title("A graph with a drawing limit")
                .summary("The contact graph as a table past two nodes.")
                .verb(ikigai_core::Verb::Source)
                .output("application/json"),
        ),
    );
    let page = ikigai_ui::testkit::render::source(
        &common::host_with(None, vec![std::sync::Arc::new(adaptive)]),
        &format!(
            "urn:demo:page:lens:contact-graph:resource:{}",
            ikigai_ui::scene::EXAMPLE_GRAPH
        ),
        &[("theme", "light")],
    )?;
    files.push((
        "/lens-large.html".into(),
        common::HTML.into(),
        page.into_bytes(),
    ));
    // Linked selection (ledger #3942): the list and the table over the example graph with a
    // `selected=` set, in every theme, so axe covers the selected rows' and items' marks (words,
    // a dotted outline and weight, never color) and the view's count of what it holds; the
    // shell's browser checks open them with the selection in the address.
    for lens in ["contact-list", "contact-table"] {
        for theme in ikigai_ui::THEMES {
            let page = ikigai_ui::testkit::render::source(
                &kernel,
                &format!(
                    "urn:demo:page:lens:{lens}:resource:{}",
                    ikigai_ui::scene::EXAMPLE_GRAPH
                ),
                &[
                    ("theme", theme),
                    (
                        "selected",
                        "urn:iki:ui:example:graph:contact:email urn:iki:ui:example:graph:contact:bug",
                    ),
                ],
            )?;
            files.push((
                format!("/lens-selected-{lens}-{theme}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
    }
    // The stage-two templates, the map (ledger #3887) and the session trail are ordinary screens: test all six, including the
    // board's second column page and its selected status facet, under the same CSP.
    for renderer in ["thread", "board", "tree", "timeline", "map", "session"] {
        let target = format!(
            "urn:demo:page:lens:demo-{renderer}:resource:{}",
            ikigai_ui::lens::DEMO_GRAPH
        );
        for theme in ["light", "dark"] {
            let page = ikigai_ui::testkit::render::source(&kernel, &target, &[("theme", theme)])?;
            files.push((
                format!("/lens-{renderer}-{theme}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
        if renderer == "board" {
            let page = ikigai_ui::testkit::render::source(
                &kernel,
                &target,
                &[
                    ("lens", "demo-board"),
                    ("page", "2"),
                    ("onlyStatus", "Todo"),
                ],
            )?;
            files.push((
                "/lens-board-page-2.html".into(),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
    }
    // Stage 5: full generated gesture forms and pre-filled operations, from the same
    // real-store fixtures as tests/lens_actions.rs. All are ordinary HTML controls.
    let vocabulary = common::lens_actions::vocabulary(None);
    let (operations, _) = common::lens_actions::operations_host();
    for (name, host, screen) in [
        (
            "lens-gestures",
            &vocabulary,
            ikigai_ui::lens::screen_name(
                "vocabulary",
                common::lens_actions::GRAPH,
                &std::collections::BTreeMap::from([
                    ("selected".into(), "urn:test:Parent".into()),
                    ("target".into(), "urn:other:Term".into()),
                ]),
            ),
        ),
        (
            "lens-operations",
            &operations,
            ikigai_ui::lens::screen_name(
                "operations",
                "urn:viewer:personal",
                &std::collections::BTreeMap::from([(
                    "dropped".into(),
                    common::lens_actions::dropped("2"),
                )]),
            ),
        ),
    ] {
        let body = ikigai_ui::testkit::render::source(
            host,
            &format!("urn:iki:ui:html:screen:{screen}"),
            &[],
        )?;
        let head = head.replace(
            "</head>",
            "<link rel=\"stylesheet\" href=\"/ui/base.css\"></head>",
        );
        files.push((
            format!("/{name}.html"),
            common::HTML.into(),
            format!("{head}<main id=\"main\" tabindex=\"-1\"><h1>{name}</h1>{body}</main>{tail}")
                .into_bytes(),
        ));
    }
    // The SHACL-violation and asserted-vs-derived lenses (ledger #3521), so axe covers the danger
    // role's color and the role rules on list items and table rows; the violations' scene datum
    // at the door URL its figure names.
    for (lens, resource) in [
        ("shacl-violations", ikigai_ui::scene::EXAMPLE_GRAPH),
        ("asserted-vs-derived", ikigai_ui::lens::EXAMPLE_LOG),
    ] {
        for theme in ["light", "dark"] {
            let page = ikigai_ui::testkit::render::source(
                &kernel,
                &format!("urn:demo:page:lens:{lens}:resource:{resource}"),
                &[("theme", theme)],
            )?;
            files.push((
                format!("/lens-{lens}-{theme}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
    }
    for (lens, resource) in [
        ("answer", "answer"),
        ("answer", "abstain"),
        ("passage", "passage-a"),
        ("entity-card", "entity"),
        ("disagreement-list", "disagreements"),
    ] {
        for theme in ["light", "dark"] {
            let page = ikigai_ui::testkit::render::source(
                &kernel,
                &format!(
                    "urn:demo:page:lens:{lens}:resource:urn:iki:ui:example:knowledge:{resource}"
                ),
                &[("theme", theme)],
            )?;
            files.push((
                format!("/knowledge-{resource}-{theme}.html"),
                common::HTML.to_string(),
                page.into_bytes(),
            ));
        }
    }
    let violations_datum = format!(
        "{}urn:iki:ui:lens:name:shacl-violations:focus:{}",
        ikigai_ui::scene::SCENE_PREFIX,
        ikigai_ui::scene::EXAMPLE_GRAPH
    );
    let rep = common::source(&kernel, &violations_datum)?;
    files.push((
        format!("/resolution/iri/{violations_datum}"),
        rep.repr_type.media_type,
        rep.bytes,
    ));
    // The lens's scene datum, at the door URL its figure names, as the gallery's below.
    let lens_datum = format!(
        "{}urn:iki:ui:lens:name:contact-graph:focus:{}",
        ikigai_ui::scene::SCENE_PREFIX,
        ikigai_ui::scene::EXAMPLE_GRAPH
    );
    let rep = common::source(&kernel, &lens_datum)?;
    files.push((
        format!("/resolution/iri/{lens_datum}"),
        rep.repr_type.media_type,
        rep.bytes,
    ));
    // The gallery scene's datum, at the door URL its figure names (decoded, as the server reads
    // it), so the renderer's one fetch is answered as a door would answer it.
    let datum = format!(
        "{}{}",
        ikigai_ui::scene::SCENE_PREFIX,
        ikigai_ui::scene::EXAMPLE_GRAPH
    );
    let rep = common::source(&kernel, &datum)?;
    files.push((
        format!("/resolution/iri/{datum}"),
        rep.repr_type.media_type,
        rep.bytes,
    ));
    // The image example's source, the demo's photo, so the page loads with no 404.
    files.push((
        "/img/lighthouse.jpg".to_string(),
        "image/jpeg".to_string(),
        include_bytes!("../demo/assets/lighthouse.jpg").to_vec(),
    ));
    let borrowed: Vec<(&str, &str, &[u8])> = files
        .iter()
        .map(|(p, t, b)| (p.as_str(), t.as_str(), b.as_slice()))
        .collect();
    ikigai_ui::testkit::site::write(&dir, &borrowed)?;
    println!("wrote {} files to {}", files.len(), dir.display());
    Ok(())
}
