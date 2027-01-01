//! Bounded, read-only comparison of two documents already obtained by the host.
//!
//! A host may use [`compare_sources`] to read both under the viewer's capability. When using
//! [`compare`] directly, the host must obtain both documents under that capability. This module
//! stores no documents and grants no access. It returns text rows usable by any face,
//! and a script-free HTML table with native disclosures for long unchanged runs.

use std::fmt;

/// Maximum UTF-8 bytes in each document.
pub const MAX_BYTES: usize = 65_536;
/// Maximum lines in each document (a final newline does not add a line).
pub const MAX_LINES: usize = 256;
/// Maximum LCS cells, excluding the extra boundary row and column.
pub const MAX_WORK: usize = MAX_LINES * MAX_LINES;
const FOLD_AT: usize = 6;

/// The relationship of a line to the two documents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Present in both.
    Same,
    /// Only in the before document.
    Removed,
    /// Only in the after document.
    Added,
}

/// A line and its relationship; text is escaped for controls and invisible format characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The relationship, also given in words in HTML.
    pub change: Change,
    /// The line without its newline, escaped as a refusal is escaped.
    pub text: String,
}

/// A comparison independent of a particular host or renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    /// All rows in order, including unchanged lines.
    pub rows: Vec<Row>,
    /// Whether a nonempty before document lacks a final newline.
    pub before_missing_newline: bool,
    /// Whether a nonempty after document lacks a final newline.
    pub after_missing_newline: bool,
}

/// A document exceeds a comparison limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit(pub String);
impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Limit {}

/// Compare documents supplied by the host. Inputs over either per-document bound are refused.
/// The LCS uses at most [`MAX_WORK`] cells and at most [`MAX_BYTES`] bytes per document.
/// A newline is the ASCII LF; CR and other controls remain visible in escaped form.
pub fn compare(before: &str, after: &str) -> Result<Comparison, Limit> {
    fn lines<'a>(text: &'a str, name: &str) -> Result<Vec<&'a str>, Limit> {
        if text.len() > MAX_BYTES {
            return Err(Limit(format!(
                "{name} exceeds the limit of {MAX_BYTES} bytes per document."
            )));
        }
        let lines: Vec<_> = text.split_terminator('\n').collect();
        if lines.len() > MAX_LINES {
            return Err(Limit(format!(
                "{name} exceeds the limit of {MAX_LINES} lines per document."
            )));
        }
        Ok(lines)
    }
    let left = lines(before, "Before")?;
    let right = lines(after, "After")?;
    let rows = diff::slice(&left, &right)
        .into_iter()
        .map(|part| {
            let (change, text) = match part {
                diff::Result::Left(s) => (Change::Removed, *s),
                diff::Result::Right(s) => (Change::Added, *s),
                diff::Result::Both(s, _) => (Change::Same, *s),
            };
            Row {
                change,
                text: crate::echo::escape(text),
            }
        })
        .collect();
    Ok(Comparison {
        rows,
        before_missing_newline: !before.is_empty() && !before.ends_with('\n'),
        after_missing_newline: !after.is_empty() && !after.ends_with('\n'),
    })
}

/// Read both source requests under the same viewer capability, then compare their UTF-8 text.
/// A failed read is propagated and no partial comparison is returned. The requests must be
/// Source requests; callers may include the source's own representation arguments.
pub async fn compare_sources(
    kernel: &ikigai_core::Kernel,
    before: ikigai_core::Request,
    after: ikigai_core::Request,
    viewer: &ikigai_core::Capability,
) -> Result<Comparison, ikigai_core::Error> {
    use ikigai_core::{Error, Verb};
    let bad = |detail: String| Error::InvalidArgument {
        name: "text diff".into(),
        detail,
    };
    if before.verb != Verb::Source || after.verb != Verb::Source {
        return Err(bad("Both document requests must use Source.".into()));
    }
    let a = kernel.issue(before, viewer).await?;
    let b = kernel.issue(after, viewer).await?;
    let left =
        std::str::from_utf8(&a.bytes).map_err(|_| bad("Before is not UTF-8 text.".into()))?;
    let right =
        std::str::from_utf8(&b.bytes).map_err(|_| bad("After is not UTF-8 text.".into()))?;
    compare(left, right).map_err(|e| bad(e.to_string()))
}

impl Comparison {
    /// Render an HTML fragment (the base stylesheet wraps long lines). Native details works with a keyboard and no script;
    /// every folded line remains in the nested table and the plain rows remain available above.
    pub fn html(&self) -> String {
        fn row(out: &mut String, row: &Row) {
            let word = match row.change {
                Change::Same => "Same",
                Change::Removed => "Removed",
                Change::Added => "Added",
            };
            out.push_str(&format!(
                "<tr><th scope=\"row\">{word}</th><td><pre class=\"ui-diff-line\">{}</pre></td></tr>",
                ikigai_fn::html::html_text(&row.text)
            ));
        }
        let mut out = String::from("<table class=\"ui-table\"><caption>Document comparison</caption><thead><tr><th scope=\"col\">Change</th><th scope=\"col\">Line</th></tr></thead><tbody>");
        let mut i = 0;
        while i < self.rows.len() {
            if self.rows[i].change == Change::Same {
                let start = i;
                while i < self.rows.len() && self.rows[i].change == Change::Same {
                    i += 1;
                }
                if i - start >= FOLD_AT {
                    out.push_str(&format!("<tr><td colspan=\"2\"><details><summary>{} unchanged lines</summary><table class=\"ui-table\"><caption>Unchanged lines</caption><thead><tr><th scope=\"col\">Change</th><th scope=\"col\">Line</th></tr></thead><tbody>", i-start));
                    for item in &self.rows[start..i] {
                        row(&mut out, item);
                    }
                    out.push_str("</tbody></table></details></td></tr>");
                } else {
                    for item in &self.rows[start..i] {
                        row(&mut out, item);
                    }
                }
            } else {
                row(&mut out, &self.rows[i]);
                i += 1;
            }
        }
        out.push_str("</tbody></table>");
        if self.before_missing_newline {
            out.push_str("<p>Before has no final newline.</p>");
        }
        if self.after_missing_newline {
            out.push_str("<p>After has no final newline.</p>");
        }
        out
    }
}
