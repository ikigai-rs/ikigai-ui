//! Every link on the demo's pages answers a page (ledger #5404): the kernel debugger for a
//! caller who holds `urn:cap:kernel:inspect`, and the lens and contacts workspace pages for the
//! door's ordinary visitor. Before #5404 every link to a resource's own view
//! (`ikigai_ui::view::href`, `/ui/view/resource/{iri}`) answered 404: the door's `/ui/{+rest}`
//! captures one path segment, so the mechanical default read `urn:ui:view:resource:{iri}`.

use std::collections::BTreeSet;
use std::sync::Arc;

use futures::stream::{self, StreamExt};
use ikigai_ui_demo::Store;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn get(addr: std::net::SocketAddr, target: &str) -> String {
    let request = format!("GET {target} HTTP/1.1\r\nHost: {addr}\r\nAccept: text/html\r\nSec-Fetch-Mode: navigate\r\nConnection: close\r\n\r\n");
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

/// Every `<a href>` on `page`, unescaped, as written.
fn links(page: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for part in page.split("<a ").skip(1) {
        let tag = &part[..part.find('>').unwrap_or(part.len())];
        if let Some(at) = tag.find("href=\"") {
            let rest = &tag[at + 6..];
            let href = &rest[..rest.find('"').expect("a closed href")];
            out.insert(href.replace("&amp;", "&"));
        }
    }
    out
}

/// What a link fetches from `path`: its fragment dropped (the browser keeps it), a link that is
/// only a fragment the page itself, and a link to another origin none.
fn target(path: &str, href: &str) -> Option<String> {
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:") {
        return None;
    }
    let href = href.split('#').next().unwrap_or_default();
    Some(match href {
        "" => path.to_string(),
        h if h.starts_with('?') => format!("{}{h}", path.split('?').next().unwrap()),
        h => {
            assert!(h.starts_with('/'), "a relative link `{h}` on {path}");
            h.to_string()
        }
    })
}

/// Fetches `path`, then every link on it, and checks each answers 200 with an HTML page.
/// Returns how many different links the page has.
async fn every_link_answers(addr: std::net::SocketAddr, path: &str) -> usize {
    let page = get(addr, path).await;
    assert!(
        page.starts_with("HTTP/1.1 200"),
        "{path}: {}",
        &page[..page.len().min(600)]
    );
    let hrefs = links(&page);
    let targets: BTreeSet<String> = hrefs.iter().filter_map(|h| target(path, h)).collect();
    let failures: Vec<String> = stream::iter(targets)
        .map(|t| async move {
            let answer = get(addr, &t).await;
            let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
            let html = head.lines().any(|l| {
                l.to_ascii_lowercase()
                    .starts_with("content-type: text/html")
            });
            if head.starts_with("HTTP/1.1 200") && html && body.contains("<main") {
                None
            } else {
                let status = head.lines().next().unwrap_or_default().to_string();
                Some(format!("{t}: {status} {}", &body[..body.len().min(200)]))
            }
        })
        // Two at a time: each debugger selection link re-renders the whole debugger, and more
        // at once on a small CI runner starve the door until it times out reading the next
        // request's headers (408), which says nothing about the link.
        .buffer_unordered(2)
        .filter_map(|f| async move { f })
        .collect()
        .await;
    assert!(
        failures.is_empty(),
        "{} of {} links on {path} do not answer a page:\n{}",
        failures.len(),
        hrefs.len(),
        failures.join("\n")
    );
    hrefs.len()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_link_on_the_kernel_debugger_answers_a_page() {
    let addr = debugger().await;
    let path = format!("/workspace/{}", ikigai_ui_demo::DEBUG_WORKSPACE);
    let n = every_link_answers(addr, &path).await;
    // So an empty or withheld page cannot pass.
    assert!(n > 100, "only {n} links on the debugger");
}

async fn debugger() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    // The door's grant and the kernel's inspect scope, so every pane draws.
    let cap = ikigai_web::fixed_cap(vec![
        ikigai_ui_demo::CONTACT_WRITE.to_string(),
        ikigai_ui_demo::WORKSPACE_WRITE.to_string(),
        "urn:cap:kernel:inspect".to_string(),
    ]);
    let kernel = Arc::new(ikigai_ui_demo::kernel(ikigai_ui_demo::root(
        Store::default(),
    )));
    tokio::spawn(ikigai_web::serve_with_listener(
        kernel,
        cap,
        listener,
        ikigai_ui_demo::door(),
    ));
    addr
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cache_links_after_elements_open_the_resources_own_views() {
    let addr = debugger().await;
    assert!(get(addr, "/page/elements")
        .await
        .starts_with("HTTP/1.1 200"));
    let path = format!("/workspace/{}", ikigai_ui_demo::DEBUG_WORKSPACE);
    let page = get(addr, &path).await;
    let (_, cache) = page.split_once(r#"id="pane-cache""#).unwrap();
    let (cache, _) = cache.split_once(r#"id="pane-explain""#).unwrap();
    let hrefs = links(cache);
    for kind in ["model", "node"] {
        assert!(hrefs.contains(&format!(
            "/ui/view/resource/urn:iki:ui:html:screen:elements:{kind}:n.3"
        )));
    }
    for href in hrefs.iter().filter(|h| h.starts_with("/ui/view/resource/")) {
        let answer = get(addr, href).await;
        assert!(answer.starts_with("HTTP/1.1 200"), "{href}: {answer}");
        // A path that happens to exist in the outer view can also return a
        // successful fragment of the wrong tree.
        assert_eq!(answer.matches("<h1").count(), 1, "{href}: {answer}");
    }
}

#[tokio::test]
async fn missing_resource_opens_a_named_404_in_the_demo() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    for iri in [
        "urn:iki:ui:html:screen:elements:model:n.999",
        "urn:iki:ui:kind:name:ghost",
    ] {
        let answer = get(addr, &format!("/ui/view/resource/{iri}")).await;
        assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
        assert!(
            answer.contains(&format!(
                "The resource {iri} was not found, so there is nothing to show."
            )),
            "{answer}"
        );
        assert_eq!(answer.matches("<h1").count(), 1);
        assert!(answer.contains("<header>") && answer.contains(r#"aria-label="Site""#));
        assert!(!answer.contains("no such node"));
    }
    let denied = get(addr, "/ui/view/resource/urn:iki:uidemo:submission:id:999").await;
    assert!(denied.starts_with("HTTP/1.1 403"), "{denied}");
    assert!(!denied.contains("Resource not found"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_link_on_the_lens_and_contacts_workspace_pages_answers_a_page() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    // The door's ordinary visitor.
    tokio::spawn(ikigai_ui_demo::serve(listener, Store::default()));
    for path in ["/page/lenses", ikigai_ui_demo::WORKSPACE_PATH] {
        let n = every_link_answers(addr, path).await;
        assert!(n > 0, "no links on {path}");
    }
}
