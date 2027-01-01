//! ui-configs (ledger #5204, design `docs/design/ui-config.md`): a named arrangement of screens,
//! a config's own custom elements and setting defaults, which a host ships one or more of, one
//! the default, and, when it allows it, lets a person choose among.
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:config` | composition | the configs this caller may choose here, as JSON ([`LISTING`]) |
//! | `urn:iki:ui:config:name:{c}` | data | one config, as JSON (the default): its label, summary, setting defaults, the host screens it replaces, its own screens and elements; with `as=` ([`FACES`], ledger #5217) written out as an outline (`text/plain`), an s-expression (`text/x-ikigai-ui-sexpr`), Turtle (`text/turtle`) or JSON-LD (`application/ld+json`), each from the one compiled [`Config`] ([`Config::outline`], [`Config::sexpr`], [`Config::turtle`], [`Config::json_ld`]); cacheable, hanging from its `:source`; any other `as=` refused, the sentence naming these |
//! | `urn:iki:ui:config:name:{c}:source` | a host's artifact | its written form: compiled in, or the file `config/{c}.outline` (or `.sexpr`) under the host's UI directory, which wins |
//! | `urn:iki:ui:config:name:{c}:screen:name:{s}` | composition | a config's own screen, compiled like any screen ([`crate::screen::compile`]) |
//! | `urn:iki:ui:config:name:{c}:element:name:{e}` | composition | a config's own custom element, an expansion into kinds, usable only inside that config |
//! | `urn:iki:ui:config:name:template` | composition | reserved: the starting template generated from the caller's inventory, with [`Configs::inventory`] ([`crate::inventory`], ledger #5533); never a file, never listed or chosen; a host shipping a config by that name, or opening in it, is refused at start |
//! | `urn:iki:ui:config:name:{c}:preview:grant:{set}` | composition | config `c` as someone holding only the grant set `set` the host declares would see it, with [`Configs::grants`] ([`preview`], ledger #5534): refused unless the caller holds every grant of the set exactly; nothing in it can be sent |
//! | `urn:iki:ui:inventory` | composition | what a config here may use, under the caller's capability, with [`Configs::inventory`] ([`crate::inventory`]) |
//! | `urn:iki:ui:setting:name:config` | setting | the active config, through the setting stack ([`crate::setting::CONFIG`]) |
//! | `urn:iki:ui:screen:name:{entry}` | composition | the host's entry screen: the active config's `home`, else the host's own |
//! | `urn:iki:ui:screen:name:{s}` for a screen the host marks replaceable | composition | the active config's screen `s` when it replaces it, else the host's own source |
//!
//! ## The written forms
//!
//! A config is DATA, an outline or an s-expression datum; both are read into one [`Config`]
//! ([`parse`]), and a test holds them equal for every config a host ships
//! ([`Config::positionless`]).
//!
//! ```text
//! config name=compact label="Compact" summary="The same tasks with less on each screen."
//!   setting name=density value=compact
//!   replace screen=contact
//!   element name=note
//!     text content="Less on each screen."
//!   screen name=home
//!     group label="Home"
//!       urn:iki:ui:config:name:compact:element:name:note
//! ```
//!
//! ```lisp
//! (config :name "compact" :label "Compact" :summary "The same tasks with less on each screen."
//!   (setting :name "density" :value "compact")
//!   (replace :screen "contact")
//!   (element :name "note" (text :content "Less on each screen."))
//!   (screen :name "home"
//!     (group :label "Home" (urn:iki:ui:config:name:compact:element:name:note))))
//! ```
//!
//! A screen's or an element's body is a screen source ([`crate::screen`], [`crate::sexpr`]),
//! compiled by the same step as every screen, under the VIEWER's capability: a config declares
//! no authority and holds none, so what the viewer may not read is never shown. A config screen
//! (or element) that names a resource the viewer's capability may not read is REFUSED for that
//! viewer, with the kernel's own refusal: it is not answered with the part left out
//! (`tests/config.rs`, `a_config_screen_naming_what_the_viewer_may_not_read_is_refused_for_that_viewer`).
//!
//! A config's own references (its screens and elements naming each other, and a host screen
//! that shows one of them under it: the entry shows `home`, a replaced screen the config's
//! screen of that name) form a graph that is checked when the config is read: a cycle is
//! refused, and so is a chain longer than [`MAX_CHAIN`], each naming the line.
//!
//! ## What a config may not do
//!
//! Each is refused at validation, `InvalidArgument`, with a sentence naming the line (an
//! outline) or the form (an s-expression):
//!
//! - name a kind that does not exist (a word that is not a kind, or a `urn:iki:ui:kind:` name);
//! - carry style or script (a `style`, `stylesheet` or `script` part, a `style`, `class` or
//!   event-handler property, a value holding `<script`, `<style` or `javascript:`);
//! - declare authority (a `requires`, `grant`, `capability` or `authority` part or property,
//!   or a `urn:cap:` name);
//! - use another config's names (`urn:iki:ui:config:name:{other}:…`), or an element of its own
//!   it does not declare;
//! - set a setting it may not default ([`defaultable`]) or a value the setting does not admit;
//! - name its own parts in a cycle, or in a chain longer than [`MAX_CHAIN`];
//! - replace a host screen the host did not mark replaceable ([`Configs::new`],
//!   [`Configs::read`] for a directory's file).
//!
//! ## Where a setting's value comes from
//!
//! The active config's setting defaults are read from its SOURCE, through the kernel, inside
//! the setting's own answer and under the caller's capability ([`Configs::layer`], used by
//! [`crate::preference::Preferences::space`]): the kernel records the source as the answer's
//! dependency, so an edit to `config/{c}.outline` cuts every cached setting that took a value
//! from it, and the next read answers the file's new value. Nothing an answer returns comes
//! from process state the kernel does not track. The `config` setting itself answers the
//! choice the stack resolves (the host's default or pin, the person's pair); where that choice
//! is not available here (not shipped, or its file does not load), the other settings take the
//! default config's defaults, and the host's screens show the default's and say so
//! ([`FELL_BACK`]).
//!
//! A config adds names only under its own (`urn:iki:ui:config:name:{c}:…`). The UI directory's
//! rule ("a directory cannot add a name") still holds for the host's names: a host ships a
//! config's source as an [`crate::Artifact`], so a directory can replace a shipped config's file
//! but cannot add a config.
//!
//! ## Host policy
//!
//! [`Policy`]: `ui.config.default` (a name) and `ui.config.switch` (`off` or `shipped`) in the
//! host's configuration. With `off` (the default) the default is the only config: the listing
//! answers it alone, a request naming another is refused (NotFound), the `config` setting is
//! pinned ([`Configs::host`]), so a person's stored choice is ignored and a preference body
//! naming it is refused as any name a person does not set. A host with neither key behaves as
//! it did before configs existed.

use std::collections::BTreeMap;
use std::sync::Arc;

use ikigai_core::{
    ArgSpec, AsyncFnEndpoint, Description, EndpointSpace, Error, Exact, Invocation, InvokeFuture,
    Iri, Kernel, ReprType, Representation, Request, UriTemplate, Verb,
};
use ikigai_sexpr::Sexpr;

use crate::echo::{echo, escape};
use crate::model::{self, Node, Value};
use crate::screen::{Head, Line, Outline};
use crate::setting::{self, Source, Stack};
use crate::{Artifact, ConfigError};

pub mod preview;
mod write;

pub use preview::{holds, preview_name, preview_screen, GrantSet, FORM_NOTE, NOT_SENT, PREVIEW};

/// The listing: the configs this caller may choose here.
pub const LISTING: &str = "urn:iki:ui:config";
/// One config is `{PREFIX}{c}`.
pub const PREFIX: &str = "urn:iki:ui:config:name:";
/// A config's written form is `{PREFIX}{c}{SOURCE_SUFFIX}`.
pub const SOURCE_SUFFIX: &str = ":source";
/// The outline form's media type.
pub const OUTLINE: &str = "text/plain; charset=utf-8";
/// The s-expression form's media type.
pub const SEXPR: &str = crate::sexpr::MEDIA_TYPE;
/// The library's default config name ([`setting::CONFIG_DEFAULT`]).
pub const DEFAULT: &str = setting::CONFIG_DEFAULT;
/// A config's entry screen: what the host's entry shows.
pub const ENTRY: &str = "home";
/// What the listing and a config answer.
pub const JSON: &str = "application/json";
/// A config's graph as Turtle (`as=text/turtle`).
pub const TURTLE: &str = "text/turtle";
/// A config's graph as JSON-LD (`as=application/ld+json`).
pub const JSON_LD: &str = model::JSON_LD;
/// Every face `urn:iki:ui:config:name:{c}` answers with `as=`, the first the default: today's
/// JSON, the outline, the s-expression, Turtle and JSON-LD, each written from the one compiled
/// [`Config`] ([`Config::outline`], [`Config::sexpr`], [`Config::turtle`], [`Config::json_ld`]).
pub const FACES: [&str; 5] = [
    JSON,
    "text/plain",
    "text/x-ikigai-ui-sexpr",
    TURTLE,
    JSON_LD,
];
/// The settings a config may give a default for: every setting but the host's own (`target`,
/// `viewer`) and the active config itself.
pub fn defaultable(name: &str) -> bool {
    setting::is_setting(name) && !matches!(name, "target" | "viewer" | setting::CONFIG)
}
/// The sentence a page shows when a person's stored choice no longer loads.
pub const FELL_BACK: &str =
    "The layout you chose is no longer available, so this page shows this host's default.";

/// The most screens or elements one config declares.
pub const MAX_PARTS: usize = 64;
/// The longest chain of a config's own screens and elements, each naming the next (a host
/// screen that shows one of them under the config counts as it): every link is one nested
/// kernel invocation, and a chain of this length, under the host's page, fits a 2 MiB thread
/// in an unoptimized build (`tests/config_stack.rs`).
pub const MAX_CHAIN: usize = 8;

/// A part of a config: a screen or an element, its name and its body as a screen source.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Part {
    /// Its name, one segment of `[a-z0-9-]`.
    pub name: String,
    /// Its body, read by the screen front end its written form uses.
    pub body: Outline,
    /// Where it is declared (a line, or a form).
    pub at: usize,
}

/// One setting default.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SettingDefault {
    /// The setting.
    pub name: String,
    /// Its value.
    pub value: String,
    /// Where it is declared.
    pub at: usize,
}

/// One host screen a config replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Replace {
    /// The host screen's name.
    pub screen: String,
    /// Where it is declared.
    pub at: usize,
}

/// One entry a config's navigation names: the host's entry, by name alone (a config may not
/// relabel an entry or change its address).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArrangedEntry {
    /// The host's entry's name.
    pub name: String,
    /// Where it is declared.
    pub at: usize,
}

/// One group of a config's navigation: its name, its label (the host's when the config gives
/// none and the host declares the group), its entries in order.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArrangedGroup {
    /// Its name.
    pub name: String,
    /// Its label, if the config gives one.
    pub label: Option<String>,
    /// Its entries, in order.
    pub entries: Vec<ArrangedEntry>,
    /// Where it is declared.
    pub at: usize,
}

/// A config's `navigation` part (ledger #5313): the form, the groups in order with their
/// labels, and the entries in order ([`crate::navigation`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Arrangement {
    /// The form.
    pub form: crate::navigation::Form,
    /// The groups, in order.
    pub groups: Vec<ArrangedGroup>,
    /// Where it is declared.
    pub at: usize,
}

/// A config, read from either written form ([`parse`]). Built only by reading one: a config is
/// data a host ships, never assembled in code.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Config {
    /// Its name.
    pub name: String,
    /// What a person is shown it as.
    pub label: String,
    /// One sentence on what it is for.
    pub summary: String,
    /// Its setting defaults, in order.
    pub defaults: Vec<SettingDefault>,
    /// The host screens it replaces.
    pub replaces: Vec<Replace>,
    /// Its own screens.
    pub screens: Vec<Part>,
    /// Its own custom elements.
    pub elements: Vec<Part>,
    /// How it arranges the host's navigation, if it does.
    pub navigation: Option<Arrangement>,
    /// What a position counts: `line` or `form`.
    pub unit: &'static str,
}

impl Config {
    /// The config with every position cleared: what both written forms agree on.
    pub fn positionless(&self) -> Config {
        fn line(l: &Line) -> Line {
            Line {
                number: 0,
                head: l.head.clone(),
                properties: l.properties.clone(),
                children: l.children.iter().map(line).collect(),
                replacement: l.replacement.as_deref().map(|r| Box::new(line(r))),
            }
        }
        let part = |p: &Part| Part {
            name: p.name.clone(),
            at: 0,
            body: Outline {
                prefixes: p.body.prefixes.as_ref().map(|(_, t)| (0, t.clone())),
                root: line(&p.body.root),
                unit: "",
            },
        };
        Config {
            name: self.name.clone(),
            label: self.label.clone(),
            summary: self.summary.clone(),
            defaults: self
                .defaults
                .iter()
                .map(|d| SettingDefault { at: 0, ..d.clone() })
                .collect(),
            replaces: self
                .replaces
                .iter()
                .map(|r| Replace { at: 0, ..r.clone() })
                .collect(),
            screens: self.screens.iter().map(part).collect(),
            elements: self.elements.iter().map(part).collect(),
            navigation: self.navigation.as_ref().map(|a| Arrangement {
                form: a.form,
                at: 0,
                groups: a
                    .groups
                    .iter()
                    .map(|g| ArrangedGroup {
                        name: g.name.clone(),
                        label: g.label.clone(),
                        at: 0,
                        entries: g
                            .entries
                            .iter()
                            .map(|e| ArrangedEntry {
                                name: e.name.clone(),
                                at: 0,
                            })
                            .collect(),
                    })
                    .collect(),
            }),
            unit: "",
        }
    }

    /// Its screen `name`, if it has one.
    pub fn screen(&self, name: &str) -> Option<&Part> {
        self.screens.iter().find(|p| p.name == name)
    }

    /// Its element `name`, if it has one.
    pub fn element(&self, name: &str) -> Option<&Part> {
        self.elements.iter().find(|p| p.name == name)
    }

    /// Whether it replaces host screen `screen`.
    pub fn replaces(&self, screen: &str) -> bool {
        self.replaces.iter().any(|r| r.screen == screen)
    }

    /// What the config resource answers: its parts by name, as JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "@id": format!("{PREFIX}{}", self.name),
            "name": self.name,
            "label": self.label,
            "summary": self.summary,
            "defaults": self.defaults.iter().map(|d| (d.name.clone(), serde_json::Value::String(d.value.clone()))).collect::<serde_json::Map<_, _>>(),
            "replaces": self.replaces.iter().map(|r| r.screen.clone()).collect::<Vec<_>>(),
            "screens": self.screens.iter().map(|p| format!("{PREFIX}{}:screen:name:{}", self.name, p.name)).collect::<Vec<_>>(),
            "elements": self.elements.iter().map(|p| format!("{PREFIX}{}:element:name:{}", self.name, p.name)).collect::<Vec<_>>(),
            "navigation": self.navigation.as_ref().map(|a| serde_json::json!({
                "form": a.form.word(),
                "groups": a.groups.iter().map(|g| serde_json::json!({
                    "name": g.name,
                    "label": g.label,
                    "entries": g.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })),
        })
    }
}

fn segment_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A refusal of config `name` at position `at`, one sentence.
fn refuse(name: &str, unit: &str, at: usize, sentence: impl std::fmt::Display) -> Error {
    Error::InvalidArgument {
        name: "config".into(),
        detail: format!("{PREFIX}{name} {unit} {at}: {sentence}"),
    }
}

const NO_STYLE: &str = "a config carries no style or script";
const NO_AUTHORITY: &str =
    "a config declares no authority: what it shows composes under the viewer's capability";

/// Why a part word or a property key is refused, if it is.
fn forbidden_word(word: &str) -> Option<&'static str> {
    match word {
        "style" | "stylesheet" | "script" | "class" => Some(NO_STYLE),
        w if w.starts_with("on")
            && w.len() > 3
            && w[2..].bytes().all(|b| b.is_ascii_lowercase()) =>
        {
            Some(NO_STYLE)
        }
        "requires" | "grant" | "capability" | "authority" => Some(NO_AUTHORITY),
        _ => None,
    }
}

fn forbidden_value(value: &str) -> bool {
    let v = value.to_ascii_lowercase();
    v.contains("<script") || v.contains("<style") || v.contains("javascript:")
}

/// Read config `name` from `bytes` in the written form `media_type` names (an s-expression for
/// [`SEXPR`], else an outline), and validate it ([`validate`]).
pub fn parse(name: &str, bytes: &[u8], media_type: &str) -> Result<Config, Error> {
    let base = media_type.split(';').next().unwrap_or("").trim();
    let config = if base == SEXPR.split(';').next().unwrap_or("") {
        parse_sexpr(name, bytes)?
    } else {
        parse_outline(name, bytes)?
    };
    validate(&config)?;
    Ok(config)
}

/// One part line of the outline form: its word, its pairs, and its line.
struct Section {
    word: String,
    pairs: Vec<(String, String)>,
    at: usize,
    block: Vec<(usize, String)>,
}

/// Read the outline form of config `name` (not yet validated: [`parse`] does both).
pub fn parse_outline(name: &str, bytes: &[u8]) -> Result<Config, Error> {
    let iri = format!("{PREFIX}{name}");
    let text = crate::screen::bound(&iri, bytes)?;
    let mut header: Option<(usize, Vec<(String, String)>)> = None;
    let mut part_indent: Option<usize> = None;
    let mut sections: Vec<Section> = Vec::new();
    let r = |at: usize, s: &str| refuse(name, "line", at, s);
    for (i, source) in text.lines().enumerate() {
        let at = i + 1;
        let trimmed = source.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if source.contains('\t') {
            return Err(r(at, "indent with spaces, not tabs"));
        }
        let indent = source.len() - source.trim_start_matches(' ').len();
        if indent == 0 {
            if header.is_some() {
                return Err(r(
                    at,
                    "a config has one root line; indent this one under it",
                ));
            }
            let (word, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
            if word != "config" {
                return Err(r(at, "a config's first line is `config name=…`"));
            }
            header = Some((at, words(&iri, at, rest)?));
            continue;
        }
        if header.is_none() {
            return Err(r(
                at,
                "a config's first line is `config name=…`, unindented",
            ));
        }
        let pi = *part_indent.get_or_insert(indent);
        if indent == pi {
            let (word, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
            sections.push(Section {
                word: word.to_string(),
                pairs: words(&iri, at, rest)?,
                at,
                block: Vec::new(),
            });
        } else if indent > pi {
            let Some(section) = sections.last_mut() else {
                return Err(r(at, "the indentation matches no line above it"));
            };
            if !matches!(section.word.as_str(), "screen" | "element" | "navigation") {
                return Err(r(
                    at,
                    "only a screen, an element or a navigation has lines nested under it",
                ));
            }
            section.block.push((at, source.to_string()));
        } else {
            return Err(r(at, "the indentation matches no line above it"));
        }
    }
    let (at, pairs) = header.ok_or_else(|| r(0, "the config has no `config` line"))?;
    let mut config = header_config(name, "line", at, &pairs)?;
    for s in sections {
        let body = match s.word.as_str() {
            "screen" | "element" => {
                let part = part_name(name, "line", s.at, &s.pairs, &s.word)?;
                Some((
                    part.clone(),
                    outline_body(name, &s.word, &part, &s.block, s.at)?,
                ))
            }
            "navigation" => {
                navigation(
                    &mut config,
                    "line",
                    s.at,
                    &s.pairs,
                    outline_groups(name, &s.block)?,
                )?;
                continue;
            }
            _ => None,
        };
        section(&mut config, "line", s.at, &s.word, &s.pairs, body)?;
    }
    Ok(config)
}

/// One line (or form) nested in a navigation: its word, its pairs, where it is, and what is
/// nested in it.
struct NavLine {
    word: String,
    pairs: Vec<(String, String)>,
    at: usize,
    nested: Vec<NavLine>,
}

/// The lines nested under an outline's `navigation` line, as a tree by indentation.
fn outline_groups(name: &str, block: &[(usize, String)]) -> Result<Vec<NavLine>, Error> {
    let iri = format!("{PREFIX}{name}");
    let mut out: Vec<NavLine> = Vec::new();
    let mut indents: Vec<usize> = Vec::new();
    for (at, source) in block {
        let indent = source.len() - source.trim_start_matches(' ').len();
        let trimmed = source.trim();
        let (word, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
        let line = NavLine {
            word: word.to_string(),
            pairs: words(&iri, *at, rest)?,
            at: *at,
            nested: Vec::new(),
        };
        let first = indents.is_empty();
        while indents.last().is_some_and(|&i| i > indent) {
            indents.pop();
        }
        if indents.is_empty() && !first {
            return Err(refuse(
                name,
                "line",
                *at,
                "the indentation matches no line above it",
            ));
        }
        if indents.last() != Some(&indent) {
            indents.push(indent);
        }
        let depth = indents.len() - 1;
        let mut list = &mut out;
        for _ in 0..depth {
            let Some(parent) = list.last_mut() else {
                return Err(refuse(
                    name,
                    "line",
                    *at,
                    "the indentation matches no line above it",
                ));
            };
            list = &mut parent.nested;
        }
        list.push(line);
    }
    Ok(out)
}

/// A config's `navigation` part, from either written form: `navigation form=…` holding
/// `group name=… [label=…]` lines, each holding `entry name=…` lines.
fn navigation(
    config: &mut Config,
    unit: &'static str,
    at: usize,
    pairs: &[(String, String)],
    groups: Vec<NavLine>,
) -> Result<(), Error> {
    let name = config.name.clone();
    let r = |at: usize, s: String| refuse(&name, unit, at, s);
    let check = |at: usize, pairs: &[(String, String)]| -> Result<(), Error> {
        for (k, v) in pairs {
            if let Some(why) = forbidden_word(k) {
                return Err(r(at, why.into()));
            }
            if forbidden_value(v) {
                return Err(r(at, NO_STYLE.into()));
            }
        }
        Ok(())
    };
    check(at, pairs)?;
    if config.navigation.is_some() {
        return Err(r(at, "a config has one navigation part".into()));
    }
    let form = match pairs {
        [] => crate::navigation::Form::Bar,
        [(k, v)] if k == "form" => crate::navigation::Form::parse(v).ok_or_else(|| {
            r(
                at,
                format!(
                    "`{}` is not a navigation form (bar, board, rail, place)",
                    crate::echo::echo(v)
                ),
            )
        })?,
        _ => return Err(r(at, "a navigation is `navigation form=…`".into())),
    };
    let mut arrangement = Arrangement {
        form,
        groups: Vec::new(),
        at,
    };
    for g in groups {
        if let Some(why) = forbidden_word(&g.word) {
            return Err(r(g.at, why.into()));
        }
        check(g.at, &g.pairs)?;
        if g.word != "group" {
            return Err(r(
                g.at,
                "a navigation holds groups: `group name=… label=…`".into(),
            ));
        }
        let get = |key: &str| {
            g.pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let known = g.pairs.iter().all(|(k, _)| k == "name" || k == "label");
        let Some(group) = get("name").filter(|n| segment_ok(n) && known) else {
            return Err(r(
                g.at,
                "a group is `group name=… label=…`, its name one segment of a-z, 0-9 and -".into(),
            ));
        };
        let mut entries = Vec::new();
        for e in g.nested {
            if let Some(why) = forbidden_word(&e.word) {
                return Err(r(e.at, why.into()));
            }
            check(e.at, &e.pairs)?;
            if e.word != "entry" {
                return Err(r(e.at, "a group holds entries: `entry name=…`".into()));
            }
            if !e.nested.is_empty() {
                return Err(r(e.at, "an entry has nothing nested under it".into()));
            }
            match e.pairs.as_slice() {
                [(k, v)] if k == "name" && segment_ok(v) => entries.push(ArrangedEntry {
                    name: v.clone(),
                    at: e.at,
                }),
                [(k, _)] if k == "name" => {
                    return Err(r(
                        e.at,
                        "an entry's name is one segment of a-z, 0-9 and -".into(),
                    ))
                }
                _ => {
                    return Err(r(
                        e.at,
                        "a config may not relabel an entry or change its address: an entry is \
                         `entry name=…`"
                            .into(),
                    ))
                }
            }
        }
        arrangement.groups.push(ArrangedGroup {
            name: group,
            label: get("label"),
            entries,
            at: g.at,
        });
    }
    config.navigation = Some(arrangement);
    Ok(())
}

/// The `key=value` pairs of a part line, as text.
fn words(iri: &str, at: usize, rest: &str) -> Result<Vec<(String, String)>, Error> {
    let pairs = crate::screen::pairs(iri, at, rest).map_err(|e| match e {
        Error::InvalidArgument { detail, .. } => Error::InvalidArgument {
            name: "config".into(),
            detail,
        },
        other => other,
    })?;
    Ok(pairs.into_iter().map(|(k, v)| (k, v.text)).collect())
}

/// A screen's or element's block, read as a screen outline with every line keeping its number:
/// the lines outside the block are blank, and the block is dedented to its first line.
fn outline_body(
    name: &str,
    word: &str,
    part: &str,
    block: &[(usize, String)],
    at: usize,
) -> Result<Outline, Error> {
    let Some((_, first)) = block.first() else {
        return Err(refuse(
            name,
            "line",
            at,
            format!("the {word} `{part}` has no body"),
        ));
    };
    let dedent = first.len() - first.trim_start_matches(' ').len();
    for (n, l) in block {
        // A part's body may not hide a style or script part behind an unknown word.
        let head = l.trim().split(' ').next().unwrap_or("");
        if let Some(why) = forbidden_word(head) {
            return Err(refuse(name, "line", *n, why));
        }
        if l.len() - l.trim_start_matches(' ').len() < dedent {
            return Err(refuse(
                name,
                "line",
                *n,
                "the indentation matches no line above it",
            ));
        }
    }
    let last = block.last().map(|(n, _)| *n).unwrap_or(0);
    let mut text = String::new();
    let mut lines = block.iter().peekable();
    for n in 1..=last {
        match lines.peek() {
            Some((m, l)) if *m == n => {
                text.push_str(&l[dedent..]);
                lines.next();
            }
            _ => {}
        }
        text.push('\n');
    }
    let iri = format!("{PREFIX}{name}:{word}:name:{part}");
    crate::screen::parse(&iri, text.as_bytes())
}

fn header_config(
    name: &str,
    unit: &'static str,
    at: usize,
    pairs: &[(String, String)],
) -> Result<Config, Error> {
    let mut config = Config {
        name: String::new(),
        label: String::new(),
        summary: String::new(),
        defaults: Vec::new(),
        replaces: Vec::new(),
        screens: Vec::new(),
        elements: Vec::new(),
        navigation: None,
        unit,
    };
    for (k, v) in pairs {
        if let Some(why) = forbidden_word(k) {
            return Err(refuse(name, unit, at, why));
        }
        if forbidden_value(v) {
            return Err(refuse(name, unit, at, NO_STYLE));
        }
        match k.as_str() {
            "name" => config.name = v.clone(),
            "label" => config.label = v.clone(),
            "summary" => config.summary = v.clone(),
            other => {
                return Err(refuse(
                    name,
                    unit,
                    at,
                    format!("`{other}` is not a config's property (name, label, summary)"),
                ))
            }
        }
    }
    if config.name != name {
        return Err(refuse(
            name,
            unit,
            at,
            "the config's `name` is not the name it is served under",
        ));
    }
    if config.label.is_empty() {
        return Err(refuse(
            name,
            unit,
            at,
            "a config has a `label` a person is shown",
        ));
    }
    if config.label.chars().any(char::is_control) || config.summary.chars().any(char::is_control) {
        return Err(refuse(
            name,
            unit,
            at,
            "a config's `label` and `summary` hold no control character",
        ));
    }
    Ok(config)
}

fn part_name(
    name: &str,
    unit: &str,
    at: usize,
    pairs: &[(String, String)],
    word: &str,
) -> Result<String, Error> {
    match pairs {
        [(k, v)] if k == "name" && segment_ok(v) => Ok(v.clone()),
        _ => Err(refuse(
            name,
            unit,
            at,
            format!("a {word} is `{word} name=…`, one segment of a-z, 0-9 and -"),
        )),
    }
}

/// One part (`setting`, `replace`, `screen` or `element`) into `config`.
fn section(
    config: &mut Config,
    unit: &'static str,
    at: usize,
    word: &str,
    pairs: &[(String, String)],
    body: Option<(String, Outline)>,
) -> Result<(), Error> {
    let name = config.name.clone();
    let r = |s: String| refuse(&name, unit, at, s);
    if let Some(why) = forbidden_word(word) {
        return Err(r(why.into()));
    }
    for (k, v) in pairs {
        if let Some(why) = forbidden_word(k) {
            return Err(r(why.into()));
        }
        if forbidden_value(v) {
            return Err(r(NO_STYLE.into()));
        }
    }
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    match word {
        "setting" => {
            let (Some(n), Some(v), 2) = (get("name"), get("value"), pairs.len()) else {
                return Err(r("a setting is `setting name=… value=…`".into()));
            };
            config.defaults.push(SettingDefault {
                name: n,
                value: v,
                at,
            });
        }
        "replace" => {
            let (Some(s), 1) = (get("screen"), pairs.len()) else {
                return Err(r("a replacement is `replace screen=…`".into()));
            };
            config.replaces.push(Replace { screen: s, at });
        }
        "screen" | "element" => {
            let (part, body) = body.expect("a part's body");
            let list = if word == "screen" {
                &mut config.screens
            } else {
                &mut config.elements
            };
            list.push(Part {
                name: part,
                body,
                at,
            });
        }
        "kind" => return Err(r("a config adds no kind".into())),
        other => {
            return Err(r(format!(
                "`{other}` is not part of a config (setting, replace, screen, element, navigation)"
            )))
        }
    }
    Ok(())
}

/// Read the s-expression form of config `name` (not yet validated: [`parse`] does both).
/// Positions count forms in reading order: the `config` form is 1.
pub fn parse_sexpr(name: &str, bytes: &[u8]) -> Result<Config, Error> {
    let iri = format!("{PREFIX}{name}");
    let text = crate::sexpr::bound(&iri, bytes)?;
    let r = |at: usize, s: &str| refuse(name, "form", at, s);
    let forms = ikigai_sexpr::parse_all(text).map_err(|e| refuse(name, "form", 0, e.detail()))?;
    let [Sexpr::List(items)] = forms.as_slice() else {
        return Err(r(1, "a config is one `(config …)` form"));
    };
    if !matches!(items.first(), Some(Sexpr::Symbol(s)) if s == "config") {
        return Err(r(1, "a config is one `(config …)` form"));
    }
    let (pairs, nested) = keywords(name, 1, &items[1..])?;
    let mut config = header_config(name, "form", 1, &pairs)?;
    let mut form = 1;
    for item in nested {
        form += 1;
        let Sexpr::List(parts) = item else {
            return Err(r(form, "a config's part is a list"));
        };
        let Some(Sexpr::Symbol(word)) = parts.first() else {
            return Err(r(form, "a config's part begins with its word"));
        };
        let (pairs, body) = keywords(name, form, &parts[1..])?;
        let body = match word.as_str() {
            "screen" | "element" => {
                let part = part_name(name, "form", form, &pairs, word)?;
                if body.is_empty() {
                    return Err(r(form, "the part has no body"));
                }
                for b in &body {
                    if let Sexpr::List(l) = b {
                        if let Some(Sexpr::Symbol(h)) = l.first() {
                            if let Some(why) = forbidden_word(h) {
                                return Err(r(form, why));
                            }
                        }
                    }
                }
                let source: Vec<String> = body.iter().map(|b| ikigai_sexpr::write(b)).collect();
                let part_iri = format!("{PREFIX}{name}:{word}:name:{part}");
                let outline = crate::sexpr::read(&part_iri, source.join("\n").as_bytes())?;
                Some((part, outline))
            }
            "navigation" => {
                let at = form;
                let groups = sexpr_groups(name, &body, &mut form)?;
                navigation(&mut config, "form", at, &pairs, groups)?;
                continue;
            }
            _ if !body.is_empty() => {
                return Err(r(
                    form,
                    "only a screen, an element or a navigation has forms nested in it",
                ))
            }
            _ => None,
        };
        section(&mut config, "form", form, word, &pairs, body)?;
    }
    Ok(config)
}

/// The forms nested in an s-expression `navigation`, as a tree, each counted in reading order
/// after the `navigation` form (`form` is the count so far).
fn sexpr_groups(name: &str, body: &[&Sexpr], form: &mut usize) -> Result<Vec<NavLine>, Error> {
    let mut out = Vec::new();
    for item in body {
        *form += 1;
        let at = *form;
        let Sexpr::List(parts) = item else {
            return Err(refuse(name, "form", at, "a navigation's part is a list"));
        };
        let Some(Sexpr::Symbol(word)) = parts.first() else {
            return Err(refuse(
                name,
                "form",
                at,
                "a navigation's part begins with its word",
            ));
        };
        let (pairs, nested) = keywords(name, at, &parts[1..])?;
        let nested = sexpr_groups(name, &nested, form)?;
        out.push(NavLine {
            word: word.clone(),
            pairs,
            at,
            nested,
        });
    }
    Ok(out)
}

/// A form's `:key value` pairs, and the lists among them.
type Keywords<'a> = (Vec<(String, String)>, Vec<&'a Sexpr>);

/// A form's `:key value` pairs, and the lists among them.
fn keywords<'a>(name: &str, form: usize, items: &'a [Sexpr]) -> Result<Keywords<'a>, Error> {
    let mut pairs = Vec::new();
    let mut nested = Vec::new();
    let mut it = items.iter();
    while let Some(item) = it.next() {
        match item {
            Sexpr::Symbol(k) if k.starts_with(':') => {
                let value = match it.next() {
                    Some(Sexpr::Str(s)) | Some(Sexpr::Symbol(s)) => s.clone(),
                    Some(Sexpr::Int(i)) => i.to_string(),
                    _ => return Err(refuse(name, "form", form, format!("`{k}` has no value"))),
                };
                pairs.push((k[1..].to_string(), value));
            }
            Sexpr::List(_) => nested.push(item),
            other => {
                return Err(refuse(
                    name,
                    "form",
                    form,
                    format!(
                        "`{}` is not a `:key value` pair or a part",
                        ikigai_sexpr::write(other)
                    ),
                ))
            }
        }
    }
    Ok((pairs, nested))
}

/// Validate a config read from either form: its name, its setting defaults, its parts' names
/// and every line of its screens and elements (the refusals of the module's list but the
/// replacement, which the host checks: [`Configs::new`]).
pub fn validate(config: &Config) -> Result<(), Error> {
    let name = &config.name;
    let unit = config.unit;
    if !segment_ok(name) {
        return Err(refuse(
            name,
            unit,
            0,
            "a config's name is one segment of a-z, 0-9 and -",
        ));
    }
    let mut seen = Vec::new();
    for d in &config.defaults {
        if !defaultable(&d.name) {
            return Err(refuse(
                name,
                unit,
                d.at,
                format!(
                    "`{}` is not a setting a config may give a default for",
                    d.name
                ),
            ));
        }
        if seen.contains(&&d.name) {
            return Err(refuse(
                name,
                unit,
                d.at,
                format!("`{}` is set twice", d.name),
            ));
        }
        seen.push(&d.name);
        if !setting::admits(&d.name, &d.value) {
            return Err(refuse(
                name,
                unit,
                d.at,
                format!("not a value of `{}`", d.name),
            ));
        }
    }
    for r in &config.replaces {
        if !segment_ok(&r.screen) {
            return Err(refuse(
                name,
                unit,
                r.at,
                "a replaced screen is one host screen's name",
            ));
        }
    }
    for list in [&config.screens, &config.elements] {
        if list.len() > MAX_PARTS {
            return Err(refuse(
                name,
                unit,
                0,
                format!("more than {MAX_PARTS} parts of one kind"),
            ));
        }
        let mut names = Vec::new();
        for p in list {
            if names.contains(&&p.name) {
                return Err(refuse(
                    name,
                    unit,
                    p.at,
                    format!("`{}` is declared twice", p.name),
                ));
            }
            names.push(&p.name);
        }
    }
    for p in config.screens.iter().chain(&config.elements) {
        let mut open = vec![&p.body.root];
        while let Some(line) = open.pop() {
            check_line(config, line).map_err(|s| refuse(name, unit, at_part(p, line.number), s))?;
            open.extend(line.children.iter());
            open.extend(line.replacement.as_deref());
        }
    }
    navigation_checks(config, None)?;
    references(config, &[])
}

/// Where a body line is reported: its own line in an outline; an s-expression body counts its
/// forms from its own first, so the part's form.
fn at_part(p: &Part, line: usize) -> usize {
    if p.body.unit == "line" {
        line
    } else {
        p.at
    }
}

/// One reference from a part to another part of the same config.
struct Edge {
    to: usize,
    at: usize,
    name: String,
}

/// The graph of a config's own references, its screens and elements naming each other: a
/// cycle is refused, and so is a chain longer than [`MAX_CHAIN`], each with a sentence naming
/// the line of the reference that closes or crosses it.
///
/// `host` maps a host screen's name to the config's own screen it shows under this config (the
/// entry shows `home`, a replaced screen the config's screen of that name): a reference to that
/// host screen is a reference to the config's own screen. [`validate`] knows no host and passes
/// none; [`Configs::new`] and a directory file's read ([`Configs`]) pass the host's.
fn references(config: &Config, host: &[(String, String)]) -> Result<(), Error> {
    let parts: Vec<(&str, &Part)> = config
        .screens
        .iter()
        .map(|p| ("screen", p))
        .chain(config.elements.iter().map(|p| ("element", p)))
        .collect();
    let index =
        |word: &str, part: &str| parts.iter().position(|(w, p)| *w == word && p.name == part);
    let own = format!("{PREFIX}{}:", config.name);
    let mut edges: Vec<Vec<Edge>> = Vec::with_capacity(parts.len());
    for (_, p) in &parts {
        let mut out = Vec::new();
        let mut open = vec![&p.body.root];
        while let Some(line) = open.pop() {
            if let Head::Reference(r) = &line.head {
                let to = match r
                    .strip_prefix(&own)
                    .and_then(|rest| rest.split_once(":name:"))
                {
                    Some((word, part)) => index(word, part),
                    None => host
                        .iter()
                        .find(|(iri, _)| iri == r)
                        .and_then(|(_, screen)| index("screen", screen)),
                };
                if let Some(to) = to {
                    out.push(Edge {
                        to,
                        at: at_part(p, line.number),
                        name: r.clone(),
                    });
                }
            }
            open.extend(line.children.iter());
            open.extend(line.replacement.as_deref());
        }
        // Reading order, so the first reference in the source is the one reported.
        out.sort_by_key(|e| e.at);
        edges.push(out);
    }
    let label = |i: usize| format!("{} {}", parts[i].0, parts[i].1.name);
    // 0: not seen, 1: on the path, 2: done. `chain[i]` counts the parts of the longest chain
    // from part i, itself included.
    let mut state = vec![0u8; parts.len()];
    let mut chain = vec![1usize; parts.len()];
    let mut path: Vec<usize> = Vec::new();
    fn visit(
        i: usize,
        edges: &[Vec<Edge>],
        state: &mut [u8],
        chain: &mut [usize],
        path: &mut Vec<usize>,
        label: &dyn Fn(usize) -> String,
    ) -> Result<(), (usize, String)> {
        state[i] = 1;
        path.push(i);
        for e in &edges[i] {
            match state[e.to] {
                1 => {
                    let from = path.iter().position(|&p| p == e.to).unwrap_or(0);
                    let cycle: Vec<String> = path[from..]
                        .iter()
                        .chain([&e.to])
                        .map(|&p| label(p))
                        .collect();
                    return Err((
                        e.at,
                        format!(
                            "`{}` makes a cycle of this config's own parts: {}",
                            e.name,
                            cycle.join(" → ")
                        ),
                    ));
                }
                0 => visit(e.to, edges, state, chain, path, label)?,
                _ => {}
            }
            if chain[e.to] + 1 > MAX_CHAIN {
                return Err((
                    e.at,
                    format!(
                        "`{}` makes a chain of more than {MAX_CHAIN} of this config's own \
                         screens and elements, each naming the next",
                        e.name
                    ),
                ));
            }
            chain[i] = chain[i].max(chain[e.to] + 1);
        }
        path.pop();
        state[i] = 2;
        Ok(())
    }
    for i in 0..parts.len() {
        if state[i] == 0 {
            visit(i, &edges, &mut state, &mut chain, &mut path, &label)
                .map_err(|(at, s)| refuse(&config.name, config.unit, at, s))?;
        }
    }
    Ok(())
}

/// The host's screens that show one of `config`'s own under it ([`references`]).
fn host_edges(config: &Config, entry: &str, replaceable: &[String]) -> Vec<(String, String)> {
    let screen = crate::screen::SCREEN_PREFIX;
    let mut host = vec![(format!("{screen}{entry}"), ENTRY.to_string())];
    host.extend(
        config
            .replaces
            .iter()
            .filter(|r| replaceable.contains(&r.screen))
            .map(|r| (format!("{screen}{}", r.screen), r.screen.clone())),
    );
    host
}

/// One body line's refusal, as a sentence.
fn check_line(config: &Config, line: &Line) -> Result<(), String> {
    let own = format!("{PREFIX}{}:", config.name);
    if let Head::Reference(r) = &line.head {
        if r.starts_with("urn:iki:ui:kind:") {
            return Err(format!("`{r}` names a kind that does not exist"));
        }
        if r.starts_with("urn:cap:") {
            return Err(NO_AUTHORITY.into());
        }
        if let Some(rest) = r.strip_prefix(&own) {
            let declared = match rest.split_once(":name:") {
                Some(("element", e)) => config.element(e).is_some(),
                Some(("screen", s)) => config.screen(s).is_some(),
                _ => false,
            };
            if !declared {
                return Err(format!(
                    "`{r}` is not an element or screen this config declares"
                ));
            }
        } else if r.starts_with(PREFIX) {
            return Err("a config uses only its own names, never another config's".into());
        }
    }
    for (k, v) in &line.properties {
        if let Some(why) = forbidden_word(k) {
            return Err(why.into());
        }
        if forbidden_value(&v.text) {
            return Err(NO_STYLE.into());
        }
    }
    Ok(())
}

// --- host policy -------------------------------------------------------------------------

/// `text` as this module's refusals repeat a name or value they were given: at most 120
/// characters, then `…`, each control character, invisible format character and line or
/// paragraph separator escaped as `\u{…}`. A host that repeats an operator's argument in its
/// own sentence (a path, a flag) uses it, so no terminal text it prints carries one raw.
pub fn repeat(text: &str) -> String {
    echo(text)
}

/// Whether a person may switch config: `ui.config.switch`. The design names more values
/// (configs from elsewhere), so a match on it keeps a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Switch {
    /// The default is the only config; the host behaves as it did before configs.
    #[default]
    Off,
    /// A person may choose among the host's own.
    Shipped,
}

impl Switch {
    /// `off` or `shipped`.
    pub fn parse(word: &str) -> Result<Self, ConfigError> {
        match word {
            "off" => Ok(Switch::Off),
            "shipped" => Ok(Switch::Shipped),
            other => Err(ConfigError(format!(
                "ui.config.switch is `off` or `shipped`, not `{}`",
                echo(other)
            ))),
        }
    }

    /// Its word.
    pub fn word(self) -> &'static str {
        match self {
            Switch::Off => "off",
            Switch::Shipped => "shipped",
        }
    }
}

/// A host's ui-config policy: `ui.config.default` and `ui.config.switch`. The default (no key)
/// is the `default` config with switching off: the host as it was before configs. Built with
/// [`Policy::new`], [`Policy::default`], [`Policy::set`] or [`Policy::from_toml`]: the design
/// names more keys.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Policy {
    /// Which config opens.
    pub default: String,
    /// Whether a person may choose another.
    pub switch: Switch,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            default: DEFAULT.into(),
            switch: Switch::Off,
        }
    }
}

impl Policy {
    /// The policy that opens config `default` and lets a person switch as `switch` says.
    /// Refused in words when `default` is not a config's name.
    pub fn new(default: &str, switch: Switch) -> Result<Self, ConfigError> {
        let mut policy = Policy {
            switch,
            ..Policy::default()
        };
        policy.set("ui.config.default", default)?;
        Ok(policy)
    }

    /// Set one key of the host's configuration: `ui.config.default` or `ui.config.switch`.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        match key {
            "ui.config.default" => {
                if !segment_ok(value) {
                    return Err(ConfigError(format!(
                        "ui.config.default is a config's name, not `{}`",
                        echo(value)
                    )));
                }
                if value == crate::inventory::TEMPLATE {
                    return Err(ConfigError(format!(
                        "ui.config.default cannot be `template`: {}",
                        crate::inventory::RESERVED
                    )));
                }
                self.default = value.to_string();
            }
            "ui.config.switch" => self.switch = Switch::parse(value)?,
            other => {
                return Err(ConfigError(format!(
                    "`{}` is not a ui-config key (ui.config.default, ui.config.switch)",
                    echo(other)
                )))
            }
        }
        Ok(())
    }

    /// The policy a host's configuration file states, read as TOML: the `ui.config` table's
    /// `default` and `switch`, however the file spells it (a `[ui.config]` table, dotted keys,
    /// an inline table, quoted keys, either kind of string). Every other table and key is the
    /// host's and is ignored. Refused in words: a file that is not TOML, a `ui.config` that is
    /// not a table, a `ui.config` key that is not one of these, and a value that is not a
    /// string or not one of the key's.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        let doc: toml::Table = text.parse().map_err(|e: toml::de::Error| {
            ConfigError(format!(
                "the host's configuration is not TOML: {}",
                escape(e.message())
            ))
        })?;
        let mut policy = Policy::default();
        let Some(ui) = doc.get("ui").and_then(toml::Value::as_table) else {
            return Ok(policy);
        };
        let Some(config) = ui.get("config") else {
            return Ok(policy);
        };
        let config = config
            .as_table()
            .ok_or_else(|| ConfigError("ui.config is a table of `default` and `switch`".into()))?;
        for (k, v) in config {
            let key = format!("ui.config.{k}");
            let v = v
                .as_str()
                .ok_or_else(|| ConfigError(format!("{key}: a value is a string")))?;
            policy.set(&key, v)?;
        }
        Ok(policy)
    }
}

// --- the host's set ----------------------------------------------------------------------

struct Inner {
    policy: Policy,
    shipped: Vec<Artifact>,
    replaceable: Vec<String>,
    entry: String,
    entry_host: String,
    /// Each shipped config as compiled in, read once at [`Configs::new`] and never changed.
    /// No answer takes a value from it: an answer reads the config's source through the
    /// kernel ([`Configs::layer`], [`Configs::space`]), where a directory's file wins and its
    /// edit cuts what read it.
    compiled: BTreeMap<String, Config>,
    /// The config an operator selected for this run alone ([`Configs::select`]): the host's
    /// value of `config` in place of the default, written nowhere, the default unchanged.
    selected: Option<String>,
    /// The host's navigation, as a config's arrangement is checked against it: its entries'
    /// and its groups' names ([`Configs::navigation`]). `None`: the host declares none.
    navigation: Option<Declared>,
    /// What a config here may use beside the kinds ([`Configs::inventory`]). `None`: the host
    /// answers no inventory and no starting template.
    inventory: Option<crate::inventory::Inventory>,
    /// The grant sets a config may be previewed under ([`Configs::grants`], ledger #5534).
    /// Empty: the host declares none, and answers no preview.
    grants: Vec<preview::GrantSet>,
}

/// The names a host's navigation declares.
#[derive(Debug, Clone, Default)]
struct Declared {
    entries: Vec<String>,
    groups: Vec<String>,
}

/// A host's shipped configs and its policy. Cloning shares it.
#[derive(Clone)]
pub struct Configs {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Configs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Configs")
            .field("policy", &self.inner.policy)
            .field("shipped", &self.names())
            .finish()
    }
}

/// A shipped config's name, from its artifact's IRI (`{PREFIX}{c}:source`).
fn artifact_name(a: &Artifact) -> Option<&str> {
    a.iri.strip_prefix(PREFIX)?.strip_suffix(SOURCE_SUFFIX)
}

/// A config's navigation against the host's: an entry the host does not declare is refused,
/// naming its line, and so is a group with no label that the host does not declare (it would
/// have no name to show), and the group name `more`, which is the last group's.
fn navigation_checks(config: &Config, host: Option<&Declared>) -> Result<(), Error> {
    let Some(a) = &config.navigation else {
        return Ok(());
    };
    let r = |at: usize, s: String| refuse(&config.name, config.unit, at, s);
    let mut groups = Vec::new();
    let mut entries = Vec::new();
    for g in &a.groups {
        if g.name == crate::navigation::MORE {
            return Err(r(
                g.at,
                format!(
                    "`{}` is the group of the entries a config leaves out; name this group \
                     otherwise",
                    crate::navigation::MORE
                ),
            ));
        }
        if groups.contains(&&g.name) {
            return Err(r(g.at, format!("the group `{}` is declared twice", g.name)));
        }
        groups.push(&g.name);
        if let Some(label) = &g.label {
            if label.trim().is_empty() || label.chars().any(char::is_control) {
                return Err(r(
                    g.at,
                    "a group's `label` is words, with no control character".into(),
                ));
            }
        }
        for e in &g.entries {
            if entries.contains(&&e.name) {
                return Err(r(e.at, format!("the entry `{}` is named twice", e.name)));
            }
            entries.push(&e.name);
        }
    }
    let Some(host) = host else {
        return Ok(());
    };
    for g in &a.groups {
        if g.label.is_none() && !host.groups.contains(&g.name) {
            return Err(r(
                g.at,
                format!(
                    "the group `{}` is not one of the host's, so it has a `label`",
                    g.name
                ),
            ));
        }
        for e in &g.entries {
            if !host.entries.contains(&e.name) {
                return Err(r(
                    e.at,
                    format!("the host declares no navigation entry `{}`", e.name),
                ));
            }
        }
    }
    Ok(())
}

/// A replacement of a screen the host did not mark replaceable, refused at its line; then the
/// config's own references with the host's screens that show its parts ([`references`]).
fn host_checks(config: &Config, replaceable: &[String], entry: &str) -> Result<(), Error> {
    for r in &config.replaces {
        if !replaceable.contains(&r.screen) {
            return Err(refuse(
                &config.name,
                config.unit,
                r.at,
                format!(
                    "the host does not mark the screen `{}` replaceable",
                    r.screen
                ),
            ));
        }
    }
    references(config, &host_edges(config, entry, replaceable))
}

impl Configs {
    /// The host's configs: each one's written form as an artifact at
    /// `urn:iki:ui:config:name:{c}:source` (file `config/{c}.outline` or `.sexpr`), the host
    /// screens a config may replace, the host's entry screen (`entry`, which shows the active
    /// config's `home`, else the host's screen `entry_host`), and the policy.
    ///
    /// Refused, in words: a config that does not read or validate, a replacement of a screen the
    /// host did not mark replaceable (naming its line), a cycle or an over-long chain through
    /// the host's screens that show the config's own ([`MAX_CHAIN`]), and a default that is not
    /// shipped or does not load. A host stops at start on any of them.
    pub fn new(
        shipped: &[Artifact],
        replaceable: &[&str],
        entry: &str,
        entry_host: &str,
        policy: Policy,
    ) -> Result<Self, ConfigError> {
        let replaceable: Vec<String> = replaceable.iter().map(|s| s.to_string()).collect();
        let mut compiled = BTreeMap::new();
        for a in shipped {
            let name = artifact_name(a)
                .ok_or_else(|| ConfigError(format!("`{}` is not a config's source name", a.iri)))?;
            if name == crate::inventory::TEMPLATE {
                return Err(ConfigError(format!(
                    "the host ships a ui-config named `template`: {}",
                    crate::inventory::RESERVED
                )));
            }
            let config = parse(name, a.bytes, a.media_type).map_err(|e| {
                ConfigError(format!(
                    "the ui-config `{name}` does not load: {}",
                    escape(&words_of(&e))
                ))
            })?;
            host_checks(&config, &replaceable, entry)
                .map_err(|e| ConfigError(escape(&words_of(&e))))?;
            compiled.insert(name.to_string(), config);
        }
        if !compiled.contains_key(&policy.default) {
            return Err(ConfigError(format!(
                "the default ui-config `{}` does not load: this host ships no config by that \
                 name (it ships: {})",
                policy.default,
                compiled.keys().cloned().collect::<Vec<_>>().join(", ")
            )));
        }
        Ok(Configs {
            inner: Arc::new(Inner {
                policy,
                shipped: shipped.to_vec(),
                replaceable,
                entry: entry.to_string(),
                entry_host: entry_host.to_string(),
                compiled,
                selected: None,
                navigation: None,
                inventory: None,
                grants: Vec::new(),
            }),
        })
    }

    /// These configs, for a host whose navigation is `navigation` (ledger #5313): each shipped
    /// config's `navigation` part is checked against it (an entry the host does not declare is
    /// refused, naming its line), and so is a directory's file when it is read. Refused in words,
    /// as [`Configs::new`] refuses, so a host stops at start.
    ///
    /// A directory shared by two hosts: a config there that names an entry one host does not
    /// declare does not load in THAT host (refused as any config that does not validate), so a
    /// person who chose it there sees the host's default and the sentence [`FELL_BACK`]; in the
    /// other host it loads. A page never fails over it.
    pub fn navigation(
        &self,
        navigation: &crate::navigation::Navigation,
    ) -> Result<Configs, ConfigError> {
        let declared = Declared {
            entries: navigation.names(),
            groups: navigation.group_names(),
        };
        for config in self.inner.compiled.values() {
            navigation_checks(config, Some(&declared))
                .map_err(|e| ConfigError(escape(&words_of(&e))))?;
        }
        let i = &self.inner;
        Ok(Configs {
            inner: Arc::new(Inner {
                policy: i.policy.clone(),
                shipped: i.shipped.clone(),
                replaceable: i.replaceable.clone(),
                entry: i.entry.clone(),
                entry_host: i.entry_host.clone(),
                compiled: i.compiled.clone(),
                selected: i.selected.clone(),
                navigation: Some(declared),
                inventory: i.inventory.clone(),
                grants: i.grants.clone(),
            }),
        })
    }

    /// These configs, answering what a config here may use (`urn:iki:ui:inventory`) under each
    /// caller's capability, and the starting template generated from it
    /// (`urn:iki:ui:config:name:template`, ledger #5533, [`crate::inventory`]). Without it a host
    /// answers neither, and `template` is NotFound as any config it does not offer.
    pub fn inventory(&self, inventory: crate::inventory::Inventory) -> Configs {
        let i = &self.inner;
        Configs {
            inner: Arc::new(Inner {
                policy: i.policy.clone(),
                shipped: i.shipped.clone(),
                replaceable: i.replaceable.clone(),
                entry: i.entry.clone(),
                entry_host: i.entry_host.clone(),
                compiled: i.compiled.clone(),
                selected: i.selected.clone(),
                navigation: i.navigation.clone(),
                inventory: Some(inventory),
                grants: i.grants.clone(),
            }),
        }
    }

    /// These configs, previewable under each of `sets` (ledger #5534, [`GrantSet`]): config
    /// `c` under set `s` is `urn:iki:ui:config:name:{c}:preview:grant:{s}`, answered only to a
    /// caller holding every grant `s` names ([`preview::holds`]). Without sets (the default) a
    /// host binds no preview. Refused in words: a set's name declared twice.
    pub fn grants(&self, sets: Vec<GrantSet>) -> Result<Configs, ConfigError> {
        for (i, set) in sets.iter().enumerate() {
            if sets[..i].iter().any(|s| s.name == set.name) {
                return Err(ConfigError(format!(
                    "the grant set `{}` is declared twice",
                    set.name
                )));
            }
        }
        let i = &self.inner;
        Ok(Configs {
            inner: Arc::new(Inner {
                policy: i.policy.clone(),
                shipped: i.shipped.clone(),
                replaceable: i.replaceable.clone(),
                entry: i.entry.clone(),
                entry_host: i.entry_host.clone(),
                compiled: i.compiled.clone(),
                selected: i.selected.clone(),
                navigation: i.navigation.clone(),
                inventory: i.inventory.clone(),
                grants: sets,
            }),
        })
    }

    /// The grant sets a config may be previewed under ([`Configs::grants`]), in their order.
    pub fn grant_sets(&self) -> &[GrantSet] {
        &self.inner.grants
    }

    /// The active config's navigation arrangement for `inv` (the default's when the choice is
    /// not available here), or `None` when it has none or no config loads.
    pub async fn arrangement(&self, inv: &Invocation<'_>) -> Option<Arrangement> {
        self.active(inv).await.ok()?.0.navigation
    }

    /// The policy.
    pub fn policy(&self) -> &Policy {
        &self.inner.policy
    }

    /// Every shipped config's name.
    pub fn names(&self) -> Vec<String> {
        self.inner
            .shipped
            .iter()
            .filter_map(artifact_name)
            .map(str::to_string)
            .collect()
    }

    /// The configs a person may choose here: the default alone when switching is off.
    pub fn choosable(&self) -> Vec<String> {
        match self.inner.policy.switch {
            Switch::Shipped => self.names(),
            _ => vec![self.inner.policy.default.clone()],
        }
    }

    /// Whether a person is offered a choice at all (switching on, more than one config).
    pub fn offers_choice(&self) -> bool {
        self.inner.policy.switch == Switch::Shipped && self.names().len() > 1
    }

    /// Whether a host's pages show its declared navigation ([`crate::navigation`]): a person may
    /// choose a layout ([`Configs::offers_choice`]), or the config this host opens in (the one
    /// selected for the run, else the policy's default), as compiled in, has a `navigation`
    /// part. A host whose default has none and that offers no choice serves its own header as
    /// before, byte for byte.
    pub fn declares_navigation(&self) -> bool {
        let opens = self
            .inner
            .selected
            .as_deref()
            .unwrap_or(&self.inner.policy.default);
        self.offers_choice()
            || self
                .inner
                .compiled
                .get(opens)
                .is_some_and(|c| c.navigation.is_some())
    }

    /// Config `name` as compiled in, if it is shipped: what the host was built with, not what
    /// a directory's file says now. An answer reads the config through the kernel instead.
    pub fn compiled(&self, name: &str) -> Option<Config> {
        self.inner.compiled.get(name).cloned()
    }

    /// `stack` with the host's policy at [`Source::Host`]: `config` is the default (or the
    /// config selected for this run, [`Configs::select`]), pinned when switching is off (so the
    /// person's stored choice and a request's are ignored).
    pub fn host(&self, stack: Stack) -> Stack {
        let host = self
            .inner
            .selected
            .as_deref()
            .unwrap_or(&self.inner.policy.default);
        let stack = stack
            .clone()
            .set(Source::Host, setting::CONFIG, host)
            .unwrap_or(stack);
        if self.inner.policy.switch == Switch::Shipped {
            stack
        } else {
            stack.clone().pin(setting::CONFIG).unwrap_or(stack)
        }
    }

    /// The refusal for an operator or a request naming config `name`, in words, when it is not
    /// one a person may choose here; `None` when it is. The sentence lists the names that are.
    pub fn unavailable(&self, name: &str) -> Option<ConfigError> {
        if self.choosable().iter().any(|c| c == name) {
            return None;
        }
        Some(ConfigError(match self.inner.policy.switch {
            Switch::Shipped => format!(
                "the ui-config `{}` is not one this host offers; the ones it offers are: {}",
                echo(name),
                self.choosable().join(", ")
            ),
            _ => format!(
                "the ui-config `{}` cannot be chosen: switching is off \
                 (ui.config.switch = \"off\"), so this host opens only `{}`",
                echo(name),
                self.inner.policy.default
            ),
        }))
    }

    /// These configs with `name` selected for this run alone: the host's value of `config`
    /// (at [`Source::Host`]) is `name` in place of the default, so a page opens in it while a
    /// person's own stored choice still wins over it. Nothing is written and the policy's
    /// default is unchanged: the listing still marks it, and a choice that no longer loads
    /// still falls back to it. Refused in words, as [`Configs::unavailable`] says, when `name`
    /// is not a config a person may choose here (with switching off, anything but the default).
    pub fn select(&self, name: &str) -> Result<Configs, ConfigError> {
        if let Some(refusal) = self.unavailable(name) {
            return Err(refusal);
        }
        let i = &self.inner;
        Ok(Configs {
            inner: Arc::new(Inner {
                policy: i.policy.clone(),
                shipped: i.shipped.clone(),
                replaceable: i.replaceable.clone(),
                entry: i.entry.clone(),
                entry_host: i.entry_host.clone(),
                compiled: i.compiled.clone(),
                selected: Some(name.to_string()),
                navigation: i.navigation.clone(),
                inventory: i.inventory.clone(),
                grants: i.grants.clone(),
            }),
        })
    }

    /// The config selected for this run ([`Configs::select`]), if any.
    pub fn selected(&self) -> Option<&str> {
        self.inner.selected.as_deref()
    }

    /// A scope that asks for config `name` as a request's explicit value: an UNNAMED space
    /// ([`setting::request_space`]) a host injects ahead of its named setting space, so the value
    /// is in no space's name and is never served to a request without it. Refused in words, as
    /// [`Configs::unavailable`] says, when `name` is not a config a person may choose here. An
    /// operator's choice for a whole run is [`Configs::select`] instead, which a person's
    /// stored choice still beats.
    pub fn request_scope(&self, name: &str) -> Result<ikigai_core::Scope, ConfigError> {
        if let Some(refusal) = self.unavailable(name) {
            return Err(refusal);
        }
        let space = setting::request_space(&self.host(Stack::new()), &[(setting::CONFIG, name)])?;
        Ok(ikigai_core::Scope::empty().with(Arc::new(space)))
    }

    /// `stack` (the person's preferences in it) with the host's policy ([`Configs::host`]) and
    /// the active config's setting defaults at [`Source::UiConfig`], and whether a choice that
    /// is not available here fell back to the default.
    ///
    /// The active config is READ through `inv`, under its caller's capability, from its source
    /// (`{PREFIX}{c}:source`: a directory's file, else the compiled-in form), so the kernel
    /// records that source as a dependency of the answer being computed: an edit to the file
    /// cuts it, and the next read takes the file's new defaults. A choice that is not choosable,
    /// or whose source does not load, is dropped from the stack (so the default answers) and
    /// reported, never quoted; then the default is read the same way. When the default does
    /// not load either, no config's defaults apply.
    pub async fn layer(&self, inv: &Invocation<'_>, stack: Stack) -> (Stack, bool) {
        let stack = self.host(stack);
        let default = self.inner.policy.default.clone();
        let chosen = stack
            .resolve(setting::CONFIG)
            .map(|r| r.value)
            .unwrap_or_else(|| default.clone());
        let mut active = None;
        if chosen != default {
            active = self.fetch(inv, &chosen).await.ok();
        }
        let fell_back = chosen != default && active.is_none();
        let stack = if fell_back {
            let stack = stack
                .unset(Source::Preference, setting::CONFIG)
                .unset(Source::Request, setting::CONFIG);
            // A run's selection that no longer loads falls back to the default too.
            stack
                .clone()
                .set(Source::Host, setting::CONFIG, &default)
                .unwrap_or(stack)
        } else {
            stack
        };
        if active.is_none() {
            active = self.fetch(inv, &default).await.ok();
        }
        let defaults = active.map(|c| c.defaults).unwrap_or_default();
        let stack = defaults.iter().fold(stack, |s, d| {
            s.clone()
                .set(Source::UiConfig, &d.name, &d.value)
                .unwrap_or(s)
        });
        (stack, fell_back)
    }

    /// Read the default config through `kernel` (a directory's file wins over the compiled-in
    /// one), parse and validate it: an operator-named default that does not load stops the host
    /// at start, the reason in words. A config selected for the run ([`Configs::select`]) is
    /// read the same way and refused the same way.
    pub async fn check(&self, kernel: &Kernel) -> Result<(), ConfigError> {
        let name = self.inner.policy.default.clone();
        self.load(kernel, &name).await.map_err(|e| {
            ConfigError(format!("the default ui-config `{name}` does not load: {e}"))
        })?;
        if let Some(name) = self.inner.selected.clone() {
            self.load(kernel, &name).await.map_err(|e| {
                ConfigError(format!(
                    "the selected ui-config `{name}` does not load: {e}"
                ))
            })?;
        }
        Ok(())
    }

    /// The configs a person may choose here that load, read through `kernel` as a start reads
    /// them ([`Configs::check`] first, so a default that does not load is refused as a start
    /// refuses it), in the listing's order; and each one that does not load, by name, with its
    /// reason in words. An operator's listing (the demo hosts' `--config-list`).
    pub async fn list(
        &self,
        kernel: &Kernel,
    ) -> Result<(Vec<Config>, Vec<(String, String)>), ConfigError> {
        let default = self.inner.policy.default.clone();
        self.load(kernel, &default).await.map_err(|e| {
            ConfigError(format!(
                "the default ui-config `{default}` does not load: {e}"
            ))
        })?;
        let (mut loaded, mut broken) = (Vec::new(), Vec::new());
        for name in self.choosable() {
            match self.load(kernel, &name).await {
                Ok(c) => loaded.push(c),
                Err(reason) => broken.push((name, reason)),
            }
        }
        Ok((loaded, broken))
    }

    /// Config `name` read through `kernel` from its source under the root capability, or why
    /// it does not load, in words.
    async fn load(&self, kernel: &Kernel, name: &str) -> Result<Config, String> {
        let iri =
            Iri::parse(format!("{PREFIX}{name}{SOURCE_SUFFIX}")).map_err(|e| e.to_string())?;
        let source = kernel
            .issue(
                Request::new(Verb::Source, iri),
                &ikigai_core::Capability::root(),
            )
            .await
            .map_err(|e| escape(&e.to_string()))?;
        self.read(name, &source).map_err(|e| escape(&words_of(&e)))
    }

    /// Parse and validate config `name` from its source's answer, with the host's checks
    /// ([`Configs::new`]): a directory's file is held to them as a compiled-in config is.
    pub fn read(&self, name: &str, source: &Representation) -> Result<Config, Error> {
        let config = parse(name, &source.bytes, &source.repr_type.media_type)?;
        host_checks(&config, &self.inner.replaceable, &self.inner.entry)?;
        navigation_checks(&config, self.inner.navigation.as_ref())?;
        Ok(config)
    }

    /// The configs' names (the listing, each config, its screens and elements), the host's entry
    /// screen and every replaceable host screen, and each shipped config's source, read from
    /// `dir` first ([`crate::artifacts`]). A host places it ahead of [`crate::screen::screens`].
    pub fn space(&self, dir: &str) -> Result<EndpointSpace, ConfigError> {
        let mut space = crate::artifacts(&self.inner.shipped, dir)?;
        let t = |s: String| UriTemplate::parse(s).expect("a template");
        let me = self.clone();
        // Ahead of `{c}`, which would take the whole rest of the name.
        if !self.inner.grants.is_empty() {
            space = space.bind(
                t(format!("{PREFIX}{{c}}{PREVIEW}{{set}}")),
                endpoint("ui-config-preview", me.clone(), Kind::Preview),
            );
        }
        space = space
            .bind(
                Exact::new(LISTING),
                endpoint("ui-config-listing", me.clone(), Kind::Listing),
            )
            .bind(
                t(format!("{PREFIX}{{c}}:screen:name:{{part}}")),
                endpoint("ui-config-screen", me.clone(), Kind::Screen),
            )
            .bind(
                t(format!("{PREFIX}{{c}}:element:name:{{part}}")),
                endpoint("ui-config-element", me.clone(), Kind::Element),
            )
            .bind(
                t(format!("{PREFIX}{{c}}")),
                endpoint("ui-config", me.clone(), Kind::Config),
            );
        if self.inner.inventory.is_some() {
            space = space.bind(
                Exact::new(crate::inventory::INVENTORY),
                endpoint("ui-inventory", me.clone(), Kind::Inventory),
            );
        }
        let mut host: Vec<String> = vec![self.inner.entry.clone()];
        host.extend(self.inner.replaceable.iter().cloned());
        for s in host {
            space = space.bind(
                Exact::new(format!("{}{s}", crate::screen::SCREEN_PREFIX)),
                endpoint("ui-config-host-screen", me.clone(), Kind::Host(s)),
            );
        }
        Ok(space)
    }

    /// Config `name`, read through the kernel from its source, when this caller may choose it.
    async fn fetch(&self, inv: &Invocation<'_>, name: &str) -> Result<Config, Error> {
        if !self.choosable().iter().any(|c| c == name) {
            inv.depends_on(format!("{PREFIX}{name}{SOURCE_SUFFIX}"));
            return Err(Error::NotFound(format!(
                "{PREFIX}{name}: not a ui-config this host offers"
            )));
        }
        let iri = Iri::parse(format!("{PREFIX}{name}{SOURCE_SUFFIX}"))
            .map_err(|e| Error::NotFound(e.to_string()))?;
        let source = inv.issue(Request::new(Verb::Source, iri)).await?;
        self.read(name, &source)
    }

    /// Config `name` as a request for it by name reads it: [`Configs::fetch`], or for the
    /// reserved `template` (with an inventory), the starting template generated from the
    /// caller's inventory, read through the kernel. Never the active config: a person cannot
    /// choose the template.
    async fn fetch_named(&self, inv: &Invocation<'_>, name: &str) -> Result<Config, Error> {
        if name == crate::inventory::TEMPLATE && self.inner.inventory.is_some() {
            let listed = crate::inventory::read_listed(inv).await?;
            let c = crate::inventory::template(&listed)?;
            host_checks(&c, &self.inner.replaceable, &self.inner.entry)?;
            navigation_checks(&c, self.inner.navigation.as_ref())?;
            return Ok(c);
        }
        self.fetch(inv, name).await
    }

    /// The active config for `inv`: the `config` setting in the space it runs in, or the default
    /// when that is not one this host offers or it no longer loads, and whether it fell back.
    async fn active(&self, inv: &Invocation<'_>) -> Result<(Config, bool), Error> {
        let chosen = setting::read(inv, setting::CONFIG)
            .await
            .unwrap_or_else(|_| self.inner.policy.default.clone());
        if chosen != self.inner.policy.default {
            if let Ok(config) = self.fetch(inv, &chosen).await {
                return Ok((config, false));
            }
        }
        let default = self.fetch(inv, &self.inner.policy.default.clone()).await?;
        Ok((default, chosen != self.inner.policy.default))
    }
}

/// An error's words, without the variant's name.
pub(crate) fn words_of(e: &Error) -> String {
    match e {
        Error::InvalidArgument { detail, .. } => detail.clone(),
        other => other.to_string(),
    }
}

#[derive(Clone)]
enum Kind {
    Listing,
    Inventory,
    Config,
    Screen,
    Element,
    Preview,
    Host(String),
}

/// Compile `part` of `config` (a screen or an element) in `inv`, as any screen is.
async fn compiled(
    inv: &Invocation<'_>,
    config: &Config,
    word: &str,
    part: &Part,
) -> Result<Node, Error> {
    let iri = format!("{PREFIX}{}:{word}:name:{}", config.name, part.name);
    let open = crate::screen::open_arg(inv)?;
    crate::screen::compile(inv, &iri, &part.body, &open).await
}

/// The fallback note on top of a screen: a `status` node beside the screen in a group.
fn noted(node: Node) -> Node {
    let status = Node {
        kind: "status".into(),
        hint: Default::default(),
        replacement: None,
        properties: [("content".to_string(), Value::Text(FELL_BACK.into()))].into(),
        children: Vec::new(),
    };
    Node {
        kind: "group".into(),
        hint: Default::default(),
        replacement: None,
        properties: [("label".to_string(), Value::Text("Layout".into()))].into(),
        children: vec![status, node],
    }
}

/// Config `c` in the face `as=` names ([`FACES`]), JSON when it names none. The answer is
/// cacheable and depends on what [`Configs::fetch`] read through the kernel: the config's
/// `:source` (the compiled-in artifact, or `config/{c}.outline` under the host's UI directory),
/// so an edit to that file ends every cached face.
fn face(inv: &Invocation<'_>, c: &Config) -> Result<Representation, Error> {
    let (media_type, bytes) = match crate::requested_face(inv)? {
        None | Some(JSON) => (
            JSON,
            serde_json::to_vec(&c.json()).map_err(|e| Error::Endpoint(e.to_string()))?,
        ),
        Some("text/plain") => (OUTLINE, c.outline()?.into_bytes()),
        Some(s) if s == SEXPR => (SEXPR, c.sexpr()?.into_bytes()),
        Some(TURTLE) => (TURTLE, c.turtle().into_bytes()),
        Some(JSON_LD) => (
            JSON_LD,
            serde_json::to_vec(&c.json_ld()).map_err(|e| Error::Endpoint(e.to_string()))?,
        ),
        Some(other) => {
            return Err(Error::InvalidArgument {
                name: "as".into(),
                detail: format!(
                    "`{}` is not a face of {PREFIX}{}: it answers {}",
                    echo(other),
                    c.name,
                    FACES.join(", ")
                ),
            })
        }
    };
    Ok(Representation::new(ReprType::new(media_type), bytes).cacheable())
}

/// The starting template in the face `as=` names: as [`face`], except that its outline and
/// s-expression carry a comment line above every part ([`crate::inventory`]).
fn template_face(inv: &Invocation<'_>, c: &Config) -> Result<Representation, Error> {
    let (media_type, text) = match crate::requested_face(inv)? {
        Some("text/plain") => (OUTLINE, crate::inventory::commented_outline(c)?),
        Some(s) if s == SEXPR => (SEXPR, crate::inventory::commented_sexpr(c)?),
        _ => return face(inv, c),
    };
    Ok(Representation::new(ReprType::new(media_type), text.into_bytes()).cacheable())
}

/// What a compiled screen's description declares beside its own arguments: the screens open
/// above it, and the three faces it serves.
fn faces(description: Description) -> Description {
    description
        .input(
            ArgSpec::new("open")
                .summary("the screens open above this one, space-separated")
                .class(crate::XSD_STRING)
                .optional(),
        )
        .output(model::MEDIA_TYPE)
        .output(model::JSON_LD)
        .output(crate::sexpr::MEDIA_TYPE)
}

fn endpoint(id: &'static str, configs: Configs, kind: Kind) -> AsyncFnEndpoint {
    let description = match &kind {
        Kind::Listing => Description::new(id)
            .title("The ui-configs")
            .summary("The ui-configs this caller may choose here, as JSON: each one's name, label and summary.")
            .output(JSON),
        Kind::Config => FACES.iter().fold(
            Description::new(id)
                .title("A ui-config")
                .summary("One ui-config: as JSON (the default), its setting defaults, the host screens it replaces, its own screens and elements; with as=, written out as an outline (text/plain), an s-expression (text/x-ikigai-ui-sexpr), Turtle (text/turtle) or JSON-LD (application/ld+json).")
                .input(ArgSpec::new("c").summary("the config").class(crate::XSD_STRING).binding())
                .input(
                    ArgSpec::new("as")
                        .summary("the face: application/json (the default), text/plain, text/x-ikigai-ui-sexpr, text/turtle or application/ld+json")
                        .class(crate::XSD_STRING)
                        .optional(),
                ),
            |d, f| d.output(*f),
        ),
        Kind::Inventory => Description::new(id)
            .title("The inventory")
            .summary("What a ui-config here may use, under the caller's capability: the kinds, the structural nodes, custom elements, lenses, views and actions, each with its contract. An HTML fragment (the default), or data with as=application/json; anything the caller may not use is absent.")
            .input(
                ArgSpec::new("as")
                    .summary("the face: text/html (the default) or application/json")
                    .class(crate::XSD_STRING)
                    .optional(),
            )
            .output(crate::inventory::HTML)
            .output(JSON),
        Kind::Screen | Kind::Element => faces(Description::new(id)
            .title("A ui-config's own screen or element")
            .summary("Compiled from the config's written form like any screen, under the viewer's capability: application/vnd.ikigai.ui+json, JSON-LD with as=application/ld+json, or the s-expression face with as=text/x-ikigai-ui-sexpr.")
            .input(ArgSpec::new("c").summary("the config").class(crate::XSD_STRING).binding())
            .input(ArgSpec::new("part").summary("the screen or element").class(crate::XSD_STRING).binding())),
        Kind::Preview => Description::new(id)
            .title("A ui-config previewed under a grant set")
            .summary("A ui-config as someone holding only a grant set the host declares would see it: its first line says it is a preview and under which set; each of its screens composed under that set, a screen the set may not read left out; no form in it can be sent. Refused (Denied) unless the caller holds every grant the set names, each exactly: application/vnd.ikigai.ui+json, JSON-LD with as=application/ld+json, or the s-expression face with as=text/x-ikigai-ui-sexpr.")
            .input(ArgSpec::new("c").summary("the config").class(crate::XSD_STRING).binding())
            .input(ArgSpec::new("set").summary("the grant set the host declares").class(crate::XSD_STRING).binding())
            .input(
                ArgSpec::new("as")
                    .summary("the face: application/ld+json or text/x-ikigai-ui-sexpr; the model by default")
                    .class(crate::XSD_STRING)
                    .optional(),
            )
            .output(model::MEDIA_TYPE)
            .output(model::JSON_LD)
            .output(crate::sexpr::MEDIA_TYPE),
        Kind::Host(_) => faces(Description::new(id)
            .title("A host screen under the active ui-config")
            .summary("The active ui-config's screen where it replaces this one (or its home, for the entry), else the host's own: application/vnd.ikigai.ui+json, JSON-LD with as=application/ld+json, or the s-expression face with as=text/x-ikigai-ui-sexpr.")),
    }
    .verb(Verb::Source)
    .verb(Verb::Meta);
    AsyncFnEndpoint::new(id, move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        let configs = configs.clone();
        let kind = kind.clone();
        Box::pin(async move {
            match kind {
                Kind::Listing => {
                    // The configs that load: one whose source does not load is left out (its
                    // read is still this answer's dependency, so fixing it lists it again).
                    let mut list = Vec::new();
                    for name in configs.choosable() {
                        let Ok(c) = configs.fetch(inv, &name).await else {
                            continue;
                        };
                        list.push(serde_json::json!({
                            "@id": format!("{PREFIX}{}", c.name),
                            "name": c.name,
                            "label": c.label,
                            "summary": c.summary,
                            "default": c.name == configs.inner.policy.default,
                        }));
                    }
                    let bytes =
                        serde_json::to_vec(&list).map_err(|e| Error::Endpoint(e.to_string()))?;
                    Ok(Representation::new(ReprType::new(JSON), bytes).cacheable())
                }
                Kind::Config => {
                    let name = inv.bindings.get("c").unwrap_or_default().to_string();
                    // The read comes first: a caller who may not read the config gets the
                    // kernel's refusal, in the same words, whatever face it asked for.
                    let c = configs.fetch_named(inv, &name).await?;
                    if name == crate::inventory::TEMPLATE {
                        return template_face(inv, &c);
                    }
                    face(inv, &c)
                }
                Kind::Screen | Kind::Element => {
                    let name = inv.bindings.get("c").unwrap_or_default().to_string();
                    let part = inv.bindings.get("part").unwrap_or_default().to_string();
                    let c = configs.fetch_named(inv, &name).await?;
                    let (word, found) = match kind {
                        Kind::Screen => ("screen", c.screen(&part)),
                        _ => ("element", c.element(&part)),
                    };
                    let found = found.ok_or_else(|| {
                        Error::NotFound(format!("{PREFIX}{name}:{word}:name:{part}"))
                    })?;
                    let node = compiled(inv, &c, word, found).await?;
                    crate::model_face(inv, &node)
                }
                Kind::Preview => {
                    let name = inv.bindings.get("c").unwrap_or_default().to_string();
                    let set = inv.bindings.get("set").unwrap_or_default().to_string();
                    let set = configs
                        .inner
                        .grants
                        .iter()
                        .find(|s| s.name == set)
                        .cloned()
                        .ok_or_else(|| {
                            Error::NotFound(format!(
                                "{PREFIX}{}{PREVIEW}{}: not a grant set this host declares",
                                echo(&name),
                                echo(&set)
                            ))
                        })?;
                    preview::answer(inv, &configs, &name, &set).await
                }
                Kind::Inventory => {
                    let inventory = configs.inner.inventory.clone().unwrap_or_default();
                    crate::inventory::answer(inv, &inventory).await
                }
                Kind::Host(screen) => {
                    let (active, fell_back) = configs.active(inv).await?;
                    let entry = screen == configs.inner.entry;
                    let own = if entry {
                        active.screen(ENTRY)
                    } else if active.replaces(&screen) {
                        active.screen(&screen)
                    } else {
                        None
                    };
                    let node = match own {
                        Some(part) => compiled(inv, &active, "screen", part).await?,
                        None if entry => {
                            let iri = Iri::parse(format!(
                                "{}{}",
                                crate::screen::SCREEN_PREFIX,
                                configs.inner.entry_host
                            ))
                            .map_err(|e| Error::Endpoint(e.to_string()))?;
                            let rep = inv.issue(Request::new(Verb::Source, iri)).await?;
                            model::parse(&rep.bytes)?
                        }
                        None if !fell_back => return crate::screen::from_source(inv).await,
                        None => {
                            let rep = crate::screen::from_source(inv).await?;
                            model::parse(&rep.bytes)?
                        }
                    };
                    let node = if fell_back { noted(node) } else { node };
                    crate::model_face(inv, &node)
                }
            }
        })
    })
    .with_description(description)
}
