//! The debug workspace's HTML face on a 2 MiB stack (ledger #4775, fix 2 of the review). Before
//! the page composed every node from one read of its model, a debug build rendering it as root
//! aborted with a stack overflow when the workspace held the `kernel-space` pane. An abort
//! cannot be caught in the test's own process, so the page renders in a child process, on a
//! thread with a 2 MiB stack, and the parent asserts how the child exited.

mod common;

use std::process::Command;
use std::sync::Arc;

use futures_executor::block_on;
use ikigai_core::{Capability, Iri, Request, Space, Verb};

const PROBE: &str = "IKIGAI_UI_DEBUG_STACK_PROBE";
const CONTACT: &str = "urn:iki:ui:example:graph:contact";
const HEADINGS: [&str; 6] = [
    "Spaces",
    "Actions",
    "Catalog",
    "Cache",
    "Explain",
    "Dependents",
];

/// The child's half: inert unless the parent set the probe. Renders the page as root on a
/// 2 MiB thread, prints the outcome, and exits before the harness can.
#[test]
fn probe_child() {
    if std::env::var(PROBE).is_err() {
        return;
    }
    let outcome = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(|| {
            let (space, iri) = ikigai_ui::debug::mount("urn:person:test", CONTACT).unwrap();
            let k = common::host_with(None, vec![Arc::new(space) as Arc<dyn Space>]);
            let face = ikigai_ui::workspace::face_name(&iri, &Default::default());
            let page = format!("urn:iki:ui:html:screen:{face}");
            match block_on(k.issue(
                Request::new(Verb::Source, Iri::parse(page).unwrap()),
                &Capability::root(),
            )) {
                Ok(rep) => {
                    let html = String::from_utf8_lossy(&rep.bytes).into_owned();
                    let missing: Vec<_> = HEADINGS
                        .iter()
                        .filter(|h| !html.contains(&format!(">{h}</h")))
                        .collect();
                    format!("ok missing={missing:?}")
                }
                Err(e) => format!("err {e}"),
            }
        })
        .unwrap()
        .join()
        .unwrap();
    println!("\nOUTCOME {}", outcome.replace('\n', " "));
    std::process::exit(0);
}

#[test]
fn the_debug_page_renders_as_root_on_a_2_mib_stack() {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "probe_child", "--nocapture", "--test-threads=1"])
        .env(PROBE, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "the debug page did not survive a 2 MiB thread: {} — {}",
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
    assert_eq!(
        outcome, "ok missing=[]",
        "the page and its six pane headings"
    );
}
