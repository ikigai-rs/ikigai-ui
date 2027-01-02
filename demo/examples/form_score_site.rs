//! The forms the form-accessibility measurement scores (ledger #5199,
//! `docs/design/form-accessibility-score.md`), written as a static site:
//! `cargo run -p ikigai-ui-demo --example form_score_site -- <dir>`, then
//! `node axe/form-score.mjs <dir>`.
//!
//! Four pages, each an isolated screen in a minimal document (a `<main>` with one `<h1>`, the
//! token and base stylesheets, no shell and no script), through the HTML face's own templates:
//!
//! - `kinds.html`: the gallery screen, which shows every kind's example
//!   (`assets/gallery.json`, `assets/example/{kind}.json`);
//! - `elements.html`: every custom element's example, expanded to core kinds;
//! - `contact.html` and `write.html`: the demo host's two screens with a form, each the form
//!   generated from the contact service's own contract (`urn:iki:ui:form:resource:…`).
//!
//! It measures forms in isolation, never a whole page: no shell, no live region, no script.

use std::path::PathBuf;
use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{Capability, Iri, Request, Verb};

const PAGES: [(&str, &str, &str); 4] = [
    (
        "kinds",
        "Every kind's example",
        "urn:iki:ui:html:screen:gallery",
    ),
    (
        "elements",
        "Every custom element's example",
        "urn:iki:ui:html:screen:elements",
    ),
    (
        "contact",
        "Contact (demo host)",
        "urn:iki:ui:html:screen:contact",
    ),
    (
        "write",
        "Write to us (demo host)",
        "urn:iki:ui:html:screen:write",
    ),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: cargo run -p ikigai-ui-demo --example form_score_site -- <dir>")?,
    );
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root(Arc::default()));
    let scope = block_on(ikigai_ui_demo::prefixes(&kernel)).map_err(|e| format!("{e:?}"))?;
    let source = |iri: &str| -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let rep = block_on(kernel.issue_in(
            Request::new(Verb::Source, Iri::parse(iri).map_err(|e| format!("{e:?}"))?),
            &Capability::root(),
            scope.clone(),
        ))
        .map_err(|e| format!("{iri}: {e:?}"))?;
        Ok(rep.bytes)
    };
    let mut files: Vec<(String, String, Vec<u8>)> = vec![
        (
            "/ui/tokens.css".into(),
            "text/css".into(),
            source(ikigai_ui::TOKENS_CSS)?,
        ),
        (
            "/ui/base.css".into(),
            "text/css".into(),
            source(ikigai_ui::BASE_CSS)?,
        ),
    ];
    for (name, title, iri) in PAGES {
        let body = String::from_utf8(source(iri)?)?;
        let page = format!(
            "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <title>{title}</title>\
             <link rel=\"stylesheet\" href=\"/ui/tokens.css\">\
             <link rel=\"stylesheet\" href=\"/ui/base.css\"></head>\n\
             <body><main id=\"main\"><h1>{title}</h1>\n{body}\n</main></body></html>\n"
        );
        files.push((
            format!("/{name}.html"),
            "text/html; charset=utf-8".into(),
            page.into_bytes(),
        ));
    }
    let refs: Vec<(&str, &str, &[u8])> = files
        .iter()
        .map(|(p, t, b)| (p.as_str(), t.as_str(), b.as_slice()))
        .collect();
    ikigai_ui::testkit::site::write(&dir, &refs)?;
    println!("wrote {} pages to {}", PAGES.len(), dir.display());
    Ok(())
}
