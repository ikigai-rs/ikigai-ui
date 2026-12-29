//! The demo end to end, through its ikigai-web door (ledger #3356): the gallery answers, the
//! contact form is the one generated from the contract, a valid submission is stored, and an
//! invalid one is refused on its field.

use std::sync::Arc;

use ikigai_core::{Capability, Iri, Request, Verb};
use ikigai_ui_demo::{Store, SUBMISSION, SUBMISSION_ID, SUBMISSION_READ};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn call(addr: std::net::SocketAddr, method: &str, target: &str, body: &str) -> String {
    let request = format!(
        "{method} {target} HTTP/1.1\r\nHost: {addr}\r\nHX-Request: true\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

fn attribute<'a>(html: &'a str, name: &str) -> &'a str {
    let at = html
        .find(&format!(" {name}=\""))
        .unwrap_or_else(|| panic!("no {name} in {html}"));
    let rest = &html[at + name.len() + 3..];
    &rest[..rest.find('"').unwrap()]
}

#[tokio::test(flavor = "current_thread")]
async fn the_door_serves_the_gallery_and_a_working_contact_form() {
    let store: Store = Arc::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, store.clone()));

    // The gallery answers, at `/` and by name, in the shell.
    for target in ["/", "/page/gallery"] {
        let answer = call(addr, "GET", target, "").await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{target}: {answer}");
        assert!(answer.contains("<title>Gallery</title>"), "{answer}");
        assert!(answer.contains("<h1>Gallery</h1>"), "{answer}");
    }
    // The shell's assets, where it links them.
    for target in ["/ui/tokens.css", "/ui/shell.js", "/ui/htmx"] {
        let answer = call(addr, "GET", target, "").await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{target}: {answer}");
    }
    // The support page.
    let answer = call(addr, "GET", "/page/support", "").await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("<table"), "{answer}");

    // The contact form: generated from the contract, its fields the Sink's, never the carrier.
    let page = call(addr, "GET", "/page/contact", "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(
        page.contains("generated from the service&#39;s model")
            || page.contains("generated from the service's model"),
        "{page}"
    );
    for field in ["name", "email", "topic", "message"] {
        assert!(
            page.contains(&format!("name=\"{field}\"")),
            "{field}: {page}"
        );
    }
    assert!(!page.contains("name=\"content\""), "{page}");
    let action = attribute(&page, "hx-post").to_string();
    assert_eq!(action, attribute(&page, "action"));

    // A valid submission, as a browser sends it (the body), is stored.
    let answer = call(
        addr,
        "POST",
        &action,
        "name=Ada+Lovelace&email=ada%40example.org&topic=question&message=Hello%21",
    )
    .await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains(&format!("{SUBMISSION_ID}1")), "{answer}");
    {
        let held = store.lock().unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].name, "Ada Lovelace");
        assert_eq!(held[0].message, "Hello!");
    }

    // An invalid one is refused on its field, and nothing is stored.
    for (body, field) in [
        (
            "name=&email=ada%40example.org&topic=question&message=Hi",
            "name",
        ),
        (
            "name=Ada&email=not-an-address&topic=question&message=Hi",
            "email",
        ),
        (
            "name=Ada&email=ada%40example.org&topic=gossip&message=Hi",
            "topic",
        ),
        (
            "name=Ada&email=ada%40example.org&topic=question&message=",
            "message",
        ),
    ] {
        let answer = call(addr, "POST", &action, body).await;
        assert!(answer.starts_with("HTTP/1.1 400"), "{field}: {answer}");
        assert!(answer.contains(&format!("`{field}`")), "{field}: {answer}");
    }
    assert_eq!(store.lock().unwrap().len(), 1);

    // The contact screen references the inbox; the door grants no read, so after a stored
    // submission a visitor still sees the withheld rung and nothing of the sender (ledger #3361).
    let page = call(addr, "GET", "/page/contact", "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("Recent messages are withheld"), "{page}");
    assert!(
        !page.contains("Ada Lovelace") && !page.contains("ada@example.org"),
        "{page}"
    );

    // The submissions are not the door's to show.
    let answer = call(addr, "GET", &format!("/resolution/iri/{SUBMISSION}"), "").await;
    assert!(!answer.starts_with("HTTP/1.1 200"), "{answer}");

    // Through the kernel, with the read capability: the list and the one stored. Since ledger
    // #5205 the inbox and a message's `email` field each need their own grant beside it.
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root(store.clone()));
    let cap = Capability::scoped(vec![
        SUBMISSION_READ.to_string(),
        ikigai_ui_demo::INBOX_READ.to_string(),
        ikigai_ui_demo::EMAIL_READ.to_string(),
    ]);
    let one = kernel
        .issue(
            Request::new(
                Verb::Source,
                Iri::parse(format!("{SUBMISSION_ID}1")).unwrap(),
            ),
            &cap,
        )
        .await
        .unwrap();
    let one: serde_json::Value = serde_json::from_slice(&one.bytes).unwrap();
    assert_eq!(one["email"], "ada@example.org");
    let all = kernel
        .issue(
            Request::new(Verb::Source, Iri::parse(SUBMISSION).unwrap()),
            &cap,
        )
        .await
        .unwrap();
    let all: serde_json::Value = serde_json::from_slice(&all.bytes).unwrap();
    assert_eq!(all.as_array().unwrap().len(), 1);

    // Under the read grant the same screen shows the inbox in place of its reference.
    let face = kernel
        .issue(
            Request::new(
                Verb::Source,
                Iri::parse("urn:iki:ui:face:target:html:screen:contact").unwrap(),
            ),
            &cap,
        )
        .await
        .unwrap();
    let face = String::from_utf8(face.bytes).unwrap();
    assert!(face.contains("Latest message from Ada Lovelace"), "{face}");
    assert!(!face.contains("withheld"), "{face}");
}

#[tokio::test(flavor = "current_thread")]
async fn the_demo_nav_links_to_the_workspace_and_lenses() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));

    let workspace = ikigai_ui_demo::WORKSPACE_PATH;
    let graph = ikigai_ui::scene::EXAMPLE_GRAPH;
    let instance = Iri::parse(format!("{}{graph}", ikigai_ui::lens::INSTANCE)).unwrap();
    let host = ikigai_ui_demo::kernel(ikigai_ui_demo::root(Store::default()));
    let registered = host
        .issue(Request::new(Verb::Source, instance), &Capability::root())
        .await
        .unwrap();
    let names: Vec<String> = serde_json::from_slice(&registered.bytes).unwrap();

    let lenses = call(addr, "GET", "/page/lenses", "").await;
    assert!(lenses.starts_with("HTTP/1.1 200"), "{lenses}");
    assert!(lenses.contains("<h1>Lenses</h1>"), "{lenses}");
    let (_, list) = lenses.split_once("<ul class=\"demo-lenses\">").unwrap();
    let (list, _) = list.split_once("</ul>").unwrap();
    let mut lens_paths = Vec::new();
    for name in ikigai_ui::lens::precedence(&[names]) {
        let expected = ikigai_ui::lens::html_href(&name, graph, &Default::default());
        let link = list
            .split("<li>")
            .find(|li| li.contains(&format!(">{name}</a>")))
            .unwrap_or_else(|| panic!("missing {name} in {list}"));
        let href = attribute(link, "href");
        assert_eq!(href, expected);
        lens_paths.push(href.to_string());
    }

    for target in std::iter::once("/".to_string())
        .chain(ikigai_ui_demo::PAGES.map(|(name, _)| format!("/page/{name}")))
        .chain(std::iter::once(workspace.to_string()))
        .chain(lens_paths)
    {
        let page = call(addr, "GET", &target, "").await;
        assert!(page.starts_with("HTTP/1.1 200"), "{target}: {page}");
        let (_, nav) = page.split_once("<nav aria-label=\"Site\">").unwrap();
        let (nav, _) = nav.split_once("</nav>").unwrap();
        assert!(nav.starts_with("<ul "), "{target}: {nav}");
        for href in [workspace, "/page/lenses"] {
            let link = format!("<li><a href=\"{href}\">");
            assert!(nav.contains(&link), "{target}: missing {href} in {nav}");
            if target == "/" {
                let (_, section) = page
                    .split_once("<section aria-labelledby=\"explore-demo\">")
                    .unwrap();
                let (section, _) = section.split_once("</section>").unwrap();
                assert!(
                    section.contains(&link),
                    "Gallery: missing {href} in {section}"
                );
            }
        }
    }
}

/// A lensed view opens through the door as a full page in the shell (ledger #3538): at the
/// path its resource's view's "Lenses" form names, with the theme, the status region and the
/// scene renderer, so the graph lens's canvas draws; its own form's lens= and facets pick
/// another; and the fragment route still answers for an htmx swap.
#[tokio::test(flavor = "current_thread")]
async fn the_door_serves_a_lensed_view_as_a_page() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    let graph = ikigai_ui::scene::EXAMPLE_GRAPH;

    // Where the resource's view's "Lenses" form opens it (tests/lens.rs checks the form).
    let href = ikigai_ui::lens::html_href("contact-graph", graph, &Default::default());
    assert_eq!(
        href,
        "/lens/name/contact-graph/resource/urn%3Aiki%3Aui%3Aexample%3Agraph%3Acontact"
    );

    let page = call(addr, "GET", &format!("{href}?theme=dark"), "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    for shell in [
        "data-theme=\"dark\"",
        "<title>",
        "href=\"/ui/tokens.css\"",
        "src=\"/ui/shell.js\"",
        "src=\"/ui/scene-renderer.js\"",
        "<div id=\"status\" role=\"status\"",
        "<main id=\"main\"",
        "<a href=\"/page/gallery\" data-home-link>Gallery</a>",
        "<canvas",
    ] {
        assert!(page.contains(shell), "{shell} not in {page}");
    }
    // Unencoded, as a person types it, the same page.
    let typed = call(
        addr,
        "GET",
        &format!("/lens/name/contact-graph/resource/{graph}"),
        "",
    )
    .await;
    assert!(typed.starts_with("HTTP/1.1 200"), "{typed}");
    assert!(typed.contains("src=\"/ui/scene-renderer.js\""), "{typed}");
    // The view's form submits to the page it is on.
    let list = call(addr, "GET", &format!("{href}?lens=contact-list"), "").await;
    assert!(list.starts_with("HTTP/1.1 200"), "{list}");
    assert!(list.contains("type=\"checkbox\""), "{list}");
    // The fragment, for htmx: no shell.
    let fragment = call(
        addr,
        "GET",
        &ikigai_ui::lens::fragment_href("contact-graph", graph, &Default::default()),
        "",
    )
    .await;
    assert!(fragment.starts_with("HTTP/1.1 200"), "{fragment}");
    assert!(!fragment.contains("<main"), "{fragment}");
}

/// The demo's workspace opens through the door as a page in the shell (ledger #3967), at the
/// path its own "Panes" list links to: the tab list, the splitters, the panes filled from the
/// example lenses, the Layout form; and `select.graph=` moves the following panes.
#[tokio::test(flavor = "current_thread")]
async fn the_door_serves_the_workspace_as_a_page() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));

    let page = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    for part in [
        "<title>Contacts workspace</title>",
        "href=\"/ui/base.css\"",
        "src=\"/ui/shell.js\"",
        "<div id=\"status\" role=\"status\"",
        "<h1>Contacts workspace</h1>",
        "<nav aria-label=\"Panes\">",
        &format!("href=\"{}#pane-table\"", ikigai_ui_demo::WORKSPACE_PATH),
        "<div role=\"tablist\"",
        "role=\"separator\"",
        "id=\"pane-table\"",
        "aria-label=\"Tabs: Dashboard, Table\"",
        "name=\"if-version\"",
    ] {
        assert!(page.contains(part), "{part} not in {page}");
    }
    assert!(
        !page.contains("is not shown under your capability"),
        "{page}"
    );
    // Percent-encoded, as one segment: the same page.
    let encoded = ikigai_ui_demo::WORKSPACE_PATH.replacen(
        ikigai_ui_demo::WORKSPACE,
        &ikigai_ui_demo::WORKSPACE.replace(':', "%3A"),
        1,
    );
    let same = call(addr, "GET", &encoded, "").await;
    assert!(same.starts_with("HTTP/1.1 200"), "{same}");
    assert!(same.contains("<h1>Contacts workspace</h1>"), "{same}");
    // Not a workspace: refused, not a page.
    let refused = call(addr, "GET", "/workspace/urn:iki:uidemo:contact", "").await;
    assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
}

/// The section of `page` whose id is `pane-{key}`, to its end.
fn pane_section<'a>(page: &'a str, key: &str) -> &'a str {
    let at = page
        .find(&format!(
            "<section class=\"ui-group ui-pane\" id=\"pane-{key}\""
        ))
        .unwrap_or_else(|| panic!("no pane {key} in {page}"));
    let rest = &page[at..];
    let end = rest
        .match_indices("<section class=\"ui-group ui-pane\"")
        .nth(1)
        .map(|(i, _)| i)
        .unwrap_or(rest.len());
    &rest[..end]
}

/// Selection in the address (ledger #3955, design section 3), with no script: the pane that
/// emits `part` renders its results' links as links to the same workspace with
/// `select.part=` changed (the rest of the address kept), each with the resource's home beside
/// it as "Open"; each pane says the roles it follows; and following one is a GET of the whole
/// workspace, where the panes that follow `part` show the new part: the part pane, and the
/// emitting pane too, which follows `part` and marks the selected one (decided 2026-11-29: the
/// shell's boosted swap matches this).
#[tokio::test(flavor = "current_thread")]
async fn a_selection_link_is_a_get_of_the_workspace_with_the_role_changed() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    let path = format!("/workspace/{}", ikigai_ui_demo::SELECTION_WORKSPACE);
    let email = "urn:iki:ui:example:graph:contact:email";
    let name = "urn:iki:ui:example:graph:contact:name";

    let page = call(addr, "GET", &path, "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("<h1>Selection workspace</h1>"), "{page}");
    assert!(
        !page.contains("is not shown under your capability"),
        "{page}"
    );
    let parts = pane_section(&page, "parts");
    assert!(parts.contains("data-ui-follows=\"graph part\""), "{parts}");
    let select = format!(
        "<a href=\"{path}?select.part=urn%3Aiki%3Aui%3Aexample%3Agraph%3Acontact%3Aemail#pane-parts\" data-ui-select=\"part\">email</a>"
    );
    assert!(parts.contains(&select), "{select} not in {parts}");
    assert!(
        parts.contains("class=\"ui-select-open\" href=\"/ui/view/resource/"),
        "{parts}"
    );
    assert!(
        parts.contains("aria-label=\"Open email\">Open</a>"),
        "{parts}"
    );
    // The saved part, shown by the pane that follows it; the field table follows only graph.
    let part = pane_section(&page, "part");
    assert!(part.contains("data-ui-follows=\"part\""), "{part}");
    assert!(part.contains(&format!("follows part: {name}")), "{part}");
    let fields = pane_section(&page, "fields");
    assert!(fields.contains("data-ui-follows=\"graph\""), "{fields}");
    assert!(!fields.contains("data-ui-select"), "{fields}");

    // The link, followed with no script: the whole workspace, the part pane on email.
    let target = attribute(&select, "href").replace("#pane-parts", "");
    let moved = call(addr, "GET", &target, "").await;
    assert!(moved.starts_with("HTTP/1.1 200"), "{moved}");
    let part = pane_section(&moved, "part");
    assert!(part.contains(&format!("follows part: {email}")), "{part}");
    assert!(part.contains(">email<"), "{part}");
    // The emitting pane follows part too: it marks the selected part, and no longer the old one.
    let parts = pane_section(&moved, "parts");
    assert!(parts.contains(">email (selected)</a>"), "{parts}");
    assert!(!parts.contains(">name (selected)</a>"), "{parts}");
    // Another selection link of the same pane now keeps select.part= out of the way of its own:
    // it sets only its own part.
    assert!(
        parts.contains(&format!(
            "href=\"{path}?select.part=urn%3Aiki%3Aui%3Aexample%3Agraph%3Acontact%3Aname#pane-parts\""
        )),
        "{parts}"
    );
    // The field table, which does not follow part, shows the same graph; only its Maximize
    // form, which keeps the address, carries the new part.
    let fields = pane_section(&moved, "fields");
    assert!(
        fields.contains("follows graph: urn:iki:ui:example:graph:contact, now"),
        "{fields}"
    );
    assert!(
        fields.contains(&format!(
            "<input type=\"hidden\" name=\"select.part\" value=\"{email}\">"
        )),
        "{fields}"
    );
}

/// The panes' ids in the page's order: the DOM's reading order.
fn pane_order(page: &str) -> Vec<&str> {
    page.match_indices("<section class=\"ui-group ui-pane\" id=\"pane-")
        .map(|(at, m)| {
            let rest = &page[at + m.len()..];
            &rest[..rest.find('"').unwrap()]
        })
        .collect()
}

/// Every rearrangement is a write to the atom (ledger #3952, design section 5A): a `move` and a
/// `reorder` posted to the edit Sink, as the "Pane" menu's forms post them with no script, each
/// write the next version, answer the one sentence with a link back to the pane, and a second
/// viewer's next read shows the new layout, its DOM order and its "Panes" list matching. An edit
/// made against an old version is refused and writes nothing; a revert writes the first layout
/// again as a new version.
#[tokio::test(flavor = "current_thread")]
async fn a_rearrangement_is_a_write_a_second_viewer_sees() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    let edit = format!(
        "/resolution/iri/{}",
        format!("{}:edit", ikigai_ui_demo::WORKSPACE).replace(':', "%3A")
    );
    let first = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert_eq!(pane_order(&first), ["list", "dashboard", "table"]);
    assert!(first.contains("name=\"if-version\" value=\"1\""), "{first}");

    let answer = call(
        addr,
        "POST",
        &edit,
        "if-version=1&op=move&pane=table&to=list&place=below",
    )
    .await;
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(
        answer.contains("<p role=\"status\" data-ui-said>Moved Table below Contacts.</p>"),
        "{answer}"
    );
    assert!(
        answer.contains(&format!(
            "href=\"{}#pane-table\"",
            ikigai_ui_demo::WORKSPACE_PATH
        )),
        "{answer}"
    );

    // Another viewer, a new connection: the new layout, at version 2.
    let second = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert!(
        second.contains("aria-label=\"Stacked: Contacts, Table\""),
        "{second}"
    );
    assert!(
        !second.contains("aria-label=\"Tabs:"),
        "a tab group of one is the pane alone"
    );
    assert_eq!(pane_order(&second), ["list", "table", "dashboard"]);
    let listed: Vec<&str> = second
        .match_indices("#pane-")
        .map(|(at, _)| {
            let rest = &second[at + 6..];
            &rest[..rest.find('"').unwrap()]
        })
        .take(3)
        .collect();
    assert_eq!(
        listed,
        ["list", "table", "dashboard"],
        "the Panes list matches"
    );
    assert!(second.contains("name=\"if-version\" value=\"2\""));

    // Made against version 1 again: refused, and nothing is written.
    let stale = call(
        addr,
        "POST",
        &edit,
        "if-version=1&op=move&pane=dashboard&to=list&place=tabs",
    )
    .await;
    assert!(!stale.starts_with("HTTP/1.1 200"), "{stale}");
    assert!(
        stale.contains("This workspace changed in another window."),
        "{stale}"
    );
    let still = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert_eq!(pane_order(&still), ["list", "table", "dashboard"]);

    // Into tabs, then a reorder: version 4.
    let tabs = call(
        addr,
        "POST",
        &edit,
        "if-version=2&op=move&pane=dashboard&to=list&place=tabs",
    )
    .await;
    assert!(
        tabs.contains("Put Dashboard in tabs with Contacts."),
        "{tabs}"
    );
    let reorder = call(
        addr,
        "POST",
        &edit,
        "if-version=3&op=reorder&pane=dashboard&index=0",
    )
    .await;
    assert!(
        reorder.contains("Moved Dashboard to tab 1 of 2."),
        "{reorder}"
    );
    let fourth = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert_eq!(pane_order(&fourth), ["dashboard", "list", "table"]);
    assert!(
        fourth.contains("aria-label=\"Tabs: Dashboard, Contacts\""),
        "{fourth}"
    );

    // The first version, written again as version 5.
    let revert = format!(
        "/resolution/iri/{}",
        format!("{}:revert", ikigai_ui_demo::WORKSPACE).replace(':', "%3A")
    );
    let back = call(addr, "POST", &revert, "to-version=1").await;
    assert!(
        back.contains("Reverted to version 1, saved as version 5."),
        "{back}"
    );
    let fifth = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert_eq!(pane_order(&fifth), ["list", "dashboard", "table"]);
    assert!(fifth.contains("name=\"if-version\" value=\"5\""));
}

/// Collapse, maximize, close and add with no script (ledger #3953, design section 5A): each a
/// form post or a link, so a keyboard and one pointer make every one. A collapse writes the
/// next version with the pane's content gone and its heading kept; maximize is an address that
/// writes nothing; an add from the "Add pane" form opens a pinned pane the Sink's answer links
/// to; a close names the version that still has the pane and links to the one that took it.
#[tokio::test(flavor = "current_thread")]
async fn collapse_maximize_close_and_add_work_with_no_script() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    let edit = format!(
        "/resolution/iri/{}",
        format!("{}:edit", ikigai_ui_demo::WORKSPACE).replace(':', "%3A")
    );
    let path = ikigai_ui_demo::WORKSPACE_PATH;
    let first = call(addr, "GET", path, "").await;
    assert!(first.contains("Collapse Contacts"), "{first}");
    assert!(first.contains("Close Table"), "{first}");
    assert!(first.contains(">Maximize Contacts<"), "{first}");
    assert!(first.contains("Add pane"), "{first}");
    // The addable list, filled from the selection: the three example lenses on the graph.
    assert!(
        first.contains("value=\"lens:contact-table:resource:urn:iki:ui:example:graph:contact\""),
        "{first}"
    );

    // Maximize: a link, read with GET, and nothing written.
    let max = call(addr, "GET", &format!("{path}?maximize=table"), "").await;
    assert!(max.starts_with("HTTP/1.1 200"), "{max}");
    assert_eq!(pane_order(&max), ["table"]);
    assert!(
        max.contains("Table maximized. Restore to see every pane."),
        "{max}"
    );
    assert!(max.contains("hidden while Table is maximized"), "{max}");
    assert!(max.contains(">Restore every pane<"), "{max}");
    // The sentence is rendered at load as #ui-said and describes Restore (ledger #3953).
    assert!(
        max.contains(
            "<p id=\"ui-said\" data-ui-announce>Table maximized. Restore to see every pane.</p>"
        ),
        "{max}"
    );
    assert!(
        max.contains("<button type=\"submit\" aria-pressed=\"true\" aria-describedby=\"ui-said\">Restore every pane</button>"),
        "{max}"
    );
    assert!(
        max.contains("name=\"if-version\" value=\"1\""),
        "maximize wrote nothing"
    );

    let collapse = call(addr, "POST", &edit, "if-version=1&op=collapse&pane=list").await;
    assert!(
        collapse.contains("data-ui-said>Collapsed Contacts.</p>"),
        "{collapse}"
    );
    let second = call(addr, "GET", path, "").await;
    assert!(
        second.contains("id=\"pane-list\" aria-label=\"Contacts\"")
            && second.contains("data-ui-collapsed=\"true\""),
        "{second}"
    );
    assert!(second.contains("ui-share-collapsed"), "{second}");
    assert!(second.contains("Expand Contacts"), "{second}");

    let add = call(
        addr,
        "POST",
        &edit,
        "if-version=2&op=add&content=lens%3Acontact-table%3Aresource%3Aurn%3Aiki%3Aui%3Aexample%3Agraph%3Acontact&to=table&place=below",
    )
    .await;
    assert!(
        add.contains("data-ui-said>Opened Contact table below Table.</p>"),
        "{add}"
    );
    assert!(
        add.contains(&format!("href=\"{path}#pane-contact-table\"")),
        "{add}"
    );
    let refused = call(
        addr,
        "POST",
        &edit,
        "if-version=3&op=add&content=lens%3Asecret%3Aresource%3Aurn%3Ax",
    )
    .await;
    assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
    let third = call(addr, "GET", path, "").await;
    assert_eq!(
        pane_order(&third),
        ["list", "dashboard", "table", "contact-table"]
    );

    let close = call(
        addr,
        "POST",
        &edit,
        "if-version=3&op=close&pane=contact-table",
    )
    .await;
    assert!(
        close
            .contains("data-ui-said>Closed Contact table. Revert to version 3 brings it back.</p>"),
        "{close}"
    );
    assert!(
        close.contains(&format!("href=\"{path}#pane-table\"")),
        "{close}"
    );
    let fourth = call(addr, "GET", path, "").await;
    assert_eq!(pane_order(&fourth), ["list", "dashboard", "table"]);
}

fn sink(iri: &str) -> String {
    format!("/resolution/iri/{}", iri.replace(':', "%3A"))
}

/// Autosave's server side (ledger #3954, design section 5A "Persistence"): an edit made in a
/// second window against an older version is refused as a conflict (409) with the one sentence,
/// and nothing is written; the toolbar's "Revert to version {m}" and "Save as a new workspace"
/// are forms that work with no script; and a change to someone else's workspace never writes
/// it: its edit Sink needs the owner's write, which the viewer does not hold, and its copy Sink
/// writes version 1 of a new name in the VIEWER's partition, saying whose it was once.
#[tokio::test(flavor = "current_thread")]
async fn autosave_refuses_a_stale_edit_and_a_shared_workspace_is_copied_never_written() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    let mine = ikigai_ui_demo::WORKSPACE;
    let edit = sink(&format!("{mine}:edit"));

    // The toolbar, with no script: Save as, and no Revert at version 1 (nothing is earlier).
    // The demo viewer's own workspace is not marked shared.
    let page = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert!(!page.contains(">Revert to version"), "{page}");
    assert!(!page.contains("data-ui-shared"), "{page}");
    assert!(page.contains(">Save as a new workspace</button>"), "{page}");
    assert!(
        page.contains("value=\"Contacts workspace (copy)\""),
        "{page}"
    );

    // Two windows: the first saves version 2, the second (still at 1) is refused, 409.
    let first = call(addr, "POST", &edit, "if-version=1&op=collapse&pane=list").await;
    assert!(first.starts_with("HTTP/1.1 200"), "{first}");
    let second = call(addr, "POST", &edit, "if-version=1&op=close&pane=table").await;
    assert!(second.starts_with("HTTP/1.1 409"), "{second}");
    assert!(
        second.contains("This workspace changed in another window. Showing the latest; your last change was not saved."),
        "{second}"
    );
    let latest = call(addr, "GET", ikigai_ui_demo::WORKSPACE_PATH, "").await;
    assert!(
        latest.contains("id=\"pane-table\""),
        "the refused close wrote nothing"
    );
    assert!(
        latest.contains("name=\"if-version\" value=\"2\""),
        "{latest}"
    );
    // At version 2 the toolbar's revert, with no script, goes back ONE change: to-version 1
    // (never the latest written again).
    let at = latest
        .find(">Revert to version 1</button>")
        .expect("a revert");
    let form = &latest[latest[..at].rfind("<form").expect("its form")..at];
    assert!(form.contains("name=\"to-version\" value=\"1\""), "{form}");

    // The toolbar's revert, as its form posts it: version 1's layout as version 3.
    let back = call(
        addr,
        "POST",
        &sink(&format!("{mine}:revert")),
        "if-version=2&to-version=1",
    )
    .await;
    assert!(
        back.contains("Reverted to version 1, saved as version 3."),
        "{back}"
    );
    let stale_revert = call(
        addr,
        "POST",
        &sink(&format!("{mine}:revert")),
        "if-version=2&to-version=1",
    )
    .await;
    assert!(stale_revert.starts_with("HTTP/1.1 409"), "{stale_revert}");

    // Save as: version 1 of a new name in the viewer's own partition, then opened.
    let saved = call(
        addr,
        "POST",
        &sink(&format!("{mine}:copy")),
        "label=My+layout",
    )
    .await;
    assert!(saved.starts_with("HTTP/1.1 200"), "{saved}");
    let copy = "urn:iki:ui:workspace:person:urn:person:demo:name:my-layout";
    assert!(
        saved.contains(&format!("data-ui-workspace=\"{copy}\"")),
        "{saved}"
    );
    assert!(
        saved.contains("Saved as a new workspace, \u{201c}My layout\u{201d}."),
        "{saved}"
    );
    let opened = call(addr, "GET", &format!("/workspace/{copy}"), "").await;
    assert!(opened.starts_with("HTTP/1.1 200"), "{opened}");
    assert!(opened.contains("My layout"), "{opened}");
    assert!(
        opened.contains("name=\"if-version\" value=\"1\""),
        "{opened}"
    );

    // Someone else's workspace: readable, never written.
    let shared = ikigai_ui_demo::SHARED_WORKSPACE;
    let theirs = call(addr, "GET", ikigai_ui_demo::SHARED_PATH, "").await;
    assert!(theirs.starts_with("HTTP/1.1 200"), "{theirs}");
    assert!(
        theirs.contains("Alice&#39;s contacts") || theirs.contains("Alice's contacts"),
        "{theirs}"
    );
    // Its page says, before anything is changed, that it is not the viewer's: the marked note
    // the shell's script copies on, and no Revert of Alice's history.
    assert!(
        theirs.contains(&format!(
            "<p class=\"ui-note\" data-ui-shared>{}</p>",
            ikigai_ui::workspace::SHARED_NOTE
        )),
        "{theirs}"
    );
    assert!(!theirs.contains(">Revert to version"), "{theirs}");
    let refused = call(
        addr,
        "POST",
        &sink(&format!("{shared}:edit")),
        "if-version=1&op=collapse&pane=list",
    )
    .await;
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    let taken = call(
        addr,
        "POST",
        &sink(&format!("{shared}:copy")),
        "label=Alice%27s+contacts+%28copy%29",
    )
    .await;
    assert!(taken.starts_with("HTTP/1.1 200"), "{taken}");
    assert!(
        taken.contains(
            "This is Alice&#39;s workspace. Your change is saved in your own copy, \u{201c}Alice&#39;s contacts (copy)\u{201d}. Alice&#39;s is unchanged."
        ) || taken.contains(
            "This is Alice's workspace. Your change is saved in your own copy, \u{201c}Alice's contacts (copy)\u{201d}. Alice's is unchanged."
        ),
        "{taken}"
    );
    let own = "urn:iki:ui:workspace:person:urn:person:demo:name:alice-s-contacts-copy";
    assert!(
        taken.contains(&format!("data-ui-workspace=\"{own}\"")),
        "{taken}"
    );
    // The edit, applied to the copy at its version 1.
    let applied = call(
        addr,
        "POST",
        &sink(&format!("{own}:edit")),
        "if-version=1&op=collapse&pane=list",
    )
    .await;
    assert!(applied.starts_with("HTTP/1.1 200"), "{applied}");
    // Alice's is still version 1, unchanged.
    let alice = call(addr, "GET", &sink(shared), "").await;
    assert!(alice.contains("version=1"), "{alice}");
    assert!(!alice.contains("\"collapsed\""), "{alice}");
    let v2 = call(addr, "GET", &sink(&format!("{shared}:version:2")), "").await;
    assert!(
        !v2.starts_with("HTTP/1.1 200"),
        "Alice's has one version: {v2}"
    );
}

/// The preferences page (ledger #5203): one form posting the demo person's one preferences
/// resource, every control labeled by its setting and opening with "No preference"; a save
/// through the door answers one sentence (which the shell says in the page's one status region,
/// swapping the form for its re-rendered self: shell.js, `data-ui-keep`); the next page shows
/// the new values; a save that leaves a choice at "No preference" clears it; a value not in the
/// setting's list is refused without being echoed.
#[tokio::test(flavor = "current_thread")]
async fn the_preferences_page_saves_announces_and_shows_a_change() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));

    let page = call(addr, "GET", "/page/preferences", "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("<h1>Preferences</h1>"), "{page}");
    assert_eq!(
        page.matches("id=\"status\"").count(),
        1,
        "one status region"
    );
    for label in [
        "Motion",
        "Text scale (percent)",
        "Spacing",
        "Target size",
        "Theme",
        "Profile",
    ] {
        assert!(
            page.contains(&format!(">{label}<")),
            "labeled {label}: {page}"
        );
    }
    assert!(
        !page.contains(">value<"),
        "no control is labeled by its input's name"
    );
    assert_eq!(
        page.matches(" data-ui-form ").count(),
        1,
        "one form: {page}"
    );
    assert!(page.contains("action=\"/preference\""), "{page}");
    assert!(page.contains(">Save preferences<"), "{page}");
    assert!(
        page.contains("<option value=\"\" selected>No preference</option>"),
        "nothing stated yet: {page}"
    );
    assert!(!page.contains("Clear "), "no separate clear forms: {page}");

    let saved = call(
        addr,
        "POST",
        "/preference",
        "motion=reduce&spacing=&profile=calm&=",
    )
    .await;
    assert!(saved.starts_with("HTTP/1.1 200"), "{saved}");
    assert!(
        saved.contains("<p data-ui-said data-ui-keep>Your preferences are saved.</p>"),
        "{saved}"
    );
    assert!(!saved.contains("role=\"status\""), "no second live region");

    let next = call(addr, "GET", "/page/preferences", "").await;
    assert!(
        next.contains("value=\"reduce\" selected"),
        "the next page shows the new value: {next}"
    );
    assert!(
        next.contains("value=\"calm\" selected"),
        "the Profile choice shows the chosen profile: {next}"
    );

    let refused = call(addr, "POST", "/preference", "motion=sideways").await;
    assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
    assert!(
        !refused.contains("sideways"),
        "the value is never echoed: {refused}"
    );
    // A body with no pair changes nothing and says so, never a clear (decision 27).
    let empty = call(addr, "POST", "/preference", "").await;
    assert!(
        empty.contains("Nothing was changed: no preference was named."),
        "{empty}"
    );
    let kept = call(addr, "GET", "/page/preferences", "").await;
    assert!(kept.contains("value=\"reduce\" selected"), "{kept}");

    // Saving with Motion at "No preference" clears it; the rest of the set is what was sent.
    let cleared = call(addr, "POST", "/preference", "motion=&profile=calm").await;
    assert!(cleared.starts_with("HTTP/1.1 200"), "{cleared}");
    let after = call(addr, "GET", "/page/preferences", "").await;
    assert!(!after.contains("value=\"reduce\" selected"), "{after}");
    assert!(after.contains("value=\"calm\" selected"), "{after}");

    // The preferences are the demo person's alone: no other route reaches them.
    let elsewhere = call(
        addr,
        "POST",
        &format!(
            "/resolution/iri/{}",
            ikigai_ui::preference::name(ikigai_ui_demo::PERSON)
                .unwrap()
                .replace(':', "%3A")
        ),
        "motion=reduce",
    )
    .await;
    assert!(!elsewhere.starts_with("HTTP/1.1 200"), "{elsewhere}");
}

/// A save with no script (no `HX-Request`) is answered 303 back to the preferences page, which
/// then shows the stored value: the form works without JavaScript.
#[tokio::test(flavor = "current_thread")]
async fn a_preferences_post_without_script_goes_back_to_the_page() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    let body = "motion=reduce&text-scale=150";
    let request = format!(
        "POST /preference HTTP/1.1\r\nHost: {addr}\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
    let location = answer
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case("location")
                .then(|| v.trim().to_string())
        })
        .unwrap_or_else(|| panic!("no Location: {answer}"));
    assert!(location.ends_with("/page/preferences"), "{location}");
    let page = call(addr, "GET", "/page/preferences", "").await;
    assert!(page.contains("value=\"reduce\" selected"), "{page}");
    assert!(page.contains("value=\"150\" selected"), "{page}");
}

/// The layout choice without script (ledger #5204): on a host with ui-config switching on, a
/// no-script POST of `config=…` with the form's other pairs answers 303 back to the
/// preferences page, and the pair is stored: the page shows it chosen, and the entry page
/// follows it.
#[tokio::test(flavor = "current_thread")]
async fn a_layout_post_without_script_goes_back_and_stores_the_pair() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let host = ikigai_ui_demo::Host::new(
        ikigai_ui::config::Policy::new("default", ikigai_ui::config::Switch::Shipped).unwrap(),
    )
    .unwrap();
    let prefs = host.preferences.clone();
    tokio::spawn(ikigai_ui_demo::serve_with(listener, Store::default(), host));
    // Wait for the door: `serve_with` checks the default config before it listens.
    let before = call(addr, "GET", "/page/preferences", "").await;
    assert!(before.contains(">Layout<"), "the Layout control: {before}");
    let body = "motion=&text-scale=&spacing=&target-size=&theme=&profile=&config=focus";
    let request = format!(
        "POST /preference HTTP/1.1\r\nHost: {addr}\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
    let location = answer
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case("location")
                .then(|| v.trim().to_string())
        })
        .unwrap_or_else(|| panic!("no Location: {answer}"));
    assert!(location.ends_with("/page/preferences"), "{location}");
    // Stored: the one pair, in the demo person's one preferences resource.
    let stored = prefs.of(ikigai_ui_demo::PERSON);
    assert_eq!(
        stored.iter().collect::<Vec<_>>(),
        [(&"config".to_string(), &"focus".to_string())]
    );
    let page = call(addr, "GET", "/page/preferences", "").await;
    assert!(page.contains("value=\"focus\" selected"), "{page}");
}

/// Serve the demo for a host whose preferences share `prefs`' store, under `policy`.
async fn serve_sharing(
    prefs: &ikigai_ui::preference::Preferences,
    policy: ikigai_ui::config::Policy,
) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let configs = ikigai_ui_demo::Host::new(policy).unwrap().configs;
    let host = ikigai_ui_demo::Host {
        preferences: prefs.clone().offering(configs.clone()),
        configs,
        people: None,
    };
    tokio::spawn(ikigai_ui_demo::serve_with(listener, Store::default(), host));
    // Wait for the door: `serve_with` checks the default config before it listens.
    let page = call(addr, "GET", "/page/preferences", "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    addr
}

/// Decision 27 through the served preferences form (ledger #5284): saving one preference
/// changes only that one. Each rule of the item, as the door's `/preference` takes a form body.
#[tokio::test(flavor = "current_thread")]
async fn saving_one_preference_through_the_form_changes_only_that_one() {
    use ikigai_ui::config::{Policy, Switch};
    let prefs = ikigai_ui::preference::Preferences::new();
    let addr = serve_sharing(&prefs, Policy::new("default", Switch::Shipped).unwrap()).await;
    let held = || {
        prefs
            .of(ikigai_ui_demo::PERSON)
            .into_iter()
            .map(|(n, v)| format!("{n} {v}"))
            .collect::<Vec<_>>()
    };
    let post = |body: &'static str| call(addr, "POST", "/preference", body);

    // Rule 1: a body sets only the names in it; every other stored name stays.
    let saved = post("motion=reduce&text-scale=150&profile=calm&=").await;
    assert!(saved.contains("Your preferences are saved."), "{saved}");
    let saved = post("theme=high-contrast").await;
    assert!(saved.contains("Your preferences are saved."), "{saved}");
    assert_eq!(
        held(),
        [
            "motion reduce",
            "profile calm",
            "text-scale 150",
            "theme high-contrast"
        ]
    );
    let page = call(addr, "GET", "/page/preferences", "").await;
    for kept in ["reduce", "150", "calm", "high-contrast"] {
        assert!(
            page.contains(&format!("value=\"{kept}\" selected")),
            "{kept}: {page}"
        );
    }

    // Rule 2: "No preference" (the empty value) removes that name alone.
    post("text-scale=").await;
    assert_eq!(
        held(),
        ["motion reduce", "profile calm", "theme high-contrast"]
    );

    // Rule 3: a body naming nothing changes nothing and says so in words.
    for body in ["", "="] {
        let said = post(body).await;
        assert!(said.starts_with("HTTP/1.1 200"), "{said}");
        assert!(
            said.contains("Nothing was changed: no preference was named."),
            "{said}"
        );
    }
    assert_eq!(
        held(),
        ["motion reduce", "profile calm", "theme high-contrast"]
    );

    // Rule 4: one bad name or value writes nothing, and the refusal quotes no token of it.
    for body in [
        "spacing=wide&motion=zqxvalue",
        "spacing=wide&zqxname=reduce",
        "spacing=wide&config=zqxvalue",
    ] {
        let refused = post(body).await;
        assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
        assert!(!refused.contains("zqx"), "quoted: {refused}");
        assert!(!refused.contains("wide"), "quoted: {refused}");
    }
    assert_eq!(
        held(),
        ["motion reduce", "profile calm", "theme high-contrast"]
    );

    // Rule 5: two saves naming different settings, sent at once, both land.
    let (a, b) = tokio::join!(post("spacing=wide"), post("target-size=large"));
    assert!(a.contains("Your preferences are saved."), "{a}");
    assert!(b.contains("Your preferences are saved."), "{b}");
    assert_eq!(
        held(),
        [
            "motion reduce",
            "profile calm",
            "spacing wide",
            "target-size large",
            "theme high-contrast"
        ]
    );

    // An older client's body, which names every name the form holds, stores exactly its
    // nonempty pairs, as a replace did.
    post("motion=&text-scale=200&spacing=&target-size=&theme=&profile=&config=focus").await;
    assert_eq!(held(), ["config focus", "text-scale 200"]);

    // Rule 6: a stored name this host does not know is kept by an unrelated save. The same
    // store on a host with config switching off, where `config` is not a name a person sets:
    // its form does not hold `config`, and a save of the whole form keeps it.
    let off = serve_sharing(&prefs, Policy::new("default", Switch::Off).unwrap()).await;
    let page = call(off, "GET", "/page/preferences", "").await;
    assert!(!page.contains(">Layout<"), "no layout choice: {page}");
    let saved = call(
        off,
        "POST",
        "/preference",
        "motion=reduce&text-scale=200&spacing=&target-size=&theme=dark&profile=",
    )
    .await;
    assert!(saved.contains("Your preferences are saved."), "{saved}");
    assert_eq!(
        held(),
        [
            "config focus",
            "motion reduce",
            "text-scale 200",
            "theme dark"
        ]
    );
}
