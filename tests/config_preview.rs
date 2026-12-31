//! Previews of a ui-config under a named grant set (ledger #5534): a caller with the exact set,
//! with more, with less and with a different set of the same size; a broad grant; what the set
//! may not read is absent even when the caller may read it; nothing in a preview can be sent;
//! one set's cached answer is never served for another.
mod common;

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{Capability, EndpointSpace, Error, Iri, Kernel, Request, Scope, Verb};
use ikigai_ui::config::{self, Configs, GrantSet, Policy, Switch};
use ikigai_ui::model::{self, Node, Value};
use ikigai_ui::Artifact;

const DIR: &str = "urn:iki:ui:dir:";
const A: &str = "urn:cap:test:a";
const B: &str = "urn:cap:test:b";
const C: &str = "urn:cap:test:c";
const SECRET: &str = "urn:iki:test:secret";

const PLAIN: &str = "config name=plain label=\"Plain\"\n";
/// Its home holds a form; its `ledger` screen names a resource only `B` may read.
const PEEK: &str = "\
config name=peek label=\"Peek\"
  screen name=home
    group label=\"Peek home\"
      heading content=\"Peek\" level=2
      form label=\"Send a note\" action=\"/note\" description=\"Writes a note.\"
        field name=body label=\"Note\"
        button label=\"Send\"
  screen name=ledger
    group label=\"Peek ledger\"
      urn:iki:test:secret
";

fn artifact(name: &'static str, bytes: &'static str) -> Artifact {
    let iri: &'static str = Box::leak(format!("{}{name}:source", config::PREFIX).into_boxed_str());
    let file: &'static str = Box::leak(format!("config/{name}.outline").into_boxed_str());
    Artifact {
        iri,
        id: "test-config",
        file,
        media_type: config::OUTLINE,
        bytes: bytes.as_bytes(),
    }
}

fn sets() -> Vec<GrantSet> {
    vec![
        GrantSet::new("reader", "Reader", &[A]).unwrap(),
        GrantSet::new("editor", "Editor", &[A, B]).unwrap(),
        GrantSet::new("other", "Other", &[A, C]).unwrap(),
        GrantSet::new("files", "Files", &["urn:cap:fs:read:/notes"]).unwrap(),
    ]
}

fn configs(grants: bool) -> Configs {
    let c = Configs::new(
        &[artifact("plain", PLAIN), artifact("peek", PEEK)],
        &["about"],
        "home",
        "plain-home",
        Policy::new("plain", Switch::Shipped).unwrap(),
    )
    .unwrap();
    if grants {
        c.grants(sets()).unwrap()
    } else {
        c
    }
}

fn kernel(configs: &Configs) -> Kernel {
    let secret = EndpointSpace::new().bind(
        ikigai_core::Exact::new(SECRET),
        ikigai_core::FnEndpoint::new("secret", |_: &ikigai_core::Invocation<'_>| {
            Ok(ikigai_core::Representation::new(
                ikigai_core::ReprType::new(model::MEDIA_TYPE),
                serde_json::json!({"kind": "text", "properties": {"content": "The secret"}})
                    .to_string()
                    .into_bytes(),
            )
            .cacheable())
        })
        .with_description(
            ikigai_core::Description::new("secret").action(
                ikigai_core::ActionSpec::new(Verb::Source)
                    .summary("a secret")
                    .requires(B),
            ),
        ),
    );
    common::host_with(
        None,
        vec![
            Arc::new(configs.space(DIR).unwrap()),
            Arc::new(secret),
            Arc::new(ikigai_ui::screen::screens()),
        ],
    )
}

fn read(kernel: &Kernel, iri: &str, cap: &Capability) -> Result<Vec<u8>, Error> {
    let r = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    block_on(kernel.issue_in(r, cap, Scope::empty())).map(|r| r.bytes)
}

fn preview(kernel: &Kernel, set: &str, cap: &Capability) -> Result<Node, Error> {
    let bytes = read(
        kernel,
        &format!("{}peek{}{set}", config::PREFIX, config::PREVIEW),
        cap,
    )?;
    Ok(model::parse(&bytes).unwrap())
}

fn text_of(node: &Node) -> String {
    serde_json::to_string(node).unwrap()
}

fn kinds(node: &Node, out: &mut Vec<String>) {
    out.push(node.kind.clone());
    for c in &node.children {
        kinds(c, out);
    }
}

fn content(node: &Node) -> String {
    match node.properties.get("content") {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

fn denied(r: Result<Node, Error>) -> String {
    match r {
        Err(Error::Denied(d)) => d.to_string(),
        other => panic!("not refused as Denied: {other:?}"),
    }
}

#[test]
fn a_caller_with_the_exact_set_sees_the_preview_its_line_first() {
    let kernel = kernel(&configs(true));
    let node = preview(&kernel, "reader", &Capability::scoped([A])).unwrap();
    // The line comes first, a level-1 heading naming the config and the set, then the sentence.
    let first = &node.children[0];
    assert_eq!(first.kind, "heading");
    assert_eq!(
        content(first),
        "Preview: the layout Peek as Reader would see it"
    );
    assert_eq!(first.properties.get("level"), Some(&Value::Number(1)));
    assert!(content(&node.children[1]).contains("grant set `reader`"));
    assert!(content(&node.children[1]).contains("nothing in it can be sent"));
    assert!(text_of(&node).contains("Peek home"));
}

#[test]
fn a_caller_with_more_sees_only_what_the_set_may_read() {
    let kernel = kernel(&configs(true));
    let more = Capability::scoped([A, B, C]);
    // The caller may read the ledger screen and its secret...
    let own = read(
        &kernel,
        "urn:iki:ui:config:name:peek:screen:name:ledger",
        &more,
    )
    .unwrap();
    assert!(String::from_utf8_lossy(&own).contains("The secret"));
    // ...but under `reader` (no `B`) it is absent: no screen, no value, no label.
    let node = preview(&kernel, "reader", &more).unwrap();
    let text = text_of(&node);
    assert!(!text.contains("The secret"), "{text}");
    assert!(!text.contains("Peek ledger"), "{text}");
    assert!(!text.contains("Screen: ledger"), "{text}");
    assert!(text.contains("Peek home"), "{text}");
    // Under `editor`, which holds `B`, it is there.
    let node = preview(&kernel, "editor", &more).unwrap();
    assert!(text_of(&node).contains("The secret"));
    // Root holds every set.
    assert!(preview(&kernel, "editor", &Capability::root()).is_ok());
}

#[test]
fn a_caller_with_less_is_refused() {
    let kernel = kernel(&configs(true));
    let why = denied(preview(&kernel, "editor", &Capability::scoped([A])));
    assert!(why.contains("lacks 1 of them"), "{why}");
    // The refusal does not name the grant it lacks.
    assert!(!why.contains(B), "{why}");
    denied(preview(&kernel, "reader", &Capability::scoped([B])));
    denied(preview(
        &kernel,
        "reader",
        &Capability::scoped(Vec::<String>::new()),
    ));
}

#[test]
fn a_caller_with_a_different_set_of_the_same_size_is_refused() {
    let kernel = kernel(&configs(true));
    // {A, B} against `other` = {A, C}: as many grants, not the same ones.
    let why = denied(preview(&kernel, "other", &Capability::scoped([A, B])));
    assert!(why.contains("lacks 1 of them"), "{why}");
    assert!(preview(&kernel, "other", &Capability::scoped([A, C])).is_ok());
}

/// A broad grant (a path prefix ikigai-fs reads as covering the set's narrower path, or a
/// family form) is not counted: attenuation would drop the set's grant, so the preview is
/// refused rather than showing less than it says.
#[test]
fn a_broad_grant_is_not_counted_as_holding_a_narrower_one() {
    let kernel = kernel(&configs(true));
    let broad = Capability::scoped(["urn:cap:fs:read:/"]);
    let why = denied(preview(&kernel, "files", &broad));
    assert!(why.contains("broader grant"), "{why}");
    denied(preview(
        &kernel,
        "files",
        &Capability::scoped(["urn:cap:fs:read:*"]),
    ));
    // Attenuation is the same rule: the broad grant does not survive narrowing to the set's.
    assert!(!broad
        .attenuate(["urn:cap:fs:read:/notes"])
        .allows("urn:cap:fs:read:/notes"));
    // The exact grant is held.
    assert!(preview(
        &kernel,
        "files",
        &Capability::scoped(["urn:cap:fs:read:/", "urn:cap:fs:read:/notes"])
    )
    .is_ok());
}

#[test]
fn nothing_in_a_preview_can_be_sent() {
    let kernel = kernel(&configs(true));
    let node = preview(&kernel, "editor", &Capability::root()).unwrap();
    let mut all = Vec::new();
    kinds(&node, &mut all);
    assert!(!all.iter().any(|k| k == "form"), "{all:?}");
    assert!(!all.iter().any(|k| k == "button"), "{all:?}");
    let text = text_of(&node);
    assert!(!text.contains("/note"), "the form's action is gone: {text}");
    // The form shows: its label, a note that it cannot be sent, its description, its field.
    assert!(text.contains("Send a note: a form: it shows here and cannot be sent"));
    assert!(text.contains("Writes a note."));
    assert!(text.contains("\"field\""));
    assert!(text.contains(&format!("Send {}", config::NOT_SENT)));
}

#[test]
fn one_sets_cached_answer_is_never_served_for_another() {
    let kernel = kernel(&configs(true));
    let root = Capability::root();
    for _ in 0..2 {
        assert!(text_of(&preview(&kernel, "editor", &root).unwrap()).contains("The secret"));
        assert!(!text_of(&preview(&kernel, "reader", &root).unwrap()).contains("The secret"));
    }
    // The other order, on a fresh kernel: the narrow set's answer first.
    let kernel = kernel_fresh();
    for _ in 0..2 {
        assert!(!text_of(&preview(&kernel, "reader", &root).unwrap()).contains("The secret"));
        assert!(text_of(&preview(&kernel, "editor", &root).unwrap()).contains("The secret"));
    }
    // A caller who may not preview under `editor` is refused even after another caller's
    // answer for it is cached.
    let _ = preview(&kernel, "editor", &root).unwrap();
    denied(preview(&kernel, "editor", &Capability::scoped([A])));
}

fn kernel_fresh() -> Kernel {
    kernel(&configs(true))
}

#[test]
fn a_host_that_declares_no_set_has_no_previews() {
    let kernel = kernel(&configs(false));
    assert!(preview(&kernel, "reader", &Capability::root()).is_err());
    // And a set this host does not declare is not found.
    let kernel = kernel_fresh();
    match preview(&kernel, "admin", &Capability::root()) {
        Err(Error::NotFound(why)) => assert!(why.contains("not a grant set"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_grant_set_is_named_grants_only() {
    assert!(GrantSet::new("Reader", "Reader", &[A]).is_err());
    assert!(GrantSet::new("reader", "", &[A]).is_err());
    assert!(GrantSet::new("reader", "Reader", &["urn:other:a"]).is_err());
    // A grant hosts mint with a final `*` is a grant: held exactly, like any other.
    assert!(GrantSet::new("reader", "Reader", &["urn:cap:test:*"]).is_ok());
    assert!(GrantSet::new("reader", "Reader", &["urn:cap:principal:urn:person:a"]).is_err());
    assert!(GrantSet::new("reader", "Reader", &[A, A]).is_err());
    let twice = vec![
        GrantSet::new("reader", "Reader", &[A]).unwrap(),
        GrantSet::new("reader", "Reader again", &[B]).unwrap(),
    ];
    assert!(configs(false).grants(twice).is_err());
}

/// The html face of a preview: its line is the page's first heading, before any screen, and
/// there is no form and no button to press.
#[test]
fn the_html_face_shows_the_line_first_and_no_form() {
    let kernel = kernel(&configs(true));
    let name = config::preview_name("peek", "editor").replace(':', "%3a");
    let html = read(
        &kernel,
        &format!("urn:iki:ui:html:screen:{name}"),
        &Capability::root(),
    )
    .unwrap();
    let html = String::from_utf8(html).unwrap();
    let line = html
        .find("Preview: the layout Peek as Editor would see it</h1>")
        .unwrap_or_else(|| panic!("{html}"));
    assert!(line < html.find("Peek home").unwrap(), "{html}");
    assert!(html.contains("<h1"), "{html}");
    assert!(!html.contains("<form"), "{html}");
    assert!(!html.contains("<button"), "{html}");
    assert!(html.contains("The secret"), "{html}");
    // Under `reader`, its line names the set, and the secret is absent.
    let name = config::preview_name("peek", "reader").replace(':', "%3a");
    let html = read(
        &kernel,
        &format!("urn:iki:ui:html:screen:{name}"),
        &Capability::root(),
    )
    .unwrap();
    let html = String::from_utf8(html).unwrap();
    assert!(html.contains("Peek as Reader"), "{html}");
    assert!(!html.contains("The secret"), "{html}");
    // A caller who does not hold the set is refused here too.
    assert!(read(
        &kernel,
        &format!("urn:iki:ui:html:screen:{name}"),
        &Capability::scoped([B]),
    )
    .is_err());
}
