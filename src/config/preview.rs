//! Previews (ledger #5534): a ui-config as someone holding fewer grants would see it.
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:config:name:{c}:preview:grant:{set}` | composition | config `c` composed under the grant set `set` the host declares ([`super::Configs::grants`]) |
//!
//! ## Named sets, never a caller's list
//!
//! A preview names a SET the host declares ([`GrantSet`]: `reader`, `editor`, or what the host
//! calls its own), never a list of scopes a request carries. A host that declares none binds no
//! preview: the name is not answered at all.
//!
//! ## It never widens
//!
//! A caller may preview under a set only when it holds every grant the set names
//! ([`holds`]): root holds them all; any other capability must hold each one EXACTLY
//! ([`Capability::allows`]). Otherwise the preview is refused, `Denied`, in words that count
//! what is missing without naming it.
//!
//! `Capability::attenuate` keeps a grant only when it is held exactly, so the check is the same
//! rule, stated before any read: a BROAD grant (a path prefix a module reads as covering a
//! narrower path, as `urn:cap:fs:read:/` covers `urn:cap:fs:read:/notes` in `ikigai-fs`, or a
//! family form ending in `*`) is not counted as holding the narrower grant a set names, and
//! the preview is refused. This crate cannot read every module's grammar, and counting the
//! broad grant would let attenuation drop the set's grant silently, so the preview would show
//! LESS than the set while saying it shows the set. Refusing fails closed and says so; a host
//! whose people hold broad grants declares its sets in the same grants.
//!
//! Every read the preview makes for the config's screens is attenuated to the set
//! (`Invocation::issue_attenuated`): each screen compiles under it, and its references and
//! custom elements resolve under it ([`crate::target`]'s composition with a
//! [`crate::region::Reach`] that carries the set's scopes). An exclusion the caller holds stays
//! (attenuation never sheds one), and the caller's principal does not pass: a preview is
//! narrower than the set, never wider.
//!
//! ## What the set may not read is absent
//!
//! A config screen the set may not read (the kernel refuses it, `Denied`) is left out of the
//! preview, even when the caller may read it; a reference inside a screen the set may not read
//! shows its fallback text ([`crate::reference`]); a `scene` whose datum the set may not read is
//! withheld as a region withholds it, shown as its replacement (a face reads a datum after
//! composition, under the CALLER's capability, so it is checked here, under the set's).
//!
//! ## Nothing in it can write
//!
//! Every `form` becomes a `group` with its label and description as text, and every `button`
//! becomes `text` saying it is not sent: there is no form to submit, at any target. Fields show
//! as they would; nothing carries them anywhere.
//!
//! ## The preview line
//!
//! The first node is a level-1 `heading` that says it is a preview, of which config and under
//! which set ([`line()`]), then a sentence that nothing in it can be sent: what a screen reader
//! reads first, and what is seen first.
//!
//! ## Caching
//!
//! The set is in the preview's NAME, so the kernel never serves one set's answer for
//! another's; each read inside is attenuated, and the kernel keys a cached answer by the
//! capability it was computed under, so a screen composed under one set is never served to
//! another. A preview whose read swallowed a refusal is uncacheable, as every such answer is.

use std::collections::BTreeSet;

use ikigai_core::{
    is_deny_scope, Capability, Error, Invocation, Iri, Representation, Request, Verb,
};

use super::{Config, Configs, ENTRY, PREFIX};
use crate::model::{self, Node, Value};
use crate::ConfigError;

/// A preview of config `c` under set `s` is `{PREFIX}{c}{PREVIEW}{s}`.
pub const PREVIEW: &str = ":preview:grant:";
/// What a button in a preview says after its label.
pub const NOT_SENT: &str = "(a button: a preview does not send it)";
/// What a form in a preview says after its label.
pub const FORM_NOTE: &str = "a form: it shows here and cannot be sent from a preview";

/// The html face's screen name for the preview of `c` under `set`
/// (`config:name:{c}:preview:grant:{set}`, its `:` escaped in a page's node names as a lensed
/// screen's are): `urn:iki:ui:html:screen:{preview_name}` is the preview as HTML.
pub fn preview_name(c: &str, set: &str) -> String {
    format!("config:name:{c}{PREVIEW}{set}")
}

/// The preview's own name when `screen` is a preview's html screen name ([`preview_name`]),
/// each part `[a-z0-9-]`; else `None`.
pub fn preview_screen(screen: &str) -> Option<String> {
    let rest = screen.strip_prefix("config:name:")?;
    let (c, set) = rest.split_once(PREVIEW)?;
    (super::segment_ok(c) && super::segment_ok(set)).then(|| format!("{PREFIX}{c}{PREVIEW}{set}"))
}

/// The principal scope's prefix: never part of a set.
const PRINCIPAL: &str = "urn:cap:principal:";

/// A named grant set a host declares, which a config may be previewed under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantSet {
    /// The set's name, `[a-z0-9-]`: the `{set}` of the preview's name.
    pub name: String,
    /// What a person calls it, in the preview's line.
    pub label: String,
    /// Every grant the set holds.
    pub scopes: Vec<String>,
}

impl GrantSet {
    /// A set named `name`, called `label`, holding `scopes`. Refused in words: a name that is
    /// not `[a-z0-9-]`, a label that is empty or holds a control character, a scope that is not
    /// `urn:cap:`, a family form ending in `*` (a requirement, not a grant), a principal (a set
    /// is grants, not someone), and a scope named twice.
    pub fn new(name: &str, label: &str, scopes: &[&str]) -> Result<Self, ConfigError> {
        if !super::segment_ok(name) {
            return Err(ConfigError(format!(
                "`{}` is not a grant set's name: lowercase letters, digits and `-`",
                crate::echo::echo(name)
            )));
        }
        if label.trim().is_empty() || label.chars().any(char::is_control) {
            return Err(ConfigError(format!(
                "the grant set `{name}`'s label is words, with no control character"
            )));
        }
        let mut seen = BTreeSet::new();
        for s in scopes {
            let why = if !s.starts_with("urn:cap:") {
                Some("is not a grant (`urn:cap:`)")
            } else if s.ends_with('*') {
                Some("is a family form, which a contract requires and no one holds")
            } else if s.starts_with(PRINCIPAL) {
                Some("names someone; a set is grants, and a preview carries no principal")
            } else if !seen.insert(*s) {
                Some("is named twice")
            } else {
                None
            };
            if let Some(why) = why {
                return Err(ConfigError(format!(
                    "the grant set `{name}`: `{}` {why}",
                    crate::echo::echo(s)
                )));
            }
        }
        Ok(GrantSet {
            name: name.to_string(),
            label: label.to_string(),
            scopes: scopes.iter().map(|s| s.to_string()).collect(),
        })
    }
}

/// Whether `cap` holds at least as much as `set`: root, or every grant the set names held
/// exactly ([`Capability::allows`]); an exclusion the set names narrows and needs no holding.
/// Refused `Denied` otherwise, the sentence counting what is missing without naming it.
pub fn holds(cap: &Capability, set: &GrantSet) -> Result<(), Error> {
    if cap.is_root() {
        return Ok(());
    }
    let missing = set
        .scopes
        .iter()
        .filter(|s| !is_deny_scope(s) && !cap.allows(s))
        .count();
    if missing == 0 {
        return Ok(());
    }
    Err(Error::Denied(
        format!(
            "a preview under the grant set `{}` shows what that set may read, so it is open only \
             to a caller holding every grant the set names, each exactly; this caller lacks {} of \
             them (a broader grant that covers one is not counted)",
            set.name, missing
        )
        .into(),
    ))
}

/// The preview's line: what it is, of which config, under which set.
pub fn line(config: &Config, set: &GrantSet) -> String {
    format!(
        "Preview: the layout {} as {} would see it",
        config.label, set.label
    )
}

/// The sentence after the line.
pub fn sentence(set: &GrantSet) -> String {
    format!(
        "This is a preview under the grant set `{}`: only what those grants may read is shown, \
         and nothing in it can be sent.",
        set.name
    )
}

fn text(content: String) -> Node {
    Node {
        kind: "text".into(),
        hint: Default::default(),
        replacement: None,
        properties: [("content".to_string(), Value::Text(content))].into(),
        children: Vec::new(),
    }
}

fn group(label: String, children: Vec<Node>) -> Node {
    Node {
        kind: "group".into(),
        hint: Default::default(),
        replacement: None,
        properties: [("label".to_string(), Value::Text(label))].into(),
        children,
    }
}

fn prop<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    match node.properties.get(name) {
        Some(Value::Text(s)) => Some(s),
        _ => None,
    }
}

/// Every scene's datum in `node`.
fn datums(node: &Node, out: &mut BTreeSet<String>) {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind == "scene" {
            if let Some(d) = prop(n, "datum") {
                out.insert(d.to_string());
            }
        }
        stack.extend(n.children.iter());
    }
}

/// `node` with nothing that writes: each form a group, each button text (in a replacement
/// too), each scene whose datum is not in `readable` its replacement, or left out.
pub fn read_only(node: &Node, readable: &BTreeSet<String>) -> Option<Node> {
    if node.kind == "scene" && !prop(node, "datum").is_some_and(|d| readable.contains(d)) {
        // Withheld as a region withholds it: its replacement, which names no datum.
        return node
            .replacement
            .as_deref()
            .and_then(|r| read_only(r, readable));
    }
    let children: Vec<Node> = node
        .children
        .iter()
        .filter_map(|c| read_only(c, readable))
        .collect();
    Some(match node.kind.as_str() {
        "form" => {
            let label = prop(node, "label").unwrap_or("A form").to_string();
            let mut inside = vec![text(format!("{label}: {FORM_NOTE}."))];
            if let Some(d) = prop(node, "description") {
                inside.push(text(d.to_string()));
            }
            inside.extend(children);
            group(label, inside)
        }
        "button" => text(format!(
            "{} {NOT_SENT}",
            prop(node, "label").unwrap_or("A button")
        )),
        _ => Node {
            kind: node.kind.clone(),
            hint: node.hint.clone(),
            replacement: node
                .replacement
                .as_deref()
                .and_then(|r| read_only(r, readable))
                .map(Box::new),
            properties: node.properties.clone(),
            children,
        },
    })
}

/// Where one screen of a preview comes from.
enum From {
    /// The config's own screen of this name.
    Own(String),
    /// The host's screen of this name, read by its name (the host's entry screen's own).
    Host(String),
    /// The host's screen of this name, compiled from its source: its name answers the
    /// ACTIVE config, not the one previewed.
    HostSource(String),
}

/// What the person would see under `config`, in order, each with its label: the host's entry
/// (the config's `home`, else the host's own), each screen the host marks replaceable (the
/// config's where it replaces it, else the host's own), then the config's other screens.
fn ordered(configs: &Configs, config: &Config) -> Vec<(String, From)> {
    let i = &configs.inner;
    let mut out = vec![(
        i.entry.clone(),
        match config.screen(ENTRY) {
            Some(_) => From::Own(ENTRY.to_string()),
            None => From::Host(i.entry_host.clone()),
        },
    )];
    for s in &i.replaceable {
        let from = if config.replaces(s) && config.screen(s).is_some() {
            From::Own(s.clone())
        } else {
            From::HostSource(s.clone())
        };
        out.push((s.clone(), from));
    }
    for p in &config.screens {
        let shown =
            p.name == ENTRY || (config.replaces(&p.name) && i.replaceable.contains(&p.name));
        if !shown {
            out.push((p.name.clone(), From::Own(p.name.clone())));
        }
    }
    out
}

/// One screen of the preview as the set reads it, compiled; `None` when the set may not read
/// it (`Denied`), which leaves it out.
async fn screen(
    inv: &Invocation<'_>,
    config: &Config,
    from: &From,
    scopes: &[String],
) -> Result<Option<Node>, Error> {
    let iri = |s: String| Iri::parse(s).map_err(|e| Error::Endpoint(e.to_string()));
    let read = match from {
        From::Own(s) => {
            let iri = iri(format!("{PREFIX}{}:screen:name:{s}", config.name))?;
            inv.issue_attenuated(Request::new(Verb::Source, iri), scopes.to_vec())
                .await
        }
        From::Host(s) => {
            let iri = iri(format!("{}{s}", crate::screen::SCREEN_PREFIX))?;
            inv.issue_attenuated(Request::new(Verb::Source, iri), scopes.to_vec())
                .await
        }
        From::HostSource(s) => {
            let name = format!("{}{s}", crate::screen::SCREEN_PREFIX);
            let source = iri(format!("{name}:source"))?;
            match inv
                .issue_attenuated(Request::new(Verb::Source, source), scopes.to_vec())
                .await
            {
                Ok(source) => {
                    let request = crate::screen::compile_named(&name, source, None);
                    inv.issue_attenuated(request, scopes.to_vec()).await
                }
                Err(e) => Err(e),
            }
        }
    };
    match read {
        Ok(rep) => Ok(Some(model::parse(&rep.bytes)?)),
        // What the set may not read is absent; so is a host screen the host does not have.
        Err(Error::Denied(_) | Error::NotFound(_) | Error::Unresolved(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The preview of config `name` under `set` for `inv`'s caller.
pub(super) async fn answer(
    inv: &Invocation<'_>,
    configs: &Configs,
    name: &str,
    set: &GrantSet,
) -> Result<Representation, Error> {
    holds(inv.capability, set)?;
    let config = configs.fetch(inv, name).await?;
    let target = crate::setting::read(inv, "target")
        .await
        .unwrap_or_else(|_| "html".to_string());
    let descriptor = crate::target::read_descriptor(inv, &target).await?;
    let reach = crate::region::Reach::attenuated(set.scopes.clone());
    let mut children = vec![
        Node {
            kind: "heading".into(),
            hint: Default::default(),
            replacement: None,
            properties: [
                ("content".to_string(), Value::Text(line(&config, set))),
                ("level".to_string(), Value::Number(1)),
            ]
            .into(),
            children: Vec::new(),
        },
        text(sentence(set)),
    ];
    for (label, from) in ordered(configs, &config) {
        let Some(node) = screen(inv, &config, &from, &set.scopes).await? else {
            continue;
        };
        let node = crate::target::compose_within(inv, &node, &descriptor, &reach).await?;
        let node = descriptor.apply(&node)?;
        let mut wanted = BTreeSet::new();
        datums(&node, &mut wanted);
        let mut readable = BTreeSet::new();
        for d in wanted {
            let Ok(iri) = Iri::parse(d.as_str()) else {
                continue;
            };
            if reach.source(inv, iri).await.is_ok() {
                readable.insert(d);
            }
        }
        let Some(node) = read_only(&node, &readable) else {
            continue;
        };
        children.push(group(format!("Screen: {label}"), vec![node]));
    }
    let root = group(line(&config, set), children);
    model::validate(&root)?;
    crate::model_face(inv, &root)
}
