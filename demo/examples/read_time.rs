//! How long one read of a workspace page's HTML face takes (ledger #4775): the debugger's
//! `debug` workspace and the contacts workspace, as root and as the door's viewer (who lacks
//! `urn:cap:kernel:inspect`), each read `READS` times on one kernel, the median printed.
//!
//! `cargo run --release -p ikigai-ui-demo --example read_time`

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::executor::block_on;
use ikigai_core::{Capability, Iri, Request, Verb};

const READS: usize = 5;

fn main() {
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root(Arc::default()));
    let scope = block_on(ikigai_ui_demo::prefixes(&kernel)).unwrap();
    let viewer = Capability::scoped([
        ikigai_ui_demo::CONTACT_WRITE,
        ikigai_ui_demo::WORKSPACE_WRITE,
    ]);
    for (page, workspace) in [
        ("debug", ikigai_ui_demo::DEBUG_WORKSPACE),
        ("contacts", ikigai_ui_demo::WORKSPACE),
    ] {
        for (who, cap) in [("root", Capability::root()), ("viewer", viewer.clone())] {
            let iri = format!("urn:iki:ui:html:screen:workspace:resource:{workspace}");
            let mut times: Vec<Duration> = (0..READS)
                .map(|_| {
                    let t = Instant::now();
                    let rep = block_on(kernel.issue_in(
                        Request::new(Verb::Source, Iri::parse(iri.as_str()).unwrap()),
                        &cap,
                        scope.clone(),
                    ))
                    .unwrap();
                    assert!(!rep.bytes.is_empty());
                    t.elapsed()
                })
                .collect();
            let first = times[0];
            times.sort();
            println!(
                "{page} as {who}: median {:?} of {READS} reads (first {first:?}, min {:?}, max {:?})",
                times[READS / 2],
                times[0],
                times[READS - 1]
            );
        }
    }
}
