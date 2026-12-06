//! The debugger as data (ledger #4775): six lenses over the kernel's readouts and the `debug`
//! workspace, every pane read under the caller's capability, live.

mod common;

use std::sync::Arc;
use std::time::Instant;

use futures_executor::block_on;
use ikigai_core::{ArgRef, Capability, Iri, Request, Space, Verb};
use ikigai_ui::model::{Node, Value};

const CONTACT: &str = "urn:iki:ui:example:graph:contact";

fn host() -> (ikigai_core::Kernel, String) {
    let (space, iri) = ikigai_ui::debug::mount("urn:person:test", CONTACT).unwrap();
    (
        common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]),
        iri,
    )
}

fn source(k: &ikigai_core::Kernel, iri: &str, cap: &Capability) -> ikigai_core::Representation {
    block_on(k.issue(Request::new(Verb::Source, Iri::parse(iri).unwrap()), cap))
        .unwrap_or_else(|e| panic!("{iri}: {e}"))
}

fn view(k: &ikigai_core::Kernel, lens: &str, iri: &str, cap: &Capability) -> Node {
    let r = source(
        k,
        &format!("urn:iki:ui:view:lens:{lens}:resource:{iri}"),
        cap,
    );
    serde_json::from_slice(&r.bytes).unwrap()
}

fn words(n: &Node, out: &mut Vec<String>) {
    for v in n.properties.values() {
        if let Value::Text(s) = v {
            out.push(s.clone());
        }
    }
    for c in &n.children {
        words(c, out);
    }
}

fn said(n: &Node) -> String {
    let mut out = Vec::new();
    words(n, &mut out);
    out.join(" | ")
}

fn panes() -> [(&'static str, String); 6] {
    [
        ("kernel-space", "urn:kernel:topology".into()),
        ("kernel-catalog", "urn:kernel:catalog".into()),
        ("kernel-action", "urn:kernel:actions".into()),
        ("kernel-cache", "urn:kernel:cache".into()),
        ("kernel-dependent", CONTACT.into()),
        ("kernel-explain", CONTACT.into()),
    ]
}

#[test]
fn every_pane_answers_for_a_caller_with_inspect() {
    let (k, _) = host();
    // Something in the cache for the cache and dependents panes to show.
    source(&k, CONTACT, &Capability::root());
    for (lens, iri) in panes() {
        let n = view(&k, lens, &iri, &Capability::root());
        let s = said(&n);
        assert!(!s.contains("withheld"), "{lens}: {s}");
        assert!(!s.contains("found nothing"), "{lens}: {s}");
    }
    let explain = said(&view(&k, "kernel-explain", CONTACT, &Capability::root()));
    assert!(explain.contains("answered"), "{explain}");
    let cache = said(&view(
        &k,
        "kernel-cache",
        "urn:kernel:cache",
        &Capability::root(),
    ));
    assert!(cache.contains(CONTACT) && cache.contains("live"), "{cache}");
}

#[test]
fn a_caller_without_inspect_sees_the_scope_and_still_its_actions() {
    let (k, _) = host();
    let cap = Capability::scoped(["urn:cap:uidemo:nothing"]);
    for (lens, iri) in panes() {
        let s = said(&view(&k, lens, &iri, &cap));
        if lens == "kernel-action" {
            assert!(!s.contains("withheld"), "{lens}: {s}");
            assert!(s.contains("Source"), "{lens}: {s}");
        } else {
            assert!(
                s.contains("withheld") && s.contains("urn:cap:kernel:inspect"),
                "{lens}: {s}"
            );
        }
    }
}

#[test]
fn the_source_form_refuses_what_is_not_a_readout() {
    let (k, _) = host();
    for bad in [
        "urn:iki:ui:lens:readout:name:uncached",
        "urn:iki:ui:lens:readout:name:cut",
        "urn:iki:ui:lens:readout:name:explain",
        "urn:iki:ui:lens:readout:name:cache:subject:urn:a",
    ] {
        let e = block_on(k.issue(
            Request::new(Verb::Source, Iri::parse(bad).unwrap()),
            &Capability::root(),
        ));
        assert!(e.is_err(), "{bad}");
    }
}

#[test]
fn panes_are_live_never_a_cached_composite() {
    let (k, _) = host();
    let root = Capability::root();
    let cache_view = "urn:iki:ui:view:lens:kernel-cache:resource:urn:kernel:cache";
    let t = Instant::now();
    let before = String::from_utf8(source(&k, cache_view, &root).bytes).unwrap();
    let first = t.elapsed();
    // A read the pane did not make: the next read of the pane shows it.
    let probe = "urn:iki:ui:lens:instance:urn:iki:ui:example:graph:contact";
    source(&k, probe, &root);
    let t = Instant::now();
    let after = String::from_utf8(source(&k, cache_view, &root).bytes).unwrap();
    let second = t.elapsed();
    println!("kernel-cache pane read: before {first:?}, after {second:?}");
    assert!(
        !before.contains(probe) && after.contains(probe),
        "the pane is live"
    );
    // Nothing over a readout is held in the cache.
    let cache = block_on(
        k.issue(
            Request::new(Verb::Source, Iri::parse("urn:kernel:cache").unwrap())
                .with_arg("as", ArgRef::Inline(b"text/turtle".to_vec())),
            &root,
        ),
    )
    .unwrap();
    let cache = String::from_utf8(cache.bytes).unwrap();
    for line in cache.lines().filter(|l| l.contains("ik:resolvedFrom")) {
        assert!(
            !line.contains("readout")
                && !line.contains("kernel-cache:focus")
                && !line.contains("view:lens:kernel-cache"),
            "{line}"
        );
    }
}

#[test]
fn the_debug_workspace_composes_with_six_landmarks() {
    let (k, iri) = host();
    let n: Node = serde_json::from_slice(
        &source(
            &k,
            &format!("urn:iki:ui:screen:workspace:{iri}"),
            &Capability::root(),
        )
        .bytes,
    )
    .unwrap();
    let s = said(&n);
    for label in [
        "Spaces",
        "Actions",
        "Catalog",
        "Cache",
        "Explain",
        "Dependents",
    ] {
        assert!(s.contains(label), "{label}: {s}");
    }
}
