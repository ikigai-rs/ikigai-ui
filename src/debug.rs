//! A debugger as data (ledger #4775): six lenses over the kernel's own readouts and one
//! workspace, `debug`, that tiles them with linked selection. No renderer is written for it.
//!
//! | lens | reads | renderer |
//! |---|---|---|
//! | `kernel-space` | `urn:kernel:topology` | `tree` |
//! | `kernel-catalog` | `urn:kernel:catalog` (and `actions`, for each endpoint's door) | `table` |
//! | `kernel-action` | `urn:kernel:actions` | `table` |
//! | `kernel-cache` | `urn:kernel:cache` | `list`, grouped by golden thread |
//! | `kernel-dependent` | `urn:kernel:dependents thread={focus}` | `table` |
//! | `kernel-explain` | `urn:kernel:explain target={focus}` | `table` |
//!
//! Each reads its readout through [`crate::lens::READOUT`], the source form that reads a kernel
//! readout's Turtle face under the CALLER's capability, never cached. `urn:kernel:uncached`
//! has no pane: it answers `text/plain` only (ledger #4782 adds its Turtle face).
//!
//! The workspace's one selection role is `name`. The action, catalog, cache and dependents
//! panes emit it; explain and dependents are about it.

use ikigai_core::{EndpointSpace, Error, Exact};

use crate::lens::NAME;

/// The debugger's lenses: (name, lens, query).
pub const LENSES: [(&str, &str, &str); 6] = [
    (
        "kernel-space",
        include_str!("../assets/debug/kernel-space.json"),
        include_str!("../assets/debug/kernel-space.rq"),
    ),
    (
        "kernel-catalog",
        include_str!("../assets/debug/kernel-catalog.json"),
        include_str!("../assets/debug/kernel-catalog.rq"),
    ),
    (
        "kernel-action",
        include_str!("../assets/debug/kernel-action.json"),
        include_str!("../assets/debug/kernel-action.rq"),
    ),
    (
        "kernel-cache",
        include_str!("../assets/debug/kernel-cache.json"),
        include_str!("../assets/debug/kernel-cache.rq"),
    ),
    (
        "kernel-dependent",
        include_str!("../assets/debug/kernel-dependent.json"),
        include_str!("../assets/debug/kernel-dependent.rq"),
    ),
    (
        "kernel-explain",
        include_str!("../assets/debug/kernel-explain.json"),
        include_str!("../assets/debug/kernel-explain.rq"),
    ),
];

/// The `debug` workspace's atom; its selection starts on `urn:kernel:actions`.
pub const WORKSPACE_ATOM: &str = include_str!("../assets/debug/workspace.json");

/// The workspace's name, under its person.
pub const WORKSPACE_NAME: &str = "debug";

/// The debugger for a host: the six lenses and the `debug` workspace of `person`
/// (`urn:iki:ui:workspace:person:{person}:name:debug`), read-only, with its selection starting
/// on `selected`. A host places it beside [`crate::space`] in front of its own spaces; every
/// pane then reads under the viewer's capability. Returns the space and the workspace's IRI.
pub fn mount(person: &str, selected: &str) -> Result<(EndpointSpace, String), Error> {
    let mut atom: serde_json::Value =
        serde_json::from_str(WORKSPACE_ATOM).map_err(|e| Error::Endpoint(e.to_string()))?;
    atom["selection"]["name"] = selected.into();
    let atom = serde_json::to_vec(&atom).map_err(|e| Error::Endpoint(e.to_string()))?;
    crate::workspace::validate(&atom)?;
    let iri = crate::workspace::name(person, WORKSPACE_NAME)?;
    let mut space = EndpointSpace::new();
    for (name, lens, query) in LENSES {
        space = space
            .bind(
                Exact::new(format!("{NAME}{name}")),
                crate::lens::fixed_data(
                    &format!("ui-lens-{name}"),
                    "A debugger lens",
                    "application/json",
                    lens.as_bytes().to_vec(),
                ),
            )
            .bind(
                Exact::new(format!("{NAME}{name}:query")),
                crate::lens::fixed_data(
                    &format!("ui-lens-{name}-query"),
                    "A debugger lens's query",
                    "application/sparql-query",
                    query.as_bytes().to_vec(),
                ),
            );
    }
    space = space.bind(
        Exact::new(iri.clone()),
        crate::lens::fixed_data(
            "ui-workspace-debug",
            "The kernel debugger workspace",
            "application/json",
            atom,
        ),
    );
    Ok((space, iri))
}
