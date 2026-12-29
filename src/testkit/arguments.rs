//! Whether every argument ikigai-ui reads is one the reading resource's contract covers (ledger
//! #5353), so a kernel that refuses undeclared arguments (`docs/design/undeclared-arguments.md`
//! in ikigai-core) refuses none of the requests ikigai-ui's own pages make.
//!
//! [`record`] runs a closure and returns every argument the crate's endpoints read on this
//! thread meanwhile, each with the verb and target of the request that read it; [`uncovered`]
//! asks the kernel for each target's contract ([`Kernel::describe`]) and names every read it
//! does not cover. Only what the closure exercises is seen, and only on this thread.

use ikigai_core::{Arguments, Kernel, Verb};

pub use crate::args::recording::{record, Read};

/// Every read in `reads` that the contract of the resource that made it does not cover, in
/// words. A name is covered when the action for the read's verb declares it, when that
/// action's argument set is open, or when core owns it (`as` on every verb; `content` on a
/// Sink or a Delete). A read of every name the request carries is covered only by an open set.
/// A verb the contract declares no action for is not checked, as the kernel's rule would not
/// check it; an `Exists` is held to `Source`'s action, as the kernel's floor holds it.
pub fn uncovered(kernel: &Kernel, reads: &[Read]) -> Vec<String> {
    let mut out = Vec::new();
    for read in reads {
        if read.verb == Verb::Meta {
            continue;
        }
        let Ok(iri) = ikigai_core::Iri::parse(&read.target) else {
            out.push(format!("{}: not an IRI", read.target));
            continue;
        };
        let Some(description) = kernel.describe(&iri) else {
            out.push(format!("{}: no contract describes it", read.target));
            continue;
        };
        let actions = description.action_specs();
        let action = actions.iter().find(|a| a.verb == read.verb).or_else(|| {
            (read.verb == Verb::Exists)
                .then(|| actions.iter().find(|a| a.verb == Verb::Source))
                .flatten()
        });
        let Some(action) = action else {
            continue;
        };
        if matches!(action.arguments, Arguments::Open(_)) {
            continue;
        }
        let id = &description.id;
        let verb = read.verb;
        match &read.name {
            None => out.push(format!(
                "{id} ({}): reads every name its {verb:?} request carries, but its argument set \
                 is not open",
                read.target
            )),
            Some(name) => {
                let core =
                    name == "as" || name == "content" && matches!(verb, Verb::Sink | Verb::Delete);
                if !core && !action.inputs.iter().any(|i| &i.name == name) {
                    out.push(format!(
                        "{id} ({}): reads `{name}` on {verb:?}, which its contract does not \
                         declare",
                        read.target
                    ));
                }
            }
        }
    }
    out
}
