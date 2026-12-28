//! The demo's screens written out as model JSON (ledger #5396), so every face, in this
//! repository or another, is tested on the same input. `demo/model/{screen}.json` is the screen
//! as compiled (`urn:iki:ui:screen:name:{screen}`, references and elements still in it);
//! `demo/model/{target}/{screen}.json` is what that target's face hands its renderer
//! (`urn:iki:ui:face:target:{target}:screen:{screen}`) for a visitor, who holds no grant to
//! read the inbox. Another repository copies them by path (`demo/model/README.md`).
//!
//! This test fails when a file is stale or missing, or when a file is there that no screen
//! writes. `BLESS=1` rewrites them.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{Capability, Iri, Kernel, Request, Scope, Verb};
use ikigai_ui::model::{self, Node};

/// The demo's screens: those its pages show, and `write`, compiled inside the demo's corridor.
/// `home` is left out: under the default ui-config policy it is the gallery.
const SCREENS: [&str; 5] = ["gallery", "elements", "contact", "preferences", "write"];
/// The faces written out per target. html and gpui are drawn in this workspace from the face
/// directly; emacs is drawn outside it, from these files.
const TARGETS: [&str; 1] = ["emacs"];

fn read(kernel: &Kernel, iri: &str, scope: &Scope) -> Node {
    let request = Request::new(Verb::Source, Iri::parse(iri).unwrap());
    // The door's visitor: no grant beyond what the door gives every caller.
    let cap = Capability::scoped([ikigai_ui_demo::CONTACT_WRITE]);
    let rep = block_on(kernel.issue_in(request, &cap, scope.clone()))
        .unwrap_or_else(|e| panic!("{iri}: {e}"));
    model::parse(&rep.bytes).unwrap_or_else(|e| panic!("{iri}: {e}"))
}

fn json(node: &Node) -> String {
    let mut text = serde_json::to_string_pretty(node).unwrap();
    text.push('\n');
    text
}

#[test]
fn the_demo_screens_are_written_out_as_model_json() {
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root(Arc::default()));
    let corridor = block_on(ikigai_ui_demo::prefixes(&kernel)).unwrap();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("model");
    let bless = std::env::var_os("BLESS").is_some();
    let mut written = BTreeSet::new();
    for screen in SCREENS {
        let scope = if screen == "write" {
            corridor.clone()
        } else {
            Scope::empty()
        };
        let mut files = vec![(
            format!("{screen}.json"),
            read(&kernel, &format!("urn:iki:ui:screen:name:{screen}"), &scope),
        )];
        for target in TARGETS {
            let face = read(
                &kernel,
                &format!("urn:iki:ui:face:target:{target}:screen:{screen}"),
                &scope,
            );
            files.push((format!("{target}/{screen}.json"), face));
        }
        for (file, node) in files {
            let path = dir.join(&file);
            let text = json(&node);
            if bless {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &text).unwrap();
            } else {
                let before = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                    panic!("demo/model/{file}: {e}; run BLESS=1 cargo test -p ikigai-ui-demo --test model_files")
                });
                assert!(
                    before == text,
                    "demo/model/{file} is stale; run BLESS=1 cargo test -p ikigai-ui-demo --test model_files"
                );
                // What is written parses back to the node it was written from.
                assert_eq!(model::parse(before.as_bytes()).unwrap(), node, "{file}");
            }
            written.insert(file);
        }
    }
    // No file is left that no screen writes, so a copy by path never reads a dead screen.
    let mut found = BTreeSet::new();
    for entry in walk(&dir) {
        let file = entry
            .strip_prefix(&dir)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if file.ends_with(".json") {
            found.insert(file);
        }
    }
    assert_eq!(
        found, written,
        "demo/model/ holds exactly the written screens"
    );
}

#[test]
fn the_emacs_files_hold_only_the_kinds_its_descriptor_draws() {
    let emacs = ikigai_ui::target::Descriptor::parse(
        include_bytes!("../../assets/target/emacs.json"),
        "emacs",
    )
    .unwrap();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("model/emacs");
    for screen in SCREENS {
        let text = std::fs::read(dir.join(format!("{screen}.json"))).unwrap();
        let node = model::parse(&text).unwrap();
        let mut walk = vec![&node];
        while let Some(node) = walk.pop() {
            assert!(
                emacs.renders.contains(&node.kind),
                "{screen}: {} in the emacs file",
                node.kind
            );
            walk.extend(&node.children);
        }
    }
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}
