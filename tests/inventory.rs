//! The inventory and the starting template (ledger #5533): two callers with different grants get
//! different inventories and neither sees the other's extra entries; the template compiles for
//! each and names nothing their inventory lacks; every refusal with its sentence; an edit to
//! what an answer depends on ends the cached answer; the page needs no script.
mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    ArgRef, Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation, Iri,
    Kernel, ReprType, Representation, Request, Verb,
};
use ikigai_ui::config::{self, Configs, Policy, Switch};
use ikigai_ui::inventory::{self, Inventory};
use ikigai_ui::screen::Head;
use ikigai_ui::Artifact;

const DIR: &str = "urn:iki:ui:dir:";
const SECRET: &str = "urn:test:secret";
const SECRET_READ: &str = "urn:cap:test:secret:read";
const SEND_FORM: &str = "urn:test:send:form";
const SEND: &str = "urn:cap:test:send";
const CARD: &str = "urn:iki:ui:element:name:card";
const LENS_FOCUS: &str = "urn:iki:ui:example:graph:contact";
/// What [`SECRET`] answers: a `status` node when set, else a `text` node. Only
/// `a_cut_on_a_view_ends_the_cached_inventory` sets it.
static SECRET_IS_STATUS: AtomicBool = AtomicBool::new(false);
const PLAIN: &str = "config name=plain label=\"Plain\" summary=\"The host's own screens.\"\n";

fn shipped(name: &'static str, bytes: &'static str) -> Artifact {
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

fn declared() -> Inventory {
    Inventory::new()
        .element(CARD, "Card")
        .unwrap()
        .lens("contact-list", LENS_FOCUS, "Contact list")
        .unwrap()
        .view(SECRET, "The secret note")
        .unwrap()
        .action(SEND_FORM, "Send a message")
        .unwrap()
}

fn configs() -> Configs {
    Configs::new(
        &[shipped("plain", PLAIN)],
        &[],
        "home",
        "plain-home",
        Policy::new("plain", Switch::Shipped).unwrap(),
    )
    .unwrap()
    .inventory(declared())
}

fn node(json: serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(&json).unwrap()
}

/// The host's own: a view only a holder of [`SECRET_READ`] reads, and a form only a holder of
/// [`SEND`] reads.
fn own() -> EndpointSpace {
    EndpointSpace::new()
        .bind(
            Exact::new(SECRET),
            FnEndpoint::new("secret", |_: &Invocation<'_>| {
                let kind = if SECRET_IS_STATUS.load(Ordering::SeqCst) { "status" } else { "text" };
                Ok(Representation::new(
                    ReprType::new(ikigai_ui::model::MEDIA_TYPE),
                    node(serde_json::json!({"kind": kind, "properties": {"content": "a secret"}})),
                )
                .cacheable())
            })
            .with_description(
                Description::new("secret")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .requires(SECRET_READ)
                    .output(ikigai_ui::model::MEDIA_TYPE),
            ),
        )
        .bind(
            Exact::new(SEND_FORM),
            FnEndpoint::new("send-form", |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new(ikigai_ui::model::MEDIA_TYPE),
                    node(serde_json::json!({"kind": "form", "properties": {"label": "Send"},
                        "children": [{"kind": "field", "properties": {"label": "Message", "name": "message"}},
                                     {"kind": "button", "properties": {"label": "Send"}}]})),
                )
                .cacheable())
            })
            .with_description(
                Description::new("send-form")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .requires(SEND)
                    .output(ikigai_ui::model::MEDIA_TYPE),
            ),
        )
}

fn host(configs: &Configs, dir: Option<&std::path::Path>) -> Kernel {
    common::host_with(
        dir,
        vec![
            Arc::new(configs.space(DIR).unwrap()),
            Arc::new(own()),
            Arc::new(ikigai_ui::screen::screens()),
        ],
    )
}

fn reader() -> Capability {
    Capability::scoped([SECRET_READ])
        .with_principal("urn:person:reader")
        .unwrap()
}

fn sender() -> Capability {
    Capability::scoped([SEND])
        .with_principal("urn:person:sender")
        .unwrap()
}

fn read(kernel: &Kernel, iri: &str, cap: &Capability, as_: Option<&str>) -> Result<String, Error> {
    let mut r = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    if let Some(a) = as_ {
        r = r.with_arg("as", ArgRef::Inline(a.as_bytes().to_vec()));
    }
    block_on(kernel.issue(r, cap)).map(|r| String::from_utf8(r.bytes).unwrap())
}

fn names(kernel: &Kernel, cap: &Capability) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(
        &read(kernel, inventory::INVENTORY, cap, Some("application/json")).unwrap(),
    )
    .unwrap();
    v["entry"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap().to_string())
        .collect()
}

fn lens_name() -> String {
    format!("urn:iki:ui:view:lens:contact-list:resource:{LENS_FOCUS}")
}

// --- under the caller's capability --------------------------------------------------------------

#[test]
fn two_callers_with_different_grants_get_different_inventories() {
    let kernel = host(&configs(), None);
    let r = names(&kernel, &reader());
    let s = names(&kernel, &sender());
    for kind in ikigai_ui::model::KINDS {
        assert!(r.contains(&kind.name.to_string()), "{}", kind.name);
        assert!(s.contains(&kind.name.to_string()), "{}", kind.name);
    }
    for shared in [CARD.to_string(), lens_name()] {
        assert!(r.contains(&shared), "{shared}: {r:?}");
        assert!(s.contains(&shared), "{shared}: {s:?}");
    }
    assert!(r.contains(&SECRET.to_string()));
    assert!(s.contains(&SEND_FORM.to_string()));
    // Neither sees the other's extra entry, in either face: absent, never listed as denied.
    for (cap, other) in [(reader(), SEND_FORM), (sender(), SECRET)] {
        for face in ["application/json", "text/html"] {
            let text = read(&kernel, inventory::INVENTORY, &cap, Some(face)).unwrap();
            assert!(!text.contains(other), "{face} names {other}");
            assert!(!text.to_lowercase().contains("denied"), "{face}");
        }
    }
    // The contracts: a kind's properties, an element's arguments, an action's fields.
    let v: serde_json::Value = serde_json::from_str(
        &read(
            &kernel,
            inventory::INVENTORY,
            &sender(),
            Some("application/json"),
        )
        .unwrap(),
    )
    .unwrap();
    let entry = |name: &str| {
        v["entry"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == name)
            .cloned()
            .unwrap()
    };
    assert_eq!(entry("heading")["contract"]["required"][0]["name"], "level");
    assert_eq!(entry(CARD)["contract"]["arguments"][0]["name"], "title");
    assert_eq!(entry(SEND_FORM)["contract"]["fields"][0], "message");
    assert_eq!(v["template"], inventory::TEMPLATE_IRI);
}

#[test]
fn a_caller_with_no_grant_gets_the_kinds_and_what_needs_none() {
    let kernel = host(&configs(), None);
    let nobody = Capability::scoped(Vec::<String>::new())
        .with_principal("urn:person:nobody")
        .unwrap();
    let n = names(&kernel, &nobody);
    assert!(!n.contains(&SECRET.to_string()));
    assert!(!n.contains(&SEND_FORM.to_string()));
    assert!(n.contains(&CARD.to_string()));
}

// --- the starting template ----------------------------------------------------------------------

/// Every name a config line in `c` uses beyond its own parts: each element line's kind and each
/// reference.
fn used(c: &config::Config) -> Vec<String> {
    fn walk(line: &ikigai_ui::screen::Line, out: &mut Vec<String>) {
        match &line.head {
            Head::Kind(k) => out.push(k.to_string()),
            Head::Element(e) => out.push(e.clone()),
            Head::Reference(r) => out.push(r.clone()),
        }
        for (k, v) in &line.properties {
            if k == "resource" {
                out.push(v.text.clone());
            }
        }
        for c in &line.children {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    for p in c.screens.iter().chain(&c.elements) {
        walk(&p.body.root, &mut out);
    }
    out
}

#[test]
fn the_template_compiles_for_each_caller_and_names_nothing_their_inventory_lacks() {
    let kernel = host(&configs(), None);
    for cap in [reader(), sender()] {
        let listed = names(&kernel, &cap);
        let outline = read(&kernel, inventory::TEMPLATE_IRI, &cap, Some("text/plain")).unwrap();
        let sexpr = read(
            &kernel,
            inventory::TEMPLATE_IRI,
            &cap,
            Some(ikigai_ui::sexpr::MEDIA_TYPE),
        )
        .unwrap();
        let a = config::parse("template", outline.as_bytes(), config::OUTLINE).unwrap();
        let b = config::parse("template", sexpr.as_bytes(), config::SEXPR).unwrap();
        assert_eq!(a.positionless(), b.positionless());
        config::validate(&a).unwrap();
        let own = format!("{}template:", config::PREFIX);
        for name in used(&a) {
            if name.starts_with(&own) || name == "reference" {
                continue;
            }
            assert!(listed.contains(&name), "{name} is not in the inventory");
        }
        // Every listed element, lens, view and action is used.
        for name in &listed {
            if ikigai_ui::model::kind(name).is_none() {
                assert!(used(&a).contains(name), "{name} is not in the template");
            }
        }
        // A comment line above each part, in both forms.
        for (form, mark) in [(&outline, "#"), (&sexpr, ";")] {
            let lines: Vec<&str> = form.lines().collect();
            for (i, l) in lines.iter().enumerate() {
                let t = l.trim_start();
                let part = ["config ", "setting ", "element ", "screen "]
                    .iter()
                    .any(|w| t.starts_with(w) || t.starts_with(&format!("({w}")));
                if part {
                    assert!(
                        i > 0 && lines[i - 1].trim_start().starts_with(mark),
                        "no comment above `{t}` in\n{form}"
                    );
                }
            }
        }
        // It compiles, under the caller's capability, as any config's screen does.
        let screen = read(
            &kernel,
            &format!("{}template:screen:name:home", config::PREFIX),
            &cap,
            None,
        )
        .unwrap();
        ikigai_ui::model::parse(screen.as_bytes()).unwrap();
        // The JSON face is a config's.
        let json: serde_json::Value =
            serde_json::from_str(&read(&kernel, inventory::TEMPLATE_IRI, &cap, None).unwrap())
                .unwrap();
        assert_eq!(json["name"], "template");
    }
}

#[test]
fn the_template_is_never_chosen_nor_listed() {
    let configs = configs();
    let kernel = host(&configs, None);
    let listing = read(&kernel, config::LISTING, &reader(), None).unwrap();
    assert!(!listing.contains("template"), "{listing}");
    let refusal = configs.unavailable("template").unwrap().to_string();
    assert!(refusal.contains("is not one this host offers"), "{refusal}");
}

#[test]
fn without_an_inventory_neither_answers() {
    let plain = Configs::new(
        &[shipped("plain", PLAIN)],
        &[],
        "home",
        "plain-home",
        Policy::new("plain", Switch::Off).unwrap(),
    )
    .unwrap();
    let kernel = host(&plain, None);
    assert!(matches!(
        read(&kernel, inventory::TEMPLATE_IRI, &reader(), None),
        Err(Error::NotFound(_))
    ));
    assert!(read(&kernel, inventory::INVENTORY, &reader(), None).is_err());
}

// --- refusals -----------------------------------------------------------------------------------

#[test]
fn a_host_shipping_a_config_named_template_is_refused_at_start() {
    let e = Configs::new(
        &[
            shipped("plain", PLAIN),
            shipped(
                "template",
                "config name=template label=\"Mine\" summary=\"x\"\n",
            ),
        ],
        &[],
        "home",
        "plain-home",
        Policy::new("plain", Switch::Shipped).unwrap(),
    )
    .unwrap_err()
    .to_string();
    assert!(
        e.contains("the host ships a ui-config named `template`"),
        "{e}"
    );
    assert!(e.contains(inventory::RESERVED), "{e}");
    println!("{e}");
}

#[test]
fn a_host_opening_in_template_is_refused_at_start() {
    let e = Policy::new("template", Switch::Off)
        .unwrap_err()
        .to_string();
    assert!(e.contains("ui.config.default cannot be `template`"), "{e}");
    assert!(e.contains(inventory::RESERVED), "{e}");
    let e = Policy::from_toml("[ui.config]\ndefault = \"template\"\n")
        .unwrap_err()
        .to_string();
    assert!(e.contains(inventory::RESERVED), "{e}");
    println!("{e}");
}

#[test]
fn an_inventory_entry_that_is_not_what_its_section_says_is_refused_in_words() {
    let cases: [(Result<Inventory, ikigai_ui::ConfigError>, &str); 7] = [
        (
            Inventory::new().element("urn:test:not-an-element", "X"),
            "is not a custom element's name",
        ),
        (Inventory::new().view("no colon", "X"), "is not an IRI"),
        (
            Inventory::new().view("urn:iki:ui:config:name:plain", "X"),
            "is a ui-config's name",
        ),
        (
            Inventory::new().action("urn:cap:test:send", "X"),
            "is a grant, not something a config uses",
        ),
        (
            Inventory::new().view(SECRET, " "),
            "has a label of words, with no control character",
        ),
        (
            Inventory::new()
                .view(SECRET, "A")
                .unwrap()
                .action(SECRET, "B"),
            "is declared twice",
        ),
        (
            Inventory::new().lens("Not A Lens", LENS_FOCUS, "X"),
            "is not a lens's name",
        ),
    ];
    for (result, words) in cases {
        let e = result.unwrap_err().to_string();
        assert!(e.contains(words), "{e}");
        assert!(e.starts_with("the inventory: "), "{e}");
    }
    let mut too_many = Inventory::new();
    for i in 0..inventory::MAX_ENTRIES {
        too_many = too_many.view(&format!("urn:test:v{i}"), "V").unwrap();
    }
    let e = too_many
        .view("urn:test:one-more", "V")
        .unwrap_err()
        .to_string();
    assert!(e.contains("at most 64 entries"), "{e}");
}

#[test]
fn an_unknown_face_of_the_inventory_is_refused_naming_the_ones_there_are() {
    let kernel = host(&configs(), None);
    match read(
        &kernel,
        inventory::INVENTORY,
        &reader(),
        Some("text/turtle"),
    ) {
        Err(Error::InvalidArgument { detail, .. }) => {
            assert_eq!(
                detail,
                "`text/turtle` is not a face of urn:iki:ui:inventory: it answers text/html, application/json"
            );
        }
        other => panic!("not refused: {other:?}"),
    }
}

// --- what each answer depends on ----------------------------------------------------------------

#[test]
fn an_edit_to_an_element_definition_ends_the_cached_inventory_and_template() {
    let dir = common::scratch("inventory-edit");
    let kernel = host(&configs(), Some(&dir));
    // The test's directory is read under the root capability (a scoped caller holds no file
    // grant on it).
    let cap = Capability::root();
    let inv_before = read(
        &kernel,
        inventory::INVENTORY,
        &cap,
        Some("application/json"),
    )
    .unwrap();
    let tpl_before = read(&kernel, inventory::TEMPLATE_IRI, &cap, Some("text/plain")).unwrap();
    assert!(tpl_before.contains("title=\"title\""), "{tpl_before}");
    // Read again: the same answer.
    assert_eq!(
        read(
            &kernel,
            inventory::INVENTORY,
            &cap,
            Some("application/json")
        )
        .unwrap(),
        inv_before
    );
    // The card's definition, edited in the host's UI directory through the kernel: a new
    // required argument.
    let card = ikigai_ui::element::ELEMENTS
        .iter()
        .find(|a| a.iri == CARD)
        .unwrap();
    let mut def: serde_json::Value = serde_json::from_slice(card.bytes).unwrap();
    def["arguments"].as_array_mut().unwrap().push(
        serde_json::json!({"name": "footer", "summary": "the card's footer", "required": true}),
    );
    let r = Request::new(
        Verb::Sink,
        Iri::parse(format!("{DIR}{}", card.file)).unwrap(),
    )
    .with_arg("content", ArgRef::Inline(serde_json::to_vec(&def).unwrap()));
    block_on(kernel.issue(r, &Capability::root())).unwrap();
    let inv_after = read(
        &kernel,
        inventory::INVENTORY,
        &cap,
        Some("application/json"),
    )
    .unwrap();
    assert_ne!(inv_after, inv_before);
    assert!(inv_after.contains("footer"));
    let tpl_after = read(&kernel, inventory::TEMPLATE_IRI, &cap, Some("text/plain")).unwrap();
    assert!(tpl_after.contains("footer=\"footer\""), "{tpl_after}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_cut_on_a_view_ends_the_cached_inventory() {
    // The view's read is the inventory's dependency: until the view's thread is cut the cached
    // inventory holds; after the cut it is recomputed from the view's new answer.
    let kernel = host(&configs(), None);
    let kind = |k: &Kernel| -> String {
        let v: serde_json::Value = serde_json::from_str(
            &read(k, inventory::INVENTORY, &reader(), Some("application/json")).unwrap(),
        )
        .unwrap();
        v["entry"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == SECRET)
            .unwrap()["contract"]["kind"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(kind(&kernel), "text");
    SECRET_IS_STATUS.store(true, Ordering::SeqCst);
    assert_eq!(
        kind(&kernel),
        "text",
        "the cached inventory holds until a cut"
    );
    kernel.cut(SECRET);
    let after = kind(&kernel);
    SECRET_IS_STATUS.store(false, Ordering::SeqCst);
    assert_eq!(after, "status");
}

// --- the page -----------------------------------------------------------------------------------

#[test]
fn the_inventory_page_needs_no_script_and_names_every_entry_a_keyboard_reaches() {
    let kernel = host(&configs(), None);
    for cap in [reader(), sender()] {
        let page = read(&kernel, inventory::INVENTORY, &cap, None).unwrap();
        assert!(!page.contains("<script"), "{page}");
        assert!(!page.contains("tabindex=\"-1\""));
        assert!(!page.contains(" on"), "an event handler in {page}");
        let listed = names(&kernel, &cap);
        // One disclosure per entry; its summary (focusable without script) holds a name.
        let summaries: Vec<&str> = page
            .split("<summary>")
            .skip(1)
            .map(|s| s.split("</summary>").next().unwrap())
            .collect();
        assert_eq!(summaries.len(), listed.len());
        for (s, name) in summaries.iter().zip(&listed) {
            assert!(!s.trim().is_empty());
            assert!(s.contains(&format!("<code>{name}</code>")), "{s} / {name}");
        }
        // Every section is a landmark named by its heading.
        for word in ["kind", "element", "lens"] {
            assert!(page.contains(&format!(
                "<section aria-labelledby=\"ui-inventory-{word}\">"
            )));
        }
    }
}
