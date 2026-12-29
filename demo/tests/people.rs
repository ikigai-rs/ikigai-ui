//! The "choose a demo person" step (ledger #5205), end to end through a loopback door: three
//! people with different grants, each request composed under the chosen person's capability,
//! resolved per request from the cookie. A demonstration, not authentication.

use ikigai_core::{Iri, Request, Verb};
use ikigai_ui_demo::people::{People, COOKIE, NOTICE, STEP_PATH, TITLE};
use ikigai_ui_demo::{Host, Store, FORM_WITHHELD, INBOX_WITHHELD};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// One request; `person` the cookie's value, if any. HX-Request so a write answers in place.
/// A write carries this door's own `Origin`, as a browser sends it from the door's own page.
async fn call(
    addr: std::net::SocketAddr,
    method: &str,
    target: &str,
    person: Option<&str>,
    body: &str,
) -> String {
    let origin = if method == "GET" {
        String::new()
    } else {
        format!("Origin: http://{addr}\r\n")
    };
    send(
        addr,
        method,
        target,
        person,
        &format!("Host: {addr}\r\nHX-Request: true\r\n{origin}"),
        body,
    )
    .await
}

/// One request with exactly the `headers` given (each ending in CRLF) beside the cookie.
async fn send(
    addr: std::net::SocketAddr,
    method: &str,
    target: &str,
    person: Option<&str>,
    headers: &str,
    body: &str,
) -> String {
    let cookie = person
        .map(|p| format!("Cookie: theme=x; {COOKIE}={p}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "{method} {target} HTTP/1.1\r\n{headers}{cookie}\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    // A test that would otherwise hang (a door that never answers) fails instead.
    tokio::time::timeout(LIMIT, stream.read_to_string(&mut answer))
        .await
        .expect("the door answers in time")
        .unwrap();
    answer
}

/// How long any one step of these tests may take.
const LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// `iri`, as a door path that resolves it.
fn resolution(iri: &str) -> String {
    format!("/resolution/iri/{}", iri.replace(':', "%3A"))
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
    let edit = resolution(&format!(
        "{}:edit",
        ikigai_ui_demo::own_workspace("urn:person:reader")
    ));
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
            // The value the owner saved above: only who posts it differs.
            "motion=reduce",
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
    let edit = resolution(&format!(
        "{}:edit",
        ikigai_ui_demo::own_workspace("urn:person:owner")
    ));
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
    // A door that wrongly starts serves until it fails: the limit turns that into a failure.
    let refused = tokio::time::timeout(
        LIMIT,
        ikigai_ui_demo::serve_with(listener, Store::default(), Host::default().with_people()),
    )
    .await
    .expect("a non-loopback door with the step refuses at once, never serves")
    .unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::PermissionDenied);
    let said = refused.to_string();
    assert!(said.contains("not authentication"), "{said}");
    assert!(said.contains("loopback"), "{said}");

    // The binary says so before it binds, and exits 2.
    let out = tokio::time::timeout(
        LIMIT,
        tokio::process::Command::new(env!("CARGO_BIN_EXE_ikigai-ui-demo"))
            .args(["0.0.0.0:0", "--person-step"])
            .kill_on_drop(true)
            .output(),
    )
    .await
    .expect("the binary refuses at once, never serves")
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
}

/// The native demo serves its web door itself, under its one fixed person: the step's checks
/// would never run there, so the function it reads its arguments with refuses the option, in
/// words. The web demo's reader still takes it.
#[test]
fn the_native_demo_refuses_the_step() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for given in [
        args(&["--person-step"]),
        args(&["127.0.0.1:8080", "--person-step"]),
        args(&["0.0.0.0:8095", "auto", "--person-step"]),
    ] {
        let refused = ikigai_ui_demo::native_command_from_args(given.clone()).unwrap_err();
        assert_eq!(refused, ikigai_ui_demo::NATIVE_PERSON_STEP, "{given:?}");
        assert!(refused.contains("web demo only"), "{refused}");
        assert!(
            ikigai_ui_demo::command_from_args(given)
                .unwrap()
                .person_step
        );
    }
    let plain = ikigai_ui_demo::native_command_from_args(args(&["127.0.0.1:8080"])).unwrap();
    assert!(!plain.person_step);
    assert_eq!(plain.rest, ["127.0.0.1:8080"]);
}

/// Each person who may write their own workspace edits and reverts it under their OWN write,
/// and saves a copy into their OWN partition: the narrow person, who holds no other workspace
/// write, included. The reader, who holds none, is refused each, and offered none.
#[tokio::test(flavor = "current_thread")]
async fn a_person_edits_reverts_and_copies_in_their_own_partition() {
    let (addr, _) = stepped().await;
    let narrow = ikigai_ui_demo::own_workspace("urn:person:narrow");
    let owner = ikigai_ui_demo::own_workspace("urn:person:owner");

    // The narrow person's page offers every write control.
    let page = call(addr, "GET", "/my/workspace", Some("narrow"), "").await;
    assert!(!page.contains(WRITE_OFF), "{page}");
    assert!(page.contains("Save as a new workspace"), "{page}");

    let edited = call(
        addr,
        "POST",
        &resolution(&format!("{narrow}:edit")),
        Some("narrow"),
        "if-version=1&op=collapse&pane=table",
    )
    .await;
    assert!(edited.starts_with("HTTP/1.1 200"), "{edited}");
    let reverted = call(
        addr,
        "POST",
        &resolution(&format!("{narrow}:revert")),
        Some("narrow"),
        "if-version=2&to-version=1",
    )
    .await;
    assert!(reverted.starts_with("HTTP/1.1 200"), "{reverted}");
    let page = call(addr, "GET", "/my/workspace", Some("narrow"), "").await;
    assert!(page.contains("name=\"if-version\" value=\"3\""), "{page}");

    // A copy of their own, and of the owner's (which anyone may read), lands in theirs.
    let mine = "urn:iki:ui:workspace:person:urn:person:narrow:name:";
    for (from, label) in [(&narrow, "Mine"), (&owner, "Theirs")] {
        let copied = call(
            addr,
            "POST",
            &resolution(&format!("{from}:copy")),
            Some("narrow"),
            &format!("label={label}"),
        )
        .await;
        assert!(copied.starts_with("HTTP/1.1 200"), "{from}: {copied}");
        let at = copied
            .find(mine)
            .expect("the copy is in narrow's partition");
        let copy = &copied[at..at + copied[at..].find(['"', '<', '&']).unwrap()];
        let read = call(addr, "GET", &resolution(copy), Some("narrow"), "").await;
        assert!(read.starts_with("HTTP/1.1 200"), "{copy}: {read}");
        assert!(read.contains(label), "{copy}: {read}");
        assert!(!copied.contains("urn:person:owner:name:theirs"), "{copied}");
    }

    // The reader may write no workspace: each write is refused, and none is offered.
    let page = call(addr, "GET", "/my/workspace", Some("reader"), "").await;
    assert!(page.contains(WRITE_OFF), "{page}");
    assert!(!page.contains("Save as a new workspace"), "{page}");
    let reader = ikigai_ui_demo::own_workspace("urn:person:reader");
    for (target, body) in [
        (
            format!("{reader}:edit"),
            "if-version=1&op=collapse&pane=table",
        ),
        (format!("{reader}:revert"), "if-version=1&to-version=1"),
        (format!("{reader}:copy"), "label=R"),
        (format!("{owner}:copy"), "label=R"),
    ] {
        let refused = call(addr, "POST", &resolution(&target), Some("reader"), body).await;
        assert!(refused.starts_with("HTTP/1.1 403"), "{target}: {refused}");
    }
    // And the narrow person may not write the owner's.
    let refused = call(
        addr,
        "POST",
        &resolution(&format!("{owner}:edit")),
        Some("narrow"),
        "if-version=1&op=collapse&pane=table",
    )
    .await;
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
}

/// The owner may read everything the demo has, the kernel debugger included: every one of its
/// panes has content. For the reader, the narrow person and nobody, the five panes that need
/// `urn:cap:kernel:inspect` are withheld, as before.
#[tokio::test(flavor = "current_thread")]
async fn the_owner_alone_reads_the_kernel_debugger() {
    let (addr, _) = stepped().await;
    let people = People::shipped();
    for p in people.all() {
        let inspect = p.grant.iter().any(|g| g == "urn:cap:kernel:inspect");
        assert_eq!(inspect, p.name == "owner", "{}", p.name);
    }
    for (person, withheld) in [
        (Some("owner"), 0),
        (Some("reader"), 5),
        (Some("narrow"), 5),
        (None, 5),
    ] {
        let viewer = person
            .map(|p| format!("urn:person:{p}"))
            .unwrap_or(ikigai_ui_demo::PERSON.to_string());
        let debug = ikigai_ui_demo::own_debug_workspace(&viewer);
        // The gallery opens the viewer's own debugger and workspace.
        let gallery = call(addr, "GET", "/page/gallery", person, "").await;
        assert!(
            gallery.contains(&format!(
                "<a href=\"/workspace/{debug}\">Kernel debugger</a>"
            )),
            "{person:?}: {gallery}"
        );
        let page = call(addr, "GET", &format!("/workspace/{debug}"), person, "").await;
        assert!(page.starts_with("HTTP/1.1 200"), "{person:?}: {page}");
        assert_eq!(
            page.matches(": withheld.").count(),
            withheld,
            "{person:?}: {page}"
        );
    }
}

/// With a person chosen, "Workspace" opens that person's own, on the gallery and on the
/// "Go to" page; nobody chosen opens the demo person's, as before.
#[tokio::test(flavor = "current_thread")]
async fn workspace_links_open_the_viewers_own() {
    let (addr, _) = stepped().await;
    for person in [Some("owner"), Some("reader"), Some("narrow"), None] {
        let viewer = person
            .map(|p| format!("urn:person:{p}"))
            .unwrap_or(ikigai_ui_demo::PERSON.to_string());
        let own = format!(
            "<a href=\"/workspace/{}\">Workspace</a>",
            ikigai_ui_demo::own_workspace(&viewer)
        );
        let gallery = call(addr, "GET", "/page/gallery", person, "").await;
        assert!(gallery.contains(&own), "{person:?}: {gallery}");
        let goto = call(addr, "GET", "/goto?q=nowhere", person, "").await;
        assert!(goto.contains(&own), "{person:?}: {goto}");
        if person.is_some() {
            assert!(
                !gallery.contains(ikigai_ui_demo::WORKSPACE_PATH),
                "{gallery}"
            );
            assert!(!goto.contains(ikigai_ui_demo::WORKSPACE_PATH), "{goto}");
            assert!(
                !gallery.contains(ikigai_ui_demo::DEBUG_WORKSPACE),
                "{gallery}"
            );
        }
    }
}

/// Another website cannot choose the person, nor write anything else at the door: a write
/// whose `Origin` (or, without one, `Sec-Fetch-Site`) is not this door is refused, and sets no
/// cookie. The form on the door's own page, posted without script, still works.
#[tokio::test(flavor = "current_thread")]
async fn a_write_from_another_site_is_refused() {
    let (addr, _) = stepped().await;
    let host = format!("Host: {addr}\r\n");
    for (headers, person) in [
        (format!("{host}Origin: http://evil.example\r\n"), None),
        (format!("{host}Origin: null\r\n"), None),
        (
            format!("{host}Origin: http://localhost:1\r\n"),
            Some("reader"),
        ),
        (format!("{host}Sec-Fetch-Site: cross-site\r\n"), None),
        (
            format!("{host}Sec-Fetch-Site: same-site\r\n"),
            Some("reader"),
        ),
        // A cookie without Origin or Sec-Fetch-Site: no current browser sends that.
        (host.clone(), Some("reader")),
    ] {
        let refused = send(addr, "POST", STEP_PATH, person, &headers, "person=owner").await;
        assert!(refused.starts_with("HTTP/1.1 403"), "{headers}: {refused}");
        assert!(header(&refused, "set-cookie").is_none(), "{refused}");
        // Nor any other write: the owner's own preference, posted from elsewhere.
        let refused = send(
            addr,
            "POST",
            "/preference/person/urn:person:owner",
            Some("owner"),
            &headers,
            "motion=reduce",
        )
        .await;
        assert!(refused.starts_with("HTTP/1.1 403"), "{headers}: {refused}");
    }
    // An opaque origin is refused even beside `Sec-Fetch-Site: same-origin`. A browser sends
    // `Origin: null` on a form post under `Referrer-Policy: no-referrer`, the door's default,
    // so with the step on every page says `same-origin`, under which it names this door.
    let opaque = send(
        addr,
        "POST",
        STEP_PATH,
        None,
        &format!("{host}Origin: null\r\nSec-Fetch-Site: same-origin\r\n"),
        "person=owner",
    )
    .await;
    assert!(opaque.starts_with("HTTP/1.1 403"), "{opaque}");
    for target in [STEP_PATH, "/page/gallery", "/my/workspace"] {
        let page = call(addr, "GET", target, Some("narrow"), "").await;
        assert_eq!(
            header(&page, "referrer-policy"),
            Some(ikigai_ui_demo::people::door::REFERRER_POLICY),
            "{target}"
        );
    }
    let refused = send(
        addr,
        "POST",
        STEP_PATH,
        None,
        &format!("{host}Origin: http://evil.example\r\n"),
        "person=owner",
    )
    .await;
    assert_eq!(header(&refused, "referrer-policy"), Some("same-origin"));
    // The form without script, from the door's own page: each of its names, and the browser's
    // own `Sec-Fetch-Site` alone.
    for origin in [
        format!("Origin: http://{addr}\r\n"),
        format!("Origin: http://localhost:{}\r\n", addr.port()),
        "Sec-Fetch-Site: same-origin\r\n".to_string(),
    ] {
        let chosen = send(
            addr,
            "POST",
            STEP_PATH,
            Some("reader"),
            &format!("{host}{origin}"),
            "person=narrow",
        )
        .await;
        assert!(chosen.starts_with("HTTP/1.1 303"), "{origin}: {chosen}");
        assert_eq!(header(&chosen, "location"), Some("/"));
        assert!(
            header(&chosen, "set-cookie").is_some_and(|c| c.starts_with("uidemo-person=narrow;")),
            "{chosen}"
        );
    }
}

/// With the step on, the door answers only to its own loopback names with its port: a page
/// that points another name at this computer reads nothing and chooses nobody. With the step
/// off, nothing changes.
#[tokio::test(flavor = "current_thread")]
async fn the_door_answers_only_to_its_own_loopback_names() {
    let (addr, _) = stepped().await;
    let port = addr.port();
    for host in [
        format!("evil.example:{port}"),
        "evil.example".to_string(),
        format!("127.0.0.1:{}", port.wrapping_add(1)),
        format!("localhost.evil.example:{port}"),
        String::new(),
    ] {
        let headers = format!("Host: {host}\r\n");
        let read = send(addr, "GET", "/page/contact", Some("owner"), &headers, "").await;
        assert!(read.starts_with("HTTP/1.1 421"), "{host}: {read}");
        assert!(read.ends_with(ikigai_ui_demo::people::WRONG_HOST), "{read}");
        assert!(!read.contains("Ada"), "{read}");
        let record = send(
            addr,
            "GET",
            "/resolution/iri/urn:iki:uidemo:submission",
            Some("owner"),
            &headers,
            "",
        )
        .await;
        assert!(record.starts_with("HTTP/1.1 421"), "{host}: {record}");
        let chose = send(
            addr,
            "POST",
            STEP_PATH,
            None,
            &format!("{headers}Origin: http://{host}\r\n"),
            "person=owner",
        )
        .await;
        assert!(chose.starts_with("HTTP/1.1 421"), "{host}: {chose}");
        assert!(header(&chose, "set-cookie").is_none(), "{chose}");
    }
    // Two Host headers are refused too.
    let two = send(
        addr,
        "GET",
        "/page/gallery",
        None,
        &format!("Host: {addr}\r\nHost: evil.example\r\n"),
        "",
    )
    .await;
    assert!(two.starts_with("HTTP/1.1 4"), "{two}");
    for host in [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("LOCALHOST:{port}"),
        format!("[::1]:{port}"),
    ] {
        let read = send(
            addr,
            "GET",
            "/page/contact",
            Some("owner"),
            &format!("Host: {host}\r\n"),
            "",
        )
        .await;
        assert!(read.starts_with("HTTP/1.1 200"), "{host}: {read}");
        assert!(read.contains(INBOX), "{host}: {read}");
    }
    assert_eq!(
        ikigai_ui_demo::people::hosts(80),
        [
            "127.0.0.1:80",
            "127.0.0.1",
            "[::1]:80",
            "[::1]",
            "localhost:80",
            "localhost"
        ]
    );

    // The step off: any Host is answered, as on main.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let off = listener.local_addr().unwrap();
    tokio::spawn(ikigai_ui_demo::serve_with(
        listener,
        Store::default(),
        Host::default(),
    ));
    let page = send(
        off,
        "GET",
        "/page/gallery",
        None,
        &format!("Host: evil.example:{}\r\n", off.port()),
        "",
    )
    .await;
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert_eq!(header(&page, "referrer-policy"), Some("no-referrer"));
}

/// The cookie is read only from a loopback peer: the same request from any other address is
/// nobody chosen.
#[test]
fn the_cookie_is_read_only_from_a_loopback_peer() {
    let people = People::shipped();
    let request = |peer: Option<&str>| ikigai_web::HttpRequest {
        method: "GET".into(),
        path: "/page/contact".into(),
        raw_target: "/page/contact".into(),
        query: vec![],
        headers: vec![("cookie".into(), format!("theme=x; {COOKIE}=owner"))],
        body: vec![],
        peer: peer.map(|p| p.parse().unwrap()),
    };
    for loopback in ["127.0.0.1", "::1", "127.0.0.2"] {
        let chosen = people.chosen(&request(Some(loopback)));
        assert_eq!(chosen.map(|p| p.name.as_str()), Some("owner"), "{loopback}");
    }
    for elsewhere in [Some("192.168.1.2"), Some("10.0.0.1"), Some("::2"), None] {
        assert!(
            people.chosen(&request(elsewhere)).is_none(),
            "{elsewhere:?}"
        );
        let cap = (people.cap_fn())(&request(elsewhere));
        assert!(!cap.satisfies(ikigai_ui_demo::INBOX_READ), "{elsewhere:?}");
        assert!((people.principal_fn())(&request(elsewhere)).is_none());
    }
}

/// A person's label and summary are text, escaped wherever the host draws them: the step's
/// page and the header's person bar.
#[test]
fn labels_are_escaped() {
    let people = People::parse(
        r#"{"person": [{"name": "odd", "label": "<b>Odd</b> & \"co\"", "iri": "urn:person:odd",
            "summary": "<script>alert(1)</script>", "grant": []}]}"#,
    )
    .unwrap();
    let odd = people.by_name("odd");
    for page in [
        people.page(odd, "auto"),
        people.page(None, "auto"),
        ikigai_ui_demo::person_bar(odd),
    ] {
        assert!(!page.contains("<b>Odd"), "{page}");
        assert!(!page.contains("<script>"), "{page}");
    }
    let page = people.page(odd, "auto");
    assert!(
        page.contains("&lt;b&gt;Odd&lt;/b&gt; &amp; &quot;co&quot;"),
        "{page}"
    );
    assert!(
        page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
        "{page}"
    );
    assert!(ikigai_ui_demo::person_bar(odd).contains("<strong>&lt;b&gt;Odd"));
}

/// The `config` setting resolves for the viewer: a ui-config one person chooses is theirs
/// alone, and nobody chosen keeps the demo person's.
#[tokio::test(flavor = "current_thread")]
async fn the_config_setting_is_the_viewers_own() {
    let policy =
        ikigai_ui::config::Policy::new("default", ikigai_ui::config::Switch::Shipped).unwrap();
    let host = Host::new(policy).unwrap().with_people();
    let addr = serve(Store::default(), host).await;
    let setting = resolution(&format!(
        "{}{}",
        ikigai_ui::setting::PREFIX,
        ikigai_ui::setting::CONFIG
    ));
    let read = |person| {
        let setting = setting.clone();
        async move {
            let answer = call(addr, "GET", &setting, person, "").await;
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
            answer.split_once("\r\n\r\n").unwrap().1.to_string()
        }
    };
    for p in [Some("owner"), Some("narrow"), None] {
        assert_eq!(read(p).await, "default", "{p:?}");
    }
    let saved = call(
        addr,
        "POST",
        "/preference/person/urn:person:narrow",
        Some("narrow"),
        "config=compact",
    )
    .await;
    assert!(saved.starts_with("HTTP/1.1 200"), "{saved}");
    assert_eq!(read(Some("narrow")).await, "compact");
    for p in [Some("owner"), Some("reader"), None] {
        assert_eq!(read(p).await, "default", "{p:?}");
    }
}

/// A copy needs the viewer's OWN write, not any workspace write: a person who holds only the
/// demo person's write may change that workspace, and may not copy it into their own partition.
#[tokio::test(flavor = "current_thread")]
async fn a_copy_needs_the_viewers_own_write() {
    let people = People::parse(&format!(
        r#"{{"person": [{{"name": "stranger", "label": "Stranger", "iri": "urn:person:stranger",
            "summary": "Holds the demo person's write, not their own.",
            "grant": ["{}"]}}]}}"#,
        ikigai_ui_demo::WORKSPACE_WRITE
    ))
    .unwrap();
    let host = Host {
        people: Some(people),
        ..Host::default()
    };
    let addr = serve(Store::default(), host).await;
    let copy = resolution(&format!("{}:copy", ikigai_ui_demo::WORKSPACE));
    let refused = call(addr, "POST", &copy, Some("stranger"), "label=Mine").await;
    assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    assert!(refused.contains("your own partition"), "{refused}");
    let mine = ikigai_ui::workspace::name("urn:person:stranger", "mine").unwrap();
    let read = call(addr, "GET", &resolution(&mine), Some("stranger"), "").await;
    assert!(read.starts_with("HTTP/1.1 404"), "{read}");
    // The workspace they may write, they may change.
    let edit = resolution(&format!("{}:edit", ikigai_ui_demo::WORKSPACE));
    let edited = call(
        addr,
        "POST",
        &edit,
        Some("stranger"),
        "if-version=1&op=collapse&pane=table",
    )
    .await;
    assert!(edited.starts_with("HTTP/1.1 200"), "{edited}");
}
