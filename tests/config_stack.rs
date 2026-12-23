//! A ui-config's own references on a 2 MiB stack (ledger #5204, point 1 of the review). Every
//! link of a chain of a config's own screens and elements is one nested kernel invocation, and
//! an unbounded chain or a cycle among them would overflow a thread's stack before the kernel's
//! own depth budget stopped it. An abort cannot be caught in the test's own process, so the
//! pages render in a child process, on a thread with a 2 MiB stack, and the parent asserts how
//! the child exited (the pattern of `tests/debug_stack.rs`).
//!
//! The child serves the deepest LEGAL config (its entry screen naming a chain of its own
//! elements, [`ikigai_ui::config::MAX_CHAIN`] parts in all) through the HTML face, and a
//! directory file whose replaced screen names the host screen it replaces, which the host
//! refuses, so that screen falls back to the host's own with the note.

mod common;

use std::process::Command;
use std::sync::Arc;

use futures_executor::block_on;
use ikigai_core::{
    ArgRef, Capability, EndpointSpace, FnEndpoint, Invocation, Iri, ReprType, Representation,
    Request, Space, Verb,
};
use ikigai_ui::config::{self, Configs, Policy, Switch};

const PROBE: &str = "IKIGAI_UI_CONFIG_STACK_PROBE";

/// The deepest legal config: `home` names `e1`, which names `e2`, …, [`config::MAX_CHAIN`]
/// parts in all.
fn deepest() -> String {
    let n = config::MAX_CHAIN;
    let mut text = String::from("config name=deep label=\"Deep\"\n  screen name=home\n    group label=\"Deep home\"\n      urn:iki:ui:config:name:deep:element:name:e1\n");
    for i in 1..n {
        text.push_str(&format!("  element name=e{i}\n    group label=\"E{i}\"\n"));
        if i + 1 < n {
            text.push_str(&format!(
                "      urn:iki:ui:config:name:deep:element:name:e{}\n",
                i + 1
            ));
        } else {
            text.push_str("      text content=\"The bottom of the chain\"\n");
        }
    }
    text
}

const PLAIN: &str = "config name=plain label=\"Plain\"\n";
const CALM: &str = "config name=calm label=\"Calm\"\n  replace screen=about\n  screen name=about\n    group label=\"Calm about\"\n      text content=\"About, calmly\"\n";
const LOOPED: &str = "config name=calm label=\"Calm\"\n  replace screen=about\n  screen name=about\n    group label=\"Calm about\"\n      urn:iki:ui:screen:name:about\n";

fn artifact(name: &'static str, bytes: &'static [u8]) -> ikigai_ui::Artifact {
    ikigai_ui::Artifact {
        iri: Box::leak(format!("{}{name}:source", config::PREFIX).into_boxed_str()),
        id: "test-config",
        file: Box::leak(format!("config/{name}.outline").into_boxed_str()),
        media_type: config::OUTLINE,
        bytes,
    }
}

fn serve() -> String {
    let deep: &'static [u8] = Box::leak(deepest().into_bytes().into_boxed_slice());
    let configs = Configs::new(
        &[
            artifact("plain", PLAIN.as_bytes()),
            artifact("deep", deep),
            artifact("calm", CALM.as_bytes()),
        ],
        &["about"],
        "home",
        "gallery",
        Policy::new("plain", Switch::Shipped).unwrap(),
    )
    .unwrap();
    let own = EndpointSpace::new().bind(
        ikigai_core::Exact::new("urn:iki:ui:screen:name:about:source"),
        FnEndpoint::new("about-source", |_: &Invocation<'_>| {
            Ok(Representation::new(
                ReprType::new("text/plain"),
                b"group label=\"Host about\"\n  text content=\"About the host\"\n".to_vec(),
            )
            .cacheable())
        }),
    );
    let dir = common::scratch("config-stack");
    let k = common::host_with(
        Some(&dir),
        vec![
            Arc::new(configs.space("urn:iki:ui:dir:").unwrap()) as Arc<dyn Space>,
            Arc::new(own),
        ],
    );
    let page = |screen: &str, config: &str| {
        let iri = Iri::parse(format!("urn:iki:ui:html:screen:{screen}")).unwrap();
        block_on(k.issue_in(
            Request::new(Verb::Source, iri),
            &Capability::root(),
            configs.request_scope(config).unwrap(),
        ))
        .map(|r| String::from_utf8_lossy(&r.bytes).into_owned())
    };
    let deep = match page("home", "deep") {
        Ok(html) => format!("deep={}", html.contains("The bottom of the chain")),
        Err(e) => format!("deep=err {e}"),
    };
    // The replaced screen names the host screen it replaces: the directory's file is refused,
    // so `about` falls back to the host's own and says so.
    let write = Request::new(
        Verb::Sink,
        Iri::parse("urn:iki:ui:dir:config/calm.outline").unwrap(),
    )
    .with_arg("content", ArgRef::Inline(LOOPED.as_bytes().to_vec()));
    block_on(k.issue(write, &Capability::root())).unwrap();
    let looped = match page("about", "calm") {
        Ok(html) => format!(
            "looped={}",
            html.contains("About the host") && html.contains("is no longer available")
        ),
        Err(e) => format!("looped=err {e}"),
    };
    let _ = std::fs::remove_dir_all(&dir);
    format!("{deep} {looped}")
}

/// The child's half: inert unless the parent set the probe. Serves both on a 2 MiB thread,
/// prints the outcome, and exits before the harness can.
#[test]
fn probe_child() {
    if std::env::var(PROBE).is_err() {
        return;
    }
    let outcome = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(serve)
        .unwrap()
        .join()
        .unwrap();
    println!("\nOUTCOME {}", outcome.replace('\n', " "));
    std::process::exit(0);
}

#[test]
fn the_deepest_legal_config_and_a_self_naming_replacement_fit_a_2_mib_stack() {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "probe_child", "--nocapture", "--test-threads=1"])
        .env(PROBE, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "the config's pages did not survive a 2 MiB thread: {} — {}",
        out.status,
        stderr
            .lines()
            .find(|l| l.contains("overflow"))
            .unwrap_or(&stderr)
    );
    let at = stdout
        .find("\nOUTCOME ")
        .unwrap_or_else(|| panic!("the probe reported nothing: {stdout}"));
    let outcome = stdout[at + "\nOUTCOME ".len()..]
        .lines()
        .next()
        .unwrap_or("");
    assert_eq!(outcome, "deep=true looped=true");
}
