//! `ui.config.switch = "off"` behaves as today (ledger #5204): every demo page, rendered by a
//! host whose ui-config policy is the default (switching off, the `default` config), is byte for
//! byte the page this host served before ui-configs existed. The snapshots under
//! `tests/snapshots/` were written from main d6a12e5, before the change; `BLESS=1` rewrites
//! them, which a change to a page (not to ui-configs) needs.

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{Capability, Iri, Request, Verb};

/// Every page the demo serves by name, and the two composed ones (a workspace, a lensed view).
fn pages() -> Vec<(String, String)> {
    let mut pages: Vec<(String, String)> = ikigai_ui_demo::PAGES
        .iter()
        .map(|(n, _)| *n)
        .chain([ikigai_ui_demo::PREFERENCES_PAGE.0, "text-diff"])
        .map(|n| (n.to_string(), format!("{}page:{n}", ikigai_ui_demo::BASE)))
        .collect();
    pages.push((
        "workspace".into(),
        format!(
            "{}page:workspace:{}",
            ikigai_ui_demo::BASE,
            ikigai_ui_demo::WORKSPACE
        ),
    ));
    pages.push((
        "lens".into(),
        format!(
            "{}page:lens:contact-table:resource:{}",
            ikigai_ui_demo::BASE,
            ikigai_ui::scene::EXAMPLE_GRAPH
        ),
    ));
    pages
}

#[test]
fn switch_off_serves_every_demo_page_unchanged() {
    // The policy a host with neither key has: the `default` config, switching off.
    let host = ikigai_ui_demo::Host::new(ikigai_ui::config::Policy::default()).unwrap();
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root_with(Arc::default(), &host));
    let cap = Capability::scoped([
        ikigai_ui_demo::CONTACT_WRITE,
        ikigai_ui_demo::WORKSPACE_WRITE,
    ]);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    for (name, iri) in pages() {
        let page =
            block_on(kernel.issue(Request::new(Verb::Source, Iri::parse(&iri).unwrap()), &cap))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
        let page = String::from_utf8(page.bytes).unwrap();
        let file = dir.join(format!("{name}.html"));
        if std::env::var_os("BLESS").is_some() {
            std::fs::write(&file, &page).unwrap();
            continue;
        }
        let before = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(page == before, "the {name} page changed under switch = off");
    }
}
