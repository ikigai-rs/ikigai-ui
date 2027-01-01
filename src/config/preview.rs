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
//! grant spelled with a final `*`, as `urn:cap:browse:read:*`) is not counted as holding the narrower grant a set names, and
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
//! A config the set may not read has no preview (`Denied`, before its label is said). A screen
//! the set may not read (the kernel refuses it, or a custom element in it, `Denied`) is left out
//! of the preview, even when the caller may read it; a reference inside a screen the set may not
//! read shows its fallback text ([`crate::reference`]).
//!
//! Whatever a face or a browser would read AFTER composition is read under the CALLER's
//! capability, so nothing in a preview is left to be read then: a `scene` is its replacement (its
//! accessible form, composed here), an `image` its alternative text, a map its table of places.
//! Checking such a name under the set first would not be enough: a resource may answer more to a
//! caller who holds more.
//!
//! A screen that does not load for any other reason says so in its place ([`NOT_LOADED`]), so a
//! broken screen is not taken for a withheld one and does not cost the rest of the preview.
//!
//! ## Never a preview inside a preview
//!
//! Every read carries the exclusion [`INSIDE`], and a preview asked for under it is refused, so
//! a config whose screen names its own preview cannot recurse (each level is a deep stack).
//!
//! ## Nothing in it can write
//!
//! Every `form` becomes a `group` with its label and description as text, and every `button`
//! becomes `text` saying it is not sent: there is no form to submit, at any target. Fields show
//! as they would; nothing carries them anywhere.
//!
//! ## What it does not show
//!
//! The config's navigation and its setting defaults. And a screen that names a HOST screen by
//! its own name (`urn:iki:ui:screen:name:{s}`) gets the active config's answer for that name, as
//! any read of it does, not the previewed config's.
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

use super::{Config, Configs, ENTRY, PREFIX, SOURCE_SUFFIX};
use crate::model::{self, Node, Value};
use crate::ConfigError;

/// A preview of config `c` under set `s` is `{PREFIX}{c}{PREVIEW}{s}`.
pub const PREVIEW: &str = ":preview:grant:";
/// What a button in a preview says after its label.
pub const NOT_SENT: &str = "(a button: a preview does not send it)";
/// What a form in a preview says after its label.
pub const FORM_NOTE: &str = "a form: it shows here and cannot be sent from a preview";

/// What a preview says in place of a screen that does not load for a reason other than its grants.
pub const NOT_LOADED: &str = "This screen does not load, for a reason other than its grants. Open \
     the screen itself to see why.";
/// What a preview says when the set may read none of the screens.
pub const NONE_READABLE: &str = "Under these grants, none of this layout's screens can be read.";
/// What an image in a preview says after its alternative text.
pub const IMAGE_NOTE: &str = "(an image: a preview does not load it)";
/// The exclusion every read inside a preview carries: a preview refuses to answer under it. An
/// exclusion, because narrowing never sheds one; a family of its own, so it satisfies no
/// contract's `urn:cap:…:*`.
pub const INSIDE: &str = "urn:cap:ui-preview:-nested";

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
    /// `urn:cap:`, a principal (a set is grants, not someone), and a scope named twice. A grant
    /// ending in `*` is taken as spelled: hosts mint them (`urn:cap:browse:read:*`), and like any
    /// other it must be held exactly.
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

fn heading(content: String, level: i64) -> Node {
    Node {
        kind: "heading".into(),
        properties: [
            ("content".to_string(), Value::Text(content)),
            ("level".to_string(), Value::Number(level)),
        ]
        .into(),
        ..text(String::new())
    }
}

/// `node` with nothing that writes and nothing left for a face to read: each form a group, each
/// button and image text, each scene its replacement, each map its table (in a replacement
/// too); and its headings below the preview's own two levels.
pub fn read_only(node: &Node) -> Option<Node> {
    if node.kind == "scene" {
        return node.replacement.as_deref().and_then(read_only);
    }
    let children: Vec<Node> = node.children.iter().filter_map(read_only).collect();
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
        "image" => text(format!(
            "{} {IMAGE_NOTE}",
            prop(node, "alt").unwrap_or("An image")
        )),
        "heading" => {
            let level = match node.properties.get("level") {
                Some(Value::Number(n)) => (n + 1).clamp(3, 6),
                _ => 3,
            };
            Node {
                hint: node.hint.clone(),
                ..heading(prop(node, "content").unwrap_or_default().into(), level)
            }
        }
        _ => Node {
            kind: node.kind.clone(),
            hint: node
                .hint
                .iter()
                .filter(|(k, _)| !k.starts_with(crate::map::HINTS))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            replacement: node
                .replacement
                .as_deref()
                .and_then(read_only)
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
/// it (`Denied`), or it is a host screen the host does not have, which leaves it out.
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
        Err(Error::Denied(_)) => Ok(None),
        Err(Error::NotFound(_) | Error::Unresolved(_)) if !matches!(from, From::Own(_)) => Ok(None),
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
    if inv
        .capability
        .scopes()
        .is_some_and(|held| held.contains(INSIDE))
    {
        return Err(Error::InvalidArgument {
            name: "preview".into(),
            detail: "a preview cannot show a preview".into(),
        });
    }
    holds(inv.capability, set)?;
    let mut scopes = set.scopes.clone();
    scopes.push(INSIDE.to_string());
    // Whether this host offers it, under the caller; then what it says, as the set reads it.
    configs.fetch(inv, name).await?;
    let source = Iri::parse(format!("{PREFIX}{name}{SOURCE_SUFFIX}"))
        .map_err(|e| Error::NotFound(e.to_string()))?;
    let config = match inv
        .issue_attenuated(Request::new(Verb::Source, source), scopes.clone())
        .await
    {
        Ok(source) => configs.read(name, &source)?,
        Err(Error::Denied(_)) => {
            return Err(Error::Denied(
                format!(
                    "the grant set `{}` may not read this layout, so there is nothing to preview",
                    set.name
                )
                .into(),
            ))
        }
        Err(e) => return Err(e),
    };
    let target = crate::setting::read(inv, "target")
        .await
        .unwrap_or_else(|_| "html".to_string());
    let descriptor = crate::target::read_descriptor(inv, &target).await?;
    let reach = crate::region::Reach::attenuated(scopes.clone());
    let mut children = vec![heading(line(&config, set), 1), text(sentence(set))];
    let before = children.len();
    for (label, from) in ordered(configs, &config) {
        let drawn = match screen(inv, &config, &from, &scopes).await {
            Ok(None) => continue,
            Ok(Some(node)) => {
                match crate::target::compose_within(inv, &node, &descriptor, &reach).await {
                    Ok(node) => descriptor.apply(&node),
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        };
        let node = match drawn {
            Ok(node) => read_only(&node),
            // A custom element in it the set may not read: the person would be refused it.
            Err(Error::Denied(_)) => continue,
            Err(_) => Some(text(NOT_LOADED.to_string())),
        };
        let Some(node) = node else { continue };
        let label = format!("Screen: {label}");
        children.push(group(label.clone(), vec![heading(label, 2), node]));
    }
    if children.len() == before {
        children.push(text(NONE_READABLE.to_string()));
    }
    let root = group(line(&config, set), children);
    model::validate(&root)?;
    crate::model_face(inv, &root)
}
