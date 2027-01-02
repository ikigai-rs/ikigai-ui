//! Bounded, read-only comparison of two documents already obtained by the host.
//!
//! A host may use [`compare_sources`] to read both under the viewer's capability. When using
//! [`compare`] directly, the host must obtain both documents under that capability. This module
//! stores no documents and grants no access. It returns text rows usable by any face,
//! and model nodes for a screen, with disclosures or counts for unchanged runs.

use crate::model::{self, Hint, Node, Value};
use std::fmt;

/// Maximum UTF-8 bytes in each document.
pub const MAX_BYTES: usize = 262_144;
/// Maximum lines in each document (a final newline does not add a line).
pub const MAX_LINES: usize = 2_000;
/// Maximum LCS cells, excluding the extra boundary row and column.
pub const MAX_WORK: usize = MAX_LINES * MAX_LINES;
const FOLD_AT: usize = 6;
const MAX_DISCLOSURE: usize = 100;
const MAX_ROWS: usize = 500;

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
    /// The relationship, also given in words in the model.
    pub change: Change,
    /// One-based position in the original document, absent for additions.
    pub before: Option<usize>,
    /// One-based position in the revised document, absent for removals.
    pub after: Option<usize>,
    /// The line without its newline. Tabs remain literal. Other controls are escaped.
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
    /// One document has a trailing CR on every line and the other has none.
    pub different_endings: bool,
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

// Keep tabs only here. Splitting before escaping distinguishes literal backslash escapes
// in a document from actual control characters.
fn document_line(line: &str) -> String {
    let mut parts = line.split('\t');
    let mut shown = crate::echo::escape(parts.next().unwrap_or_default());
    for part in parts {
        shown.push('\t');
        shown.push_str(&crate::echo::escape(part));
    }
    shown
}

/// Compare documents supplied by the host. Inputs over either per-document bound are refused.
/// The LCS uses at most [`MAX_WORK`] cells and at most [`MAX_BYTES`] bytes per document.
/// LF separates lines. Tabs are literal. CR and other controls remain visible in escaped form.
pub fn compare(before: &str, after: &str) -> Result<Comparison, Limit> {
    fn lines<'a>(text: &'a str, name: &str) -> Result<Vec<&'a str>, Limit> {
        if text.len() > MAX_BYTES {
            return Err(Limit(format!(
                "{name} has {} bytes, exceeding the limit of {MAX_BYTES} bytes per document.",
                text.len()
            )));
        }
        let lines = text.split_terminator('\n');
        let count = lines.clone().count();
        if count > MAX_LINES {
            return Err(Limit(format!(
                "{name} has {count} lines, exceeding the limit of {MAX_LINES} lines per document."
            )));
        }
        Ok(lines.collect())
    }
    let left = lines(before, "Before")?;
    let right = lines(after, "After")?;
    let different_endings = !left.is_empty()
        && !right.is_empty()
        && ((left.iter().all(|s| s.ends_with('\r')) && right.iter().all(|s| !s.ends_with('\r')))
            || (right.iter().all(|s| s.ends_with('\r'))
                && left.iter().all(|s| !s.ends_with('\r'))));
    let mut before_line = 1..;
    let mut after_line = 1..;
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
                before: if change == Change::Added {
                    None
                } else {
                    before_line.next()
                },
                after: if change == Change::Removed {
                    None
                } else {
                    after_line.next()
                },
                text: document_line(text),
            }
        })
        .collect();
    Ok(Comparison {
        rows,
        different_endings,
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

fn node(kind: &str, properties: &[(&str, &str)], children: Vec<Node>) -> Node {
    Node {
        kind: kind.into(),
        properties: properties
            .iter()
            .map(|(k, v)| (k.to_string(), Value::Text(v.to_string())))
            .collect(),
        children,
        hint: Default::default(),
        replacement: None,
    }
}

fn text(s: &str) -> Node {
    node("text", &[("content", s)], vec![])
}

// At most 4,000 comparison rows.
fn count(n: usize) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", n / 1000, n % 1000)
    }
}

fn ranges(rows: &[Row]) -> String {
    fn range(name: &str, mut numbers: impl DoubleEndedIterator<Item = usize>) -> String {
        match (numbers.next(), numbers.next_back()) {
            (Some(first), Some(last)) => {
                format!("{name} lines {} to {}", count(first), count(last))
            }
            (Some(first), None) => format!("{name} line {}", count(first)),
            _ => format!("No {name} lines"),
        }
    }
    format!(
        "{}, {}",
        range("Before", rows.iter().filter_map(|r| r.before)),
        range("After", rows.iter().filter_map(|r| r.after))
    )
}

fn table(chunk: &[Row]) -> Node {
    let caption = ranges(chunk);
    let mut children = vec![node(
        "group",
        &[("label", "Headers"), ("header", "column")],
        vec![
            text("Change"),
            text("Before line"),
            text("After line"),
            text("Text"),
        ],
    )];
    for row in chunk {
        let word = match row.change {
            Change::Same => "Same",
            Change::Removed => "Removed",
            Change::Added => "Added",
        };
        let number = |n: Option<usize>| n.map_or_else(|| text("None"), |n| text(&n.to_string()));
        // Text nodes require nonempty content. Keep the original blank in Row.
        let mut line = text(if row.text.is_empty() {
            "Blank line"
        } else {
            &row.text
        });
        line.hint.insert(
            model::PREFORMATTED.into(),
            Hint::Plain(Value::Text("preformatted".into())),
        );
        children.push(node(
            "group",
            &[("label", word), ("header", "row")],
            vec![text(word), number(row.before), number(row.after), line],
        ));
    }
    node("table", &[("caption", &caption)], children)
}

// Tabs, backslashes and quotes need one extra byte each in JSON. Other controls
// have already been made visible by document_line.
fn line_bytes(row: &Row) -> usize {
    row.text.len() + row.text.matches(['\t', '\\', '"']).count()
}

// Reserve changed rows before spending space on context. Leave half the model
// budget for row and table structure, omission messages and the enclosing screen.
struct Page<'a> {
    rows: &'a [Row],
    changes: usize,
    context_rows: usize,
    context_bytes: usize,
}

impl Page<'_> {
    // None keeps a short run inline in the surrounding table.
    fn context(&mut self, run: &[Row]) -> Option<Node> {
        let size = run.iter().map(line_bytes).sum::<usize>();
        if run.len() > MAX_DISCLOSURE || run.len() > self.context_rows || size > self.context_bytes
        {
            let message = if run.len() == 1 {
                "1 unchanged line is not shown".to_string()
            } else {
                format!("{} unchanged lines are not shown", count(run.len()))
            };
            return Some(text(&format!("{message}. {}.", ranges(run))));
        }
        self.context_rows -= run.len();
        self.context_bytes -= size;
        (run.len() >= FOLD_AT).then(|| disclosure(run))
    }
}

impl Comparison {
    fn page(&self) -> Page<'_> {
        let mut changes = 0;
        let mut bytes = model::MAX_BYTES / 2;
        for (index, row) in self.rows.iter().enumerate() {
            if row.change != Change::Same {
                let size = line_bytes(row);
                if changes == MAX_ROWS || size > bytes {
                    return Page {
                        rows: &self.rows[..index],
                        changes,
                        context_rows: 0,
                        context_bytes: 0,
                    };
                }
                changes += 1;
                bytes -= size;
            }
        }
        Page {
            rows: &self.rows,
            changes,
            context_rows: MAX_ROWS - changes,
            context_bytes: bytes,
        }
    }

    /// Whether [`Self::nodes`] shows every added and removed line. A page asking
    /// someone to approve the change must withhold approval when this is false.
    /// Counted or collapsed unchanged runs do not affect this answer.
    pub fn all_changes_shown(&self) -> bool {
        self.page().rows.len() == self.rows.len()
    }

    /// Append these children to one screen. The result and any partial-change
    /// warning precede the tables. At most 500 data rows are drawn, including
    /// disclosures for 6–100 unchanged lines. Longer runs and context that
    /// does not fit are counted with both line ranges. Changed lines take
    /// priority, in order, within 512 KiB of JSON-escaped line text.
    /// [`Self::rows`] always retains the full comparison.
    pub fn nodes(&self) -> Vec<Node> {
        let added = self
            .rows
            .iter()
            .filter(|r| r.change == Change::Added)
            .count();
        let removed = self
            .rows
            .iter()
            .filter(|r| r.change == Change::Removed)
            .count();
        let mut out = Vec::new();
        if added == 0 && removed == 0 {
            if self.before_missing_newline != self.after_missing_newline {
                return vec![text(if self.before_missing_newline {
                    "The only difference is that Before has no final newline."
                } else {
                    "The only difference is that After has no final newline."
                })];
            }
            out.push(text("The two documents are the same."));
        } else {
            let noun = if added == 1 { "line" } else { "lines" };
            out.push(text(&format!("{added} {noun} added, {removed} removed.")));
        }
        let mut page = self.page();
        let rows = page.rows;
        let shown = page.changes;
        let changes = added + removed;
        if shown < changes {
            if shown == 0 {
                out.push(text("The first changed line is too large to display. No lines of this comparison are shown."));
            } else {
                let total = count(changes);
                let kind = if changes == self.rows.len() {
                    "lines"
                } else {
                    "changed lines"
                };
                let warning = if shown == 1 {
                    format!("Only the first of {total} {kind} of this comparison is shown.")
                } else {
                    format!(
                        "Only the first {shown} of {total} {kind} of this comparison are shown."
                    )
                };
                out.push(text(&warning));
            }
        }
        if self.rows.is_empty() {
            out.push(text("Both documents are empty."));
        } else if added == self.rows.len() {
            out.push(text("Before is empty."));
        } else if removed == self.rows.len() {
            out.push(text("After is empty."));
        }
        if self.different_endings {
            out.push(text("The two documents use different line endings."));
        }
        if self.before_missing_newline {
            out.push(text("Before has no final newline."));
        }
        if self.after_missing_newline {
            out.push(text("After has no final newline."));
        }

        let mut start = 0;
        let mut offset = 0;
        for run in rows.chunk_by(|a, b| a.change == b.change) {
            if run[0].change == Change::Same {
                if let Some(context) = page.context(run) {
                    if start < offset {
                        out.push(table(&rows[start..offset]));
                    }
                    out.push(context);
                    start = offset + run.len();
                }
            }
            offset += run.len();
        }
        if start < rows.len() {
            out.push(table(&rows[start..]));
        }
        let tail = &self.rows[rows.len()..];
        if tail.iter().any(|r| r.change == Change::Same) {
            out.push(text(&format!(
                "The rest of the comparison is not shown. {}.",
                ranges(tail)
            )));
        }
        out
    }
}

fn disclosure(run: &[Row]) -> Node {
    let summary = format!("{} unchanged lines", run.len());
    let mut disclosure = node(
        crate::html::DISCLOSURE,
        &[
            ("summary", &summary),
            ("fallback", &summary),
            ("body", "These lines are the same in both documents."),
        ],
        vec![table(run)],
    );
    disclosure
        .properties
        .insert("level".into(), Value::Number(2));
    disclosure
}
