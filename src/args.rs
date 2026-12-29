//! Every request argument ikigai-ui reads, read here (ledger #5353).
//!
//! An endpoint reads its arguments through these functions and never through
//! `Invocation::inline_str` and its siblings or `inv.request.args` directly (a unit test below
//! holds the crate to that). With the `testkit` feature, a test can record every read a request
//! makes ([`crate::testkit::arguments`]) and ask the kernel whether the contract of the resource
//! that read it covers the name. So a new endpoint that reads a name its contract does not cover
//! fails that test without the name being written down a second time.

use ikigai_core::{Error, Invocation};

/// The bytes of an inline argument ([`Invocation::inline_arg`]).
pub(crate) fn inline_arg<'a>(inv: &'a Invocation<'_>, name: &str) -> Result<&'a [u8], Error> {
    record(inv, Some(name));
    inv.inline_arg(name)
}

/// An inline argument as UTF-8 ([`Invocation::inline_str`]).
pub(crate) fn inline_str<'a>(inv: &'a Invocation<'_>, name: &str) -> Result<&'a str, Error> {
    record(inv, Some(name));
    inv.inline_str(name)
}

/// An optional inline argument as UTF-8 ([`Invocation::optional_str`]).
pub(crate) fn optional_str<'a>(
    inv: &'a Invocation<'_>,
    name: &str,
) -> Result<Option<&'a str>, Error> {
    record(inv, Some(name));
    inv.optional_str(name)
}

/// Whether the request carries `name`.
pub(crate) fn given(inv: &Invocation<'_>, name: &str) -> bool {
    record(inv, Some(name));
    inv.request.args.contains_key(name)
}

/// Every name the request carries: a reader of these reads names no contract can list in
/// advance, so its contract's set must be open.
pub(crate) fn names<'a>(inv: &'a Invocation<'_>) -> impl Iterator<Item = &'a String> + 'a {
    record(inv, None);
    inv.request.args.keys()
}

#[cfg(not(feature = "testkit"))]
fn record(_: &Invocation<'_>, _: Option<&str>) {}

#[cfg(feature = "testkit")]
fn record(inv: &Invocation<'_>, name: Option<&str>) {
    recording::push(inv, name);
}

#[cfg(feature = "testkit")]
pub(crate) mod recording {
    use std::cell::RefCell;

    use ikigai_core::{Invocation, Verb};

    /// One read: the request's verb and target, and the name it read (`None`: every name the
    /// request carries).
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Read {
        /// The verb of the request whose endpoint read the argument.
        pub verb: Verb,
        /// The request's target.
        pub target: String,
        /// The name read, or `None` when the endpoint read every name it was sent.
        pub name: Option<String>,
    }

    thread_local! {
        static READS: RefCell<Option<Vec<Read>>> = const { RefCell::new(None) };
    }

    pub(super) fn push(inv: &Invocation<'_>, name: Option<&str>) {
        READS.with(|reads| {
            if let Some(reads) = reads.borrow_mut().as_mut() {
                let read = Read {
                    verb: inv.request.verb,
                    target: inv.request.target.as_str().to_string(),
                    name: name.map(str::to_string),
                };
                if !reads.contains(&read) {
                    reads.push(read);
                }
            }
        });
    }

    /// Runs `f`, recording the reads this thread makes meanwhile.
    pub fn record<T>(f: impl FnOnce() -> T) -> (T, Vec<Read>) {
        let outer = READS.with(|reads| reads.borrow_mut().replace(Vec::new()));
        let out = f();
        let reads = READS.with(|reads| std::mem::replace(&mut *reads.borrow_mut(), outer));
        (out, reads.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    /// Every argument read in this crate goes through this module, so a test can see it. A read
    /// written another way is named here with its file and line.
    #[test]
    fn every_argument_read_goes_through_this_module() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![root];
        let mut found = Vec::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    // The test kit reads its own fixtures' arguments, not the crate's.
                    if !path.ends_with("testkit") {
                        stack.push(path);
                    }
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs") || path.ends_with("args.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                // Joined, so a call split over lines (`inv\n    .optional_str(`) is seen.
                let joined: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
                for pattern in [
                    "inv.request.args.",
                    "inv .request .args",
                    "inv.inline_",
                    "inv.optional_",
                    "inv .inline_",
                    "inv .optional_",
                ] {
                    for (at, _) in joined.match_indices(pattern) {
                        let mut from = at.saturating_sub(160);
                        while !joined.is_char_boundary(from) {
                            from -= 1;
                        }
                        let mut to = (at + 60).min(joined.len());
                        while !joined.is_char_boundary(to) {
                            to += 1;
                        }
                        let context = &joined[from..at];
                        // A read that refuses every name it does not take, so the contract
                        // stays closed: it reads no name to use it.
                        if !context.contains("args: refuses the rest") {
                            found.push(format!("{}: …{}", path.display(), &joined[at..to]));
                        }
                    }
                }
            }
        }
        assert!(
            found.is_empty(),
            "read through crate::args instead:\n{}",
            found.join("\n")
        );
    }
}
