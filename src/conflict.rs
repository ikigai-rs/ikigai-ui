//! A form's 412, kept (ledger #5655): the person's values stay, what is stored now is shown
//! beside each field that differs, as text, and the form offers "Use my version" and "Start
//! again".
//!
//! A Sink that checks a version (`If-Match`, or a version field the form carries) refuses a
//! write made against an older one with 412 Precondition Failed. Without help the person's
//! typing is lost, or kept with no way to see what changed. [`kept`] turns the form the person
//! sent into the form to answer that 412 with:
//!
//! - every field holds what the person sent, fields of one name in the order they were sent and
//!   a checkbox by its name and its own value;
//! - a field whose stored value differs says so in its description, as text, starting
//!   [`STORED_NOW`], so it is read with the field (`aria-describedby`) and never only drawn;
//!   stored text is escaped as the library escapes what it repeats and shortened ([`shown`]);
//! - the version field the host names ([`Version`]) takes the STORED version, so "Use my
//!   version" is a write against the version now stored; any other hidden field keeps what was
//!   sent, and one stored differently is refused, since the person can neither see nor settle it;
//! - a password or a write-only field is never sent back to the page and nothing stored is shown
//!   for it ([`ENTER_AGAIN`]); a file must be chosen again ([`CHOOSE_AGAIN`]);
//! - the form's buttons are replaced by one submit button, [`USE_MINE`], carrying the name and
//!   value of the button the person pressed, and a link, [`START_AGAIN`], to the page the host
//!   names, which shows what is stored now (a plain GET, so it works with no script);
//! - the form's description says what happened, [`KEPT`], its first sentence the host's own when
//!   it passes one. It never says who changed it.
//!
//! Nothing here reads anything. The host reads the stored values under the viewer's own
//! capability, as it would to draw the form at all, and passes them in; a stored name the form
//! does not hold is never shown. The node is the same form, in the same place, with the same
//! children before its buttons, so drawn in the page's own screen it keeps the same ids. The
//! shell's script swaps a 412 answer holding a `form[data-ui-form]` of the sent form's id in
//! place of that form, and takes nothing else from the answer (shell rule 2b); with no script the
//! host answers the whole page with the kept form in it.

use std::collections::HashMap;

use ikigai_core::Error;

use crate::echo::{echo, escape};
use crate::model::{Hint, Node, Value};

/// The default first sentence of a kept form's description: what happened, never who did it.
/// A host replaces it with its own (`changed` in [`kept`]), such as "calendar.toml was changed on
/// disk at 10:41, after this page was opened."
pub const CHANGED: &str = "This changed after you opened the page.";
/// The rest of a kept form's description, after the first sentence.
pub const NOT_SAVED: &str = "Your changes are not saved. They are still in this form, and each \
     field that differs shows what is stored now.";
/// The whole default description of a kept form: [`CHANGED`] then [`NOT_SAVED`].
pub const KEPT: &str = "This changed after you opened the page. Your changes are not saved. They \
     are still in this form, and each field that differs shows what is stored now.";
/// What starts a field's description when its stored value differs from the person's.
pub const STORED_NOW: &str = "Stored now:";
/// The stored value, when it is empty.
pub const EMPTY: &str = "empty";
/// A checkbox stored checked.
pub const CHECKED: &str = "checked";
/// A checkbox stored not checked.
pub const NOT_CHECKED: &str = "not checked";
/// A password's or a write-only field's description when the form is kept: nothing typed or
/// stored in it is sent back to the page.
pub const ENTER_AGAIN: &str = "Enter this again: it is never sent back to the page.";
/// A file field's description when the form is kept: a chosen file is never sent back.
pub const CHOOSE_AGAIN: &str =
    "Choose the file again: a chosen file is never sent back to the page.";
/// Said after a choice's value that none of its options offers any longer.
pub const NOT_OFFERED: &str = "no longer offered";
/// The submit button of a kept form.
pub const USE_MINE: &str = "Use my version";
/// The link of a kept form, to the page showing what is stored now.
pub const START_AGAIN: &str = "Start again";
/// The most characters of a stored value a field's description shows; the rest is counted.
pub const SHOWN: usize = 200;

/// Where the host keeps the version a save is checked against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version<'a> {
    /// A field of the form, by name: it takes the stored version, so the next save is checked
    /// against what is stored now. It must be in the form and in `stored`.
    Field(&'a str),
    /// No field: the host sends the version in a header (`If-Match`) and keeps it itself.
    Header,
}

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

/// A field's `input`, compared as the browser compares the html face's `type`: ASCII case
/// folded, `text` when none.
fn input(node: &Node) -> String {
    text(node, "input").unwrap_or("text").to_ascii_lowercase()
}

/// The values of `name` in `pairs`, in order.
fn all<'a>(pairs: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    pairs
        .iter()
        .filter(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
        .collect()
}

/// A path on the page's own origin, the same rule as `model::is_same_origin_path` (ledger
/// #5654): one `/`, then no `/` right after it, no `\`, whitespace or control character, and
/// a path `ikigai_fn::html::safe_href` keeps as it is.
fn same_origin_path(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('/') else {
        return false;
    };
    !rest.starts_with('/')
        && !s
            .chars()
            .any(|c| c == '\\' || c.is_whitespace() || c.is_control())
        && ikigai_fn::html::safe_href(s).is_some_and(|h| h == s)
}

/// CRLF and LF are the same text.
fn same(a: &str, b: &str) -> bool {
    a.replace("\r\n", "\n") == b.replace("\r\n", "\n")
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

/// Stored text as a person is shown it: control and format characters (the right-to-left
/// overrides among them) in the library's escaped form, `\u{…}`, and at most [`SHOWN`]
/// characters, then how many were left out.
pub fn shown(value: &str) -> String {
    if value.is_empty() {
        return EMPTY.into();
    }
    let value = value.replace("\r\n", "\n");
    let count = value.chars().count();
    let head: String = value.chars().take(SHOWN).collect();
    let mut out = escape(&head);
    if count > SHOWN {
        let left = count - SHOWN;
        let unit = if left == 1 { "character" } else { "characters" };
        out.push_str(&format!("… ({left} more {unit} not shown)"));
    }
    out
}

/// `said` before the field's own description.
fn prefix(node: &mut Node, said: &str) {
    let description = match text(node, "description") {
        Some(own) => format!("{said} {own}"),
        None => said.to_string(),
    };
    set(node, "description", &description);
}

/// `{STORED_NOW} {what}.`, before the field's own description.
fn describe(node: &mut Node, what: &str) {
    prefix(node, &format!("{STORED_NOW} {what}."));
}

/// A choice's option label for `value`, or none when no option offers it.
fn option_label(choice: &Node, value: &str) -> Option<String> {
    choice
        .children
        .iter()
        .find(|o| o.kind == "option" && text(o, "value").unwrap_or("") == value)
        .map(|o| text(o, "label").unwrap_or(value).to_string())
}

/// Which stored values mean a checkbox is checked: `true`, or the checkbox's own value (`on`
/// or empty when it names none). `false`, or another checkbox's of the same name, means not checked.
fn stored_checked(value: &str, own: Option<&str>) -> bool {
    value == "true" || is_own(value, own)
}

/// Whether `value` is the checkbox's own. One that names none is sent empty by the html face
/// (`value=""`) and `on` by a browser given no `value` at all, so either is its own.
fn is_own(value: &str, own: Option<&str>) -> bool {
    match own {
        Some(own) => value == own,
        None => value.is_empty() || value == "on",
    }
}

struct Keep<'a> {
    mine: &'a [(String, String)],
    stored: &'a [(String, String)],
    version: Version<'a>,
    /// How many fields of each name were met so far: repeated fields are matched in order.
    seen: HashMap<String, usize>,
    /// Each checkbox name's own values in the form.
    boxes: HashMap<String, Vec<String>>,
}

fn boxes(node: &Node, out: &mut HashMap<String, Vec<String>>) {
    if node.kind == "field" && input(node) == "checkbox" {
        if let Some(name) = text(node, "name") {
            let own = out.entry(name.into()).or_default();
            match text(node, "value") {
                Some(v) => own.push(v.into()),
                None => own.extend(["on".into(), String::new()]),
            }
        }
    }
    if node.kind != "form" {
        for c in &node.children {
            boxes(c, out);
        }
    }
}

impl Keep<'_> {
    fn nth(&mut self, name: &str) -> usize {
        let n = self.seen.entry(name.into()).or_default();
        let at = *n;
        *n += 1;
        at
    }

    fn field(&mut self, node: &Node, out: &mut Node) -> Result<(), Error> {
        let Some(name) = text(node, "name").map(str::to_string) else {
            return Ok(());
        };
        out.properties.remove("error");
        let kind = input(node);
        // Counted for every field but a checkbox, a write-only one too: what was sent for it must
        // never be taken for the next field of its name.
        let at = if kind == "checkbox" {
            0
        } else {
            self.nth(&name)
        };
        if node.properties.contains_key("resource") || kind == "password" {
            // Written, never read back: nothing typed or stored goes to the page.
            out.properties.remove("value");
            prefix(out, ENTER_AGAIN);
            return Ok(());
        }
        if kind == "file" {
            out.properties.remove("value");
            prefix(out, CHOOSE_AGAIN);
            return Ok(());
        }
        if kind == "checkbox" {
            let own = text(node, "value");
            let checked = self.mine.iter().any(|(n, v)| *n == name && is_own(v, own));
            for h in [crate::lens::CHECKED, crate::lens::GPUI_CHECKED] {
                if checked {
                    out.hint
                        .insert(h.into(), Hint::Plain(Value::Text("checked".into())));
                } else {
                    out.hint.remove(h);
                }
            }
            let stored = all(self.stored, &name);
            let mates = self.boxes.get(&name).cloned().unwrap_or_default();
            if let Some(bad) = stored
                .iter()
                .find(|v| !matches!(**v, "true" | "false") && !mates.iter().any(|m| m == *v))
            {
                return Err(refuse(format!(
                    "the stored value {:?} of the checkbox `{}` is not true, false or its own \
                     value",
                    echo(bad),
                    echo(&name)
                )));
            }
            if !stored.is_empty() {
                let was = stored.iter().any(|v| stored_checked(v, own));
                if was != checked {
                    describe(out, if was { CHECKED } else { NOT_CHECKED });
                }
            }
            return Ok(());
        }
        let stored = all(self.stored, &name).get(at).copied();
        if self.version == Version::Field(&name) {
            // The version: the stored one, so the next save is checked against it.
            set(out, "value", stored.unwrap_or(""));
            return Ok(());
        }
        let sent = all(self.mine, &name).get(at).copied();
        if kind == "hidden" {
            // The person cannot see or settle a hidden field: it keeps what was sent, and one
            // whose stored value differs is refused.
            let value = sent.or_else(|| text(node, "value")).unwrap_or("");
            // A hidden field beside a checkbox of its name is the value sent when it is not
            // ticked: the checkbox says what is stored.
            if !self.boxes.contains_key(&name) && stored.is_some_and(|s| !same(s, value)) {
                return Err(refuse(format!(
                    "the hidden field `{}` is stored differently now; the person can neither \
                     see nor settle it",
                    echo(&name)
                )));
            }
            set(out, "value", value);
            return Ok(());
        }
        let value = sent.unwrap_or("");
        set(out, "value", value);
        if let Some(s) = stored.filter(|s| !same(s, value)) {
            describe(out, &shown(s));
        }
        Ok(())
    }

    fn choice(&mut self, node: &Node, out: &mut Node) {
        let Some(name) = text(node, "name").map(str::to_string) else {
            return;
        };
        out.properties.remove("error");
        let at = self.nth(&name);
        let sent = all(self.mine, &name).get(at).copied();
        let value = sent.unwrap_or("");
        set(out, "value", value);
        let stored = all(self.stored, &name).get(at).copied();
        if let Some(s) = stored.filter(|s| *s != value) {
            match option_label(node, s) {
                Some(label) => describe(out, &shown(&label)),
                None => describe(out, &format!("{}, {NOT_OFFERED}", shown(s))),
            }
        }
        if sent.is_some() && option_label(node, value).is_none() {
            prefix(
                out,
                &format!("Your choice, {}, is {NOT_OFFERED}.", shown(value)),
            );
        }
    }

    fn keep(&mut self, node: &Node) -> Result<Option<Node>, Error> {
        let mut out = node.clone();
        match node.kind.as_str() {
            // The form's own buttons go: a kept form's choices are its own.
            "button" => return Ok(None),
            "field" => self.field(node, &mut out)?,
            "choice" => self.choice(node, &mut out),
            // An option is its choice's; a nested form is not this form's.
            "option" | "form" => {}
            _ => {
                let mut children = Vec::new();
                for c in &node.children {
                    if let Some(c) = self.keep(c)? {
                        children.push(c);
                    }
                }
                out.children = children;
            }
        }
        Ok(Some(out))
    }
}

/// The form's buttons, in order.
fn buttons<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
    for c in &node.children {
        match c.kind.as_str() {
            "button" => out.push(c),
            "form" => {}
            _ => buttons(c, out),
        }
    }
}

/// The fields and choices of `form` named `name`, in order (not those of a nested form).
fn named<'a>(node: &'a Node, name: &str, out: &mut Vec<&'a Node>) {
    for c in &node.children {
        if matches!(c.kind.as_str(), "field" | "choice") && text(c, "name") == Some(name) {
            out.push(c);
        }
        if c.kind != "form" {
            named(c, name, out);
        }
    }
}

/// Whether `node` can carry the version: a field whose value is sent back as it is stored.
fn carries_version(node: &Node) -> bool {
    node.kind == "field"
        && !node.properties.contains_key("resource")
        && !matches!(input(node).as_str(), "password" | "checkbox" | "file")
}

/// The form to answer a 412 with: `form` holding `mine` (the names and values the person sent,
/// in the request's order), what is `stored` now shown beside each field that differs, a
/// [`USE_MINE`] submit button and a [`START_AGAIN`] link to `again` (the page's own path, which
/// shows what is stored now).
///
/// - Fields that share a name are matched in the order they were sent, and so is `stored`; a
///   checkbox by its name and its own value (`on` or empty when it names none). More values of
///   one name than the form has fields for are left out.
/// - A checkbox's stored value means checked when it is `true` or the checkbox's own value, and
///   not checked when it is `false` or another checkbox's of the same name; anything else is
///   refused.
/// - `version` names the field that carries the version ([`Version::Field`]); it takes the
///   stored version. Every other hidden field keeps what was sent, and one whose stored value
///   differs is refused, naming it, since the person can neither see nor settle it. A host that
///   sends the version in a header passes [`Version::Header`].
/// - A password (any case of `input`) and a write-only field (one naming its own `resource`)
///   are never sent back, and nothing stored is shown for them; a file field says the file must
///   be chosen again.
/// - "Use my version" takes the name and value of the button the person pressed, when `mine`
///   holds one of the form's named buttons.
/// - `changed` replaces the description's first sentence ([`CHANGED`]); it never says who.
///
/// `form` is the host's own form as it draws it for a first visit, never one this function
/// answered earlier: that one's descriptions and its "Start again" would be repeated.
///
/// `stored` is what the host read under the viewer's own capability; a name in it that the form
/// does not hold is never shown.
///
/// Refused as `InvalidArgument`: a node that is not a form, a form that does not post, an
/// `again` that is not a path on the page's own origin, a version field missing from the form
/// or from `stored`, one that appears twice or cannot carry a version (a password, a write-only
/// field, a file, a checkbox or a choice), a hidden field stored differently, a checkbox stored as anything but
/// `true`, `false` or a value of its own, and an empty `changed`.
pub fn kept(
    form: &Node,
    mine: &[(String, String)],
    stored: &[(String, String)],
    version: Version<'_>,
    again: &str,
    changed: Option<&str>,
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
            "{:?}: Start again must be a path on the page's own origin",
            echo(again)
        )));
    }
    if let Version::Field(v) = version {
        let mut fields = Vec::new();
        named(form, v, &mut fields);
        if fields.is_empty() {
            return Err(refuse(format!(
                "the version field `{}` is not in the form; each save would be refused again",
                echo(v)
            )));
        }
        if fields.len() > 1 || !carries_version(fields[0]) {
            return Err(refuse(format!(
                "the version field `{}` must be one field that the page can send back; a \
                 password, a write-only field, a file, a checkbox or a choice cannot carry it",
                echo(v)
            )));
        }
        if all(stored, v).is_empty() {
            return Err(refuse(format!(
                "the version field `{}` has no stored value; each save would be refused again",
                echo(v)
            )));
        }
    }
    let first = match changed {
        None => CHANGED.to_string(),
        Some(c) if c.trim().is_empty() => {
            return Err(refuse("the sentence saying what changed is empty"));
        }
        Some(c) => escape(c.trim()),
    };
    let mut pressed = Vec::new();
    buttons(form, &mut pressed);
    // The last one sent: a hidden field of the button's name comes before it.
    let pressed = mine
        .iter()
        .rev()
        .find(|(n, v)| {
            pressed
                .iter()
                .any(|b| text(b, "name") == Some(n) && text(b, "value").unwrap_or("") == v)
        })
        .cloned();
    let mut keep = Keep {
        mine,
        stored,
        version,
        seen: HashMap::new(),
        boxes: HashMap::new(),
    };
    for c in &form.children {
        boxes(c, &mut keep.boxes);
    }
    let mut out = form.clone();
    let mut children = Vec::new();
    for c in &form.children {
        if let Some(c) = keep.keep(c)? {
            children.push(c);
        }
    }
    out.children = children;
    set(&mut out, "description", &format!("{first} {NOT_SAVED}"));
    let mut button = Node {
        kind: "button".into(),
        hint: Default::default(),
        replacement: None,
        properties: [("label".into(), Value::Text(USE_MINE.into()))].into(),
        children: Vec::new(),
    };
    if let Some((n, v)) = pressed {
        set(&mut button, "name", &n);
        set(&mut button, "value", &v);
    }
    out.children.push(button);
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
