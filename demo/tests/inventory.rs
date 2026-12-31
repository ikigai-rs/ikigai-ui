//! The demo's inventory and starting template (ledger #5533), for each demo person: different
//! grants give different inventories and neither sees the other's extra entries; the template
//! compiles for each and names nothing that person's inventory lacks; the inventory page needs
//! no script, and every entry is a named control a keyboard reaches.

use futures::executor::block_on;
use ikigai_core::{ArgRef, Capability, Iri, Kernel, Request, Verb};
use ikigai_ui::config::{self, Policy, Switch};
use ikigai_ui::inventory;
use ikigai_ui::screen::{Head, Line};
use ikigai_ui_demo::people::People;
use ikigai_ui_demo::{Host, Store, CONTACT_FORM, INBOX};

fn kernel(policy: Policy) -> Kernel {
    let host = Host::new(policy).unwrap().with_people();
    ikigai_ui_demo::kernel(ikigai_ui_demo::root_with(Store::default(), &host))
}

fn person(name: &str) -> Capability {
    People::shipped().by_name(name).unwrap().capability()
}

fn read(kernel: &Kernel, iri: &str, cap: &Capability, as_: Option<&str>) -> String {
    let mut r = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    if let Some(a) = as_ {
        r = r.with_arg("as", ArgRef::Inline(a.as_bytes().to_vec()));
    }
    String::from_utf8(block_on(kernel.issue(r, cap)).unwrap().bytes).unwrap()
}

fn names(kernel: &Kernel, cap: &Capability) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(&read(
        kernel,
        inventory::INVENTORY,
        cap,
        Some("application/json"),
    ))
    .unwrap();
    v["entry"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn two_demo_people_with_different_grants_get_different_inventories() {
    let kernel = kernel(Policy::new("default", Switch::Shipped).unwrap());
    let owner = names(&kernel, &person("owner"));
    let reader = names(&kernel, &person("reader"));
    let narrow = names(&kernel, &person("narrow"));
    // The owner reads both; the reader reads the inbox and not the form; the narrow person the
    // form and not the inbox.
    assert!(owner.contains(&INBOX.to_string()) && owner.contains(&CONTACT_FORM.to_string()));
    assert!(reader.contains(&INBOX.to_string()));
    assert!(narrow.contains(&CONTACT_FORM.to_string()));
    for (who, other) in [("reader", CONTACT_FORM), ("narrow", INBOX)] {
        for face in ["application/json", "text/html"] {
            let text = read(&kernel, inventory::INVENTORY, &person(who), Some(face));
            assert!(!text.contains(other), "{who}'s {face} names {other}");
        }
        let page = read(&kernel, "urn:iki:uidemo:page:inventory", &person(who), None);
        assert!(!page.contains(other), "{who}'s page names {other}");
    }
    assert_ne!(reader, narrow);
    // What none of them needs a grant for, each of them has: the kinds, the elements, the lenses.
    for list in [&owner, &reader, &narrow] {
        assert!(list.contains(&"heading".to_string()));
        assert!(list.contains(&"urn:iki:ui:element:name:card".to_string()));
        assert!(list.contains(
            &"urn:iki:ui:view:lens:contact-list:resource:urn:iki:ui:example:graph:contact"
                .to_string()
        ));
    }
}

fn used(line: &Line, out: &mut Vec<String>) {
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
        used(c, out);
    }
}

#[test]
fn the_template_compiles_for_each_demo_person_and_names_nothing_their_inventory_lacks() {
    // With switching off too: the template is not a config a person chooses.
    for policy in [
        Policy::new("default", Switch::Shipped).unwrap(),
        Policy::default(),
    ] {
        let kernel = kernel(policy);
        for who in ["owner", "reader", "narrow"] {
            let cap = person(who);
            let listed = names(&kernel, &cap);
            let outline = read(&kernel, inventory::TEMPLATE_IRI, &cap, Some("text/plain"));
            let sexpr = read(
                &kernel,
                inventory::TEMPLATE_IRI,
                &cap,
                Some(ikigai_ui::sexpr::MEDIA_TYPE),
            );
            let a = config::parse("template", outline.as_bytes(), config::OUTLINE).unwrap();
            let b = config::parse("template", sexpr.as_bytes(), config::SEXPR).unwrap();
            assert_eq!(a.positionless(), b.positionless(), "{who}");
            let mut names = Vec::new();
            for p in a.screens.iter().chain(&a.elements) {
                used(&p.body.root, &mut names);
            }
            let own = format!("{}template:", config::PREFIX);
            for n in names {
                if n.starts_with(&own) || n == "reference" {
                    continue;
                }
                assert!(listed.contains(&n), "{who}: {n} is not in their inventory");
            }
            // Compiled under the person's capability, as any config's screen is.
            let screen = read(
                &kernel,
                &format!("{}template:screen:name:home", config::PREFIX),
                &cap,
                None,
            );
            ikigai_ui::model::parse(screen.as_bytes()).unwrap();
        }
    }
}

#[test]
fn the_inventory_page_works_without_script_and_names_every_entry() {
    let kernel = kernel(Policy::new("default", Switch::Shipped).unwrap());
    for who in ["owner", "reader", "narrow"] {
        let cap = person(who);
        let fragment = read(&kernel, "urn:iki:uidemo:fragment:inventory", &cap, None);
        assert!(!fragment.contains("<script"), "{fragment}");
        assert!(!fragment.contains("tabindex=\"-1\""));
        let listed = names(&kernel, &cap);
        let summaries: Vec<&str> = fragment
            .split("<summary>")
            .skip(1)
            .map(|s| s.split("</summary>").next().unwrap())
            .collect();
        assert_eq!(summaries.len(), listed.len(), "{who}");
        for (s, name) in summaries.iter().zip(&listed) {
            assert!(s.contains(&format!("<code>{name}</code>")), "{s}");
        }
        // The starting template is a link in each written form.
        for (_, as_) in ikigai_ui_demo::TEMPLATE_FORMS {
            assert!(fragment.contains(&format!("<a href=\"/ui/config:name:template?as={as_}\">")));
        }
        let page = read(&kernel, "urn:iki:uidemo:page:inventory", &cap, None);
        assert!(page.contains("<title>What a layout may use"), "{page}");
        assert_eq!(page.matches("<h1>").count(), 1);
    }
}

#[test]
fn the_preferences_page_links_the_inventory_when_a_person_may_switch() {
    let kernel = kernel(Policy::new("default", Switch::Shipped).unwrap());
    let page = read(
        &kernel,
        "urn:iki:uidemo:fragment:preferences",
        &person("owner"),
        None,
    );
    assert!(page.contains("<a href=\"/page/inventory\">"), "{page}");
}
