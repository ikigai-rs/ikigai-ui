//! A form's 412, kept (ledger #5655): the person's values stay, what is stored now is shown
//! beside each field that differs, as text, and the form offers "Use mine" and "Start again".
//!
//! A Sink that checks a version (`If-Match`, or a hidden version field the form carries) refuses
//! a write made against an older one with 412 Precondition Failed. Without help the person's
//! typing is lost, or kept with no way to see what changed. [`kept`] turns the form the person
//! sent into the form to answer that 412 with:
//!
//! - every field holds what the person sent ([`Value`]s from the request's own body);
//! - a field whose stored value differs says so in its description, as text, starting
//!   [`STORED_NOW`], so it is read with the field (`aria-describedby`) and never only drawn;
//! - a hidden field (the version) takes the STORED value, so "Use mine" is a write against the
//!   version now stored, and the host's own check decides it again;
//! - a password is never sent back to the page: its value is dropped and nothing stored is shown;
//! - the form's buttons are replaced by one submit button, [`USE_MINE`], and a link,
//!   [`START_AGAIN`], to the page the host names, which shows what is stored now (a plain GET, so
//!   it works with no script);
//! - the form's description says what happened, [`KEPT`].
//!
//! Nothing here reads anything. The host reads the stored values under the viewer's own
//! capability, as it would to draw the form at all, and passes them in; a stored name the form
//! does not hold is never shown. The node is the same form, in the same place, with the same
//! children before its buttons, so drawn in the page's own screen it keeps the same ids. The
//! shell's script swaps a 412 answer holding a `form[data-ui-form]` of the sent form's id in
//! place of that form (shell rule 2); with no script the host answers the whole page with the
//! kept form in it.

use ikigai_core::Error;

use crate::model::{Hint, Node, Value};

/// The form's description when it is kept: what happened, and what the two choices do.
pub const KEPT: &str = "This was changed by someone else after you opened it. Your values are \
     kept. What is stored now is shown under each field that differs. Use mine saves your values \
     over it; Start again shows what is stored now.";
/// What starts a field's description when its stored value differs from the person's.
pub const STORED_NOW: &str = "Stored now:";
/// The stored value, when it is empty.
pub const EMPTY: &str = "empty";
/// A checkbox stored checked.
pub const CHECKED: &str = "checked";
/// A checkbox stored not checked.
pub const NOT_CHECKED: &str = "not checked";
/// A password's description when the form is kept: it is never sent back to the page.
pub const ENTER_AGAIN: &str = "Enter this again: a password is never sent back to the page.";
/// The submit button of a kept form.
pub const USE_MINE: &str = "Use mine";
/// The link of a kept form, to the page showing what is stored now.
pub const START_AGAIN: &str = "Start again";

/// The html face's checkbox hint (ledger #3531), `checked` when it starts checked.
const CHECKED_HINT: &str = crate::lens::CHECKED;

fn refuse(detail: impl Into<String>) -> Error {
    Error::InvalidArgument {
        name: "form".into(),
        detail: detail.into(),
    }
}

fn text<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    match node.properties.get(name) {
        Some(Value::Text(t)) => Some(t),
        _ => None,
    }
}

fn first<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

/// A path on the page's own origin: one `/`, then no `/` or `\` right after it, no whitespace
/// and no control character. A scheme, `//host` and a relative path are refused.
fn same_origin_path(path: &str) -> bool {
    let mut chars = path.chars();
    chars.next() == Some('/')
        && !matches!(chars.next(), Some('/' | '\\'))
        && !path.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// `value` as a property (the model refuses an empty text value, so empty is none).
fn set(node: &mut Node, name: &str, value: &str) {
    if value.is_empty() {
        node.properties.remove(name);
    } else {
        node.properties
            .insert(name.into(), Value::Text(value.to_string()));
    }
}

/// `{STORED_NOW} {what}.`, before the field's own description.
fn describe(node: &mut Node, what: &str) {
    let said = format!("{STORED_NOW} {what}.");
    let description = match text(node, "description") {
        Some(own) => format!("{said} {own}"),
        None => said,
    };
    set(node, "description", &description);
}

/// A choice's option label for `value`, else the value itself.
fn option_label(choice: &Node, value: &str) -> String {
    choice
        .children
        .iter()
        .find(|o| o.kind == "option" && text(o, "value").unwrap_or("") == value)
        .and_then(|o| text(o, "label"))
        .unwrap_or(value)
        .to_string()
}

fn keep(node: &Node, mine: &[(String, String)], stored: &[(String, String)]) -> Option<Node> {
    let mut out = node.clone();
    match node.kind.as_str() {
        // The form's own buttons go: a kept form's choices are its own.
        "button" => return None,
        "field" => {
            let Some(name) = text(node, "name").map(str::to_string) else {
                return Some(out);
            };
            out.properties.remove("error");
            match text(node, "input").unwrap_or("text") {
                "password" => {
                    out.properties.remove("value");
                    set(&mut out, "description", ENTER_AGAIN);
                }
                "hidden" => {
                    // The version: the stored one, so "Use mine" is checked against it.
                    if let Some(v) = first(stored, &name).or_else(|| first(mine, &name)) {
                        set(&mut out, "value", v);
                    }
                }
                "checkbox" => {
                    // A checkbox is sent only when checked.
                    let checked = first(mine, &name).is_some();
                    if checked {
                        out.hint.insert(
                            CHECKED_HINT.into(),
                            Hint::Plain(Value::Text("checked".into())),
                        );
                    } else {
                        out.hint.remove(CHECKED_HINT);
                    }
                    if let Some(s) = first(stored, &name) {
                        let was = !s.is_empty();
                        if was != checked {
                            describe(&mut out, if was { CHECKED } else { NOT_CHECKED });
                        }
                    }
                }
                _ => {
                    let value = first(mine, &name).unwrap_or("");
                    set(&mut out, "value", value);
                    if let Some(s) = first(stored, &name).filter(|s| *s != value) {
                        describe(&mut out, if s.is_empty() { EMPTY } else { s });
                    }
                }
            }
        }
        "choice" => {
            let Some(name) = text(node, "name").map(str::to_string) else {
                return Some(out);
            };
            out.properties.remove("error");
            let value = first(mine, &name).unwrap_or("");
            set(&mut out, "value", value);
            if let Some(s) = first(stored, &name).filter(|s| *s != value) {
                let label = option_label(node, s);
                describe(&mut out, if label.is_empty() { EMPTY } else { &label });
            }
        }
        // An option is its choice's; a nested form is not this form's.
        "option" | "form" => {}
        _ => {
            out.children = node
                .children
                .iter()
                .filter_map(|c| keep(c, mine, stored))
                .collect();
        }
    }
    Some(out)
}

/// The form to answer a 412 with: `form` holding `mine` (the names and values the person sent,
/// in the request's order), what is `stored` now shown beside each field that differs, a
/// [`USE_MINE`] submit button and a [`START_AGAIN`] link to `again` (the page's own path, which
/// shows what is stored now).
///
/// `stored` is what the host read under the viewer's own capability; a name in it that the form
/// does not hold is never shown. A hidden field takes its stored value (the version), so the
/// next save is checked against what is stored now.
///
/// Refused as `InvalidArgument`: a node that is not a form, a form that does not post (a read
/// has no stored version to lose), and an `again` that is not a path on the page's own origin.
pub fn kept(
    form: &Node,
    mine: &[(String, String)],
    stored: &[(String, String)],
    again: &str,
) -> Result<Node, Error> {
    if form.kind != "form" {
        return Err(refuse(format!("a {} is not a form", form.kind)));
    }
    if text(form, "method") != Some("post") {
        return Err(refuse(
            "only a form that posts has a stored version to keep",
        ));
    }
    if !same_origin_path(again) {
        return Err(refuse(format!(
            "{again:?}: Start again must be a path on the page's own origin"
        )));
    }
    let mut out = form.clone();
    out.children = form
        .children
        .iter()
        .filter_map(|c| keep(c, mine, stored))
        .collect();
    set(&mut out, "description", KEPT);
    out.children.push(Node {
        kind: "button".into(),
        hint: Default::default(),
        replacement: None,
        properties: [("label".into(), Value::Text(USE_MINE.into()))].into(),
        children: Vec::new(),
    });
    out.children.push(Node {
        kind: "link".into(),
        hint: Default::default(),
        replacement: None,
        properties: [
            ("label".into(), Value::Text(START_AGAIN.into())),
            ("href".into(), Value::Text(again.into())),
        ]
        .into(),
        children: Vec::new(),
    });
    crate::model::validate(&out)?;
    Ok(out)
}
