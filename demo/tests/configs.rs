//! The demo's four ui-configs (ledger #5204): both written forms read to one config, each
//! entry screen renders, switching through the door changes the one setting and the page, the
//! header links to the layout choice only when switching is allowed, and the flags and the
//! host's configuration pick the policy.

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{ArgRef, Capability, Iri, Request, Scope, Verb};
use ikigai_ui::config::{Policy, Switch};
use ikigai_ui::setting::{Source, Stack};
use ikigai_ui_demo::{Host, CONFIGS, CONFIG_SEXPRS, PERSON};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const NAMES: [&str; 4] = ["default", "compact", "simplified", "focus"];

fn shipped() -> Policy {
    Policy {
        default: "default".into(),
        switch: Switch::Shipped,
    }
}

#[test]
fn both_written_forms_read_to_one_config_for_every_shipped_config() {
    assert_eq!(CONFIGS.len(), 4);
    for (artifact, (name, sexpr)) in CONFIGS.iter().zip(CONFIG_SEXPRS) {
        let outline =
            ikigai_ui::config::parse(name, artifact.bytes, ikigai_ui::config::OUTLINE).unwrap();
        let datum =
            ikigai_ui::config::parse(name, sexpr.as_bytes(), ikigai_ui::config::SEXPR).unwrap();
        assert_eq!(outline.positionless(), datum.positionless(), "{name}");
    }
    // One of them carries a custom element of its own.
    let simplified =
        ikigai_ui::config::parse("simplified", CONFIGS[2].bytes, ikigai_ui::config::OUTLINE)
            .unwrap();
    assert_eq!(simplified.elements[0].name, "step");
}

fn page(kernel: &ikigai_core::Kernel, name: &str, scope: Scope) -> String {
    let iri = format!("{}page:{name}", ikigai_ui_demo::BASE);
    let cap = Capability::scoped([ikigai_ui_demo::CONTACT_WRITE]);
    let rep = block_on(kernel.issue_in(
        Request::new(Verb::Source, Iri::parse(&iri).unwrap()),
        &cap,
        scope,
    ))
    .unwrap_or_else(|e| panic!("{name}: {e}"));
    String::from_utf8(rep.bytes).unwrap()
}

fn in_config(c: &str) -> Scope {
    Stack::new()
        .set(Source::Request, "config", c)
        .unwrap()
        .scope(&format!("urn:iki:uidemo:space:test:{c}"))
        .unwrap()
}

#[test]
fn each_config_s_entry_and_contact_screens_render() {
    let host = Host::new(shipped()).unwrap();
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root_with(Arc::default(), &host));
    let default_home = page(&kernel, "home", in_config("default"));
    assert!(default_home.contains("Gallery"), "{default_home}");
    let compact = page(&kernel, "home", in_config("compact"));
    assert!(compact.contains("href=\"/page/contact\""), "{compact}");
    let simplified = page(&kernel, "home", in_config("simplified"));
    assert!(simplified.contains("Step 1 of 2"), "{simplified}");
    assert!(
        simplified.contains("What do you want to do?"),
        "{simplified}"
    );
    let focus = page(&kernel, "home", in_config("focus"));
    assert!(focus.contains("data-ui-form"), "the one task: {focus}");
    assert!(!focus.contains("Step "), "no counters: {focus}");
    // `compact`, `simplified` and `focus` replace the contact screen (marked replaceable):
    // the inbox panel is gone; `default` keeps the host's own.
    let withheld = ikigai_ui_demo::INBOX_WITHHELD;
    assert!(page(&kernel, "contact", in_config("default")).contains(withheld));
    for c in ["compact", "simplified", "focus"] {
        let contact = page(&kernel, "contact", in_config(c));
        assert!(!contact.contains(withheld), "{c}: {contact}");
        assert!(contact.contains("data-ui-form"), "{c}: {contact}");
    }
    assert!(page(&kernel, "contact", in_config("simplified")).contains("Step 2 of 2"));
}

#[test]
fn an_unknown_operator_default_stops_the_host_in_words() {
    let err = Host::new(Policy {
        default: "sepia".into(),
        switch: Switch::Off,
    })
    .unwrap_err();
    assert_eq!(
        err.0,
        "the default ui-config `sepia` does not load: this host ships no config by that name \
         (it ships: compact, default, focus, simplified)"
    );
}

#[test]
fn the_flags_and_the_host_configuration_pick_the_policy() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let (p, rest) = ikigai_ui_demo::policy_from_args(args(&[
        "127.0.0.1:0",
        "--config-default",
        "focus",
        "--config-switch=shipped",
    ]))
    .unwrap();
    assert_eq!(
        p,
        Policy {
            default: "focus".into(),
            switch: Switch::Shipped
        }
    );
    assert_eq!(rest, ["127.0.0.1:0"]);
    let file = std::env::temp_dir().join(format!("uidemo-config-{}.toml", std::process::id()));
    std::fs::write(
        &file,
        "[ui.config]\ndefault = \"simplified\"\nswitch = \"off\"\n",
    )
    .unwrap();
    let (p, _) = ikigai_ui_demo::policy_from_args(args(&[
        "--config-file",
        file.to_str().unwrap(),
        "--config-switch",
        "shipped",
    ]))
    .unwrap();
    assert_eq!(
        p,
        Policy {
            default: "simplified".into(),
            switch: Switch::Shipped
        },
        "a flag over the file"
    );
    std::fs::remove_file(&file).unwrap();
    assert!(ikigai_ui_demo::policy_from_args(args(&["--config-switch", "any"])).is_err());
}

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

/// Switching through the door: the header links to the preferences screen, whose one form
/// carries the layout choice beside every other preference; saving it changes the one
/// setting, the entry page follows, and the person's other preferences stay.
#[tokio::test(flavor = "current_thread")]
async fn switching_through_the_door_changes_the_entry_page() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let host = Host::new(shipped()).unwrap();
    let prefs = host.preferences.clone();
    tokio::spawn(ikigai_ui_demo::serve_with(listener, Arc::default(), host));

    let root = call(addr, "GET", "/", "").await;
    assert!(root.starts_with("HTTP/1.1 200"), "{root}");
    assert!(root.contains("<title>Home</title>"), "{root}");
    assert!(
        root.contains(ikigai_ui_demo::LAYOUT_LINK),
        "the header link: {root}"
    );

    let screen = call(addr, "GET", "/page/preferences", "").await;
    assert!(screen.contains(">Layout<"), "{screen}");
    assert_eq!(screen.matches(" data-ui-form ").count(), 1, "one form");
    for name in NAMES {
        assert!(
            screen.contains(&format!("<option value=\"{name}\"")),
            "{name}"
        );
    }
    let saved = call(
        addr,
        "POST",
        "/preference",
        "motion=reduce&config=simplified",
    )
    .await;
    assert!(saved.starts_with("HTTP/1.1 200"), "{saved}");
    let root = call(addr, "GET", "/", "").await;
    assert!(root.contains("Step 1 of 2"), "the page follows: {root}");
    let pairs = prefs.of(PERSON);
    assert_eq!(pairs.get("motion").map(String::as_str), Some("reduce"));
    assert_eq!(pairs.get("config").map(String::as_str), Some("simplified"));

    let refused = call(addr, "POST", "/preference", "config=sepia").await;
    assert!(!refused.starts_with("HTTP/1.1 200"), "{refused}");
    assert!(!refused.contains("sepia"), "never echoed: {refused}");
}

/// With switching off the header has no layout link and the preferences screen no layout.
#[test]
fn switch_off_has_no_chooser() {
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root_with(
        Arc::default(),
        &Host::new(Policy::default()).unwrap(),
    ));
    let gallery = page(&kernel, "gallery", Scope::empty());
    assert!(!gallery.contains(ikigai_ui_demo::LAYOUT_LINK));
    let prefs = page(&kernel, "preferences", Scope::empty());
    assert!(!prefs.contains(">Layout<"), "{prefs}");
    // A body naming `config` is refused, as any name a person does not set.
    let r = Request::new(
        Verb::Sink,
        Iri::parse(ikigai_ui::preference::name(PERSON).unwrap()).unwrap(),
    )
    .with_arg("content", ArgRef::Inline(b"config focus".to_vec()));
    let refused = block_on(kernel.issue(r, &Capability::root())).unwrap_err();
    assert!(!refused.to_string().contains("focus"), "{refused}");
}
