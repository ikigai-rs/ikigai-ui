//! The inventory and the starting template (ledger #5533, design `docs/design/ui-config.md`
//! sections 1 and 9.4): someone who wants to write a ui-config asks the host what it supports,
//! and gets a starting file.
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:inventory` | composition | the kinds, custom elements, lenses, generated views and actions the CALLER may use, each with its contract: an HTML fragment (the default, `as=text/html`) or data (`as=application/json`) |
//! | `urn:iki:ui:config:name:template` | composition | a config generated from the caller's inventory, answered as any config is ([`crate::config`]): JSON, or `as=` an outline, an s-expression (each with a comment line on every part), Turtle or JSON-LD; its screen and element too |
//!
//! ## Under the caller's capability
//!
//! A host declares what a config here may use beside the kinds ([`Inventory`]): custom
//! elements, lenses over a resource, views and actions, each by the name a config's line uses.
//! The inventory answers each one by READING it through the kernel under the caller's
//! capability: an element's definition, a lens's definition and its lensed view of its focus, a view's
//! node, an action's form. Whatever that read refuses (a grant the caller lacks, a name that
//! does not resolve, an answer that is not what the entry says it is) is ABSENT: never listed as
//! denied, never named. The kinds are sealed and every caller may use them; they are always
//! listed, with their properties and children.
//!
//! ## The starting template
//!
//! `template` is a reserved config name, never a file: a host that ships a config by that name,
//! or names it its default, is refused at start ([`RESERVED`]). The template is generated from
//! the inventory the CALLER is answered ([`template`]), so it names nothing that inventory lacks:
//! one setting default, an element of its own, and an entry screen with one line per element,
//! lens, view and action listed. It is read back by the config reader and checked as a shipped
//! config is, so it compiles as it stands in both written forms; each written form carries a
//! comment line above every part saying what it is for.
//!
//! ## What each answer depends on
//!
//! | answer | depends on |
//! |---|---|
//! | the inventory | the caller's capability (the kernel's cache partitions by it), every entry's read above (an element's or a lens's definition, a lens's view, a view's node, an action's form), and the host's declaration, fixed at start |
//! | the template, each face | the caller's inventory, read through the kernel as data |
//! | the template's screen and element | the template, and what the screen's lines read when it is compiled, under the viewer's capability |
//!
//! Each read is issued through the kernel, so it is the answer's dependency: a change to any of
//! them (an edited definition, a cut) ends the cached inventory, and with it the template
//! (`tests/inventory.rs`).

use ikigai_core::{ArgRef, Error, Invocation, Iri, ReprType, Representation, Request, Verb};
use ikigai_fn::html::html_text;

use crate::config::{self, Config};
use crate::echo::echo;
use crate::model::{self, Children, Node, Value};
use crate::ConfigError;

/// The inventory.
pub const INVENTORY: &str = "urn:iki:ui:inventory";
/// The reserved config name of the starting template.
pub const TEMPLATE: &str = "template";
/// The starting template, `{config::PREFIX}template`.
pub const TEMPLATE_IRI: &str = "urn:iki:ui:config:name:template";
/// The inventory's page face, an HTML fragment.
pub const HTML: &str = "text/html; charset=utf-8";
/// The inventory's data face.
pub const JSON: &str = "application/json";
/// The faces the inventory answers with `as=`.
pub const FACES: [&str; 2] = ["text/html", JSON];
/// The most entries a host declares beside the kinds.
pub const MAX_ENTRIES: usize = 64;
/// Why a host may not ship a config named `template`, or open in it.
pub const RESERVED: &str = "`template` is a reserved ui-config name: \
urn:iki:ui:config:name:template is the starting template each caller is generated from their \
inventory, never a file, so a host may not ship a config by that name or open in it";

/// Which part of the inventory an entry is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Section {
    /// A core kind.
    Kind,
    /// A custom element ([`crate::element`]).
    Element,
    /// A lens over a resource ([`crate::lens`]).
    Lens,
    /// A view: a resource that answers a UI node.
    View,
    /// An action: a resource that answers a form.
    Action,
}

impl Section {
    /// Every section, in the order the inventory lists them.
    pub const ALL: [Section; 5] = [
        Section::Kind,
        Section::Element,
        Section::Lens,
        Section::View,
        Section::Action,
    ];

    /// Its word, in the data face.
    pub fn word(self) -> &'static str {
        match self {
            Section::Kind => "kind",
            Section::Element => "element",
            Section::Lens => "lens",
            Section::View => "view",
            Section::Action => "action",
        }
    }

    /// Its heading, on the page and in the template.
    pub fn heading(self) -> &'static str {
        match self {
            Section::Kind => "Kinds",
            Section::Element => "Elements",
            Section::Lens => "Lenses",
            Section::View => "Views",
            Section::Action => "Actions",
        }
    }
}

/// One entry a host declares: its section, the name a config's line uses, its label, and for a
/// lens its name and focus.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Declared {
    section: Section,
    name: String,
    label: String,
    lens: Option<(String, String)>,
}

/// What a host declares a config here may use beside the kinds. Built once, at start; refused
/// in words when an entry is not what its section says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    entries: Vec<Declared>,
}

fn refuse_entry(detail: impl std::fmt::Display) -> ConfigError {
    ConfigError(format!("the inventory: {detail}"))
}

impl Inventory {
    /// No entries beside the kinds.
    pub fn new() -> Self {
        Inventory::default()
    }

    fn add(mut self, d: Declared) -> Result<Self, ConfigError> {
        if self.entries.len() >= MAX_ENTRIES {
            return Err(refuse_entry(format!(
                "a host declares at most {MAX_ENTRIES} entries beside the kinds"
            )));
        }
        if d.label.trim().is_empty() || d.label.chars().any(char::is_control) {
            return Err(refuse_entry(format!(
                "`{}` has a label of words, with no control character",
                echo(&d.name)
            )));
        }
        if Iri::parse(d.name.clone()).is_err() || !d.name.contains(':') {
            return Err(refuse_entry(format!("`{}` is not an IRI", echo(&d.name))));
        }
        if d.name.starts_with(config::PREFIX) || d.name.starts_with(config::LISTING) {
            return Err(refuse_entry(format!(
                "`{}` is a ui-config's name; an entry is something every config here may use",
                echo(&d.name)
            )));
        }
        if d.name.starts_with("urn:cap:") {
            return Err(refuse_entry(format!(
                "`{}` is a grant, not something a config uses",
                echo(&d.name)
            )));
        }
        if self.entries.iter().any(|e| e.name == d.name) {
            return Err(refuse_entry(format!(
                "`{}` is declared twice",
                echo(&d.name)
            )));
        }
        self.entries.push(d);
        Ok(self)
    }

    /// A custom element, by its IRI (`urn:{ns}:ui:element:name:{e}`), which a config's line
    /// names as its kind.
    pub fn element(self, iri: &str, label: &str) -> Result<Self, ConfigError> {
        if !model::is_element(iri) {
            return Err(refuse_entry(format!(
                "`{}` is not a custom element's name (urn:{{ns}}:ui:element:name:{{e}})",
                echo(iri)
            )));
        }
        self.add(Declared {
            section: Section::Element,
            name: iri.into(),
            label: label.into(),
            lens: None,
        })
    }

    /// Lens `lens` over the resource `focus`: a config's line references its lensed view,
    /// `urn:iki:ui:view:lens:{lens}:resource:{focus}`.
    pub fn lens(self, lens: &str, focus: &str, label: &str) -> Result<Self, ConfigError> {
        if lens.is_empty()
            || !lens
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(refuse_entry(format!(
                "`{}` is not a lens's name",
                echo(lens)
            )));
        }
        if Iri::parse(focus.to_string()).is_err() || !focus.contains(':') {
            return Err(refuse_entry(format!("`{}` is not an IRI", echo(focus))));
        }
        self.add(Declared {
            section: Section::Lens,
            name: format!("{}{lens}:resource:{focus}", crate::lens::VIEW),
            label: label.into(),
            lens: Some((lens.into(), focus.into())),
        })
    }

    /// A view: a resource that answers a UI node, which a config's line references.
    pub fn view(self, iri: &str, label: &str) -> Result<Self, ConfigError> {
        self.add(Declared {
            section: Section::View,
            name: iri.into(),
            label: label.into(),
            lens: None,
        })
    }

    /// An action: a resource that answers a `form` node, which a config's line references.
    pub fn action(self, iri: &str, label: &str) -> Result<Self, ConfigError> {
        self.add(Declared {
            section: Section::Action,
            name: iri.into(),
            label: label.into(),
            lens: None,
        })
    }
}

/// One entry the caller may use: its section, the name a config's line uses, its label, and
/// its contract as data.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Listed {
    /// Its section.
    pub section: Section,
    /// What a config's line names: a kind's word, an element's IRI, the resource it references.
    pub name: String,
    /// What it is called.
    pub label: String,
    /// What using it takes, as data.
    pub contract: serde_json::Value,
}

impl Listed {
    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "section": self.section.word(),
            "name": self.name,
            "label": self.label,
            "contract": self.contract,
        })
    }
}

fn type_word(t: model::Type) -> String {
    format!("{t:?}").to_lowercase()
}

fn kind_entry(k: &model::Kind) -> Listed {
    let props = |list: &[(&str, model::Type)]| -> Vec<serde_json::Value> {
        list.iter()
            .map(|(n, t)| serde_json::json!({"name": n, "type": type_word(*t)}))
            .collect()
    };
    let children = match k.children {
        Children::Leaf => "none".to_string(),
        Children::Any => "any".to_string(),
        Children::Only(only) => only.to_string(),
    };
    Listed {
        section: Section::Kind,
        name: k.name.into(),
        label: k.name.into(),
        contract: serde_json::json!({
            "shape": format!("{}{}", model::KIND_PREFIX, k.name),
            "fallback": k.fallback,
            "required": props(k.required),
            "optional": props(k.optional),
            "children": children,
        }),
    }
}

async fn read(inv: &Invocation<'_>, iri: &str) -> Option<Representation> {
    let iri = Iri::parse(iri.to_string()).ok()?;
    inv.issue(Request::new(Verb::Source, iri)).await.ok()
}

/// Every field a form holds, by name, depth first.
fn fields(node: &Node, out: &mut Vec<String>) {
    if node.kind == "field" || node.kind == "choice" {
        if let Some(Value::Text(name)) = node.properties.get("name") {
            out.push(name.clone());
        }
    }
    for c in &node.children {
        fields(c, out);
    }
}

/// One declared entry, read under the caller's capability: `None` when that read is refused or
/// is not what the entry says it is.
async fn probe(inv: &Invocation<'_>, d: &Declared) -> Option<Listed> {
    let contract = match d.section {
        Section::Kind => return None,
        Section::Element => {
            let rep = read(inv, &d.name).await?;
            let def = crate::element::Definition::parse(&rep.bytes, &d.name).ok()?;
            let args: Vec<serde_json::Value> = def
                .arguments
                .iter()
                .map(|a| {
                    serde_json::json!({
                        "name": a.name,
                        "summary": a.summary,
                        "required": a.required,
                        "default": a.default,
                    })
                })
                .collect();
            serde_json::json!({
                "definition": d.name,
                "fallback": model::ELEMENT_FALLBACK,
                "arguments": args,
            })
        }
        Section::Lens => {
            let (lens, focus) = d.lens.as_ref()?;
            let def = read(inv, &format!("{}{lens}", crate::lens::NAME)).await?;
            let def = crate::lens::Lens::parse(&def.bytes, lens).ok()?;
            let view = read(inv, &d.name).await?;
            model::parse(&view.bytes).ok()?;
            serde_json::json!({"lens": lens, "focus": focus, "legend": def.legend})
        }
        Section::View => {
            let rep = read(inv, &d.name).await?;
            let node = model::parse(&rep.bytes).ok()?;
            serde_json::json!({"reads": d.name, "kind": node.kind})
        }
        Section::Action => {
            let rep = read(inv, &d.name).await?;
            let node = model::parse(&rep.bytes).ok()?;
            let form = find_form(&node)?;
            let mut names = Vec::new();
            fields(form, &mut names);
            let verb = match form.properties.get("verb") {
                Some(Value::Text(v)) => v.clone(),
                _ => "sink".into(),
            };
            serde_json::json!({"reads": d.name, "verb": verb, "fields": names})
        }
    };
    Some(Listed {
        section: d.section,
        name: d.name.clone(),
        label: d.label.clone(),
        contract,
    })
}

fn find_form(node: &Node) -> Option<&Node> {
    if node.kind == "form" {
        return Some(node);
    }
    node.children.iter().find_map(find_form)
}

/// What the caller of `inv` may use here: every kind, then each declared entry whose read
/// under that caller's capability answers what it says, in the order declared.
pub async fn listed(inv: &Invocation<'_>, inventory: &Inventory) -> Vec<Listed> {
    let mut out: Vec<Listed> = model::KINDS.iter().map(kind_entry).collect();
    for d in &inventory.entries {
        if let Some(l) = probe(inv, d).await {
            out.push(l);
        }
    }
    out
}

/// The inventory's data face: `{"@id": "urn:iki:ui:inventory", "entry": [...]}`.
pub fn json(listed: &[Listed]) -> serde_json::Value {
    serde_json::json!({
        "@id": INVENTORY,
        "template": TEMPLATE_IRI,
        "entry": listed.iter().map(Listed::json).collect::<Vec<_>>(),
    })
}

/// The inventory's page face: one section per part of the inventory, a heading, and a list in
/// which every entry is a disclosure (`<details>`) named by its label and the name a config
/// uses, its contract inside. Every entry is reached by keyboard (a `<summary>` takes focus) and
/// needs no script; each takes `base.css`'s `.ui-disclosure` style, whose padding gives the
/// summary a target of at least 24px (WCAG 2.2 target size).
pub fn html(listed: &[Listed]) -> String {
    let mut out = String::from("<div class=\"ui-inventory\">\n");
    for s in Section::ALL {
        let entries: Vec<&Listed> = listed.iter().filter(|l| l.section == s).collect();
        if entries.is_empty() {
            continue;
        }
        let id = format!("ui-inventory-{}", s.word());
        out.push_str(&format!(
            "<section aria-labelledby=\"{id}\">\n<h2 id=\"{id}\">{}</h2>\n<ul>\n",
            s.heading()
        ));
        for l in entries {
            let contract =
                serde_json::to_string_pretty(&l.contract).unwrap_or_else(|_| "{}".into());
            let name = if l.label == l.name {
                format!("<code>{}</code>", html_text(&l.name))
            } else {
                format!(
                    "{} <code>{}</code>",
                    html_text(&l.label),
                    html_text(&l.name)
                )
            };
            out.push_str(&format!(
                "<li><details class=\"ui-disclosure\"><summary>{name}</summary>\n<pre><code>{}</code></pre>\n</details></li>\n",
                html_text(&contract)
            ));
        }
        out.push_str("</ul>\n</section>\n");
    }
    out.push_str("</div>\n");
    out
}

/// The inventory's answer in the face `as=` names (the page fragment when none).
pub(crate) async fn answer(
    inv: &Invocation<'_>,
    inventory: &Inventory,
) -> Result<Representation, Error> {
    let face = crate::requested_face(inv)?;
    match face {
        None | Some("text/html") => {
            let listed = listed(inv, inventory).await;
            Ok(Representation::new(ReprType::new(HTML), html(&listed).into_bytes()).cacheable())
        }
        Some(JSON) => {
            let listed = listed(inv, inventory).await;
            let bytes =
                serde_json::to_vec(&json(&listed)).map_err(|e| Error::Endpoint(e.to_string()))?;
            Ok(Representation::new(ReprType::new(JSON), bytes).cacheable())
        }
        Some(other) => Err(Error::InvalidArgument {
            name: "as".into(),
            detail: format!(
                "`{}` is not a face of {INVENTORY}: it answers {}",
                echo(other),
                FACES.join(", ")
            ),
        }),
    }
}

/// The caller's inventory, read through the kernel as data, so it is the dependency of
/// whatever reads it.
pub(crate) async fn read_listed(inv: &Invocation<'_>) -> Result<Vec<Listed>, Error> {
    let iri = Iri::parse(INVENTORY.to_string()).map_err(|e| Error::Endpoint(e.to_string()))?;
    let rep = inv
        .issue(Request::new(Verb::Source, iri).with_arg("as", ArgRef::Inline(JSON.into())))
        .await?;
    let v: serde_json::Value =
        serde_json::from_slice(&rep.bytes).map_err(|e| Error::Endpoint(e.to_string()))?;
    let mut out = Vec::new();
    for e in v["entry"].as_array().into_iter().flatten() {
        let section = match e["section"].as_str() {
            Some("kind") => Section::Kind,
            Some("element") => Section::Element,
            Some("lens") => Section::Lens,
            Some("view") => Section::View,
            Some("action") => Section::Action,
            _ => continue,
        };
        let (Some(name), Some(label)) = (e["name"].as_str(), e["label"].as_str()) else {
            continue;
        };
        out.push(Listed {
            section,
            name: name.into(),
            label: label.into(),
            contract: e["contract"].clone(),
        });
    }
    Ok(out)
}

/// A value as an outline writes it.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What a required argument with no default is written as in the template: a number where its
/// summary asks for one, else its own name, for the author to replace.
fn placeholder(arg: &serde_json::Value) -> String {
    if let Some(d) = arg["default"].as_str() {
        return d.to_string();
    }
    let summary = arg["summary"].as_str().unwrap_or_default();
    if summary.contains("number") {
        return "1".into();
    }
    arg["name"].as_str().unwrap_or("value").to_string()
}

/// The comment each part of the template carries, keyed by what its line begins with in the
/// outline and in the s-expression.
const NOTES: [(&str, &str, &str); 4] = [
    (
        "config name=",
        "(config :name",
        "The starting template: a ui-config generated from what this host's inventory \
         (urn:iki:ui:inventory) lists for you. Rename it, keep what you need, and ship it as \
         config/{name}.outline or .sexpr.",
    ),
    (
        "setting name=",
        "(setting :name",
        "A setting default: screens open at this density; a person's own preference still wins.",
    ),
    (
        "element name=note",
        "(element :name \"note\"",
        "An element of this config's own, made of kinds: a note saying what the layout is for.",
    ),
    (
        "screen name=home",
        "(screen :name \"home\"",
        "The entry screen, shown in place of the host's home: one line for each element, lens, \
         view and action the inventory lists for you, each under the viewer's capability.",
    ),
];

/// The template's outline, generated from `listed`.
fn outline(listed: &[Listed]) -> String {
    let mut out = format!(
        "config name={TEMPLATE} label=\"Starting template\" summary=\"A starting point that uses only what this host lets you use.\"\n  \
         setting name=density value=\"compact\"\n  \
         element name=note\n    \
         text content=\"Say here what this layout is for, and who it is for.\"\n  \
         screen name=home\n    \
         group label=\"Home\"\n      \
         {}{TEMPLATE}:element:name:note\n",
        config::PREFIX
    );
    for s in [
        Section::Element,
        Section::Lens,
        Section::View,
        Section::Action,
    ] {
        let entries: Vec<&Listed> = listed.iter().filter(|l| l.section == s).collect();
        if entries.is_empty() {
            continue;
        }
        out.push_str(&format!("      group label=\"{}\"\n", s.heading()));
        for l in entries {
            if s == Section::Element {
                out.push_str(&format!(
                    "        {} {}={}",
                    l.name,
                    model::ELEMENT_FALLBACK,
                    quoted(&l.label)
                ));
                for a in l.contract["arguments"].as_array().into_iter().flatten() {
                    if a["required"].as_bool() == Some(true) {
                        if let Some(n) = a["name"].as_str() {
                            out.push_str(&format!(" {n}={}", quoted(&placeholder(a))));
                        }
                    }
                }
                out.push('\n');
            } else {
                out.push_str(&format!(
                    "        reference resource={} fallback={}\n",
                    l.name,
                    quoted(&format!(
                        "{}: shown only to a viewer who may read it.",
                        l.label
                    ))
                ));
            }
        }
    }
    out
}

/// The starting template for the inventory `listed`: read back by the config reader, so a
/// template that would not compile is refused here, never answered.
pub fn template(listed: &[Listed]) -> Result<Config, Error> {
    let text = outline(listed);
    let c = config::parse_outline(TEMPLATE, text.as_bytes())?;
    config::validate(&c)?;
    Ok(c)
}

/// `text`, a written form of the template, with a comment line (`mark`) above every part,
/// at the part's own indentation. `outline` picks which of each note's openings to match.
fn annotate(text: &str, mark: &str, outline: bool) -> String {
    let mut out = String::with_capacity(text.len() + 1024);
    for line in text.lines() {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        for (o, s, note) in NOTES {
            let opening = if outline { o } else { s };
            if trimmed.starts_with(opening) {
                out.push_str(&format!("{indent}{mark} {note}\n"));
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The template's outline, written by the config writer ([`Config::outline`]), each part
/// commented.
pub fn commented_outline(c: &Config) -> Result<String, Error> {
    Ok(annotate(&c.outline()?, "#", true))
}

/// The template's s-expression, written by the config writer ([`Config::sexpr`]), each part
/// commented.
pub fn commented_sexpr(c: &Config) -> Result<String, Error> {
    Ok(annotate(&c.sexpr()?, ";", false))
}
