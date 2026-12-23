//! ui-configs (ledger #5204, design `docs/design/ui-config.md`): a named arrangement of screens,
//! a config's own custom elements and setting defaults, which a host ships one or more of, one
//! the default, and, when it allows it, lets a person choose among.
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:config` | composition | the configs this caller may choose here, as JSON ([`LISTING`]) |
//! | `urn:iki:ui:config:name:{c}` | data | one config, as JSON: its label, summary, setting defaults, the host screens it replaces, its own screens and elements |
//! | `urn:iki:ui:config:name:{c}:source` | a host's artifact | its written form: compiled in, or the file `config/{c}.outline` (or `.sexpr`) under the host's UI directory, which wins |
//! | `urn:iki:ui:config:name:{c}:screen:name:{s}` | composition | a config's own screen, compiled like any screen ([`crate::screen::compile`]) |
//! | `urn:iki:ui:config:name:{c}:element:name:{e}` | composition | a config's own custom element, an expansion into kinds, usable only inside that config |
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
//! no authority and holds none, so what the viewer may not read is absent (a reference's
//! fallback), never shown.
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
//! - replace a host screen the host did not mark replaceable ([`Configs::new`]).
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
use std::sync::{Arc, Mutex};

use ikigai_core::{
    ArgSpec, AsyncFnEndpoint, Description, EndpointSpace, Error, Exact, Invocation, InvokeFuture,
    Iri, Kernel, ReprType, Representation, Request, UriTemplate, Verb,
};
use ikigai_sexpr::Sexpr;

use crate::model::{self, Node, Value};
use crate::screen::{Head, Line, Outline};
use crate::setting::{self, Source, Stack};
use crate::{Artifact, ConfigError};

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

/// A part of a config: a screen or an element, its name and its body as a screen source.
#[derive(Debug, Clone, PartialEq, Eq)]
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
pub struct Replace {
    /// The host screen's name.
    pub screen: String,
    /// Where it is declared.
    pub at: usize,
}

/// A config, read from either written form ([`parse`]).
#[derive(Debug, Clone, PartialEq, Eq)]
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
            if !matches!(section.word.as_str(), "screen" | "element") {
                return Err(r(
                    at,
                    "only a screen or an element has lines nested under it",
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
            _ => None,
        };
        section(&mut config, "line", s.at, &s.word, &s.pairs, body)?;
    }
    Ok(config)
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
                "`{other}` is not part of a config (setting, replace, screen, element)"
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
            _ if !body.is_empty() => {
                return Err(r(
                    form,
                    "only a screen or an element has forms nested in it",
                ))
            }
            _ => None,
        };
        section(&mut config, "form", form, word, &pairs, body)?;
    }
    Ok(config)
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
        // An s-expression body counts its forms from its own first; report the part's form.
        let at_part = |n: usize| if p.body.unit == "line" { n } else { p.at };
        let mut open = vec![&p.body.root];
        while let Some(line) = open.pop() {
            check_line(config, line).map_err(|s| refuse(name, unit, at_part(line.number), s))?;
            open.extend(line.children.iter());
            open.extend(line.replacement.as_deref());
        }
    }
    Ok(())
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

/// Whether a person may switch config: `ui.config.switch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
                "ui.config.switch is `off` or `shipped`, not `{other}`"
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
/// is the `default` config with switching off: the host as it was before configs.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Set one key of the host's configuration: `ui.config.default` or `ui.config.switch`.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        match key {
            "ui.config.default" => {
                if !segment_ok(value) {
                    return Err(ConfigError(format!(
                        "ui.config.default is a config's name, not `{value}`"
                    )));
                }
                self.default = value.to_string();
            }
            "ui.config.switch" => self.switch = Switch::parse(value)?,
            other => {
                return Err(ConfigError(format!(
                    "`{other}` is not a ui-config key (ui.config.default, ui.config.switch)"
                )))
            }
        }
        Ok(())
    }

    /// The policy a host's configuration file states: the keys of a `[ui.config]` table, or
    /// dotted `ui.config.…` keys, each `key = "value"`. Other tables and keys are the host's
    /// and are skipped; a ui-config key with a bad value is refused.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        let mut policy = Policy::default();
        let mut table = String::new();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(t) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                table = t.trim().to_string();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = if table.is_empty() {
                k.trim().to_string()
            } else {
                format!("{table}.{}", k.trim())
            };
            if !key.starts_with("ui.config.") {
                continue;
            }
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .ok_or_else(|| ConfigError(format!("{key}: a value is a quoted string")))?;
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
    /// Each config as last read: compiled in, or the directory's file once read through the
    /// kernel ([`Configs::check`], or any read of the config).
    loaded: Mutex<BTreeMap<String, Config>>,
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

impl Configs {
    /// The host's configs: each one's written form as an artifact at
    /// `urn:iki:ui:config:name:{c}:source` (file `config/{c}.outline` or `.sexpr`), the host
    /// screens a config may replace, the host's entry screen (`entry`, which shows the active
    /// config's `home`, else the host's screen `entry_host`), and the policy.
    ///
    /// Refused, in words: a config that does not read or validate, a replacement of a screen the
    /// host did not mark replaceable (naming its line), and a default that is not shipped or does
    /// not load. A host stops at start on any of them.
    pub fn new(
        shipped: &[Artifact],
        replaceable: &[&str],
        entry: &str,
        entry_host: &str,
        policy: Policy,
    ) -> Result<Self, ConfigError> {
        let mut loaded = BTreeMap::new();
        for a in shipped {
            let name = artifact_name(a)
                .ok_or_else(|| ConfigError(format!("`{}` is not a config's source name", a.iri)))?;
            let config = parse(name, a.bytes, a.media_type).map_err(|e| {
                ConfigError(format!(
                    "the ui-config `{name}` does not load: {}",
                    words_of(&e)
                ))
            })?;
            for r in &config.replaces {
                if !replaceable.contains(&r.screen.as_str()) {
                    return Err(ConfigError(words_of(&refuse(
                        name,
                        config.unit,
                        r.at,
                        format!(
                            "the host does not mark the screen `{}` replaceable",
                            r.screen
                        ),
                    ))));
                }
            }
            loaded.insert(name.to_string(), config);
        }
        if !loaded.contains_key(&policy.default) {
            return Err(ConfigError(format!(
                "the default ui-config `{}` does not load: this host ships no config by that \
                 name (it ships: {})",
                policy.default,
                loaded.keys().cloned().collect::<Vec<_>>().join(", ")
            )));
        }
        Ok(Configs {
            inner: Arc::new(Inner {
                policy,
                shipped: shipped.to_vec(),
                replaceable: replaceable.iter().map(|s| s.to_string()).collect(),
                entry: entry.to_string(),
                entry_host: entry_host.to_string(),
                loaded: Mutex::new(loaded),
            }),
        })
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
            Switch::Off => vec![self.inner.policy.default.clone()],
            Switch::Shipped => self.names(),
        }
    }

    /// Whether a person is offered a choice at all (switching on, more than one config).
    pub fn offers_choice(&self) -> bool {
        self.inner.policy.switch == Switch::Shipped && self.names().len() > 1
    }

    /// Config `name` as last read, if it is shipped.
    pub fn config(&self, name: &str) -> Option<Config> {
        self.loaded().get(name).cloned()
    }

    fn loaded(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Config>> {
        self.inner.loaded.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `stack` with the host's policy at [`Source::Host`]: `config` is the default, pinned when
    /// switching is off (so the person's stored choice and a request's are ignored).
    pub fn host(&self, stack: Stack) -> Stack {
        let stack = stack
            .clone()
            .set(Source::Host, setting::CONFIG, &self.inner.policy.default)
            .unwrap_or(stack);
        if self.inner.policy.switch == Switch::Off {
            stack.clone().pin(setting::CONFIG).unwrap_or(stack)
        } else {
            stack
        }
    }

    /// `stack` (the host's policy and the person's preferences in it) with the active config's
    /// setting defaults at [`Source::UiConfig`], and whether a choice that is not available here
    /// fell back to the default. A choice that is not choosable, or no longer loads, is dropped
    /// from the stack (so the default answers) and reported, never quoted.
    pub fn layer(&self, stack: Stack) -> (Stack, bool) {
        let stack = self.host(stack);
        let mut fell_back = false;
        let active = stack
            .resolve(setting::CONFIG)
            .map(|r| r.value)
            .unwrap_or_default();
        let available = self.choosable().contains(&active) && self.loaded().contains_key(&active);
        let stack = if available {
            stack
        } else {
            fell_back = true;
            stack
                .unset(Source::Preference, setting::CONFIG)
                .unset(Source::Request, setting::CONFIG)
        };
        let active = stack
            .resolve(setting::CONFIG)
            .map(|r| r.value)
            .unwrap_or_default();
        let defaults = self.config(&active).map(|c| c.defaults).unwrap_or_default();
        let stack = defaults.iter().fold(stack, |s, d| {
            s.clone()
                .set(Source::UiConfig, &d.name, &d.value)
                .unwrap_or(s)
        });
        (stack, fell_back)
    }

    /// Read the default config through `kernel` (a directory's file wins over the compiled-in
    /// one), parse and validate it: an operator-named default that does not load stops the host
    /// at start, the reason in words.
    pub async fn check(&self, kernel: &Kernel) -> Result<(), ConfigError> {
        let name = self.inner.policy.default.clone();
        let iri = Iri::parse(format!("{PREFIX}{name}{SOURCE_SUFFIX}"))
            .map_err(|e| ConfigError(e.to_string()))?;
        let source = kernel
            .issue(
                Request::new(Verb::Source, iri),
                &ikigai_core::Capability::root(),
            )
            .await
            .map_err(|e| {
                ConfigError(format!("the default ui-config `{name}` does not load: {e}"))
            })?;
        let config = self.read(&name, &source).map_err(|e| {
            ConfigError(format!(
                "the default ui-config `{name}` does not load: {}",
                words_of(&e)
            ))
        })?;
        self.loaded().insert(name, config);
        Ok(())
    }

    /// Parse and validate config `name` from its source's answer, replacements included.
    fn read(&self, name: &str, source: &Representation) -> Result<Config, Error> {
        let config = parse(name, &source.bytes, &source.repr_type.media_type)?;
        for r in &config.replaces {
            if !self.inner.replaceable.contains(&r.screen) {
                return Err(refuse(
                    name,
                    config.unit,
                    r.at,
                    format!(
                        "the host does not mark the screen `{}` replaceable",
                        r.screen
                    ),
                ));
            }
        }
        Ok(config)
    }

    /// The configs' names (the listing, each config, its screens and elements), the host's entry
    /// screen and every replaceable host screen, and each shipped config's source, read from
    /// `dir` first ([`crate::artifacts`]). A host places it ahead of [`crate::screen::screens`].
    pub fn space(&self, dir: &str) -> Result<EndpointSpace, ConfigError> {
        let mut space = crate::artifacts(&self.inner.shipped, dir)?;
        let t = |s: String| UriTemplate::parse(s).expect("a template");
        let me = self.clone();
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
        let config = self.read(name, &source)?;
        self.loaded().insert(name.to_string(), config.clone());
        Ok(config)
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
fn words_of(e: &Error) -> String {
    match e {
        Error::InvalidArgument { detail, .. } => detail.clone(),
        other => other.to_string(),
    }
}

#[derive(Clone)]
enum Kind {
    Listing,
    Config,
    Screen,
    Element,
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

fn endpoint(id: &'static str, configs: Configs, kind: Kind) -> AsyncFnEndpoint {
    let description = match &kind {
        Kind::Listing => Description::new(id)
            .title("The ui-configs")
            .summary("The ui-configs this caller may choose here, as JSON: each one's name, label and summary.")
            .output(JSON),
        Kind::Config => Description::new(id)
            .title("A ui-config")
            .summary("One ui-config, as JSON: its setting defaults, the host screens it replaces, its own screens and elements.")
            .input(ArgSpec::new("c").summary("the config").class(crate::XSD_STRING).binding())
            .output(JSON),
        Kind::Screen | Kind::Element => Description::new(id)
            .title("A ui-config's own screen or element")
            .summary("Compiled from the config's written form like any screen, under the viewer's capability.")
            .input(ArgSpec::new("c").summary("the config").class(crate::XSD_STRING).binding())
            .input(ArgSpec::new("part").summary("the screen or element").class(crate::XSD_STRING).binding())
            .output(model::MEDIA_TYPE),
        Kind::Host(_) => Description::new(id)
            .title("A host screen under the active ui-config")
            .summary("The active ui-config's screen where it replaces this one (or its home, for the entry), else the host's own.")
            .output(model::MEDIA_TYPE),
    }
    .verb(Verb::Source)
    .verb(Verb::Meta);
    AsyncFnEndpoint::new(id, move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        let configs = configs.clone();
        let kind = kind.clone();
        Box::pin(async move {
            match kind {
                Kind::Listing => {
                    let mut list = Vec::new();
                    for name in configs.choosable() {
                        let c = configs.fetch(inv, &name).await?;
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
                    let c = configs.fetch(inv, &name).await?;
                    let bytes = serde_json::to_vec(&c.json())
                        .map_err(|e| Error::Endpoint(e.to_string()))?;
                    Ok(Representation::new(ReprType::new(JSON), bytes).cacheable())
                }
                Kind::Screen | Kind::Element => {
                    let name = inv.bindings.get("c").unwrap_or_default().to_string();
                    let part = inv.bindings.get("part").unwrap_or_default().to_string();
                    let c = configs.fetch(inv, &name).await?;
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
