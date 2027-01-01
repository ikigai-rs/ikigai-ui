//! What a preview (ledger #5534) could show beyond its grant set, each path on its own: what a
//! face or a browser reads later under the caller's capability, a region that names scopes, a
//! config the set may not read, a preview inside a preview; and what one unreadable or broken
//! screen costs the rest.
mod common;

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    ActionSpec, Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation, Iri,
    Kernel, ReprType, Representation, Request, UriTemplate, Verb,
};
use ikigai_ui::config::{self, preview, Configs, GrantSet, Policy, Switch};
use ikigai_ui::{model, Artifact};
use serde_json::json;

const A: &str = "urn:cap:test:a";
const B: &str = "urn:cap:test:b";

fn artifact(name: &str, text: &str) -> Artifact {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    Artifact {
        iri: leak(format!("{}{name}:source", config::PREFIX)),
        id: "test-config",
        file: leak(format!("config/{name}.outline")),
        media_type: config::OUTLINE,
        bytes: leak(text.to_string()).as_bytes(),
    }
}

/// Config `x`, its home a group holding `body` (outline lines at six spaces).
fn home(body: &str) -> String {
    format!("config name=x label=\"X\"\n  screen name=home\n    group label=\"Home here\"\n{body}")
}

fn model_of(v: serde_json::Value) -> Representation {
    let bytes = v.to_string().into_bytes();
    Representation::new(ReprType::new(model::MEDIA_TYPE), bytes).cacheable()
}

fn text(content: &str) -> serde_json::Value {
    json!({"kind": "text", "properties": {"content": content}})
}

fn describe(id: &str, requires: Option<&str>) -> Description {
    let action = ActionSpec::new(Verb::Source).summary("a test resource");
    Description::new(id).action(match requires {
        Some(r) => action.requires(r),
        None => action,
    })
}

fn app() -> EndpointSpace {
    EndpointSpace::new()
        .bind(
            Exact::new("urn:iki:test:scene"),
            FnEndpoint::new("scene", |_: &Invocation<'_>| {
                Ok(model_of(json!({
                    "kind": "scene",
                    "properties": {"label": "S", "datum": "urn:iki:test:projected"},
                    "replacement": text("The scene as text"),
                })))
            })
            .with_description(describe("scene", None)),
        )
        .bind(
            // Readable by anyone, and says more to a caller holding `B`.
            Exact::new("urn:iki:test:projected"),
            FnEndpoint::new("projected", |inv: &Invocation<'_>| {
                let full = inv.capability.allows(B);
                Ok(model_of(text(if full { "all of it" } else { "a little" })))
            })
            .with_description(describe("projected", None)),
        )
        .bind(
            Exact::new("urn:app:ui:element:name:locked"),
            FnEndpoint::new("locked", |_: &Invocation<'_>| {
                let d = json!({"arguments": [], "expansion": text("The locked element")});
                Ok(Representation::new(
                    ReprType::new("application/json"),
                    d.to_string().into_bytes(),
                )
                .cacheable())
            })
            .with_description(describe("locked", Some(B))),
        )
        .bind(
            // Reads its grants as ikigai-fs does: a broad grant, less what an exclusion names.
            UriTemplate::parse("urn:iki:test:file:{path}").unwrap(),
            FnEndpoint::new("file", |inv: &Invocation<'_>| {
                let path = inv.bindings.get("path").unwrap_or_default().to_string();
                let may = inv.capability.scopes().is_none_or(|held| {
                    held.contains("urn:cap:fs:read:/")
                        && !held.contains(&format!("urn:cap:fs:read:-/{path}"))
                });
                match may {
                    true => Ok(model_of(text(&format!("contents of {path}")))),
                    false => Err(Error::Denied("no".to_string().into())),
                }
            })
            .with_description(describe("file", None)),
        )
}

fn kernel(configs: &[(&str, &str)], sets: Vec<GrantSet>, first: Option<EndpointSpace>) -> Kernel {
    let mut shipped = vec![artifact("plain", "config name=plain label=\"Plain\"\n")];
    shipped.extend(configs.iter().map(|(n, t)| artifact(n, t)));
    let policy = Policy::new("plain", Switch::Shipped).unwrap();
    let configs = Configs::new(&shipped, &["about"], "home", "plain-home", policy)
        .unwrap()
        .grants(sets)
        .unwrap();
    let mut spaces: Vec<Arc<dyn ikigai_core::Space>> = Vec::new();
    spaces.extend(first.map(|s| Arc::new(s) as Arc<dyn ikigai_core::Space>));
    spaces.push(Arc::new(configs.space("urn:iki:ui:dir:").unwrap()));
    spaces.push(Arc::new(app()));
    spaces.push(Arc::new(ikigai_ui::screen::screens()));
    common::host_with(None, spaces)
}

fn sets() -> Vec<GrantSet> {
    vec![
        GrantSet::new("reader", "Reader", &[A]).unwrap(),
        GrantSet::new("editor", "Editor", &[A, B]).unwrap(),
    ]
}

fn get(kernel: &Kernel, iri: &str, cap: &Capability) -> Result<String, Error> {
    let request = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    block_on(kernel.issue(request, cap)).map(|r| String::from_utf8(r.bytes.to_vec()).unwrap())
}

fn preview_of(kernel: &Kernel, set: &str, cap: &Capability) -> Result<String, Error> {
    let iri = format!("{}x{}{set}", config::PREFIX, config::PREVIEW);
    get(kernel, &iri, cap)
}

fn html(kernel: &Kernel, config: &str, set: &str) -> Result<String, Error> {
    let name = config::preview_name(config, set).replace(':', "%3a");
    let iri = format!("urn:iki:ui:html:screen:{name}");
    get(kernel, &iri, &Capability::root())
}

/// The browser would fetch the picture, and the page's script the scene's datum, under the
/// VIEWER's session: neither address is in the page, whatever the set may read.
#[test]
fn nothing_is_left_for_the_page_to_read_later() {
    let x = home(
        "      image src=\"/file/plan.png\" alt=\"The plan\"\n      urn:iki:test:scene\n\
         \x20     heading content=\"Own title\" level=1\n",
    );
    let page = html(&kernel(&[("x", &x)], sets(), None), "x", "reader").unwrap();
    assert!(page.contains("The plan") && page.contains("The scene as text"));
    assert!(!page.contains("/file/plan.png"), "{page}");
    assert!(!page.contains("data-ui-scene"), "{page}");
    assert!(!page.contains("projected"), "{page}");
    // One level-1 heading, the preview's; each screen has a visible heading under it.
    assert_eq!(page.matches("<h1").count(), 1, "{page}");
    assert!(page.contains("<h2>Screen: home</h2>"), "{page}");
    assert!(page.contains("<h3>Own title</h3>"), "{page}");
}

/// A region that names scopes keeps the set's exclusions: the caller holds the broad grant
/// without them, so losing one would read what the set may not.
#[test]
fn a_region_does_not_drop_the_sets_exclusion() {
    let set = || {
        let grants = ["urn:cap:fs:read:/", "urn:cap:fs:read:-/private"];
        vec![GrantSet::new("files", "Files", &grants).unwrap()]
    };
    for scopes in ["", " scopes=\"urn:cap:fs:read:/\""] {
        let x = home(&format!(
            "      region label=\"R\" allow=\"urn:iki:test:file:private urn:iki:test:file:open\"{scopes}\n\
             \x20       reference resource=\"urn:iki:test:file:private\" fallback=\"withheld\"\n\
             \x20       reference resource=\"urn:iki:test:file:open\" fallback=\"withheld\"\n"
        ));
        let kernel = kernel(&[("x", &x)], set(), None);
        for cap in [
            Capability::scoped(["urn:cap:fs:read:/"]),
            Capability::root(),
        ] {
            let page = preview_of(&kernel, "files", &cap).unwrap();
            assert!(page.contains("contents of open"), "{scopes}: {page}");
            assert!(!page.contains("contents of private"), "{scopes}: {page}");
        }
    }
}

/// A custom element the set may not read costs its own screen, not the whole preview.
#[test]
fn an_element_the_set_may_not_read_costs_only_its_screen() {
    let x = home("      urn:app:ui:element:name:locked fallback=\"locked\"\n")
        + "  screen name=second\n    text content=\"Second here\"\n";
    let kernel = kernel(&[("x", &x)], sets(), None);
    let root = Capability::root();
    let editor = preview_of(&kernel, "editor", &root).unwrap();
    assert!(editor.contains("The locked element"), "{editor}");
    let reader = preview_of(&kernel, "reader", &root).unwrap();
    assert!(reader.contains("Second here"), "{reader}");
    assert!(!reader.contains("Home here"), "{reader}");
}

/// A screen that is broken says so, however it is broken: it is not taken for one the set may
/// not read, and the other screens still show.
#[test]
fn a_broken_screen_says_so_and_costs_only_itself() {
    for line in [
        "urn:iki:test:typo",
        "reference resource=\"urn:iki:test:typo\" fallback=\"f\"",
    ] {
        let x = home("      text content=\"fine\"\n")
            + &format!("  screen name=second\n    group label=\"G\"\n      {line}\n");
        let kernel = kernel(&[("x", &x)], sets(), None);
        let page = preview_of(&kernel, "reader", &Capability::root()).unwrap();
        assert!(page.contains("fine"), "{page}");
        assert!(page.contains("Screen: second"), "{page}");
        assert!(page.contains(preview::NOT_LOADED), "{page}");
    }
}

/// A config the set may not read is refused before its label is said.
#[test]
fn a_config_the_set_may_not_read_has_no_preview() {
    let file = EndpointSpace::new().bind(
        Exact::new("urn:iki:ui:dir:config/x.outline"),
        FnEndpoint::new("file-x", |_: &Invocation<'_>| {
            let text = b"config name=x label=\"The quiet project\"\n".to_vec();
            Ok(Representation::new(ReprType::new("text/plain"), text).cacheable())
        })
        .with_description(describe("file-x", Some(B))),
    );
    let kernel = kernel(&[("x", &home(""))], sets(), Some(file));
    let root = Capability::root();
    let editor = preview_of(&kernel, "editor", &root).unwrap();
    assert!(editor.contains("The quiet project"), "{editor}");
    match preview_of(&kernel, "reader", &root) {
        Err(Error::Denied(why)) => {
            let why = why.to_string();
            assert!(why.contains("`reader` may not read this layout"), "{why}");
            assert!(!why.contains("quiet"), "{why}");
        }
        other => panic!("{other:?}"),
    }
}

/// A screen that names its own config's preview is refused at the first level, on a stack the
/// size a door gives a request.
#[test]
fn a_preview_inside_a_preview_is_refused() {
    let x = home(
        "      reference resource=\"urn:iki:ui:config:name:x:preview:grant:reader\" fallback=\"f\"\n",
    );
    let kernel = kernel(&[("x", &x)], sets(), None);
    let page = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || preview_of(&kernel, "reader", &Capability::root()).unwrap())
        .unwrap()
        .join()
        .unwrap();
    assert!(page.contains(preview::NOT_LOADED), "{page}");
}

/// The words the html face's own names use (`node`, `model`) are ordinary config and set names.
#[test]
fn a_config_or_set_may_be_named_node_or_model() {
    let x = |name: &str| {
        home("      text content=\"fine\"\n").replace("name=x", &format!("name={name}"))
    };
    let (node, model) = (x("node"), x("model"));
    let sets = ["node", "model"].map(|n| GrantSet::new(n, n, &[A]).unwrap());
    let kernel = kernel(&[("node", &node), ("model", &model)], sets.into(), None);
    for config in ["node", "model"] {
        for set in ["node", "model"] {
            let page = html(&kernel, config, set);
            assert!(
                page.as_ref().is_ok_and(|p| p.contains("fine")),
                "{config} {set}: {page:?}"
            );
        }
    }
}
