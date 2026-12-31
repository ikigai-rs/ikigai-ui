//! Previews of the demo's ui-configs as each demo person (ledger #5534), end to end through a
//! loopback door with the person step on: the preferences page links each config's preview as
//! each person; a viewer holding a person's grants sees the config as that person would, its
//! line first, no form to send; a viewer who does not hold them is refused.

use ikigai_ui_demo::people::{People, COOKIE};
use ikigai_ui_demo::{preview_href, Host, Store, CONFIGS, FORM_WITHHELD};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

async fn get(addr: std::net::SocketAddr, target: &str, person: &str) -> String {
    let request = format!(
        "GET {target} HTTP/1.1\r\nHost: {addr}\r\nCookie: {COOKIE}={person}\r\n\
         Connection: close\r\n\r\n"
    );
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    tokio::time::timeout(LIMIT, stream.read_to_string(&mut answer))
        .await
        .expect("the door answers in time")
        .unwrap();
    answer
}

async fn serve() -> std::net::SocketAddr {
    let policy =
        ikigai_ui::config::Policy::new("default", ikigai_ui::config::Switch::Shipped).unwrap();
    let host = Host::new(policy).unwrap().with_people();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve_with(listener, Store::default(), host));
    let page = get(addr, "/page/gallery", "owner").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    addr
}

/// The page's `<main>`.
fn main_of(page: &str) -> &str {
    let at = page.find("<main").unwrap_or_else(|| panic!("{page}"));
    let end = page[at..].find("</main>").unwrap() + at;
    &page[at..end]
}

fn config_names() -> Vec<String> {
    CONFIGS
        .iter()
        .map(|a| {
            a.iri
                .strip_prefix(ikigai_ui::config::PREFIX)
                .and_then(|r| r.strip_suffix(":source"))
                .unwrap()
                .to_string()
        })
        .collect()
}

/// The owner holds every person's set: each shipped config previews as each person, its line
/// the first thing in the page's main, naming the config and the person, and nothing in it
/// can be sent.
#[tokio::test(flavor = "current_thread")]
async fn each_shipped_config_previews_as_each_demo_person() {
    let addr = serve().await;
    let preferences = get(addr, "/page/preferences", "owner").await;
    let people = People::shipped();
    for c in config_names() {
        for person in people.all() {
            let href = preview_href(&c, &person.name);
            assert!(
                preferences.contains(&format!("href=\"{href}\"")),
                "the preferences page links {href}"
            );
            let page = get(addr, &href, "owner").await;
            assert!(
                page.starts_with("HTTP/1.1 200"),
                "{href}: {}",
                &page[page.len().saturating_sub(600)..]
            );
            let main = main_of(&page);
            let heading = main.find("<h1").unwrap_or_else(|| panic!("{href}: {main}"));
            let line = format!("as {} would see it</h1>", person.label);
            let at = main.find(&line).unwrap_or_else(|| panic!("{href}: {main}"));
            assert!(heading < at, "{href}");
            // Nothing before the line but the markup that holds it.
            assert!(
                !main[..heading].contains("<p") && !main[..heading].contains("<h"),
                "{href}: {main}"
            );
            assert!(!main.contains("<form"), "{href}: {main}");
            assert!(!main.contains("<button"), "{href}: {main}");
        }
    }
}

/// What a person's set may not read is absent from the preview, though the viewer may read
/// it: under `default` the host's own contact screen shows, and its inbox (which `narrow` may
/// not read) and its form (which `reader` may not) are each withheld in the preview as that
/// person, while the owner's own page has them.
#[tokio::test(flavor = "current_thread")]
async fn what_the_person_may_not_read_is_absent_even_for_the_owner() {
    const INBOX_WITHHELD: &str = "Recent messages are withheld";
    let addr = serve().await;
    let own = get(addr, "/page/contact", "owner").await;
    assert!(own.contains("<form"), "the owner may send a message");
    assert!(!own.contains(INBOX_WITHHELD), "the owner reads the inbox");
    let main = main_of(&get(addr, &preview_href("default", "owner"), "owner").await).to_string();
    assert!(!main.contains(INBOX_WITHHELD), "{main}");
    assert!(!main.contains(FORM_WITHHELD), "{main}");
    assert!(main.contains("cannot be sent from a preview"), "{main}");
    let main = main_of(&get(addr, &preview_href("default", "narrow"), "owner").await).to_string();
    assert!(main.contains(INBOX_WITHHELD), "{main}");
    assert!(!main.contains(FORM_WITHHELD), "{main}");
    let main = main_of(&get(addr, &preview_href("default", "reader"), "owner").await).to_string();
    assert!(main.contains(FORM_WITHHELD), "{main}");
    assert!(!main.contains(INBOX_WITHHELD), "{main}");
    assert!(!main.contains("<form"), "{main}");
}

/// A viewer who does not hold a person's grants may not preview as that person.
#[tokio::test(flavor = "current_thread")]
async fn a_viewer_with_fewer_grants_is_refused() {
    let addr = serve().await;
    // And is not offered the link: the preferences page lists only who they may preview as.
    let preferences = get(addr, "/page/preferences", "reader").await;
    assert!(preferences.contains(&preview_href("focus", "reader")));
    for set in ["owner", "narrow"] {
        assert!(!preferences.contains(&preview_href("focus", set)), "{set}");
    }
    for (viewer, set) in [
        ("reader", "owner"),
        ("narrow", "reader"),
        ("reader", "narrow"),
    ] {
        let page = get(addr, &preview_href("focus", set), viewer).await;
        assert!(
            !page.starts_with("HTTP/1.1 200"),
            "{viewer} as {set}: {page}"
        );
    }
    for (viewer, set) in [
        ("reader", "reader"),
        ("narrow", "narrow"),
        ("owner", "owner"),
    ] {
        let page = get(addr, &preview_href("focus", set), viewer).await;
        assert!(
            page.starts_with("HTTP/1.1 200"),
            "{viewer} as {set}: {page}"
        );
    }
}
