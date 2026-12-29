//! The "choose a demo person" step (ledger #5205), end to end through a loopback door: three
//! people with different grants, each request composed under the chosen person's capability,
//! resolved per request from the cookie. A demonstration, not authentication.

use std::sync::Arc;

use ikigai_core::{Iri, Request, Verb};
use ikigai_ui_demo::people::{People, COOKIE, NOTICE, STEP_PATH, TITLE};
use ikigai_ui_demo::{Host, Store, FORM_WITHHELD, INBOX_WITHHELD};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// One request; `person` the cookie's value, if any. HX-Request so a write answers in place.
async fn call(
    addr: std::net::SocketAddr,
    method: &str,
    target: &str,
    person: Option<&str>,
    body: &str,
) -> String {
    let cookie = person
        .map(|p| format!("Cookie: theme=x; {COOKIE}={p}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "{method} {target} HTTP/1.1\r\nHost: {addr}\r\nHX-Request: true\r\n{cookie}\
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

fn header<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
    answer.lines().take_while(|l| !l.is_empty()).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

/// A demo host with the step on, over `store`, on a fresh loopback port.
async fn serve(store: Store, host: Host) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve_with(listener, store, host));
    // Wait for the door: `serve_with` checks the default config before it listens.
    let page = call(addr, "GET", "/page/gallery", None, "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    addr
}

async fn stepped() -> (std::net::SocketAddr, Store) {
    let store = Store::default();
    let addr = serve(store.clone(), Host::default().with_people()).await;
    // One stored message, sent by the owner, so the inbox and the records have a value.
    let page = call(addr, "GET", "/page/contact", Some("owner"), "").await;
    let at = page.find(" hx-post=\"").expect("the owner sees the form") + 10;
    let action = &page[at..at + page[at..].find('"').unwrap()];
    let sent = call(
        addr,
        "POST",
        action,
        Some("owner"),
        "name=Ada+Lovelace&email=ada%40example.org&topic=question&message=Hello",
    )
    .await;
    assert!(sent.starts_with("HTTP/1.1 200"), "{sent}");
    (addr, store)
}

const FORM: &str = "name=\"message\"";
const INBOX: &str = "Latest message from Ada Lovelace";
const EMAIL: &str = "ada@example.org";
/// What a viewer who may not write their workspace is told (ikigai-ui's design 5A, "A viewer
/// who cannot write"): with it, no Revert and no "Save as" (the write controls are absent).
const WRITE_OFF: &str = "This session cannot change this workspace or save a copy of it";

/// Each person sees exactly what their grant allows, and nothing they may not read reaches the
/// page: the inbox, the contact form (a control) and the workspace's edit controls are each
/// absent, never hidden.
#[tokio::test(flavor = "current_thread")]
async fn each_person_sees_exactly_what_their_grant_allows() {
    let (addr, _) = stepped().await;
    // (person, sees the form, sees the inbox, sees the email in a record, may edit their workspace)
    let cases: [(Option<&str>, bool, bool, bool, bool); 4] = [
        (Some("owner"), true, true, true, true),
        (Some("reader"), false, true, true, false),
        (Some("narrow"), true, false, false, true),
        (None, true, false, false, true),
    ];
    for (person, form, inbox, email, edit) in cases {
        let page = call(addr, "GET", "/page/contact", person, "").await;
        assert!(page.starts_with("HTTP/1.1 200"), "{person:?}: {page}");
        assert_eq!(page.contains(FORM), form, "{person:?} form: {page}");
        assert_eq!(page.contains(FORM_WITHHELD), !form, "{person:?}: {page}");
        assert_eq!(page.contains(INBOX), inbox, "{person:?} inbox: {page}");
        assert_eq!(page.contains(INBOX_WITHHELD), !inbox, "{person:?}: {page}");
        // No part of a value the person may not read is anywhere in the page.
        if !inbox {
            assert!(!page.contains("Ada Lovelace"), "{person:?}: {page}");
        }

        // A stored message's record: the narrow person reads it without the email field.
        let record = call(
            addr,
            "GET",
            "/resolution/iri/urn:iki:uidemo:submission:id:1",
            person,
            "",
        )
        .await;
        match person {
            None => assert!(!record.starts_with("HTTP/1.1 200"), "{record}"),
            Some(p) => {
                assert!(record.starts_with("HTTP/1.1 200"), "{p}: {record}");
                let body = record.split("\r\n\r\n").nth(1).unwrap();
                let json: serde_json::Value = serde_json::from_str(body).unwrap();
                assert_eq!(json.get("email").is_some(), email, "{p}: {json}");
                assert_eq!(json["name"], "Ada Lovelace");
                assert_eq!(record.contains(EMAIL), email, "{p}: {record}");
            }
        }

        // Their own workspace: a viewer without the write is told so, and has no "Save as".
        let ws = call(addr, "GET", "/my/workspace", person, "").await;
        assert!(ws.starts_with("HTTP/1.1 200"), "{person:?}: {ws}");
        assert_eq!(ws.contains(WRITE_OFF), !edit, "{person:?} edit: {ws}");
        if !edit {
            assert!(!ws.contains(">Save as"), "{person:?}: {ws}");
            assert!(!ws.contains("Revert to version"), "{person:?}: {ws}");
        }
        let own = match person {
            Some(p) => format!("urn:person:{p}"),
            None => ikigai_ui_demo::PERSON.to_string(),
        };
        assert!(
            ws.contains(&ikigai_ui_demo::own_workspace(&own)),
            "the workspace is the viewer's own: {ws}"
        );
    }

    // The reader may not write: a message posted by hand is refused, as is an edit.
    let refused = call(
        addr,
        "POST",
        "/resolution/iri/urn:iki:uidemo:contact",
        Some("reader"),
        "name=R&email=r%40example.org&topic=question&message=Hi",
    )
    .await;
    assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
    let edit = format!(
        "/resolution/iri/{}",
        format!(
            "{}:edit",
            ikigai_ui_demo::own_workspace("urn:person:reader")
        )
        .replace(':', "%3A")
    );
    let refused = call(
        addr,
        "POST",
        &edit,
        Some("reader"),
        "if-version=1&op=collapse&pane=table",
    )
    .await;
    assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
}

/// The same, read from the model itself rather than a face: the contact screen as the html
/// target composes it, under each person's capability, holds the form and the inbox only for
/// those who may read them.
#[tokio::test(flavor = "current_thread")]
async fn what_a_person_may_not_read_is_absent_from_the_composed_model() {
    let store = Store::default();
    let host = Host::default().with_people();
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root_with(store, &host));
    let people = People::shipped();
    let read = |cap: ikigai_core::Capability, iri: &str| {
        let kernel = &kernel;
        let iri = iri.to_string();
        async move {
            kernel
                .issue(Request::new(Verb::Source, Iri::parse(iri).unwrap()), &cap)
                .await
        }
    };
    for (name, form, inbox) in [
        ("owner", true, true),
        ("reader", false, true),
        ("narrow", true, false),
    ] {
        let cap = people.by_name(name).unwrap().capability();
        assert_eq!(
            read(cap.clone(), ikigai_ui_demo::CONTACT_FORM)
                .await
                .is_ok(),
            form,
            "{name}"
        );
        assert_eq!(
            read(cap.clone(), ikigai_ui_demo::INBOX).await.is_ok(),
            inbox,
            "{name}"
        );
        let face = read(cap, "urn:iki:ui:face:target:html:screen:contact")
            .await
            .unwrap();
        let face = String::from_utf8(face.bytes).unwrap();
        // The html target's composed model, before the html face projects it.
        assert_eq!(
            face.contains("\"name\":\"message\""),
            form,
            "{name}: {face}"
        );
        assert_eq!(face.contains(FORM_WITHHELD), !form, "{name}: {face}");
        assert_eq!(face.contains("No messages yet."), inbox, "{name}: {face}");
    }
}

/// The step's page: drawn by the host, its title and first sentence saying it is a
/// demonstration and not authentication, the notice before the controls, every control labeled.
#[tokio::test(flavor = "current_thread")]
async fn the_step_says_it_is_a_demonstration_and_its_controls_are_labeled() {
    let (addr, _) = stepped().await;
    let page = call(addr, "GET", STEP_PATH, None, "").await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(
        page.contains("<title>Choose a demo person: a demonstration, not authentication</title>"),
        "{page}"
    );
    assert!(TITLE.contains("not authentication"));
    let notice = page
        .find("not authentication. Choosing")
        .expect("the notice");
    let form = page.find("<form").expect("one form");
    assert!(notice < form, "the notice is read before the controls");
    assert!(NOTICE.starts_with("This is a demonstration, not authentication."));
    assert!(page.contains("aria-describedby=\"notice\""), "{page}");
    assert!(page.contains("<legend>Demo person</legend>"), "{page}");
    for id in [
        "person-owner",
        "person-reader",
        "person-narrow",
        "person-nobody",
    ] {
        assert!(page.contains(&format!("id=\"{id}\"")), "{id}");
        assert!(
            page.contains(&format!("<label for=\"{id}\">")),
            "labeled {id}"
        );
    }
    assert!(
        page.contains("<button type=\"submit\">Use this person</button>"),
        "{page}"
    );
    assert!(page.contains("Now: nobody chosen"), "{page}");
    let owner = call(addr, "GET", STEP_PATH, Some("owner"), "").await;
    assert!(owner.contains("Now: Owner."), "{owner}");
    assert!(
        owner.contains("value=\"owner\" aria-describedby=\"person-owner-summary\" checked"),
        "{owner}"
    );

    // "Switch person" and "Leave" are in the host's own header on every page, for anyone.
    for (target, person) in [
        ("/page/gallery", None),
        ("/page/contact", Some("reader")),
        ("/my/workspace", Some("narrow")),
        ("/page/preferences", Some("owner")),
    ] {
        let page = call(addr, "GET", target, person, "").await;
        assert!(
            page.contains(&format!("<a href=\"{STEP_PATH}\">Switch person</a>")),
            "{target}: {page}"
        );
        assert!(page.contains(">Leave</button>"), "{target}: {page}");
        assert!(page.contains("a demonstration, not sign-in"), "{target}");
    }
}

/// Choosing sets the cookie (a bearer value, bounded: HttpOnly, SameSite=Strict, one hour) and
/// answers 303; leaving expires it. An unknown name is refused and sets nothing.
#[tokio::test(flavor = "current_thread")]
async fn choosing_sets_a_bounded_cookie_and_leaving_expires_it() {
    let (addr, _) = stepped().await;
    let chosen = call(addr, "POST", STEP_PATH, None, "person=reader").await;
    assert!(chosen.starts_with("HTTP/1.1 303"), "{chosen}");
    assert_eq!(header(&chosen, "location"), Some("/"));
    assert_eq!(
        header(&chosen, "set-cookie"),
        Some("uidemo-person=reader; Path=/; Max-Age=3600; HttpOnly; SameSite=Strict")
    );
    let left = call(addr, "POST", STEP_PATH, Some("reader"), "person=").await;
    assert!(left.starts_with("HTTP/1.1 303"), "{left}");
    assert_eq!(
        header(&left, "set-cookie"),
        Some("uidemo-person=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict")
    );
    let unknown = call(addr, "POST", STEP_PATH, None, "person=root").await;
    assert!(!unknown.starts_with("HTTP/1.1 30"), "{unknown}");
    assert!(header(&unknown, "set-cookie").is_none(), "{unknown}");
    // A cookie naming nobody the demo knows is the public grant.
    let page = call(addr, "GET", "/page/contact", Some("root"), "").await;
    assert!(page.contains(INBOX_WITHHELD), "{page}");
    assert!(page.contains("nobody chosen"), "{page}");
}

/// Switching person changes what an open page shows on its next load, with no restart.
#[tokio::test(flavor = "current_thread")]
async fn switching_person_changes_an_open_page_without_a_restart() {
    let (addr, _) = stepped().await;
    let before = call(addr, "GET", "/page/contact", Some("reader"), "").await;
    assert!(!before.contains(FORM), "{before}");
    assert!(before.contains(INBOX), "{before}");
    let switched = call(addr, "POST", STEP_PATH, Some("reader"), "person=narrow").await;
    let cookie = header(&switched, "set-cookie").unwrap();
    let value = cookie.split(';').next().unwrap().split_once('=').unwrap().1;
    assert_eq!(value, "narrow");
    let after = call(addr, "GET", "/page/contact", Some(value), "").await;
    assert!(after.contains(FORM), "{after}");
    assert!(!after.contains(INBOX), "{after}");
    assert!(after.contains("<strong>Narrow</strong>"), "{after}");
    // And back: the reader's answer was never replaced by the narrow one's in a shared entry.
    let again = call(addr, "GET", "/page/contact", Some("reader"), "").await;
    assert!(again.contains(INBOX), "{again}");
}

/// Two people never share a cache entry or a preference: each one's preference is theirs
/// alone, posted only to their own path, and the same page read in turn by each answers each.
#[tokio::test(flavor = "current_thread")]
async fn two_people_never_share_a_cache_entry_or_a_preference() {
    let (addr, _) = stepped().await;
    // Warm every person's preferences page first, so a shared entry would be served stale.
    for p in [Some("owner"), Some("reader"), None] {
        let page = call(addr, "GET", "/page/preferences", p, "").await;
        assert!(!page.contains("value=\"reduce\" selected"), "{page}");
    }
    let owner_page = call(addr, "GET", "/page/preferences", Some("owner"), "").await;
    assert!(
        owner_page.contains("action=\"/preference/person/urn:person:owner\""),
        "{owner_page}"
    );
    let saved = call(
        addr,
        "POST",
        "/preference/person/urn:person:owner",
        Some("owner"),
        "motion=reduce",
    )
    .await;
    assert!(saved.starts_with("HTTP/1.1 200"), "{saved}");

    let owner = call(addr, "GET", "/page/preferences", Some("owner"), "").await;
    assert!(owner.contains("value=\"reduce\" selected"), "{owner}");
    for p in [Some("reader"), Some("narrow"), None] {
        let page = call(addr, "GET", "/page/preferences", p, "").await;
        assert!(!page.contains("value=\"reduce\" selected"), "{p:?}: {page}");
    }
    // Nobody writes another's: the reader posting to the owner's path, or nobody chosen.
    for p in [Some("reader"), None] {
        let refused = call(
            addr,
            "POST",
            "/preference/person/urn:person:owner",
            p,
            "motion=no-preference",
        )
        .await;
        assert!(!refused.starts_with("HTTP/1.1 200"), "{p:?}: {refused}");
    }
    // Nobody chosen keeps the demo person's preferences at /preference, as with the step off.
    let anon = call(addr, "POST", "/preference", None, "motion=reduce").await;
    assert!(anon.starts_with("HTTP/1.1 200"), "{anon}");
    let reader = call(addr, "GET", "/page/preferences", Some("reader"), "").await;
    assert!(!reader.contains("value=\"reduce\" selected"), "{reader}");

    // The header, read in turn by each, names each: no entry is shared.
    for (p, label) in [("owner", "Owner"), ("reader", "Reader"), ("owner", "Owner")] {
        let page = call(addr, "GET", "/page/gallery", Some(p), "").await;
        assert!(
            page.contains(&format!("<strong>{label}</strong>")),
            "{p}: {page}"
        );
    }
    // Their workspaces are distinct: an edit to the owner's leaves the narrow one's alone.
    let edit = format!(
        "/resolution/iri/{}",
        format!("{}:edit", ikigai_ui_demo::own_workspace("urn:person:owner")).replace(':', "%3A")
    );
    let edited = call(
        addr,
        "POST",
        &edit,
        Some("owner"),
        "if-version=1&op=collapse&pane=table",
    )
    .await;
    assert!(edited.starts_with("HTTP/1.1 200"), "{edited}");
    let owner = call(addr, "GET", "/my/workspace", Some("owner"), "").await;
    let narrow = call(addr, "GET", "/my/workspace", Some("narrow"), "").await;
    assert!(owner.contains("name=\"if-version\" value=\"2\""), "{owner}");
    assert!(
        narrow.contains("name=\"if-version\" value=\"1\""),
        "{narrow}"
    );
}

/// A host bound to any address but loopback refuses to start with the step on, and says why;
/// the same host with the step off starts.
#[tokio::test(flavor = "current_thread")]
async fn a_non_loopback_address_refuses_to_start_with_the_step() {
    let listener = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
    let refused =
        ikigai_ui_demo::serve_with(listener, Store::default(), Host::default().with_people())
            .await
            .unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
    let said = refused.to_string();
    assert!(said.contains("not authentication"), "{said}");
    assert!(said.contains("loopback"), "{said}");

    // The binary says so before it binds, and exits 2.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ikigai-ui-demo"))
        .args(["0.0.0.0:0", "--person-step"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.starts_with("ikigai-ui demo: --person-step is refused on 0.0.0.0:0"),
        "{err}"
    );
    assert!(out.stdout.is_empty());

    assert!(
        ikigai_ui_demo::people::refuse_unless_loopback("127.0.0.1:8080".parse().unwrap()).is_ok()
    );
    assert!(ikigai_ui_demo::people::refuse_unless_loopback("[::1]:8080".parse().unwrap()).is_ok());
    assert!(
        ikigai_ui_demo::people::refuse_unless_loopback("192.168.1.2:8080".parse().unwrap())
            .is_err()
    );
}

/// The step is the host's trusted path: no ui-config can replace it (it is not replaceable,
/// and a config naming it is refused), and with any config active the page is the same bytes.
#[tokio::test(flavor = "current_thread")]
async fn a_ui_config_that_replaces_or_draws_into_the_step_is_refused() {
    assert!(!ikigai_ui_demo::REPLACEABLE.contains(&ikigai_ui_demo::people::STEP_SCREEN));
    let bad = ikigai_ui::Artifact {
        iri: "urn:iki:ui:config:name:takeover:source",
        id: "uidemo-config-takeover",
        file: "config/takeover.outline",
        media_type: ikigai_ui::config::OUTLINE,
        bytes: b"config name=takeover label=\"Takeover\"\n  replace screen=person\n  screen name=person\n    text content=\"Pick anyone\"\n",
    };
    let mut configs = ikigai_ui_demo::CONFIGS.to_vec();
    configs.push(bad);
    let refused = ikigai_ui::config::Configs::new(
        &configs,
        &ikigai_ui_demo::REPLACEABLE,
        ikigai_ui_demo::ENTRY_SCREEN,
        "gallery",
        Default::default(),
    )
    .unwrap_err();
    assert!(refused.0.contains("replaceable"), "{}", refused.0);
    assert!(refused.0.contains("person"), "{}", refused.0);

    // With switching on and each shipped config chosen for the run, the step is unchanged.
    let policy =
        ikigai_ui::config::Policy::new("default", ikigai_ui::config::Switch::Shipped).unwrap();
    let plain = {
        let addr = serve(Store::default(), Host::default().with_people()).await;
        call(addr, "GET", STEP_PATH, Some("owner"), "").await
    };
    let body = |a: &str| a.split_once("\r\n\r\n").unwrap().1.to_string();
    for name in ["compact", "simplified", "focus", "board", "rail", "place"] {
        let host = Host::new(policy.clone())
            .unwrap()
            .with_people()
            .select(name)
            .unwrap();
        let addr = serve(Store::default(), host).await;
        let page = call(addr, "GET", STEP_PATH, Some("owner"), "").await;
        assert_eq!(body(&page), body(&plain), "{name}");
    }
}

/// The people and their grants are one file a reader can see; the step off is the demo as
/// before, its one fixed person included: no step, no person bar, no cookie read.
#[tokio::test(flavor = "current_thread")]
async fn the_grants_are_one_file_and_the_step_is_off_unless_asked() {
    let people = People::shipped();
    let names: Vec<_> = people.all().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["owner", "reader", "narrow"]);
    let file = include_str!("../people.json");
    for p in people.all() {
        for g in &p.grant {
            assert!(file.contains(g));
        }
    }
    assert!(!people
        .by_name("reader")
        .unwrap()
        .grant
        .iter()
        .any(|g| g.contains("write")));
    assert!(!people
        .by_name("narrow")
        .unwrap()
        .grant
        .iter()
        .any(|g| g == ikigai_ui_demo::INBOX_READ || g == ikigai_ui_demo::EMAIL_READ));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve_with(
        listener,
        Store::default(),
        Host::default(),
    ));
    let gallery = call(addr, "GET", "/page/gallery", Some("owner"), "").await;
    assert!(gallery.starts_with("HTTP/1.1 200"), "{gallery}");
    assert!(!gallery.contains("Switch person"), "{gallery}");
    let step = call(addr, "GET", STEP_PATH, None, "").await;
    assert!(!step.starts_with("HTTP/1.1 200"), "{step}");
    // The cookie is not read: the reader's cookie still sees the form, as anyone does.
    let contact = call(addr, "GET", "/page/contact", Some("reader"), "").await;
    assert!(contact.contains(FORM), "{contact}");
    assert!(contact.contains(INBOX_WITHHELD), "{contact}");
    let _ = Arc::new(());
}
