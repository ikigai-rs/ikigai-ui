//! Host-defined controls. Resolve and check the same declaration on each request.
//! A submitted choice may supply an argument to a Source, never its address.

use std::collections::{BTreeMap, BTreeSet};

use ikigai_core::{ArgRef, Error, Invocation, Iri, Request, Verb};
use serde::Deserialize;

use super::{invalid, model, text, Node, Value};

pub(super) const LINES: &str = "Enter one value per line. Blank lines are ignored.";
const ACTION: &str = "_action";
const LIMIT: usize = 256;

/// Split a text area into values, preserving order, duplicates and spaces within
/// nonblank lines. Browsers submit CRLF and native editors use LF.
pub fn lines(value: &str) -> Vec<String> {
    value
        .split(['\r', '\n'])
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// A host's form. The resource is the host's Sink that calls [`Plan::submit`].
#[derive(Debug, Clone, Copy)]
pub struct Plan<'a> {
    /// The visible form name.
    pub label: &'a str,
    /// The destination for both updating the fields and submitting.
    pub resource: &'a str,
    /// In reading order, with a controlling choice before its dependents.
    pub fields: &'a [Field<'a>],
}

/// A control with a visible name and an optional condition.
#[derive(Debug, Clone, Copy)]
pub struct Field<'a> {
    /// Unique ASCII letters, digits, underscores or hyphens. `_action` and `as` are reserved.
    pub name: &'a str,
    /// Visible label.
    pub label: &'a str,
    /// What the user can enter.
    pub control: Control<'a>,
    /// Require a nonblank answer when shown.
    pub required: bool,
    /// Show only when this earlier single choice has this value.
    pub when: Option<(&'a str, &'a str)>,
}

/// The input offered by a [`Field`].
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum Control<'a> {
    /// Single-line text.
    Text,
    /// One text value per line.
    List,
    /// A single selection.
    Choice(Options<'a>),
    /// One checkbox per option. Answers follow the catalog's order.
    Many(Options<'a>),
    /// A select over a names-only JSON string array at this fixed IRI.
    /// The host must publish only names here. No secret is dereferenced.
    SecretName(&'a str),
}

/// Where a choice gets its values and the words to show for them.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub enum Options<'a> {
    /// Pairs of (value, label).
    Fixed(&'a [(&'a str, &'a str)]),
    /// A JSON array of strings or objects with exactly `value` and `label`.
    Resource(&'a str),
    /// As above, passing an earlier choice under its own name as a Source argument.
    /// Until the choice is made this field is absent and the Source is not read.
    ForChoice {
        /// Fixed catalog IRI.
        resource: &'a str,
        /// Earlier single choice.
        choice: &'a str,
    },
}

/// Only checked, active answers reach the host. Empty optional scalars are absent.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Answer {
    /// Text or one choice's value.
    One(String),
    /// A list of lines or selected values.
    Many(Vec<String>),
    /// Only an identifier from the viewer's current list of names.
    SecretName(String),
}

/// The two buttons have separate outcomes. An update must never perform the write.
#[derive(Debug)]
#[non_exhaustive]
pub enum Submission {
    /// Render this form again with its new fields.
    Update(Node),
    /// The host can now apply its own authorization and write these answers.
    Ready(BTreeMap<String, Answer>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    value: String,
    label: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Name(String),
    Labeled(Item),
}

fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

async fn catalog(
    inv: &Invocation<'_>,
    name: &str,
    resource: &str,
    arg: Option<(&str, &str)>,
    secret: bool,
) -> Result<Vec<Item>, Error> {
    let bad = || {
        invalid(
            name,
            "The resource did not provide a valid list of choices.",
        )
    };
    let mut request = Request::new(Verb::Source, Iri::parse(resource).map_err(|_| bad())?)
        .with_arg("as", ArgRef::Inline(b"application/json".to_vec()));
    if let Some((key, value)) = arg {
        request = request.with_arg(key, ArgRef::Inline(value.as_bytes().to_vec()));
    }
    let rep = inv.issue(request).await?;
    if rep.repr_type.media_type != "application/json" || model::bound(&rep.bytes).is_err() {
        return Err(bad());
    }
    // Neither a parser error nor a rejected answer may repeat the resource's data.
    let entries: Vec<Entry> = serde_json::from_slice(&rep.bytes).map_err(|_| bad())?;
    entries
        .into_iter()
        .map(|entry| match entry {
            Entry::Name(value) if !secret || identifier(&value) => Ok(Item {
                label: value.clone(),
                value,
            }),
            Entry::Labeled(item) if !secret => Ok(item),
            _ => Err(bad()),
        })
        .collect()
}

impl<'a> Control<'a> {
    fn options(self) -> Option<Options<'a>> {
        match self {
            Self::Choice(o) | Self::Many(o) => Some(o),
            _ => None,
        }
    }

    fn parent(self) -> Option<&'a str> {
        match self.options() {
            Some(Options::ForChoice { choice, .. }) => Some(choice),
            _ => None,
        }
    }
}

impl Field<'_> {
    async fn items(&self, inv: &Invocation<'_>, parent: Option<&str>) -> Result<Vec<Item>, Error> {
        let items = match self.control.options() {
            Some(Options::Fixed(pairs)) => pairs
                .iter()
                .map(|&(value, label)| Item {
                    value: value.into(),
                    label: label.into(),
                })
                .collect(),
            Some(Options::Resource(iri)) => catalog(inv, self.name, iri, None, false).await?,
            Some(Options::ForChoice { resource, choice }) => {
                catalog(inv, self.name, resource, parent.map(|v| (choice, v)), false).await?
            }
            None => match self.control {
                Control::SecretName(iri) => catalog(inv, self.name, iri, None, true).await?,
                _ => return Ok(Vec::new()),
            },
        };
        let mut seen = BTreeSet::new();
        if items.len() > LIMIT
            || items.iter().any(|i| {
                i.value.trim().is_empty()
                    || i.value.contains(['\r', '\n', '\0'])
                    || i.label.trim().is_empty()
                    || !seen.insert(&i.value)
            })
        {
            return Err(invalid(
                self.name,
                "Provide at most 256 distinct choices with nonblank values and labels.",
            ));
        }
        Ok(items)
    }
}

type Values = BTreeMap<String, String>;

fn node<const N: usize>(kind: &str, properties: [(String, Value); N]) -> Node {
    Node {
        kind: kind.into(),
        properties: properties.into(),
        children: Vec::new(),
        hint: Default::default(),
        replacement: None,
    }
}

impl Field<'_> {
    // Consume only the controls this field would actually draw. Anything left
    // over at the end of a final submission is stale or forged.
    fn read(
        &self,
        values: &mut Values,
        items: &[Item],
        draft: bool,
    ) -> Result<Option<Answer>, Error> {
        if matches!(self.control, Control::Many(_)) {
            let mut selected = Vec::new();
            for item in items {
                // Stable across catalog reorderings. A field name cannot contain a dot.
                match values
                    .remove(&format!("{}.{}", self.name, item.value))
                    .as_deref()
                {
                    Some("on" | "true") => selected.push(item.value.clone()),
                    None | Some("false") => {}
                    _ => return Err(invalid(self.name, "Choose only the listed options.")),
                }
            }
            return Ok(Some(Answer::Many(selected)));
        }
        let value = values.remove(self.name).unwrap_or_default();
        if matches!(self.control, Control::List) {
            if value.contains('\0') {
                return Err(invalid(
                    self.name,
                    "Remove the null character from the list.",
                ));
            }
            return Ok(Some(Answer::Many(lines(&value))));
        }
        if value.is_empty() {
            return Ok(None);
        }
        if matches!(self.control, Control::Text) {
            if value.contains(['\r', '\n', '\0']) {
                return Err(invalid(
                    self.name,
                    "Enter one line without null characters.",
                ));
            }
            return Ok((!value.trim().is_empty()).then_some(Answer::One(value)));
        }
        if !items.iter().any(|i| i.value == value) {
            if draft && self.control.parent().is_some() {
                // The user changed the controlling choice. Reset a stale selection.
                return Ok(None);
            }
            return Err(invalid(self.name, "Choose a listed option."));
        }
        Ok(Some(if matches!(self.control, Control::SecretName(_)) {
            Answer::SecretName(value)
        } else {
            Answer::One(value)
        }))
    }

    fn boxes(&self, items: &[Item], selected: &[String]) -> Node {
        let instruction = if items.is_empty() {
            "No options available."
        } else if self.required {
            "Choose at least one."
        } else {
            "Choose any that apply."
        };
        let mut group = node("group", [text("label", self.label)]);
        group.children.push(node(
            "text",
            [text("content", &format!("{}. {instruction}", self.label))],
        ));
        for item in items {
            let mut checkbox = node(
                "field",
                [
                    text("name", &format!("{}.{}", self.name, item.value)),
                    text("label", &item.label),
                    text("input", "checkbox"),
                    text("value", "on"),
                ],
            );
            if selected.contains(&item.value) {
                for key in [crate::lens::CHECKED, crate::lens::GPUI_CHECKED] {
                    checkbox.hint.insert(
                        key.into(),
                        model::Hint::Plain(Value::Text("checked".into())),
                    );
                }
            }
            group.children.push(checkbox);
        }
        group
    }

    fn draw(&self, items: &[Item], answer: Option<&Answer>, controls_others: bool) -> Node {
        let choice = matches!(self.control, Control::Choice(_) | Control::SecretName(_));
        let mut n = node(
            if choice { "choice" } else { "field" },
            [
                text("name", self.name),
                text("label", self.label),
                ("required".into(), Value::Bool(self.required)),
            ],
        );
        let value = match answer {
            Some(Answer::Many(v)) if matches!(self.control, Control::Many(_)) => {
                return self.boxes(items, v)
            }
            Some(Answer::Many(v)) => v.join("\n"),
            Some(Answer::One(v) | Answer::SecretName(v)) => v.clone(),
            None => String::new(),
        };
        if !value.is_empty() {
            n.properties.insert("value".into(), Value::Text(value));
        }
        if choice {
            let option = |value: &str, label: &str| {
                node("option", [text("label", label), text("value", value)])
            };
            let prompt = if items.is_empty() {
                "No options available"
            } else {
                "Choose an option"
            };
            n.children.push(option("", prompt));
            n.children
                .extend(items.iter().map(|i| option(&i.value, &i.label)));
        }
        let help = match self.control {
            Control::List => {
                n.properties
                    .insert("input".into(), Value::Text("textarea".into()));
                LINES
            }
            Control::SecretName(_) => "Choose a secret name. Never enter its value.",
            _ if controls_others => "Choose an option, then select Update fields.",
            _ => return n,
        };
        n.properties
            .insert("description".into(), Value::Text(help.into()));
        n
    }
}

impl Plan<'_> {
    /// Initial form, with no selection assumed.
    pub async fn render(&self, inv: &Invocation<'_>) -> Result<Node, Error> {
        self.update(inv, BTreeMap::new()).await
    }

    /// Redisplay a draft, dropping inactive controls. This never returns answers for a write.
    pub async fn update(
        &self,
        inv: &Invocation<'_>,
        values: BTreeMap<String, String>,
    ) -> Result<Node, Error> {
        let mut children = Vec::new();
        self.resolve(inv, values, Some(&mut children)).await?;
        let button = |label: &str, value: &str| {
            node(
                "button",
                [
                    text("label", label),
                    text("name", ACTION),
                    text("value", value),
                ],
            )
        };
        if self.has_dependencies() {
            children.push(button("Update fields", "update"));
        }
        children.push(button("Submit", "submit"));
        super::assemble(self.label, self.resource, None, children)
    }

    fn has_dependencies(&self) -> bool {
        self.fields
            .iter()
            .any(|f| f.when.is_some() || f.control.parent().is_some())
    }

    /// Re-read catalogs through the submission's invocation. Pass the original pairs
    /// (e.g. from `ikigai_fn::html::form_pairs`) so duplicates can be refused.
    pub async fn submit(
        &self,
        inv: &Invocation<'_>,
        pairs: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Submission, Error> {
        let mut values = BTreeMap::new();
        for (key, value) in pairs {
            if values.insert(key, value).is_some() {
                return Err(invalid("form", "Give each control only once."));
            }
        }
        match values.remove(ACTION).as_deref() {
            Some("update") if self.has_dependencies() => {
                self.update(inv, values).await.map(Submission::Update)
            }
            None | Some("submit") => self.resolve(inv, values, None).await.map(Submission::Ready),
            _ => Err(invalid(ACTION, "Unknown form action.")),
        }
    }

    // Check the whole declaration before the first read. Requiring an earlier
    // choice rules out cycles, forward references and free text as arguments.
    fn controllers(&self) -> Result<BTreeSet<&str>, Error> {
        let mut names = BTreeSet::new();
        let mut choices = BTreeMap::new();
        let mut controllers = BTreeSet::new();
        for field in self.fields {
            let Field {
                name,
                label,
                control,
                when,
                ..
            } = *field;
            if !identifier(name)
                || matches!(name, ACTION | "as")
                || !names.insert(name)
                || label.trim().is_empty()
            {
                return Err(invalid(
                    "form",
                    "Each field needs a unique name and a visible label.",
                ));
            }
            for key in when.map(|(k, _)| k).into_iter().chain(control.parent()) {
                controllers.insert(key);
                if !choices.contains_key(key) {
                    return Err(invalid(
                        name,
                        "A dependent field must follow its controlling choice.",
                    ));
                }
            }
            if let Some((key, want)) = when {
                if let Some(Options::Fixed(items)) = choices.get(key) {
                    if !items.iter().any(|(value, _)| *value == want) {
                        return Err(invalid(
                            name,
                            "The controlling choice does not offer this value.",
                        ));
                    }
                }
            }
            if let Control::Choice(options) = control {
                choices.insert(name, options);
            }
        }
        Ok(controllers)
    }

    // Both paths check the controlling selection before reading any dependent catalog.
    async fn resolve(
        &self,
        inv: &Invocation<'_>,
        mut values: Values,
        mut draft: Option<&mut Vec<Node>>,
    ) -> Result<BTreeMap<String, Answer>, Error> {
        let controllers = self.controllers()?;
        let mut answers = BTreeMap::new();
        for field in self.fields {
            let Field {
                name,
                control,
                required,
                when,
                ..
            } = *field;
            let selected = |key: &str| match answers.get(key) {
                Some(Answer::One(value)) => Some(value.as_str()),
                _ => None,
            };
            if when.is_some_and(|(key, want)| selected(key) != Some(want)) {
                continue;
            }
            let parent = control.parent().and_then(selected);
            if control.parent().is_some() && parent.is_none() {
                continue;
            }
            let items = field.items(inv, parent).await?;
            let answer = field.read(&mut values, &items, draft.is_some())?;
            if let Some(children) = &mut draft {
                children.push(field.draw(&items, answer.as_ref(), controllers.contains(name)));
            } else if required
                && (answer.is_none() || matches!(&answer, Some(Answer::Many(v)) if v.is_empty()))
            {
                if when.is_some() || control.parent().is_some() {
                    return Err(invalid(
                        name,
                        format!("Select Update fields, then fill in {}.", field.label),
                    ));
                }
                return Err(invalid(name, "This field is required."));
            }
            if let Some(answer) = answer {
                answers.insert(name.into(), answer);
            }
        }
        if draft.is_none() && !values.is_empty() {
            return Err(invalid(
                "form",
                "Submit only the fields and choices currently shown.",
            ));
        }
        Ok(answers)
    }
}
