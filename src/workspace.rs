//! The workspace (ledger #3950, design `docs/design/workspace.md`): a tiled layout of panes,
//! saved as a resource, composed into an ORDINARY screen.
//!
//! ## The names (section 1, decision 2)
//!
//! | Name | What it is |
//! |---|---|
//! | `urn:iki:ui:workspace:person:{person}:name:{name}` | one person's workspace: the atom ([`Workspace`]), stored by the host |
//! | `…:name:{name}:version:{n}` | one saved version, never rewritten |
//! | `…:name:{name}:as-of:{instant}` | the version in force at an RFC 3339 instant |
//! | `…:name:{name}:edit` | the edit Sink the "Layout" form posts to, with `if-version` (section 5A) |
//! | `…:name:{name}:revert` | the revert Sink: version `n+1` with an earlier version's content, `to-version` ([`revert`], ledger #3954) |
//! | `…:name:{name}:copy` | the copy Sink: version 1 of a new name in the caller's own partition ([`copy`], [`copied`], ledger #3954) |
//! | [`SHAPE`] | the atom's closed SHACL shape; [`validate`] says the same in Rust |
//! | `urn:iki:ui:screen:workspace:{workspace-iri}` | the workspace as a screen ([`compose`]) |
//! | `urn:iki:ui:screen:name:workspace:[select:…:][maximize:{key}:][version:{n}:]resource:{workspace-iri}` | the screen under its face name ([`face_name`]); `version:{n}:` pins a page to the saved version its bare name answered, so the page is composed over a name that never changes (ledger #4483) |
//!
//! ikigai-ui stores nothing (decision 4). It validates the atom and composes it.
//!
//! ## What a workspace composes to (decision 1)
//!
//! The whole workspace is a `group` labeled with the workspace's label. Each split is a `group`
//! carrying [`SPLIT`] (its axis and shares, `row 300 700`), each tabs node a `group` carrying
//! [`TABS`] (the active pane's key), and each pane a [`crate::region`] labeled with the pane's
//! label, allowed to read only its content screen and attenuated by its `scopes`, whose child is
//! a [`crate::reference`] to that screen with the selection put in (a lensed pane is also given
//! its followed roles' IRIs as its `selected=` set, to mark and count, ledger #3942; a pinned
//! pane is given nothing). A face that does not claim
//! [`HINTS`] drops the hints and keeps the panes in reading order: the linear form.
//!
//! ## Selection links (ledger #3955, decisions 8 and 9)
//!
//! A pane that `emits` a role reads its lensed screen with `emits={role}`
//! ([`crate::lens::EMITS`]). Its view then marks each link to a result resource's home, and
//! [`select_links`] makes it a link to this workspace with `select.{role}=` changed and the rest
//! of the address kept. The home link stays beside it as "Open". With no script, a selection is
//! a GET of the whole workspace. The shell's script swaps only the panes whose region says they
//! follow the role ([`FOLLOWS`]) and pushes the address.
//!
//! ## No authority (decision 10)
//!
//! A workspace holds no grant. Every pane reads under the viewer's capability, narrowed by its
//! region; an action is only ever a generated form through `urn:iki:ui:lens:operation:`; and a
//! selection is part of the request ([`compose`] is a pure function of the atom and the
//! address), so a selection never writes.

use std::collections::{BTreeMap, BTreeSet};

use ikigai_core::{Error, Iri};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use crate::model::{Hint, Node, Value};

/// Every workspace's prefix: `{PREFIX}{person}:name:{name}`.
pub const PREFIX: &str = "urn:iki:ui:workspace:person:";
/// The atom's closed shape.
pub const SHAPE: &str = "urn:iki:ui:shape:workspace";
/// The workspace screen's prefix: `{SCREEN}{workspace-iri}`.
pub const SCREEN: &str = "urn:iki:ui:screen:workspace:";
/// The workspace screen under its face name: `{FACE}[select:{role}={pct-iri}&…:]resource:{iri}`,
/// so an html face (`urn:iki:ui:html:screen:{name}`) reaches it like any named screen.
pub const FACE: &str = "urn:iki:ui:screen:name:workspace:";
/// The atom's shape as Turtle, served at [`SHAPE`]. It has no blank nodes: every node is named
/// under the shape's own IRI.
pub const SHAPE_TTL: &str = include_str!("../assets/workspace/shape.ttl");
/// The layout hints' namespace. A face that does not claim it gets the linear form.
pub const HINTS: &str = "urn:iki:ui:hint:layout:";
/// A split group: `{axis} {share} {share}…`, the axis `row` or `column`, shares in thousandths.
pub const SPLIT: &str = "urn:iki:ui:hint:layout:split";
/// A tabs group: the active pane's key.
pub const TABS: &str = "urn:iki:ui:hint:layout:tabs";
/// A pane's region: its key, which is also its fragment id's suffix (`#pane-{key}`).
pub const PANE: &str = "urn:iki:ui:hint:layout:pane";
/// A collapsed child of a split (section 5A): it keeps its share.
pub const COLLAPSED: &str = "urn:iki:ui:hint:layout:collapsed";
/// A pane's header toggle (ledger #3953): a one-button form whose button carries its state,
/// `expanded true|false` (Collapse or Expand) or `pressed true|false` (Maximize or Restore).
pub const TOGGLE: &str = "urn:iki:ui:hint:layout:toggle";
/// A sentence the page says in `#status` when it arrives (ledger #3953): "Session maximized.
/// Restore to see every pane."
pub const SAID: &str = "urn:iki:ui:hint:layout:said";
/// The workspace is not the viewer's to write (ledger #3954, section 5A "A shared workspace"):
/// a note under its heading, [`SHARED_NOTE`], marked `data-ui-shared`, which tells the shell's
/// script to make the viewer's own copy BEFORE the first change is applied.
pub const SHARED: &str = "urn:iki:ui:hint:layout:shared";
/// The viewer may write neither the workspace nor a copy of it (ledger #3954, section 5A "A
/// viewer who cannot write"): a note under its heading, [`WRITE_OFF_NOTE`], marked
/// `data-ui-write-note` on the html face, which the shell's script points every structural
/// control at as it disables them, as it does when a session's write lapses.
pub const WRITE_OFF: &str = "urn:iki:ui:hint:layout:write-off";

/// A pane's region: the roles it follows, separated by spaces (ledger #3955). The html face
/// says them as the pane's `data-ui-follows`, so the shell's boosted selection swaps only the
/// panes that follow the role a link sets.
pub const FOLLOWS: &str = "urn:iki:ui:hint:layout:follows";
/// The workspace's group: its page's address with the selection and maximized pane in it and
/// no fragment (ledger #3955), what [`select_links`] makes each selection link from.
pub const ADDRESS: &str = "urn:iki:ui:hint:selection:address";
/// A selection link (ledger #3955): `{role} {home}`, the role it sets and the resource's home
/// link, which the html face keeps beside it as "Open".
pub const SELECT_LINK: &str = "urn:iki:ui:hint:selection:link";

/// The most panes in one workspace.
pub const MAX_PANES: usize = 16;
/// How deep a layout nests (the root is depth 1).
pub const MAX_DEPTH: usize = 4;
/// The most panes in one tabs node.
pub const MAX_TABS: usize = 8;
/// The most selection roles.
pub const MAX_ROLES: usize = 8;
/// The longest pane key or role, in bytes.
pub const MAX_KEY: usize = 32;
/// What the shares in one split add up to.
pub const WHOLE: u32 = 1000;
/// The least share a split child may hold (5%, section 5A).
pub const MIN_SHARE: u32 = 50;
/// The longest atom, in bytes.
pub const MAX_BYTES: usize = 64 * 1024;
/// The longest label, in bytes.
pub const MAX_LABEL: usize = 256;

/// One workspace: its label, its layout, its panes and its saved selection. Closed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Workspace {
    /// The workspace's accessible name.
    pub label: String,
    /// The layout tree.
    pub layout: Layout,
    /// The panes, by key.
    pub panes: BTreeMap<String, Pane>,
    /// The saved selection: role to IRI.
    pub selection: BTreeMap<String, String>,
}

/// A layout node.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Layout {
    /// A split: an axis and its children, each with its share.
    Split {
        /// `row` (side by side) or `column` (stacked).
        axis: Axis,
        /// The children, in reading order.
        children: Vec<Child>,
    },
    /// Tabs: the panes it holds and the active one.
    Tabs {
        /// The panes' keys, in order.
        tabs: Vec<String>,
        /// The active pane's key.
        active: String,
    },
    /// One pane, by key.
    Pane(String),
}

/// A split's child.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Child {
    /// Its share, in thousandths.
    pub share: u32,
    /// Collapsed to its header (a pane or tabs only); it keeps its share.
    pub collapsed: bool,
    /// What it is.
    pub node: Layout,
}

/// A split's axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Axis {
    /// Side by side.
    Row,
    /// Stacked.
    Column,
}

impl Axis {
    /// The axis's word.
    pub fn as_str(self) -> &'static str {
        match self {
            Axis::Row => "row",
            Axis::Column => "column",
        }
    }
}

/// One pane (section 2): one contract, with two flags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pane {
    /// Its accessible name and title. Never empty.
    pub label: String,
    /// Its address: a screen name, with at most one `{role}` per followed role.
    pub content: String,
    /// The roles it follows, separated by spaces. Without it, the pane is pinned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// The one role its selection links set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emits: Option<String>,
    /// The classes a followed IRI must have, separated by spaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepts: Option<String>,
    /// A live stream.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
    /// The content answers `as-of=`.
    #[serde(default, rename = "as-of", skip_serializing_if = "std::ops::Not::not")]
    pub as_of: bool,
    /// Capability scopes the pane's reads are narrowed to, separated by spaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<String>,
}

impl Pane {
    /// The roles it follows.
    pub fn followed(&self) -> Vec<&str> {
        self.follows
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .collect()
    }
}

fn refuse(detail: impl Into<String>) -> Error {
    Error::InvalidArgument {
        name: "workspace".into(),
        detail: detail.into(),
    }
}

/// Whether `key` is a pane key or a role: `[a-z0-9-]`, 1 to [`MAX_KEY`] bytes.
pub fn is_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_segment(s: &str) -> bool {
    !s.is_empty() && !s.contains([' ', '{', '}', '<', '>', '"']) && !s.chars().any(char::is_control)
}

/// A workspace's IRI: `urn:iki:ui:workspace:person:{person}:name:{name}`.
pub fn name(person: &str, name: &str) -> Result<String, Error> {
    if !is_segment(person) || Iri::parse(person).is_err() {
        return Err(refuse(format!("`{person}` is not a person's IRI")));
    }
    if !is_key(name) {
        return Err(refuse(format!(
            "`{name}` is not a workspace name ([a-z0-9-], at most {MAX_KEY} bytes)"
        )));
    }
    Ok(format!("{PREFIX}{person}:name:{name}"))
}

/// One saved version of a workspace.
pub fn version(workspace: &str, n: u64) -> String {
    format!("{workspace}:version:{n}")
}

/// The version of a workspace in force at an RFC 3339 instant.
pub fn as_of(workspace: &str, instant: &str) -> Result<String, Error> {
    chrono::DateTime::parse_from_rfc3339(instant)
        .map_err(|_| refuse(format!("`{instant}` is not an RFC 3339 instant")))?;
    Ok(format!("{workspace}:as-of:{instant}"))
}

/// The edit Sink the "Layout" form posts to (section 5A).
pub fn edit(workspace: &str) -> String {
    format!("{workspace}:edit")
}

/// The revert Sink (section 5A "The edit"): writes version `n+1` with the content of an earlier
/// version, `to-version`. History is never rewritten.
pub fn revert(workspace: &str) -> String {
    format!("{workspace}:revert")
}

/// The copy Sink (section 1, section 5A "Persistence"): writes version 1 of a new name in the
/// CALLER's own partition, labeled `label`. "Save as a new workspace" and the copy a shared
/// workspace's first change makes both use it.
pub fn copy(workspace: &str) -> String {
    format!("{workspace}:copy")
}

/// What writing any workspace in `person`'s partition requires (section 1, "Saved per
/// person"): `urn:cap:ui:workspace:write:person:{person}`. A caller whose capability does not
/// satisfy it for a workspace's owner sees that workspace as shared ([`compose_viewed`]).
pub fn write_scope(person: &str) -> String {
    format!("urn:cap:ui:workspace:write:person:{person}")
}

/// The workspace as a screen.
pub fn screen(workspace: &str) -> String {
    format!("{SCREEN}{workspace}")
}

/// A workspace IRI's person and name, or `None` when it is not one (a version, an as-of, an
/// edit or anything else is not the bare name).
pub fn parse_name(iri: &str) -> Option<(&str, &str)> {
    let rest = iri.strip_prefix(PREFIX)?;
    let (person, name) = rest.rsplit_once(":name:")?;
    (is_segment(person) && is_key(name)).then_some((person, name))
}

/// Parse and validate an atom: closed, bounded, every pane placed once, every share adding up.
/// The first fault is refused as `InvalidArgument`, naming it in words.
pub fn validate(bytes: &[u8]) -> Result<Workspace, Error> {
    if bytes.len() > MAX_BYTES {
        return Err(refuse(format!("the atom is over {MAX_BYTES} bytes")));
    }
    let json: Json = serde_json::from_slice(bytes).map_err(|e| refuse(format!("not JSON: {e}")))?;
    let top = object(&json, "the workspace")?;
    closed(
        top,
        "the workspace",
        &["label", "layout", "panes", "selection"],
    )?;
    let label = label(top.get("label"), "the workspace")?;
    let Some(Json::Object(raw_panes)) = top.get("panes") else {
        return Err(refuse("the workspace has no `panes` object"));
    };
    if raw_panes.len() > MAX_PANES {
        return Err(refuse(format!(
            "a workspace holds at most {MAX_PANES} panes"
        )));
    }
    let mut panes = BTreeMap::new();
    for (key, raw) in raw_panes {
        if !is_key(key) {
            return Err(refuse(format!(
                "pane key `{key}` is not [a-z0-9-], at most {MAX_KEY} bytes"
            )));
        }
        let pane: Pane = serde_json::from_value(raw.clone())
            .map_err(|e| refuse(format!("pane `{key}`: {e}")))?;
        check_pane(key, &pane)?;
        panes.insert(key.clone(), pane);
    }
    let selection = match top.get("selection") {
        None => BTreeMap::new(),
        Some(Json::Object(map)) => {
            if map.len() > MAX_ROLES {
                return Err(refuse(format!("at most {MAX_ROLES} selection roles")));
            }
            let mut out = BTreeMap::new();
            for (role, value) in map {
                let Json::String(iri) = value else {
                    return Err(refuse(format!("selection `{role}` is not an IRI")));
                };
                check_selection(role, iri)?;
                out.insert(role.clone(), iri.clone());
            }
            out
        }
        Some(_) => return Err(refuse("`selection` is not an object")),
    };
    let Some(raw_layout) = top.get("layout") else {
        return Err(refuse("the workspace has no `layout`"));
    };
    let mut placed = BTreeSet::new();
    let layout = layout(raw_layout, 1, &panes, &mut placed)?;
    if let Some(unplaced) = panes.keys().find(|k| !placed.contains(k.as_str())) {
        return Err(refuse(format!("pane `{unplaced}` is not in the layout")));
    }
    let roles: BTreeSet<&str> = panes
        .values()
        .flat_map(|p| p.followed().into_iter().chain(p.emits.as_deref()))
        .chain(selection.keys().map(String::as_str))
        .collect();
    if roles.len() > MAX_ROLES {
        return Err(refuse(format!("at most {MAX_ROLES} selection roles")));
    }
    Ok(Workspace {
        label,
        layout,
        panes,
        selection,
    })
}

/// A selection's IRI: absolute, one IRI, no placeholder.
fn check_selection(role: &str, iri: &str) -> Result<(), Error> {
    if !is_key(role) {
        return Err(refuse(format!("selection role `{role}` is not [a-z0-9-]")));
    }
    if !is_segment(iri) || Iri::parse(iri).is_err() {
        return Err(refuse(format!(
            "selection `{role}` is not one absolute IRI"
        )));
    }
    Ok(())
}

fn object<'a>(json: &'a Json, what: &str) -> Result<&'a Map<String, Json>, Error> {
    json.as_object()
        .ok_or_else(|| refuse(format!("{what} is not an object")))
}

fn closed(map: &Map<String, Json>, what: &str, known: &[&str]) -> Result<(), Error> {
    match map.keys().find(|k| !known.contains(&k.as_str())) {
        Some(field) => Err(refuse(format!("{what}: unknown field `{field}`"))),
        None => Ok(()),
    }
}

fn label(json: Option<&Json>, what: &str) -> Result<String, Error> {
    match json {
        Some(Json::String(s))
            if !s.trim().is_empty() && s.len() <= MAX_LABEL && !s.chars().any(char::is_control) =>
        {
            Ok(s.clone())
        }
        _ => Err(refuse(format!(
            "{what} needs a `label`: nonempty text of at most {MAX_LABEL} bytes"
        ))),
    }
}

/// The placeholders in a pane's content, in order.
fn placeholders(content: &str) -> Result<Vec<&str>, Error> {
    let mut out = Vec::new();
    let mut rest = content;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| refuse("a content placeholder is not closed"))?;
        out.push(&after[..close]);
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return Err(refuse("a content placeholder is not opened"));
    }
    Ok(out)
}

fn check_pane(key: &str, pane: &Pane) -> Result<(), Error> {
    label(
        Some(&Json::String(pane.label.clone())),
        &format!("pane `{key}`"),
    )?;
    let content = pane.content.as_str();
    let shaped = content.starts_with("lens:") && content.contains(":resource:")
        || content.starts_with("view:resource:")
        || content.starts_with("urn:iki:ui:screen:name:");
    if !shaped || content.contains([' ', '<', '>', '"']) || content.len() > MAX_LABEL * 4 {
        return Err(refuse(format!(
            "pane `{key}`: content `{content}` is not a screen name (lens:{{lens}}:resource:{{iri}}, \
             view:resource:{{iri}} or urn:iki:ui:screen:name:{{name}})"
        )));
    }
    let followed = pane.followed();
    for role in &followed {
        if !is_key(role) {
            return Err(refuse(format!(
                "pane `{key}`: role `{role}` is not [a-z0-9-]"
            )));
        }
    }
    let mut seen = BTreeSet::new();
    for role in placeholders(content)? {
        if !followed.contains(&role) {
            return Err(refuse(format!(
                "pane `{key}`: content names `{{{role}}}`, a role it does not follow"
            )));
        }
        if !seen.insert(role) {
            return Err(refuse(format!(
                "pane `{key}`: content names `{{{role}}}` more than once"
            )));
        }
    }
    if let Some(emits) = &pane.emits {
        if !is_key(emits) {
            return Err(refuse(format!(
                "pane `{key}`: `emits` is not one role ([a-z0-9-])"
            )));
        }
    }
    for class in pane
        .accepts
        .as_deref()
        .unwrap_or_default()
        .split_whitespace()
    {
        if Iri::parse(class).is_err() {
            return Err(refuse(format!(
                "pane `{key}`: accepts `{class}`, not an IRI"
            )));
        }
    }
    if let Some(scopes) = &pane.scopes {
        if scopes.split_whitespace().count() == 0
            || scopes.split_whitespace().count() > crate::region::MAX_SCOPES
        {
            return Err(refuse(format!(
                "pane `{key}`: `scopes` names 1 to {} scopes",
                crate::region::MAX_SCOPES
            )));
        }
    }
    Ok(())
}

fn place(
    key: &str,
    panes: &BTreeMap<String, Pane>,
    placed: &mut BTreeSet<String>,
) -> Result<String, Error> {
    if !panes.contains_key(key) {
        return Err(refuse(format!(
            "the layout names pane `{key}`, which is not in `panes`"
        )));
    }
    if !placed.insert(key.to_string()) {
        return Err(refuse(format!(
            "pane `{key}` is in the layout more than once"
        )));
    }
    Ok(key.to_string())
}

fn layout(
    json: &Json,
    depth: usize,
    panes: &BTreeMap<String, Pane>,
    placed: &mut BTreeSet<String>,
) -> Result<Layout, Error> {
    if depth > MAX_DEPTH {
        return Err(refuse(format!("a layout is at most {MAX_DEPTH} deep")));
    }
    let map = object(json, "a layout node")?;
    let what = ["split", "tabs", "pane"]
        .into_iter()
        .filter(|k| map.contains_key(*k))
        .collect::<Vec<_>>();
    let [what] = what[..] else {
        return Err(refuse(
            "a layout node is exactly one of a `split`, a `tabs` or a `pane`",
        ));
    };
    match what {
        "pane" => {
            closed(map, "a pane leaf", &["pane", "share", "collapsed"])?;
            let Some(Json::String(key)) = map.get("pane") else {
                return Err(refuse("a pane leaf's `pane` is not a key"));
            };
            Ok(Layout::Pane(place(key, panes, placed)?))
        }
        "tabs" => {
            closed(map, "a tabs node", &["tabs", "active", "share", "collapsed"])?;
            let Some(Json::Array(keys)) = map.get("tabs") else {
                return Err(refuse("a tabs node's `tabs` is not a list of pane keys"));
            };
            if keys.is_empty() || keys.len() > MAX_TABS {
                return Err(refuse(format!("a tab group holds 1 to {MAX_TABS} panes")));
            }
            let mut tabs = Vec::new();
            for key in keys {
                let Json::String(key) = key else {
                    return Err(refuse("a tabs node's `tabs` is not a list of pane keys"));
                };
                tabs.push(place(key, panes, placed)?);
            }
            let active = match map.get("active") {
                None => tabs[0].clone(),
                Some(Json::String(a)) if tabs.contains(a) => a.clone(),
                Some(_) => return Err(refuse("a tabs node's `active` is not one of its tabs")),
            };
            Ok(Layout::Tabs { tabs, active })
        }
        _ => {
            closed(map, "a split", &["split", "children", "share", "collapsed"])?;
            let axis = match map.get("split") {
                Some(Json::String(s)) if s == "row" => Axis::Row,
                Some(Json::String(s)) if s == "column" => Axis::Column,
                _ => return Err(refuse("a split's axis is `row` or `column`")),
            };
            let Some(Json::Array(raw)) = map.get("children") else {
                return Err(refuse("a split has no `children` list"));
            };
            if raw.len() < 2 {
                return Err(refuse("a split has at least two children"));
            }
            let mut children = Vec::new();
            let mut total = 0u32;
            for child in raw {
                let map = object(child, "a split's child")?;
                let share = match map.get("share").and_then(Json::as_u64) {
                    Some(s) if (MIN_SHARE as u64..=WHOLE as u64).contains(&s) => s as u32,
                    _ => {
                        return Err(refuse(format!(
                            "a split's child needs a `share`: an integer from {MIN_SHARE} to {WHOLE} thousandths"
                        )))
                    }
                };
                let collapsed = match map.get("collapsed") {
                    None | Some(Json::Bool(false)) => false,
                    Some(Json::Bool(true)) if !map.contains_key("split") => true,
                    _ => {
                        return Err(refuse(
                            "`collapsed` is `true` on a pane or a tabs node only",
                        ))
                    }
                };
                total += share;
                children.push(Child {
                    share,
                    collapsed,
                    node: layout(child, depth + 1, panes, placed)?,
                });
            }
            if total != WHOLE {
                return Err(refuse(format!(
                    "the shares in a split add up to {total}, not {WHOLE}"
                )));
            }
            Ok(Layout::Split { axis, children })
        }
    }
    .and_then(|node| {
        if depth == 1 && (map.contains_key("share") || map.contains_key("collapsed")) {
            Err(refuse("the layout's root has no `share` and is not `collapsed`"))
        } else {
            Ok(node)
        }
    })
}

/// The selection in force: the address's, over the saved one. Each value is refused unless it
/// is one absolute IRI.
pub fn selection(
    workspace: &Workspace,
    address: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, Error> {
    let mut out = workspace.selection.clone();
    for (role, iri) in address {
        check_selection(role, iri)?;
        out.insert(role.clone(), iri.clone());
    }
    Ok(out)
}

/// A pane's content screen with the selection put in, or the role it is still waiting for.
///
/// A lensed pane (`lens:{lens}…:resource:{iri}`, any lens but `operations`) that follows a role
/// is also given that role's IRI in its request-local `selected=` set (ledger #3942; section 3):
/// only the roles it follows, never another pane's, so a selection it does not follow leaves
/// its screen, and its cache entry, as they are. A pinned pane, and one whose roles are not
/// selected, is given nothing. Its renderer marks the rows and nodes that hold one, and the view
/// says how many of the set it holds. The set is the followed roles' IRIs first, then any the
/// pane's own content names, each once, at most [`crate::lens::MAX_SELECTED`] (what is past it
/// is dropped, and the pane's region says so), in canonical order.
pub fn content(pane: &Pane, selection: &BTreeMap<String, String>) -> Result<String, String> {
    composed(pane, selection).map(|(screen, _)| screen)
}

/// The followed roles' IRIs a pane is given (one per role, in its `follows` order). `accepts`
/// is not checked here: the workspace reads no IRI's classes, so a pane moves to, and marks,
/// any IRI of a role it follows; this is the one place a class check would narrow both.
fn followed_iris<'s>(pane: &Pane, selection: &'s BTreeMap<String, String>) -> Vec<&'s str> {
    pane.followed()
        .into_iter()
        .filter_map(|role| selection.get(role).map(String::as_str))
        .collect()
}

/// [`content`], with the IRIs dropped from the pane's `selected=` set past its bound.
fn composed(
    pane: &Pane,
    selection: &BTreeMap<String, String>,
) -> Result<(String, Vec<String>), String> {
    let mut out = pane.content.clone();
    for role in pane.followed() {
        let slot = format!("{{{role}}}");
        if out.contains(&slot) {
            let iri = selection.get(role).ok_or_else(|| role.to_string())?;
            out = out.replace(&slot, iri);
        }
    }
    let bare = out
        .strip_prefix("urn:iki:ui:screen:name:")
        .unwrap_or(&out)
        .to_string();
    let (bare, dropped) = with_selected(&bare, &followed_iris(pane, selection));
    Ok((format!("urn:iki:ui:screen:name:{bare}"), dropped))
}

/// `screen` with `iris` (a pane's followed roles' IRIs) added to its `selected=` set, when it
/// is a lensed screen (not the operations lens) and `iris` names any; else `screen` as it is.
/// The roles' IRIs come first; past [`crate::lens::MAX_SELECTED`] the rest are dropped and
/// returned.
fn with_selected(screen: &str, iris: &[&str]) -> (String, Vec<String>) {
    if iris.is_empty() {
        return (screen.to_string(), Vec::new());
    }
    let Some(Ok((lens, mut chosen, resource))) = crate::lens::parse_screen(screen) else {
        return (screen.to_string(), Vec::new());
    };
    if lens == "operations" {
        return (screen.to_string(), Vec::new());
    }
    let mut set: Vec<&str> = Vec::new();
    let own = chosen.get("selected").cloned().unwrap_or_default();
    for iri in iris.iter().copied().chain(own.split_ascii_whitespace()) {
        if !set.contains(&iri) {
            set.push(iri);
        }
    }
    let dropped = set
        .split_off(set.len().min(crate::lens::MAX_SELECTED))
        .into_iter()
        .map(str::to_string)
        .collect();
    chosen.insert(
        "selected".into(),
        crate::lens::canonical_selected(&set.join(" ")),
    );
    (crate::lens::screen_name(&lens, &resource, &chosen), dropped)
}

fn text(name: &str, value: impl Into<String>) -> (String, Value) {
    (name.to_string(), Value::Text(value.into()))
}

fn node(kind: &str, properties: Vec<(String, Value)>, children: Vec<Node>) -> Node {
    Node {
        kind: kind.into(),
        hint: Default::default(),
        replacement: None,
        properties: properties.into_iter().collect(),
        children,
    }
}

fn hinted(mut n: Node, key: &str, value: impl Into<String>) -> Node {
    n.hint
        .insert(key.into(), Hint::Plain(Value::Text(value.into())));
    n
}

/// The words for what a pane shows: "now" or its live flag, and what it follows.
fn says(pane: &Pane, selection: &BTreeMap<String, String>) -> String {
    let mut words = Vec::new();
    for role in pane.followed() {
        match selection.get(role) {
            Some(iri) => words.push(format!("follows {role}: {iri}")),
            None => words.push(format!("follows {role}, nothing selected")),
        }
    }
    if pane.followed().is_empty() {
        words.push("pinned".into());
    }
    words.push(if pane.live { "live" } else { "now" }.into());
    words.join(", ")
}

/// What every pane's composition needs to know of the whole: the atom, its IRI and version.
struct Whole<'a> {
    workspace: &'a Workspace,
    iri: &'a str,
    version: u64,
    /// The selection in the address, kept by the maximize and restore links.
    address: &'a BTreeMap<String, String>,
    /// The pane maximized in the address, if any.
    maximized: Option<&'a str>,
    /// What can be opened in a new pane now, read under the viewer's capability.
    offers: &'a [Offer],
}

/// The workspace page's address with the selection, `maximize={key}` when given, and `#pane-{at}`.
fn workspace_href(
    iri: &str,
    address: &BTreeMap<String, String>,
    maximize: Option<&str>,
    at: &str,
) -> String {
    let mut query: Vec<String> = address
        .iter()
        .map(|(role, value)| format!("select.{role}={}", crate::lens::pct(value)))
        .collect();
    if let Some(k) = maximize {
        query.push(format!("maximize={k}"));
    }
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("?{}", query.join("&"))
    };
    format!("/workspace/{iri}{query}#pane-{at}")
}

/// A pane's header toggles (section 5A "Collapse, maximize and restore"): "Collapse {pane}"
/// (`aria-expanded="true"`) or "Expand {pane}" (`aria-expanded="false"`) in the same place, a
/// `collapse` or `expand` edit; and "Maximize {pane}" (`aria-pressed="false"`) or "Restore
/// every pane" (`aria-pressed="true"`) in the same place, a GET of the workspace's own address
/// with `maximize={key}` or without it, so it works with no script and never writes. No
/// Collapse where nothing would take the space; none while maximized.
fn toggles(key: &str, whole: &Whole<'_>) -> Vec<Node> {
    let ws = whole.workspace;
    let label = &ws.panes[key].label;
    let mut out = Vec::new();
    let mut layout = ws.layout.clone();
    if whole.maximized.is_none() {
        if let Some((children, i)) = child_of(&mut layout, key) {
            let collapsed = children[i].collapsed;
            let last_open = !collapsed
                && children
                    .iter()
                    .enumerate()
                    .all(|(j, c)| j == i || c.collapsed);
            if !last_open {
                let (word, op, state) = if collapsed {
                    ("Expand", "expand", "expanded false")
                } else {
                    ("Collapse", "collapse", "expanded true")
                };
                let form = edit_form(
                    whole,
                    format!("{word} {label}"),
                    None,
                    vec![hidden("Edit", "op", op), hidden("Pane", "pane", key)],
                );
                out.push(hinted(form, TOGGLE, state));
            }
        }
    }
    let maximized = whole.maximized == Some(key);
    let mut fields: Vec<Node> = whole
        .address
        .iter()
        .map(|(role, value)| hidden("Selected", &format!("select.{role}"), value))
        .collect();
    if !maximized {
        fields.push(hidden("Maximize", "maximize", key));
    }
    let form = node(
        "form",
        vec![
            text(
                "label",
                if maximized {
                    "Restore every pane".to_string()
                } else {
                    format!("Maximize {label}")
                },
            ),
            text("method", "get"),
            text("action", format!("/workspace/{}#pane-{key}", whole.iri)),
            text("verb", "source"),
        ],
        fields,
    );
    out.push(hinted(
        form,
        TOGGLE,
        if maximized {
            "pressed true"
        } else {
            "pressed false"
        },
    ));
    out
}

fn button(label: impl Into<String>) -> Node {
    node("button", vec![text("label", label)], vec![])
}

/// The Close and "Open in a new pane" forms of a pane's menu (ledger #3953).
fn structure_forms(key: &str, whole: &Whole<'_>) -> Vec<Node> {
    let ws = whole.workspace;
    let label = &ws.panes[key].label;
    let mut forms = Vec::new();
    if ws.panes.len() > 1 {
        forms.push(edit_form(
            whole,
            format!("Close {label}"),
            Some(format!(
                "Takes {label} out of the workspace. Reverting to this version brings it back."
            )),
            vec![
                hidden("Edit", "op", "close"),
                hidden("Pane", "pane", key),
                button("Close"),
            ],
        ));
    }
    if let Some(role) = ws.panes[key].emits.as_deref() {
        if ws.panes.len() < MAX_PANES {
            for offer in whole
                .offers
                .iter()
                .filter(|o| o.role.as_deref() == Some(role))
            {
                forms.push(edit_form(
                    whole,
                    format!("Open this selection in a new pane: {}", offer.label),
                    Some(format!(
                        "Opens {} in a new pane to the right of {label}, pinned to the {role} selected now.",
                        offer.label
                    )),
                    vec![
                        hidden("Edit", "op", "add"),
                        hidden("Open", "content", &offer.content),
                        hidden("Beside", "to", key),
                        hidden("Where", "place", "right"),
                        button(format!("Open {} in a new pane", offer.label)),
                    ],
                ));
            }
        }
    }
    forms
}

/// The workspace's "Add pane" form (section 5A "Add"): what can be opened, beside which pane and
/// where, posting one `add` edit. `None` when nothing can be opened.
fn add_form(whole: &Whole<'_>) -> Option<Node> {
    let ws = whole.workspace;
    if whole.offers.is_empty() {
        return None;
    }
    if ws.panes.len() >= MAX_PANES {
        return Some(node(
            "text",
            vec![text(
                "content",
                format!("A workspace holds at most {MAX_PANES} panes: close one to add another."),
            )],
            vec![],
        ));
    }
    let beside = reading_order(&ws.layout)
        .into_iter()
        .map(|k| (k.to_string(), ws.panes[k].label.clone()))
        .collect();
    Some(edit_form(
        whole,
        "Add pane".to_string(),
        Some("Opens a new pane. Saving writes a new version.".to_string()),
        vec![
            hidden("Edit", "op", "add"),
            choice(
                "Open",
                "content",
                whole
                    .offers
                    .iter()
                    .map(|o| (o.content.clone(), o.label.clone()))
                    .collect(),
            ),
            choice("Beside", "to", beside),
            choice(
                "Where",
                "place",
                [
                    ("right", "To its right"),
                    ("left", "To its left"),
                    ("above", "Above it"),
                    ("below", "Below it"),
                    ("tabs", "Into tabs with it"),
                ]
                .into_iter()
                .map(|(v, l)| (v.to_string(), l.to_string()))
                .collect(),
            ),
            button("Add pane"),
        ],
    ))
}

fn hidden(label: &str, name: &str, value: impl Into<String>) -> Node {
    node(
        "field",
        vec![
            text("label", label),
            text("name", name),
            text("input", "hidden"),
            text("value", value),
        ],
        vec![],
    )
}

fn edit_form(
    whole: &Whole<'_>,
    label: String,
    description: Option<String>,
    mut fields: Vec<Node>,
) -> Node {
    let mut properties = vec![
        text("label", label),
        text("method", "post"),
        text("resource", edit(whole.iri)),
        text("verb", "sink"),
    ];
    if let Some(d) = description {
        properties.push(text("description", d));
    }
    fields.insert(
        0,
        hidden(
            "Made against version",
            "if-version",
            whole.version.to_string(),
        ),
    );
    node("form", properties, fields)
}

fn choice(label: &str, name: &str, options: Vec<(String, String)>) -> Node {
    node(
        "choice",
        vec![text("label", label), text("name", name)],
        options
            .into_iter()
            .map(|(value, label)| {
                node(
                    "option",
                    vec![text("label", label), text("value", value)],
                    vec![],
                )
            })
            .collect(),
    )
}

/// A pane's "Pane" menu (section 5A "Rearrange", ledger #3952): the edit forms that do what a
/// drag does, by keyboard alone and with no script. "Move…" (another pane, and left, right,
/// above, below or into tabs with it), "Put in tabs with…" (the panes whose tab group has room;
/// a full one is said in words), and on a tab "Move tab earlier" and "Move tab later". Each is
/// one edit posted to the edit Sink with `if-version`. `None` for a workspace of one pane.
fn pane_menu(key: &str, whole: &Whole<'_>) -> Option<Node> {
    let ws = whole.workspace;
    let label = &ws.panes[key].label;
    let others: Vec<&str> = reading_order(&ws.layout)
        .into_iter()
        .filter(|k| *k != key)
        .collect();
    let mut forms = Vec::new();
    let names = |keys: &[&str]| -> Vec<(String, String)> {
        keys.iter()
            .map(|k| (k.to_string(), ws.panes[*k].label.clone()))
            .collect()
    };
    if !others.is_empty() {
        forms.push(edit_form(
            whole,
            format!("Move {label}…"),
            Some(format!(
            "Puts {label} beside another pane, or into tabs with it. Saving writes a new version."
        )),
            vec![
                hidden("Edit", "op", "move"),
                hidden("Pane", "pane", key),
                choice("Next to", "to", names(&others)),
                choice(
                    "Where",
                    "place",
                    [
                        ("left", "To its left"),
                        ("right", "To its right"),
                        ("above", "Above it"),
                        ("below", "Below it"),
                        ("tabs", "Into tabs with it"),
                    ]
                    .into_iter()
                    .map(|(v, l)| (v.to_string(), l.to_string()))
                    .collect(),
                ),
                node("button", vec![text("label", "Move")], vec![]),
            ],
        ));
    }
    let own = tab_group(&ws.layout, key);
    let mut full = Vec::new();
    let room: Vec<&str> = others
        .iter()
        .copied()
        .filter(|k| match tab_group(&ws.layout, k) {
            Some((tabs, _)) if tabs.iter().any(|t| t == key) => false,
            Some((tabs, _)) if tabs.len() >= MAX_TABS => {
                full.push(ws.panes[*k].label.as_str());
                false
            }
            _ => true,
        })
        .collect();
    let why = (!full.is_empty()).then(|| {
        format!(
            "Not offered: {}, in a full tab group. A tab group holds at most {MAX_TABS} panes.",
            full.join(", ")
        )
    });
    if !room.is_empty() {
        forms.push(edit_form(
            whole,
            format!("Put {label} in tabs with…"),
            why,
            vec![
                hidden("Edit", "op", "move"),
                hidden("Pane", "pane", key),
                hidden("Where", "place", "tabs"),
                choice("Tabs with", "to", names(&room)),
                node("button", vec![text("label", "Put in tabs")], vec![]),
            ],
        ));
    } else if let Some(why) = why {
        forms.push(node("text", vec![text("content", why)], vec![]));
    }
    if let Some((tabs, i)) = own {
        for (to, word) in [
            (i.checked_sub(1), "earlier"),
            (Some(i + 1).filter(|n| *n < tabs.len()), "later"),
        ] {
            if let Some(to) = to {
                forms.push(edit_form(
                    whole,
                    format!("Move {label} tab {word}"),
                    None,
                    vec![
                        hidden("Edit", "op", "reorder"),
                        hidden("Pane", "pane", key),
                        hidden("To position", "index", to.to_string()),
                        node(
                            "button",
                            vec![text("label", format!("Move tab {word}"))],
                            vec![],
                        ),
                    ],
                ));
            }
        }
    }
    forms.extend(structure_forms(key, whole));
    if forms.is_empty() {
        return None;
    }
    Some(hinted(
        node("group", vec![text("label", label)], forms),
        MENU,
        key,
    ))
}

fn pane_region(
    key: &str,
    pane: &Pane,
    selection: &BTreeMap<String, String>,
    collapsed: bool,
    whole: &Whole<'_>,
) -> Node {
    let mut children = vec![node(
        "heading",
        vec![
            text("content", &pane.label),
            ("level".into(), Value::Number(2)),
        ],
        vec![],
    )];
    children.extend(toggles(key, whole));
    children.push(node(
        "text",
        vec![text("content", says(pane, selection))],
        vec![],
    ));
    children.extend(pane_menu(key, whole));
    let mut properties = vec![text("label", &pane.label)];
    match composed(pane, selection) {
        Ok((screen, dropped)) => {
            if !dropped.is_empty() {
                // Capped, never refused: the pane is shown, and says what it does not mark.
                children.push(node(
                    "text",
                    vec![text(
                        "content",
                        format!(
                            "This pane marks at most {} selected IRIs; not marked: {}.",
                            crate::lens::MAX_SELECTED,
                            dropped.join(", ")
                        ),
                    )],
                    vec![],
                ));
            }
            let alone = screen.trim_start_matches("urn:iki:ui:screen:name:");
            // "Open alone" is the plain screen; the pane reads it with `emits=` (ledger #3955).
            let screen = emitting(&screen, pane.emits.as_deref());
            children.push(node(
                "link",
                vec![
                    text("label", format!("Open {} alone", pane.label)),
                    text("href", alone_href(alone)),
                ],
                vec![],
            ));
            if !collapsed {
                children.push(node(
                    crate::reference::KIND,
                    vec![
                        text(crate::reference::RESOURCE, &screen),
                        text(
                            crate::reference::FALLBACK,
                            format!("{} is not shown under your capability.", pane.label),
                        ),
                    ],
                    vec![],
                ));
            }
            properties.push(text(crate::region::ALLOW, screen));
        }
        Err(role) => children.push(node(
            "text",
            vec![text(
                "content",
                format!("Nothing is selected for {role}. Select one to fill this pane."),
            )],
            vec![],
        )),
    }
    if let Some(scopes) = &pane.scopes {
        properties.push(text(crate::region::SCOPES, scopes));
    }
    let mut region = hinted(node(crate::region::KIND, properties, children), PANE, key);
    region = hinted(region, DROP, offered(whole.workspace, key).join(" "));
    if !pane.followed().is_empty() {
        region = hinted(region, FOLLOWS, pane.followed().join(" "));
    }
    if collapsed {
        region = hinted(region, COLLAPSED, "collapsed");
    }
    region
}

/// The screen a pane that emits `role` reads: its lensed screen with `emits={role}`
/// ([`crate::lens::EMITS`]), so the view marks its result links for [`select_links`]. Any
/// other content, or a pane that emits nothing, reads its screen as it is.
fn emitting(screen: &str, role: Option<&str>) -> String {
    let Some(role) = role else {
        return screen.to_string();
    };
    let name = screen.trim_start_matches("urn:iki:ui:screen:name:");
    match crate::lens::parse_screen(name) {
        Some(Ok((lens, mut chosen, resource))) => {
            chosen.insert(crate::lens::EMITS.into(), role.into());
            format!(
                "urn:iki:ui:screen:name:{}",
                crate::lens::screen_name(&lens, &resource, &chosen)
            )
        }
        _ => screen.to_string(),
    }
}

/// Every selection link in a composed workspace (ledger #3955, design section 3 "Selection
/// and the existing selection list"): a link a pane's view marked [`crate::lens::SELECTS`]
/// (`{role} {iri}`), inside a pane of a workspace whose group says its [`ADDRESS`], becomes
/// a link to the same workspace with `select.{role}={iri}` changed and every other part of
/// the address kept, at `#pane-{key}` of the pane it is in, marked [`SELECT_LINK`] with the
/// role and the home link it had, which the html face keeps beside it as "Open". So with no
/// script a selection is a GET of the whole workspace; the shell's script boosts it. A mark
/// outside a workspace is dropped and the link stays its home link.
pub fn select_links(node: Node) -> Node {
    select_within(node, None, None)
}

fn select_within(mut node: Node, address: Option<&str>, pane: Option<&str>) -> Node {
    let own_address = match node.hint.get(ADDRESS) {
        Some(Hint::Plain(Value::Text(a))) => Some(a.clone()),
        _ => None,
    };
    let own_pane = match node.hint.get(PANE) {
        Some(Hint::Plain(Value::Text(k))) if is_key(k) => Some(k.clone()),
        _ => None,
    };
    let address = own_address.as_deref().or(address);
    let pane = own_pane.as_deref().or(pane);
    if let Some(Hint::Plain(Value::Text(mark))) = node.hint.remove(crate::lens::SELECTS) {
        let href = match node.properties.get("href") {
            Some(Value::Text(h)) => Some(h.clone()),
            _ => None,
        };
        if let (Some((role, iri)), Some(address), Some(pane), Some(home)) =
            (mark.split_once(' '), address, pane, href)
        {
            if is_key(role) && check_selection(role, iri).is_ok() {
                node.properties
                    .insert("href".into(), select_href(address, role, iri, pane));
                node.hint.insert(
                    SELECT_LINK.into(),
                    Hint::Plain(Value::Text(format!("{role} {home}"))),
                );
            }
        }
    }
    node.children = node
        .children
        .into_iter()
        .map(|c| select_within(c, address, pane))
        .collect();
    node.replacement = node
        .replacement
        .map(|r| Box::new(select_within(*r, address, pane)));
    node
}

/// `address` (a workspace page's, no fragment) with `select.{role}={iri}` set and `#pane-{at}`.
fn select_href(address: &str, role: &str, iri: &str, at: &str) -> Value {
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let key = format!("select.{role}");
    let mut pairs: Vec<String> = query
        .split('&')
        .filter(|p| !p.is_empty() && p.split('=').next() != Some(key.as_str()))
        .map(str::to_string)
        .collect();
    pairs.push(format!("{key}={}", crate::lens::pct(iri)));
    pairs.sort();
    Value::Text(format!("{path}?{}#pane-{at}", pairs.join("&")))
}

/// A pane's "Open alone" address: its lensed page, or its screen's fragment route.
fn alone_href(screen: &str) -> String {
    if let Some(rest) = screen.strip_prefix("lens:") {
        if let Some((lens, resource)) = rest.split_once(":resource:") {
            if !lens.contains(':') {
                return format!("/lens/name/{lens}/resource/{resource}");
            }
        }
    }
    // A lensed pane with facets (its `selected=` set among them, ledger #3942) opens as the
    // same lensed page, its facets in the query.
    if let Some(Ok((lens, chosen, resource))) = crate::lens::parse_screen(screen) {
        return crate::lens::html_href(&lens, &resource, &chosen);
    }
    format!("/ui/html:screen:{screen}")
}

fn compose_layout(
    layout: &Layout,
    whole: &Whole<'_>,
    selection: &BTreeMap<String, String>,
    collapsed: bool,
) -> Node {
    let workspace = whole.workspace;
    match layout {
        Layout::Pane(key) => pane_region(key, &workspace.panes[key], selection, collapsed, whole),
        Layout::Tabs { tabs, active } => {
            let label = tabs
                .iter()
                .map(|k| workspace.panes[k].label.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let children = tabs
                .iter()
                .map(|k| pane_region(k, &workspace.panes[k], selection, collapsed, whole))
                .collect();
            let mut group = node(
                "group",
                vec![text("label", format!("Tabs: {label}"))],
                children,
            );
            group = hinted(group, TABS, active);
            if collapsed {
                group = hinted(group, COLLAPSED, "collapsed");
            }
            group
        }
        Layout::Split { axis, children } => {
            let shares = children
                .iter()
                .map(|c| c.share.to_string())
                .collect::<Vec<_>>()
                .join(" ");
            let names = children
                .iter()
                .map(|c| first_label(&c.node, workspace))
                .collect::<Vec<_>>()
                .join(", ");
            let composed = children
                .iter()
                .map(|c| compose_layout(&c.node, whole, selection, c.collapsed))
                .collect();
            let word = match axis {
                Axis::Row => "Side by side",
                Axis::Column => "Stacked",
            };
            hinted(
                node(
                    "group",
                    vec![text("label", format!("{word}: {names}"))],
                    composed,
                ),
                SPLIT,
                format!("{} {shares}", axis.as_str()),
            )
        }
    }
}

fn first_label<'a>(layout: &'a Layout, workspace: &'a Workspace) -> &'a str {
    match layout {
        Layout::Pane(k) => &workspace.panes[k].label,
        Layout::Tabs { active, .. } => &workspace.panes[active].label,
        Layout::Split { children, .. } => first_label(&children[0].node, workspace),
    }
}

/// The panes in reading order (layout order, depth first).
pub fn reading_order(layout: &Layout) -> Vec<&str> {
    match layout {
        Layout::Pane(k) => vec![k.as_str()],
        Layout::Tabs { tabs, .. } => tabs.iter().map(String::as_str).collect(),
        Layout::Split { children, .. } => children
            .iter()
            .flat_map(|c| reading_order(&c.node))
            .collect(),
    }
}

/// The "Layout" form (section 5A): every split child's share as a number, posting one
/// `resize` edit to the edit Sink with `if-version`. It works with no script.
pub fn layout_form(workspace: &Workspace, iri: &str, version: u64) -> Node {
    let mut fields = vec![
        node(
            "field",
            vec![
                text("label", "Edit"),
                text("name", "op"),
                text("input", "hidden"),
                text("value", "resize"),
            ],
            vec![],
        ),
        node(
            "field",
            vec![
                text("label", "Made against version"),
                text("name", "if-version"),
                text("input", "hidden"),
                text("value", version.to_string()),
            ],
            vec![],
        ),
    ];
    fn walk(layout: &Layout, ws: &Workspace, path: &str, out: &mut Vec<Node>) {
        if let Layout::Split { axis, children } = layout {
            let word = match axis {
                Axis::Row => "width",
                Axis::Column => "height",
            };
            for (i, child) in children.iter().enumerate() {
                let at = format!("{path}.{i}");
                out.push(node(
                    "field",
                    vec![
                        text(
                            "label",
                            format!("{} {word}, in thousandths", first_label(&child.node, ws)),
                        ),
                        text("name", format!("share{at}")),
                        text("input", "number"),
                        text("value", child.share.to_string()),
                        text(
                            "description",
                            format!(
                                "From {MIN_SHARE} to {WHOLE}. The shares side by side add up to {WHOLE}."
                            ),
                        ),
                    ],
                    vec![],
                ));
                walk(&child.node, ws, &at, out);
            }
        }
    }
    walk(&workspace.layout, workspace, "", &mut fields);
    fields.push(node("button", vec![text("label", "Save layout")], vec![]));
    node(
        "form",
        vec![
            text("label", "Layout"),
            text("method", "post"),
            text("resource", edit(iri)),
            text("verb", "sink"),
            text(
                "description",
                "Sizes each pane as a number. Saving writes a new version.",
            ),
        ],
        fields,
    )
}

/// One `resize` edit (section 5A) applied to a workspace: the "Layout" form's arguments, or
/// the same arguments the shell's splitter sends at the end of a drag or a second after the last
/// key. Each `share{path}` (`share.0`, `share.1.0`, as [`layout_form`] names them) sets that
/// split child's share; a child not named keeps its own. `op` must be `resize`; `if-version`
/// is the host's to check against its latest version and is not looked at here. Anything else,
/// a path that is not a split child, or a result whose shares do not add up to [`WHOLE`] in
/// every split, each at least [`MIN_SHARE`], is refused naming it, and nothing is changed.
/// The edit only moves shares: no pane, address or selection changes (decision 10).
pub fn resize(workspace: &Workspace, args: &BTreeMap<String, String>) -> Result<Workspace, Error> {
    match args.get("op").map(String::as_str) {
        Some("resize") => {}
        Some(op) => return Err(refuse(format!("`{op}` is not a resize edit"))),
        None => return Err(refuse("the edit has no `op`")),
    }
    let mut out = workspace.clone();
    for (name, value) in args {
        if name == "op" || name == "if-version" {
            continue;
        }
        let Some(path) = name.strip_prefix("share.") else {
            return Err(refuse(format!(
                "`{name}` is not an argument of a resize edit"
            )));
        };
        let share: u32 = value
            .trim()
            .parse()
            .map_err(|_| refuse(format!("`{name}` is not a whole number of thousandths")))?;
        let mut at = &mut out.layout;
        let steps = path.split('.').collect::<Vec<_>>();
        for (n, step) in steps.iter().enumerate() {
            let i: usize = step
                .parse()
                .map_err(|_| refuse(format!("`{name}` names no split child")))?;
            let Layout::Split { children, .. } = at else {
                return Err(refuse(format!("`{name}` names no split child")));
            };
            let Some(child) = children.get_mut(i) else {
                return Err(refuse(format!("`{name}` names no split child")));
            };
            if n + 1 == steps.len() {
                child.share = share;
            }
            at = &mut child.node;
        }
    }
    fn check(layout: &Layout, path: &str) -> Result<(), Error> {
        if let Layout::Split { children, .. } = layout {
            let mut total = 0;
            for (i, child) in children.iter().enumerate() {
                if !(MIN_SHARE..=WHOLE).contains(&child.share) {
                    return Err(refuse(format!(
                        "`share{path}.{i}` is {}: a share is from {MIN_SHARE} to {WHOLE} thousandths",
                        child.share
                    )));
                }
                total += child.share;
                check(&child.node, &format!("{path}.{i}"))?;
            }
            if total != WHOLE {
                let at = if path.is_empty() {
                    "the layout's root"
                } else {
                    path
                };
                return Err(refuse(format!(
                    "the shares in the split at {at} add up to {total}, not {WHOLE}"
                )));
            }
        }
        Ok(())
    }
    check(&out.layout, "")?;
    Ok(out)
}

/// The workspace as an ordinary screen: its heading, the pane list, the layout (groups with
/// the split and tabs hints, panes as regions) and the "Layout" form. A pure function of the
/// atom, its IRI, its version and the selection in the address: it reads nothing and writes
/// nothing. [`compose_with`] with nothing maximized and nothing to add.
pub fn compose(
    workspace: &Workspace,
    iri: &str,
    version: u64,
    address: &BTreeMap<String, String>,
) -> Result<Node, Error> {
    compose_with(workspace, iri, version, address, None, &[])
}

/// [`compose`], with the pane `maximize={key}` in the address names (section 5A "Maximize":
/// a view, never written) and what can be opened in a new pane ([`offers`], already read under
/// the viewer's capability). Maximized, the layout is that pane alone: the others are not in
/// the page (so out of the tab order and the accessibility tree), the pane list still lists
/// them, "hidden while {pane} is maximized", each linking back to every pane at itself, and the
/// pane's "Maximize" link is "Restore every pane" in the same place. With offers, an "Add pane"
/// form after the pane list, and in each pane that emits a role, "Open this selection in a new
/// pane".
pub fn compose_with(
    workspace: &Workspace,
    iri: &str,
    version: u64,
    address: &BTreeMap<String, String>,
    maximize: Option<&str>,
    offers: &[Offer],
) -> Result<Node, Error> {
    compose_viewed(
        workspace,
        iri,
        version,
        address,
        maximize,
        offers,
        Viewer::Owner,
    )
}

/// What the viewer may write of a workspace (section 5A "A shared workspace", "A viewer who
/// cannot write"), as the workspace screen decides it from the caller's capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewer {
    /// The owner's write ([`write_scope`]) is the caller's: every control, Revert too.
    Owner,
    /// Someone else's, and the copy Sink ([`copy`]) is offered under the caller's capability:
    /// [`SHARED_NOTE`], and the first change makes the viewer's own copy.
    Shared,
    /// Neither the owner's write nor the copy (a viewer whose own write has lapsed, or who
    /// only reads): [`WRITE_OFF_NOTE`], no Revert and no "Save as".
    ReadOnly,
}

/// [`compose_with`], for `viewer` (section 5A "A shared workspace", decision 5). A
/// [`Viewer::Shared`] page's heading is followed by [`SHARED_NOTE`] (hinted [`SHARED`],
/// `data-ui-shared` on the html face), so the viewer is told before changing anything and the
/// shell's script copies FIRST, and there is no "Revert to version {m}", which would write the
/// owner's history; every other control stays: the first change goes to the viewer's own copy.
/// A [`Viewer::ReadOnly`] page's heading is followed by [`WRITE_OFF_NOTE`] (hinted
/// [`WRITE_OFF`], `data-ui-write-note`), and it has neither Revert nor "Save as".
pub fn compose_viewed(
    workspace: &Workspace,
    iri: &str,
    version: u64,
    address: &BTreeMap<String, String>,
    maximize: Option<&str>,
    offers: &[Offer],
    viewer: Viewer,
) -> Result<Node, Error> {
    let selection = selection(workspace, address)?;
    let max_label = match maximize {
        Some(k) => Some(
            workspace
                .panes
                .get(k)
                .map(|p| p.label.clone())
                .ok_or_else(|| refuse(format!("there is no pane `{k}` to maximize")))?,
        ),
        None => None,
    };
    let list = reading_order(&workspace.layout)
        .into_iter()
        .map(|k| {
            let pane = &workspace.panes[k];
            let (label, href) = match (&max_label, maximize) {
                (Some(m), Some(mk)) if mk != k => (
                    format!(
                        "{}: {}, hidden while {m} is maximized",
                        pane.label,
                        says(pane, &selection)
                    ),
                    workspace_href(iri, address, None, k),
                ),
                (_, Some(mk)) => (
                    format!("{}: {}", pane.label, says(pane, &selection)),
                    workspace_href(iri, address, Some(mk), k),
                ),
                _ => (
                    format!("{}: {}", pane.label, says(pane, &selection)),
                    format!("/workspace/{iri}#pane-{k}"),
                ),
            };
            node(
                "link",
                vec![text("label", label), text("href", href)],
                vec![],
            )
        })
        .collect();
    let whole = Whole {
        workspace,
        iri,
        version,
        address,
        maximized: maximize,
        offers,
    };
    let mut children = vec![
        node(
            "heading",
            vec![
                text("content", &workspace.label),
                ("level".into(), Value::Number(1)),
            ],
            vec![],
        ),
        node("nav", vec![text("label", "Panes")], list),
    ];
    let note = match viewer {
        Viewer::Owner => None,
        Viewer::Shared => Some((SHARED_NOTE, SHARED, "shared")),
        Viewer::ReadOnly => Some((WRITE_OFF_NOTE, WRITE_OFF, "write-off")),
    };
    if let Some((content, hint, value)) = note {
        children.insert(
            1,
            hinted(
                node("text", vec![text("content", content)], vec![]),
                hint,
                value,
            ),
        );
    }
    children.extend(add_form(&whole));
    match (maximize, &max_label) {
        (Some(k), Some(m)) => {
            children.push(hinted(
                node(
                    "text",
                    vec![text(
                        "content",
                        format!("{m} maximized. Restore to see every pane."),
                    )],
                    vec![],
                ),
                SAID,
                "maximized",
            ));
            children.push(pane_region(
                k,
                &workspace.panes[k],
                &selection,
                false,
                &whole,
            ));
        }
        _ => children.push(compose_layout(&workspace.layout, &whole, &selection, false)),
    }
    // After the layout, so the panes keep their place on the screen (ledger #3954).
    children.extend(version_forms(&whole, viewer));
    children.push(layout_form(workspace, iri, version));
    let address_href = workspace_href(iri, address, maximize, "");
    let address_href = address_href.trim_end_matches("#pane-").to_string();
    Ok(hinted(
        node("group", vec![text("label", &workspace.label)], children),
        ADDRESS,
        address_href,
    ))
}

/// The workspace screen, `urn:iki:ui:screen:workspace:{iri}`: reads the atom at `{iri}` under
/// the caller's capability (`Source`, never anything else), validates it and [`compose`]s it.
/// The selection is the request's `select.{role}` arguments; `version` (the version the host's
/// store answered for the bare name, default 1) is what the "Layout" form's `if-version` says.
/// `at-version` (a pinned face name's `n`, [`pin`]) reads the atom at `{iri}:version:{n}`
/// instead, and that `n` is the `if-version`; a store that withholds that version is read at
/// `{iri}`, as with no `at-version`.
pub(crate) fn screen_endpoint() -> ikigai_core::AsyncFnEndpoint {
    use ikigai_core::{
        ArgSpec, AsyncFnEndpoint, Description, Invocation, InvokeFuture, ReprType, Representation,
        Request, Verb,
    };
    AsyncFnEndpoint::new(
        "ui-workspace-screen",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let iri = inv.bindings.get("iri").unwrap_or_default().to_string();
                if parse_name(&iri).is_none() && !iri.contains(":version:") {
                    return Err(refuse(format!("`{iri}` is not a workspace")));
                }
                let mut address = BTreeMap::new();
                let mut version = 1u64;
                let mut maximize: Option<String> = None;
                let mut at: Option<u64> = None;
                for name in crate::args::names(inv) {
                    let value = crate::args::inline_str(inv, name)?;
                    if let Some(role) = name.strip_prefix("select.") {
                        address.insert(role.to_string(), value.to_string());
                    } else if name == "maximize" {
                        maximize = (!value.is_empty()).then(|| value.to_string());
                    } else if name == "version" {
                        version = value
                            .parse()
                            .map_err(|_| refuse("`version` is not a whole number"))?;
                    } else if name == "at-version" {
                        at = Some(
                            value
                                .parse()
                                .map_err(|_| refuse("`at-version` is not a whole number"))?,
                        );
                    }
                }
                let bare = Iri::parse(iri.as_str()).map_err(|e| refuse(e.to_string()))?;
                // Pinned to a saved version (ledger #4483): its atom, never rewritten, so this
                // screen is as cacheable as what it composes. A store that serves no such
                // version (or withholds it) is read at the bare name, as an unpinned screen is.
                let pinned = match at.filter(|_| parse_name(&iri).is_some()) {
                    Some(n) => {
                        let saved = Iri::parse(self::version(&iri, n))
                            .map_err(|e| refuse(e.to_string()))?;
                        match inv.issue(Request::new(Verb::Source, saved)).await {
                            Ok(atom) => Some(atom),
                            Err(e) if withheld(&e) => None,
                            Err(e) => return Err(e),
                        }
                    }
                    None => None,
                };
                let read_at = pinned.as_ref().and(at);
                let atom = match pinned {
                    Some(atom) => atom,
                    None => inv.issue(Request::new(Verb::Source, bare)).await?,
                };
                // A host's store may say which version it answered (`application/json;
                // version=3`, ledger #3952), so the edit forms carry the right `if-version`;
                // a pinned screen's is the version it read.
                if !crate::args::given(inv, "version") {
                    let said = || {
                        atom.repr_type
                            .params
                            .get("version")
                            .and_then(|v| v.parse().ok())
                    };
                    if let Some(n) = read_at.or_else(said) {
                        version = n;
                    }
                }
                let workspace = validate(&atom.bytes)?;
                let offered = readable_offers(inv, &iri, &workspace, &address).await?;
                let viewer = viewer(inv, &iri).await?;
                let node = compose_viewed(
                    &workspace,
                    &iri,
                    version,
                    &address,
                    maximize.as_deref(),
                    &offered,
                    viewer,
                )?;
                crate::model::validate(&node)?;
                let bytes = serde_json::to_vec(&node).map_err(|e| refuse(e.to_string()))?;
                Ok(Representation::new(ReprType::new(crate::model::MEDIA_TYPE), bytes).cacheable())
            })
        },
    )
    .with_description(
        Description::new("ui-workspace-screen")
            .title("A workspace as a screen")
            .summary(
                "Reads the workspace atom under the caller's capability, validates it and \
                 composes its layout into groups with the layout hints and its panes into \
                 regions, each referencing its content screen with the selection put in. \
                 Reads only; a selection never writes.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                ArgSpec::new("iri")
                    .class("http://www.w3.org/2001/XMLSchema#anyURI")
                    .binding(),
            )
            .input(maximize_arg())
            .input(
                ArgSpec::new("version")
                    .summary("the version used by the layout form")
                    .class("http://www.w3.org/2001/XMLSchema#unsignedLong")
                    .optional(),
            )
            .input(
                ArgSpec::new("at-version")
                    .summary("the saved version to read")
                    .class("http://www.w3.org/2001/XMLSchema#unsignedLong")
                    .optional(),
            )
            .open_arguments(SELECT_ARGUMENTS)
            .output(crate::model::MEDIA_TYPE),
    )
}

/// What an open argument set says its other names are where a request's selection is read
/// (ledger #5335): a workspace's roles are its own, so no contract can list them.
pub(crate) const SELECT_ARGUMENTS: &str =
    "select.{role} chooses an IRI for a workspace selection role";

/// `maximize`, the pane a workspace screen shows alone.
pub(crate) fn maximize_arg() -> ikigai_core::ArgSpec {
    ikigai_core::ArgSpec::new("maximize")
        .summary("the pane key to maximize")
        .class("http://www.w3.org/2001/XMLSchema#string")
        .optional()
}

/// What can be opened in a new pane now (ledger #3953): the host's `{iri}:addable` list, read
/// under the caller's capability, filled from the selection ([`offers`]), and only the entries
/// the caller can read. Readability is asked of the very screen each entry would open (its
/// filled content as a screen name: `urn:iki:ui:screen:name:lens:{lens}:resource:{iri}` for an
/// accepting entry, not the selected IRI alone) with `Exists`, once per screen, not by
/// rendering it: ikigai-ui's own screens answer `Exists` without compiling or running a lens
/// ([`crate::screen`], [`crate::lens`]). An `Exists` may answer Ok with `false`, so its body is
/// read: `false` leaves the entry out, as does a denial (or a name concealed as not found or
/// unresolved). Any other body is an answer, so the entry is readable (an endpoint that does
/// not dispatch on the verb answers `Exists` with its content). Any other failure is the
/// page's, named, never hidden. No list bound is nothing offered.
async fn readable_offers(
    inv: &ikigai_core::Invocation<'_>,
    iri: &str,
    workspace: &Workspace,
    address: &BTreeMap<String, String>,
) -> Result<Vec<Offer>, Error> {
    use ikigai_core::{Request, Verb};
    let at = Iri::parse(addable_iri(iri)).map_err(|e| refuse(e.to_string()))?;
    let answer = match inv.issue(Request::new(Verb::Source, at)).await {
        Ok(answer) => answer,
        Err(e) if withheld(&e) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let list = addable(&answer.bytes)?;
    let chosen = selection(workspace, address)?;
    let mut readable: BTreeMap<String, bool> = BTreeMap::new();
    let mut out = Vec::new();
    for offer in offers(&list, &chosen) {
        let target = offer_screen(&offer.content);
        let ok = match readable.get(&target) {
            Some(ok) => *ok,
            None => {
                let name = Iri::parse(target.as_str()).map_err(|e| {
                    refuse(format!(
                        "addable `{}` opens `{target}`, not an IRI: {e}",
                        offer.label
                    ))
                })?;
                let ok = exists(inv.issue(Request::new(Verb::Exists, name)).await)?;
                readable.insert(target, ok);
                ok
            }
        };
        if ok {
            out.push(offer);
        }
    }
    Ok(out)
}

/// What the caller may write of workspace `iri` (ledger #3954). The owner's write
/// ([`write_scope`]) in the caller's capability, as the edit Sink's `requires` would be decided
/// at dispatch: [`Viewer::Owner`]. Else [`Viewer::Shared`] only when the copy Sink ([`copy`])
/// is offered under the caller's capability: its contract (a `Meta`, which the kernel answers
/// from the description and never enters the endpoint, so nothing is copied) declares a `Sink`
/// whose every required scope the caller holds. Else (no copy Sink bound, or one the caller
/// cannot invoke, as when the viewer's own write has lapsed) [`Viewer::ReadOnly`]. A name that
/// is not a workspace's bare name is the owner's, as before.
async fn viewer(inv: &ikigai_core::Invocation<'_>, iri: &str) -> Result<Viewer, Error> {
    use ikigai_core::{ArgRef, Description, Request, Verb};
    let Some((person, _)) = parse_name(iri) else {
        return Ok(Viewer::Owner);
    };
    if inv.capability.satisfies(&write_scope(person)) {
        return Ok(Viewer::Owner);
    }
    let at = Iri::parse(copy(iri)).map_err(|e| refuse(e.to_string()))?;
    let request =
        Request::new(Verb::Meta, at).with_arg("as", ArgRef::Inline(b"application/json".to_vec()));
    let contract = match inv.issue(request).await {
        Ok(answer) => serde_json::from_slice::<Description>(&answer.bytes).ok(),
        Err(e) if withheld(&e) => None,
        Err(e) => return Err(e),
    };
    let offered = contract.is_some_and(|d| {
        d.verbs.contains(&Verb::Sink)
            && d.required_scopes(Verb::Sink)
                .iter()
                .all(|scope| inv.capability.satisfies(scope))
    });
    Ok(if offered {
        Viewer::Shared
    } else {
        Viewer::ReadOnly
    })
}

/// The screen an offer's filled `content` opens, as a pane's [`content`] names it.
fn offer_screen(content: &str) -> String {
    if content.starts_with("urn:iki:ui:screen:name:") {
        content.to_string()
    } else {
        format!("urn:iki:ui:screen:name:{content}")
    }
}

/// A failure that withholds a name from the caller: denied, or concealed as not found or
/// unresolved.
fn withheld(e: &Error) -> bool {
    matches!(
        e,
        Error::Denied(_) | Error::NotFound(_) | Error::Unresolved(_)
    )
}

/// [`readable_offers`]' reading of one `Exists` answer: Ok unless its body is `false`; a
/// withheld name is not readable; any other failure is the caller's.
fn exists(answer: Result<ikigai_core::Representation, Error>) -> Result<bool, Error> {
    match answer {
        Ok(answer) => Ok(answer.bytes.trim_ascii() != b"false"),
        Err(e) if withheld(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The workspace screen's face name, without [`FACE`]'s `urn:iki:ui:screen:name:` part:
/// `workspace:resource:{iri}`, or `workspace:select:{role}={pct-iri}&…:resource:{iri}` with a
/// selection. Each selected IRI is percent-encoded, so no `:` in it splits the name.
pub fn face_name(workspace: &str, selection: &BTreeMap<String, String>) -> String {
    if selection.is_empty() {
        return format!("workspace:resource:{workspace}");
    }
    let select = selection
        .iter()
        .map(|(role, iri)| format!("{role}={}", crate::lens::pct(iri)))
        .collect::<Vec<_>>()
        .join("&");
    format!("workspace:select:{select}:resource:{workspace}")
}

/// [`face_name`] with a maximized pane (ledger #3953): `…:maximize:{key}:resource:{iri}`.
pub fn face_name_with(
    workspace: &str,
    selection: &BTreeMap<String, String>,
    maximize: Option<&str>,
) -> String {
    face_name_at(workspace, selection, maximize, None)
}

/// [`face_name_with`] pinned to one saved version (ledger #4483):
/// `…[maximize:{key}:]version:{n}:resource:{iri}`, `{iri}` still the bare name. The html face
/// pins a page to the version the bare name answered ([`pin`]), so the page's screen and every
/// node of it are read over [`version`], which never changes, and the kernel's cache answers
/// their re-reads.
fn face_name_at(
    workspace: &str,
    selection: &BTreeMap<String, String>,
    maximize: Option<&str>,
    at: Option<u64>,
) -> String {
    let maximize = maximize.filter(|k| is_key(k));
    if maximize.is_none() && at.is_none() {
        return face_name(workspace, selection);
    }
    let select = if selection.is_empty() {
        String::new()
    } else {
        let pairs = selection
            .iter()
            .map(|(role, iri)| format!("{role}={}", crate::lens::pct(iri)))
            .collect::<Vec<_>>()
            .join("&");
        format!("select:{pairs}:")
    };
    let maximize = maximize
        .map(|k| format!("maximize:{k}:"))
        .unwrap_or_default();
    let at = at.map(|n| format!("version:{n}:")).unwrap_or_default();
    format!("workspace:{select}{maximize}{at}resource:{workspace}")
}

/// A face name read back: the workspace's IRI and the selection by role.
pub type FaceName = (String, BTreeMap<String, String>);

/// A face name's workspace and selection, from what follows `workspace:`. `None` when it is
/// not one; a refusal when its selection is malformed. A maximized pane in it is dropped
/// ([`parse_face`] keeps it).
pub fn parse_face_name(rest: &str) -> Option<Result<FaceName, Error>> {
    parse_face(rest).map(|r| r.map(|(iri, selection, _)| (iri, selection)))
}

/// A face name read back with its maximized pane: the IRI, the selection, the pane.
pub type Face = (String, BTreeMap<String, String>, Option<String>);

/// A face name's workspace, selection and maximized pane (ledger #3953): what follows
/// `workspace:`, `[select:{role}={pct-iri}&…:][maximize:{key}:]resource:{iri}`. A version the
/// name is pinned to (`version:{n}:`, ledger #4483) is dropped.
pub fn parse_face(rest: &str) -> Option<Result<Face, Error>> {
    parse_pinned(rest).map(|r| r.map(|(face, _)| face))
}

/// [`parse_face`] with the version the name is pinned to, if any (ledger #4483):
/// `[select:…:][maximize:{key}:][version:{n}:]resource:{iri}`.
fn parse_pinned(rest: &str) -> Option<Result<(Face, Option<u64>), Error>> {
    let (select, rest) = match rest.strip_prefix("select:") {
        Some(r) => {
            let (select, r) = r.split_once(':')?;
            (select, r)
        }
        None => ("", rest),
    };
    let (maximize, rest) = match rest.strip_prefix("maximize:") {
        Some(r) => {
            let (k, r) = r.split_once(':')?;
            if !is_key(k) {
                return Some(Err(refuse(format!("`{k}` is not a pane key to maximize"))));
            }
            (Some(k.to_string()), r)
        }
        None => (None, rest),
    };
    let (at, rest) = match rest.strip_prefix("version:") {
        Some(r) => {
            let (n, r) = r.split_once(':')?;
            // One spelling per version, so one name (and one cache entry) per page.
            match n.parse::<u64>() {
                Ok(v) if v.to_string() == n => (Some(v), r),
                _ => return Some(Err(refuse(format!("`{n}` is not a workspace version")))),
            }
        }
        None => (None, rest),
    };
    let iri = rest.strip_prefix("resource:")?;
    if iri.is_empty() {
        return None;
    }
    let mut out = BTreeMap::new();
    for pair in select.split('&').filter(|p| !p.is_empty()) {
        let Some((role, value)) = pair.split_once('=') else {
            return Some(Err(refuse(format!("`{pair}` is not role=iri"))));
        };
        match crate::lens::unpct(value) {
            Ok(v) => out.insert(role.to_string(), v),
            Err(e) => return Some(Err(e)),
        };
    }
    Some(Ok(((iri.to_string(), out, maximize), at)))
}

/// The screen a browser's request names: a workspace face name with the request's
/// `select.{role}` parameters folded in over the name's own (an empty value drops the role),
/// else `screen` itself.
pub fn fold(inv: &ikigai_core::Invocation<'_>, screen: &str) -> Result<String, Error> {
    let Some(rest) = screen.strip_prefix("workspace:") else {
        return Ok(screen.to_string());
    };
    let Some(parsed) = parse_pinned(rest) else {
        return Ok(screen.to_string());
    };
    let ((iri, mut chosen, mut maximize), at) = parsed?;
    let mut changed = false;
    for name in crate::args::names(inv) {
        if name == "maximize" {
            let value = crate::args::inline_str(inv, name)?;
            if !value.is_empty() && !is_key(value) {
                return Err(refuse(format!("`{value}` is not a pane key to maximize")));
            }
            changed = true;
            maximize = (!value.is_empty()).then(|| value.to_string());
        } else if let Some(role) = name.strip_prefix("select.") {
            let value = crate::args::inline_str(inv, name)?;
            changed = true;
            if value.is_empty() {
                chosen.remove(role);
            } else {
                chosen.insert(role.to_string(), value.to_string());
            }
        }
    }
    Ok(if changed {
        face_name_at(&iri, &chosen, maximize.as_deref(), at)
    } else {
        screen.to_string()
    })
}

/// A workspace face name pinned to the version its bare name answers now (ledger #4483): the
/// html face reads the bare name once per page to learn `n` (its type says `version=n`), and
/// names the page's screen and every node of it over `…:version:{n}`, which is never
/// rewritten, so the kernel's cache answers each node's re-read of the screen. The bare name
/// stays uncacheable, so the page that read it is never cached and an edit shows at once.
/// Any other name, a name already pinned, or a bare name that says no version (or cannot be
/// read: the screen says why) is `screen` as it is.
pub(crate) async fn pin(inv: &ikigai_core::Invocation<'_>, screen: &str) -> String {
    use ikigai_core::{Request, Verb};
    let Some(Ok(((iri, chosen, maximize), None))) =
        screen.strip_prefix("workspace:").and_then(parse_pinned)
    else {
        return screen.to_string();
    };
    let Ok(at) = Iri::parse(iri.as_str()) else {
        return screen.to_string();
    };
    let Ok(atom) = inv.issue(Request::new(Verb::Source, at)).await else {
        return screen.to_string();
    };
    match atom
        .repr_type
        .params
        .get("version")
        .and_then(|v| v.parse::<u64>().ok())
    {
        Some(n) if parse_name(&iri).is_some() => {
            face_name_at(&iri, &chosen, maximize.as_deref(), Some(n))
        }
        _ => screen.to_string(),
    }
}

/// [`FACE`]`{rest}`: the workspace screen under its face name, read through
/// `urn:iki:ui:screen:workspace:{iri}` with the name's selection as `select.{role}` arguments.
/// Reads only, under the caller's capability.
pub(crate) fn face_endpoint() -> ikigai_core::AsyncFnEndpoint {
    use ikigai_core::{
        ArgRef, ArgSpec, AsyncFnEndpoint, Description, Invocation, InvokeFuture, Request, Verb,
    };
    AsyncFnEndpoint::new(
        "ui-workspace-face",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let rest = inv.bindings.get("rest").unwrap_or_default();
                let ((iri, selection, maximize), at) = parse_pinned(rest)
                    .ok_or_else(|| Error::NotFound(format!("workspace:{rest}")))??;
                let mut request = Request::new(
                    Verb::Source,
                    Iri::parse(screen(&iri)).map_err(|e| refuse(e.to_string()))?,
                );
                for (role, value) in &selection {
                    request = request.with_arg(
                        format!("select.{role}"),
                        ArgRef::Inline(value.as_bytes().to_vec()),
                    );
                }
                if let Some(k) = maximize {
                    request = request.with_arg("maximize", ArgRef::Inline(k.into_bytes()));
                }
                // Pinned ([`pin`]): the atom is read at its saved version, not the bare name.
                if let Some(n) = at {
                    request =
                        request.with_arg("at-version", ArgRef::Inline(n.to_string().into_bytes()));
                }
                inv.issue(request).await
            })
        },
    )
    .with_description(
        Description::new("ui-workspace-face")
            .title("A workspace as a named screen")
            .summary(
                "The workspace screen under a screen name, workspace:resource:{iri} or \
                 workspace:select:{role}={iri}&…:resource:{iri}, so a face reaches it like any \
                 named screen. Reads only.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                ArgSpec::new("rest")
                    .summary("resource:{iri}, or select:{role}={pct-iri}&…:resource:{iri}")
                    .class("http://www.w3.org/2001/XMLSchema#string")
                    .binding()
                    .example("resource:urn:iki:ui:workspace:person:urn:person:probe:name:probe"),
            )
            .output(crate::model::MEDIA_TYPE),
    )
}

/// `urn:iki:ui:workspace:title:{rest}`: a workspace page's title, `{rest}` as in
/// [`parse_face_name`]: the atom's `label`, read under the caller's capability, or "Workspace"
/// when it cannot be read or is not a workspace (the page's main content says why).
pub const TITLE: &str = "urn:iki:ui:workspace:title:";

/// The screen a workspace PAGE shows (`{base}page:workspace:{iri}`, [`crate::Pages::workspaces`]):
/// the IRI as the door gave it, percent-encoded or not, decoded and checked (an absolute IRI with
/// no `?`, `#`, `%`, `<`, `>`, `"` or space, naming a workspace), as its face name
/// (`workspace:resource:{iri}`, [`face_name`]) with the request's `select.{role}` parameters
/// folded in ([`fold`]). Anything else is refused with `InvalidArgument` before anything is read.
pub fn page_screen(inv: &ikigai_core::Invocation<'_>, given: &str) -> Result<String, Error> {
    let iri = crate::lens::unpct(given)?;
    if iri
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '?' | '#' | '%' | '<' | '>' | '"'))
    {
        return Err(refuse(format!(
            "`{iri}`: a workspace page's IRI carries no ? # % < > \" or space"
        )));
    }
    if parse_name(&iri).is_none() && !iri.contains(":version:") {
        return Err(refuse(format!("`{iri}` is not a workspace")));
    }
    Iri::parse(iri.as_str()).map_err(|e| refuse(e.to_string()))?;
    fold(inv, &face_name(&iri, &BTreeMap::new()))
}

/// [`TITLE`]`{rest}`: the atom's label, as text, for the page's `<title>`.
pub(crate) fn title_endpoint() -> ikigai_core::AsyncFnEndpoint {
    use ikigai_core::{
        ArgSpec, AsyncFnEndpoint, Description, Invocation, InvokeFuture, ReprType, Representation,
        Request, Verb,
    };
    AsyncFnEndpoint::new(
        "ui-workspace-title",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let rest = inv.bindings.get("rest").unwrap_or_default();
                let (iri, _) = parse_face_name(rest)
                    .ok_or_else(|| Error::NotFound(format!("{TITLE}{rest}")))??;
                let label = match Iri::parse(iri.as_str()) {
                    Ok(at) => match inv.issue(Request::new(Verb::Source, at)).await {
                        Ok(atom) => validate(&atom.bytes).ok().map(|w| w.label),
                        Err(_) => None,
                    },
                    Err(_) => None,
                };
                let label = label.unwrap_or_else(|| "Workspace".to_string());
                Ok(Representation::new(ReprType::new(crate::HTML), label.into_bytes()).cacheable())
            })
        },
    )
    .with_description(
        Description::new("ui-workspace-title")
            .title("A workspace page's title")
            .summary(
                "The title a workspace page's shell shows: the atom's label, read under the \
                 caller's capability, as text; Workspace when it cannot be read.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                ArgSpec::new("rest")
                    .summary("resource:{iri}, or select:{role}={pct-iri}&…:resource:{iri}")
                    .class("http://www.w3.org/2001/XMLSchema#string")
                    .binding()
                    .example("resource:urn:iki:ui:workspace:person:urn:person:probe:name:probe"),
            )
            .output(crate::HTML),
    )
}

/// [`SHAPE`]: the atom's closed SHACL shape, [`SHAPE_TTL`].
pub(crate) fn shape_endpoint() -> ikigai_core::FnEndpoint {
    use ikigai_core::{Description, Verb};
    crate::fixed("ui-shape-workspace", crate::TURTLE, SHAPE_TTL).with_description(
        Description::new("ui-shape-workspace")
            .title("The workspace atom's shape")
            .summary(
                "The closed SHACL shape of a workspace atom: its label, layout (a split, tabs \
                 or one pane), panes and selection. It has no blank nodes.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(crate::TURTLE),
    )
}

/// A rearrange hint on a pane's region (ledger #3952): the places a pane dragged onto it may go,
/// `left right above below tabs` or fewer ([`offered`]). The shell's drag shows only these.
pub const DROP: &str = "urn:iki:ui:hint:layout:drop";
/// A pane's "Pane" menu (ledger #3952): a group of the edit forms that rearrange it.
pub const MENU: &str = "urn:iki:ui:hint:layout:menu";

/// Where a `move` edit puts a pane, relative to another (section 5A "Rearrange").
pub const PLACES: [&str; 5] = ["left", "right", "above", "below", "tabs"];

/// The atom as JSON, in the shape [`validate`] reads: `validate(&atom(ws))` gives `ws` back.
pub fn atom(workspace: &Workspace) -> Vec<u8> {
    fn node(layout: &Layout, out: &mut Map<String, Json>) {
        match layout {
            Layout::Pane(k) => {
                out.insert("pane".into(), Json::String(k.clone()));
            }
            Layout::Tabs { tabs, active } => {
                out.insert(
                    "tabs".into(),
                    Json::Array(tabs.iter().cloned().map(Json::String).collect()),
                );
                out.insert("active".into(), Json::String(active.clone()));
            }
            Layout::Split { axis, children } => {
                out.insert("split".into(), Json::String(axis.as_str().into()));
                let kids = children
                    .iter()
                    .map(|c| {
                        let mut m = Map::new();
                        m.insert("share".into(), Json::from(c.share));
                        if c.collapsed {
                            m.insert("collapsed".into(), Json::Bool(true));
                        }
                        node(&c.node, &mut m);
                        Json::Object(m)
                    })
                    .collect();
                out.insert("children".into(), Json::Array(kids));
            }
        }
    }
    let mut layout = Map::new();
    node(&workspace.layout, &mut layout);
    let json = serde_json::json!({
        "label": workspace.label,
        "layout": Json::Object(layout),
        "panes": workspace.panes,
        "selection": workspace.selection,
    });
    serde_json::to_vec(&json).expect("a workspace is JSON")
}

fn depth_of(layout: &Layout) -> usize {
    match layout {
        Layout::Split { children, .. } => {
            1 + children
                .iter()
                .map(|c| depth_of(&c.node))
                .max()
                .unwrap_or(0)
        }
        _ => 1,
    }
}

/// Whether `layout` is the unit a drop on `key` lands beside: the pane leaf itself, or the
/// tabs node holding it (a pane in tabs is placed beside its whole tab group).
fn is_unit(layout: &Layout, key: &str) -> bool {
    match layout {
        Layout::Pane(k) => k == key,
        Layout::Tabs { tabs, .. } => tabs.iter().any(|t| t == key),
        Layout::Split { .. } => false,
    }
}

/// The tabs node holding `key`, and its position there.
fn tab_group<'a>(layout: &'a Layout, key: &str) -> Option<(&'a [String], usize)> {
    match layout {
        Layout::Tabs { tabs, .. } => tabs.iter().position(|t| t == key).map(|i| (&tabs[..], i)),
        Layout::Pane(_) => None,
        Layout::Split { children, .. } => children.iter().find_map(|c| tab_group(&c.node, key)),
    }
}

/// A unit, its depth (the root is 1), and the axis and share it has in the split around it.
type Unit<'a> = (&'a Layout, usize, Option<(Axis, u32)>);

/// The unit holding `key`, its depth (the root is 1), and the axis and share it has in the split
/// around it, if any.
fn unit_of<'a>(
    layout: &'a Layout,
    key: &str,
    depth: usize,
    around: Option<(Axis, u32)>,
) -> Option<Unit<'a>> {
    if is_unit(layout, key) {
        return Some((layout, depth, around));
    }
    if let Layout::Split { axis, children } = layout {
        for c in children {
            if let Some(found) = unit_of(&c.node, key, depth + 1, Some((*axis, c.share))) {
                return Some(found);
            }
        }
    }
    None
}

fn axis_of(place: &str) -> Axis {
    if matches!(place, "left" | "right") {
        Axis::Row
    } else {
        Axis::Column
    }
}

/// The places a pane may be dropped on `target` without breaking a bound (section 5A
/// "Bounds"): `tabs` unless its tab group holds [`MAX_TABS`]; an edge unless the split it makes
/// would nest the layout deeper than [`MAX_DEPTH`]. The edit Sink checks again, whatever is
/// offered.
pub fn offered(workspace: &Workspace, target: &str) -> Vec<&'static str> {
    let Some((unit, depth, around)) = unit_of(&workspace.layout, target, 1, None) else {
        return Vec::new();
    };
    PLACES
        .into_iter()
        .filter(|place| match *place {
            "tabs" => !matches!(unit, Layout::Tabs { tabs, .. } if tabs.len() >= MAX_TABS),
            edge => {
                let beside = matches!(around, Some((a, share)) if a == axis_of(edge) && share / 2 >= MIN_SHARE);
                beside || depth < MAX_DEPTH
            }
        })
        .collect()
}

fn args_get<'a>(args: &'a BTreeMap<String, String>, name: &str) -> Result<&'a str, Error> {
    args.get(name)
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| refuse(format!("the edit has no `{name}`")))
}

fn closed_args(args: &BTreeMap<String, String>, op: &str, known: &[&str]) -> Result<(), Error> {
    match args
        .keys()
        .find(|k| !known.contains(&k.as_str()) && *k != "op" && *k != "if-version")
    {
        Some(k) => Err(refuse(format!("`{k}` is not an argument of a {op} edit"))),
        None => Ok(()),
    }
}

/// `layout` with pane `key` taken out: its tab group loses it (a group of one becomes the pane
/// alone), its split loses it and the neighbor before it (or after it) takes its share, and a
/// split left with one child becomes that child. `None` when nothing is left.
fn take(layout: Layout, key: &str) -> Option<Layout> {
    match layout {
        Layout::Pane(k) if k == key => None,
        Layout::Pane(k) => Some(Layout::Pane(k)),
        Layout::Tabs { mut tabs, active } => {
            let Some(i) = tabs.iter().position(|t| t == key) else {
                return Some(Layout::Tabs { tabs, active });
            };
            tabs.remove(i);
            match tabs.len() {
                0 => None,
                1 => Some(Layout::Pane(tabs.remove(0))),
                _ => {
                    let active = if active == key {
                        tabs[i.saturating_sub(1)].clone()
                    } else {
                        active
                    };
                    Some(Layout::Tabs { tabs, active })
                }
            }
        }
        Layout::Split { axis, children } => {
            let mut out: Vec<Child> = Vec::new();
            let mut freed = 0;
            let mut gone_at = None;
            for (i, c) in children.into_iter().enumerate() {
                match take(c.node, key) {
                    Some(node) => out.push(Child { node, ..c }),
                    None => {
                        freed = c.share;
                        gone_at = Some(i);
                    }
                }
            }
            if let Some(i) = gone_at {
                let n = if i > 0 { i - 1 } else { 0 };
                if let Some(c) = out.get_mut(n) {
                    c.share += freed;
                }
            }
            match out.len() {
                0 => None,
                1 => Some(out.remove(0).node),
                _ => Some(Layout::Split {
                    axis,
                    children: out,
                }),
            }
        }
    }
}

/// `layout` with pane `moved` put at `place` of the unit holding `target`.
fn put(layout: Layout, moved: &str, target: &str, place: &str) -> Layout {
    if is_unit(&layout, target) {
        if place == "tabs" {
            return match layout {
                Layout::Tabs { mut tabs, .. } => {
                    tabs.push(moved.to_string());
                    Layout::Tabs {
                        tabs,
                        active: moved.to_string(),
                    }
                }
                unit => Layout::Tabs {
                    tabs: vec![reading_order(&unit)[0].to_string(), moved.to_string()],
                    active: moved.to_string(),
                },
            };
        }
        let new = Child {
            share: WHOLE / 2,
            collapsed: false,
            node: Layout::Pane(moved.to_string()),
        };
        let old = Child {
            share: WHOLE / 2,
            collapsed: false,
            node: layout,
        };
        let children = if matches!(place, "left" | "above") {
            vec![new, old]
        } else {
            vec![old, new]
        };
        return Layout::Split {
            axis: axis_of(place),
            children,
        };
    }
    match layout {
        Layout::Split { axis, children } => {
            let mut out = Vec::new();
            for c in children {
                let beside = place != "tabs"
                    && is_unit(&c.node, target)
                    && axis == axis_of(place)
                    && c.share / 2 >= MIN_SHARE;
                if beside {
                    let half = c.share / 2;
                    let new = Child {
                        share: half,
                        collapsed: false,
                        node: Layout::Pane(moved.to_string()),
                    };
                    let old = Child {
                        share: c.share - half,
                        ..c
                    };
                    if matches!(place, "left" | "above") {
                        out.extend([new, old]);
                    } else {
                        out.extend([old, new]);
                    }
                } else if c.collapsed && is_unit(&c.node, target) && place != "tabs" {
                    // A collapsed unit stays collapsed inside the split it now shares.
                    let share = c.share;
                    let inner = Child {
                        share: WHOLE / 2,
                        collapsed: true,
                        node: c.node,
                    };
                    let new = Child {
                        share: WHOLE / 2,
                        collapsed: false,
                        node: Layout::Pane(moved.to_string()),
                    };
                    let children = if matches!(place, "left" | "above") {
                        vec![new, inner]
                    } else {
                        vec![inner, new]
                    };
                    out.push(Child {
                        share,
                        collapsed: false,
                        node: Layout::Split {
                            axis: axis_of(place),
                            children,
                        },
                    });
                } else {
                    out.push(Child {
                        node: put(c.node, moved, target, place),
                        ..c
                    });
                }
            }
            Layout::Split {
                axis,
                children: out,
            }
        }
        other => other,
    }
}

/// The sentence `#status` says after a move (section 5A "Accessibility of the interaction").
fn moved_sentence(moved: &str, target: &str, place: &str) -> String {
    match place {
        "left" => format!("Moved {moved} to the left of {target}."),
        "right" => format!("Moved {moved} to the right of {target}."),
        "above" => format!("Moved {moved} above {target}."),
        "below" => format!("Moved {moved} below {target}."),
        _ => format!("Put {moved} in tabs with {target}."),
    }
}

/// One `move` edit (section 5A "Rearrange"): `pane` taken out of where it is and put at
/// `place` (`left`, `right`, `above`, `below` or `tabs`, [`PLACES`]) of `to`. A pane in tabs is
/// placed beside, or added to, its whole tab group. Beside a pane in a split of the same axis
/// it takes half that pane's share; otherwise the two make a new split, half each. Into tabs, it
/// joins the tab group (or makes one of the two) and is its active tab. Out of tabs to an edge,
/// it leaves its group (a group of one becomes the pane alone). Refused, naming why, when a pane
/// is not in the workspace, the move is onto itself, or the result breaks a bound. It moves only
/// keys the atom already holds: no pane, address or selection is added (decision 10).
pub fn move_pane(
    workspace: &Workspace,
    args: &BTreeMap<String, String>,
) -> Result<(Workspace, String), Error> {
    closed_args(args, "move", &["pane", "to", "place"])?;
    let pane = args_get(args, "pane")?;
    let to = args_get(args, "to")?;
    let place = args_get(args, "place")?;
    let label = |k: &str| {
        workspace
            .panes
            .get(k)
            .map(|p| p.label.clone())
            .ok_or_else(|| refuse(format!("there is no pane `{k}` in this workspace")))
    };
    let (moved, target) = (label(pane)?, label(to)?);
    if !PLACES.contains(&place) {
        return Err(refuse(format!(
            "`{place}` is not a place: left, right, above, below or tabs"
        )));
    }
    if pane == to {
        return Err(refuse(format!("{moved} cannot be moved beside itself")));
    }
    if place == "tabs" {
        if let Some((tabs, _)) = tab_group(&workspace.layout, to) {
            if tabs.iter().any(|t| t == pane) {
                return Err(refuse(format!("{moved} is already in tabs with {target}")));
            }
            if tabs.len() >= MAX_TABS {
                return Err(refuse(format!(
                    "A tab group holds at most {MAX_TABS} panes"
                )));
            }
        }
    }
    let rest = take(workspace.layout.clone(), pane)
        .ok_or_else(|| refuse("a workspace keeps at least one pane"))?;
    let layout = put(rest, pane, to, place);
    if depth_of(&layout) > MAX_DEPTH {
        return Err(refuse(format!(
            "A layout nests at most {MAX_DEPTH} deep: {moved} cannot go there"
        )));
    }
    let out = Workspace {
        layout,
        ..workspace.clone()
    };
    // The bounds and every share, checked as the atom is read back.
    let out = validate(&atom(&out))?;
    Ok((out, moved_sentence(&moved, &target, place)))
}

/// One `reorder` edit (section 5A "Reorder tabs"): pane `pane` moved to position `index` (from
/// 0) of its tab group, and made its active tab. Refused when the pane is not in tabs or the
/// position is not in the group.
pub fn reorder(
    workspace: &Workspace,
    args: &BTreeMap<String, String>,
) -> Result<(Workspace, String), Error> {
    closed_args(args, "reorder", &["pane", "index"])?;
    let pane = args_get(args, "pane")?;
    let index: usize = args_get(args, "index")?
        .parse()
        .map_err(|_| refuse("`index` is not a whole number"))?;
    let label = workspace
        .panes
        .get(pane)
        .map(|p| p.label.clone())
        .ok_or_else(|| refuse(format!("there is no pane `{pane}` in this workspace")))?;
    fn walk(layout: &mut Layout, pane: &str, index: usize) -> Option<Result<usize, usize>> {
        match layout {
            Layout::Tabs { tabs, active } => {
                let i = tabs.iter().position(|t| t == pane)?;
                if index >= tabs.len() {
                    return Some(Err(tabs.len()));
                }
                let key = tabs.remove(i);
                tabs.insert(index, key);
                *active = pane.to_string();
                Some(Ok(tabs.len()))
            }
            Layout::Pane(_) => None,
            Layout::Split { children, .. } => children
                .iter_mut()
                .find_map(|c| walk(&mut c.node, pane, index)),
        }
    }
    let mut layout = workspace.layout.clone();
    let count = match walk(&mut layout, pane, index) {
        None => return Err(refuse(format!("{label} is not in tabs"))),
        Some(Err(n)) => {
            return Err(refuse(format!(
                "{label}'s tab group has {n} tabs: there is no tab {}",
                index + 1
            )))
        }
        Some(Ok(n)) => n,
    };
    let out = Workspace {
        layout,
        ..workspace.clone()
    };
    Ok((
        out,
        format!("Moved {label} to tab {} of {count}.", index + 1),
    ))
}

/// One edit applied (section 5A "The edit"): [`apply_with`] with no `addable` list, so an
/// `add` is refused. The result and the one sentence `#status` says for it (empty for a resize,
/// whose splitter says it). `if-version` is the host's to check. The result is validated as the
/// atom: a host stores [`atom`] of it as the next version.
pub fn apply(
    workspace: &Workspace,
    args: &BTreeMap<String, String>,
) -> Result<(Workspace, String), Error> {
    apply_with(workspace, args, &[]).map(|e| (e.workspace, e.said))
}

/// What an edit Sink answers a form that posted with no script (section 5A): the sentence, in
/// a status paragraph marked `data-ui-said` (which the shell's script reads, as text), and a
/// link back to the workspace at the pane that changed, marked `data-ui-focus-pane` with the
/// pane's key (the one link the shell's script reads to know where focus goes, ledger #3953).
pub fn edited_html(workspace: &str, pane: Option<&str>, sentence: &str) -> String {
    use ikigai_fn::html::{attr, html_text, url_reserved};
    let said = if sentence.is_empty() {
        "Saved."
    } else {
        sentence
    };
    let key = pane.filter(|k| is_key(k));
    let at = key.map(|k| format!("#pane-{k}")).unwrap_or_default();
    let marker = key
        .map(|k| format!(" data-ui-focus-pane=\"{k}\""))
        .unwrap_or_default();
    format!(
        "<p role=\"status\" data-ui-said>{}</p><p><a href=\"/workspace/{}{at}\"{marker}>Back to the workspace</a></p>",
        html_text(said),
        attr(&url_reserved(workspace))
    )
}

// ---- Collapse, maximize, close and add (ledger #3953, section 5A, section 7 proposal 6) ----

/// One entry of a workspace's `addable` list (section 5A "Close and add"): what the host offers
/// to open in a new pane. `content` is a screen name; with `accepts` (a selection role) it holds
/// `{role}` once, filled with that role's selected IRI, and it is offered only while that role
/// has a selection. The list is the host's: it binds `{workspace}:addable` ([`addable_iri`])
/// to a JSON array of these, and the workspace screen reads it under the viewer's capability
/// and offers only the entries whose content the viewer can read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Addable {
    /// What the new pane is called.
    pub label: String,
    /// Its address: a screen name, with `{role}` once when `accepts` is given.
    pub content: String,
    /// The selection role whose IRI fills `{role}` in `content`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepts: Option<String>,
}

/// The most entries an `addable` list holds.
pub const MAX_ADDABLE: usize = 64;

/// `{workspace}:addable`: the composed list of what can be opened in a new pane.
pub fn addable_iri(workspace: &str) -> String {
    format!("{workspace}:addable")
}

/// Parse an `addable` list: a JSON array of [`Addable`], closed and bounded.
pub fn addable(bytes: &[u8]) -> Result<Vec<Addable>, Error> {
    let list: Vec<Addable> = serde_json::from_slice(bytes)
        .map_err(|e| refuse(format!("the addable list is not a list of panes: {e}")))?;
    if list.len() > MAX_ADDABLE {
        return Err(refuse(format!(
            "an addable list holds at most {MAX_ADDABLE} entries"
        )));
    }
    for entry in &list {
        label(Some(&Json::String(entry.label.clone())), "an addable entry")?;
        match &entry.accepts {
            Some(role) => {
                if !is_key(role) || entry.content.matches(&format!("{{{role}}}")).count() != 1 {
                    return Err(refuse(format!(
                        "addable `{}` accepts `{role}` but its content does not hold `{{{role}}}` once",
                        entry.label
                    )));
                }
            }
            None => {
                if entry.content.contains('{') {
                    return Err(refuse(format!(
                        "addable `{}` has a placeholder and accepts no role",
                        entry.label
                    )));
                }
            }
        }
    }
    Ok(list)
}

/// One thing that can be opened now: its label, its filled content, and the role it was filled
/// from (`None` for a pinned entry).
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// What the new pane is called.
    pub label: String,
    /// Its filled content screen name.
    pub content: String,
    /// The selection role it was filled from.
    pub role: Option<String>,
}

/// The entries of `list` that can be opened under `selection`: pinned ones as they are, and
/// those that accept a selected role filled with its IRI. An entry whose role has nothing
/// selected is not offered.
pub fn offers(list: &[Addable], selection: &BTreeMap<String, String>) -> Vec<Offer> {
    list.iter()
        .filter_map(|e| match &e.accepts {
            None => Some(Offer {
                label: e.label.clone(),
                content: e.content.clone(),
                role: None,
            }),
            Some(role) => selection.get(role).map(|iri| Offer {
                label: e.label.clone(),
                content: e.content.replace(&format!("{{{role}}}"), iri),
                role: Some(role.clone()),
            }),
        })
        .collect()
}

/// Whether `content` is something `list` offers: a pinned entry's content, or an accepting
/// entry's with one absolute IRI in its placeholder.
fn is_offered(list: &[Addable], content: &str) -> Option<String> {
    list.iter().find_map(|e| match &e.accepts {
        None => (e.content == content).then(|| e.label.clone()),
        Some(role) => {
            let (before, after) = e.content.split_once(&format!("{{{role}}}"))?;
            let iri = content.strip_prefix(before)?.strip_suffix(after)?;
            (is_segment(iri) && Iri::parse(iri).is_ok()).then(|| e.label.clone())
        }
    })
}

/// What one edit did: the workspace it gives, the one sentence `#status` says for it (empty
/// for a resize), and the pane focus goes to after it (the moved, collapsed or added pane; after
/// a close, the pane that took its place).
#[derive(Debug, Clone, PartialEq)]
pub struct Edited {
    /// The workspace after the edit, validated as the atom.
    pub workspace: Workspace,
    /// The `#status` sentence.
    pub said: String,
    /// The pane focus goes to.
    pub pane: Option<String>,
}

fn label_of(workspace: &Workspace, key: &str) -> Result<String, Error> {
    workspace
        .panes
        .get(key)
        .map(|p| p.label.clone())
        .ok_or_else(|| refuse(format!("there is no pane `{key}` in this workspace")))
}

/// The split child whose node is the unit holding `key`, with its siblings' collapsed flags.
fn child_of<'a>(layout: &'a mut Layout, key: &str) -> Option<(&'a mut Vec<Child>, usize)> {
    let Layout::Split { children, .. } = layout else {
        return None;
    };
    if let Some(i) = children.iter().position(|c| is_unit(&c.node, key)) {
        return Some((children, i));
    }
    children.iter_mut().find_map(|c| child_of(&mut c.node, key))
}

/// One `collapse` or `expand` edit (section 5A "Collapse"): the unit holding `pane` (the pane,
/// or its whole tab group) collapsed to its header, keeping its share, or opened again. Refused
/// when the pane fills the workspace alone, when it is already so, or when collapsing it would
/// leave no open pane beside it in its split.
pub fn collapse(
    workspace: &Workspace,
    args: &BTreeMap<String, String>,
    collapsed: bool,
) -> Result<Edited, Error> {
    let op = if collapsed { "collapse" } else { "expand" };
    closed_args(args, op, &["pane"])?;
    let pane = args_get(args, "pane")?;
    let label = label_of(workspace, pane)?;
    let mut layout = workspace.layout.clone();
    let Some((children, i)) = child_of(&mut layout, pane) else {
        return Err(refuse(format!(
            "{label} fills the workspace: there is nothing beside it to collapse it into"
        )));
    };
    if children[i].collapsed == collapsed {
        return Err(refuse(if collapsed {
            format!("{label} is already collapsed")
        } else {
            format!("{label} is not collapsed")
        }));
    }
    if collapsed
        && children
            .iter()
            .enumerate()
            .all(|(j, c)| j == i || c.collapsed)
    {
        return Err(refuse(format!(
            "{label} is the last open pane beside the collapsed ones: one stays open"
        )));
    }
    children[i].collapsed = collapsed;
    let out = validate(&atom(&Workspace {
        layout,
        ..workspace.clone()
    }))?;
    let said = if collapsed {
        format!("Collapsed {label}.")
    } else {
        format!("Expanded {label}.")
    };
    Ok(Edited {
        workspace: out,
        said,
        pane: Some(pane.to_string()),
    })
}

/// One `close` edit (section 5A "Close"): `pane` taken out of the layout and out of the panes;
/// its neighbor takes its space (as a move takes a pane out). The sentence names the version
/// that still has it (`if-version`), since the version history is the undo; focus goes to the
/// pane before it in reading order (after it, for the first). Refused for the last pane.
pub fn close(workspace: &Workspace, args: &BTreeMap<String, String>) -> Result<Edited, Error> {
    closed_args(args, "close", &["pane"])?;
    let pane = args_get(args, "pane")?;
    let label = label_of(workspace, pane)?;
    let order = reading_order(&workspace.layout);
    let at = order.iter().position(|k| *k == pane).unwrap_or(0);
    let heir = if at > 0 {
        order.get(at - 1)
    } else {
        order.get(1)
    }
    .map(|k| k.to_string());
    let layout = take(workspace.layout.clone(), pane)
        .ok_or_else(|| refuse(format!("{label} is the last pane: a workspace keeps one")))?;
    let mut out = Workspace {
        layout,
        ..workspace.clone()
    };
    out.panes.remove(pane);
    let out = validate(&atom(&out))?;
    let said = match args
        .get("if-version")
        .and_then(|v| v.trim().parse::<u64>().ok())
    {
        Some(n) => format!("Closed {label}. Revert to version {n} brings it back."),
        None => format!("Closed {label}."),
    };
    Ok(Edited {
        workspace: out,
        said,
        pane: heir,
    })
}

/// A new pane's key from its label: `[a-z0-9-]`, not already taken.
fn new_key(workspace: &Workspace, label: &str) -> String {
    let mut base: String = label
        .chars()
        .map(|c| {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                '-'
            }
        })
        .collect();
    base = base
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    base.truncate(24);
    let base = base.trim_end_matches('-').to_string();
    let base = if base.is_empty() { "pane".into() } else { base };
    let mut key = base.clone();
    let mut n = 2;
    while workspace.panes.contains_key(&key) {
        key = format!("{base}-{n}");
        n += 1;
    }
    key
}

/// One `add` edit (section 5A "Add" and "Open this selection in a new pane"): a pinned pane
/// with `content`, which must be one of `list`'s entries (an accepting entry filled with one
/// absolute IRI), put at `place` (default `right`) of pane `to` (default the first pane). It
/// can add only what the host's `addable` list offers (decision 10); its content is read under
/// the viewer's capability like any pane's. Refused, naming why, for anything else or a result
/// that breaks a bound.
pub fn add(
    workspace: &Workspace,
    args: &BTreeMap<String, String>,
    list: &[Addable],
) -> Result<Edited, Error> {
    closed_args(args, "add", &["content", "to", "place"])?;
    let content = args_get(args, "content")?;
    let Some(label) = is_offered(list, content) else {
        return Err(refuse(format!(
            "`{content}` is not something this workspace can open"
        )));
    };
    let order = reading_order(&workspace.layout);
    let to = match args.get("to").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(to) => to.to_string(),
        None => order[0].to_string(),
    };
    let target = label_of(workspace, &to)?;
    let place = args
        .get("place")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("right");
    if !PLACES.contains(&place) {
        return Err(refuse(format!(
            "`{place}` is not a place: left, right, above, below or tabs"
        )));
    }
    if workspace.panes.len() >= MAX_PANES {
        return Err(refuse(format!(
            "A workspace holds at most {MAX_PANES} panes: close one to open {label}"
        )));
    }
    if place == "tabs" {
        if let Some((tabs, _)) = tab_group(&workspace.layout, &to) {
            if tabs.len() >= MAX_TABS {
                return Err(refuse(format!(
                    "A tab group holds at most {MAX_TABS} panes"
                )));
            }
        }
    }
    let key = new_key(workspace, &label);
    let layout = put(workspace.layout.clone(), &key, &to, place);
    if depth_of(&layout) > MAX_DEPTH {
        return Err(refuse(format!(
            "A layout nests at most {MAX_DEPTH} deep: {label} cannot open there"
        )));
    }
    let mut out = Workspace {
        layout,
        ..workspace.clone()
    };
    out.panes.insert(
        key.clone(),
        Pane {
            label: label.clone(),
            content: content.to_string(),
            follows: None,
            emits: None,
            accepts: None,
            live: false,
            as_of: false,
            scopes: None,
        },
    );
    let out = validate(&atom(&out))?;
    let said = match place {
        "tabs" => format!("Opened {label} in tabs with {target}."),
        "left" => format!("Opened {label} to the left of {target}."),
        "above" => format!("Opened {label} above {target}."),
        "below" => format!("Opened {label} below {target}."),
        _ => format!("Opened {label} to the right of {target}."),
    };
    Ok(Edited {
        workspace: out,
        said,
        pane: Some(key),
    })
}

/// One edit applied, with the host's `addable` list for an `add` (section 5A "The edit"):
/// `resize`, `move`, `reorder`, `collapse`, `expand`, `close` or `add`. A host stores
/// [`atom`] of the result as the next version and answers [`edited_html`] for `pane`.
pub fn apply_with(
    workspace: &Workspace,
    args: &BTreeMap<String, String>,
    list: &[Addable],
) -> Result<Edited, Error> {
    let moved = |(workspace, said): (Workspace, String)| Edited {
        workspace,
        said,
        pane: args.get("pane").cloned(),
    };
    match args.get("op").map(String::as_str) {
        Some("resize") => Ok(Edited {
            workspace: resize(workspace, args)?,
            said: String::new(),
            pane: None,
        }),
        Some("move") => move_pane(workspace, args).map(moved),
        Some("reorder") => reorder(workspace, args).map(moved),
        Some("collapse") => collapse(workspace, args, true),
        Some("expand") => collapse(workspace, args, false),
        Some("close") => close(workspace, args),
        Some("add") => add(workspace, args, list),
        Some(op) => Err(refuse(format!(
            "`{op}` is not an edit this workspace makes (resize, move, reorder, collapse, \
             expand, close or add)"
        ))),
        None => Err(refuse("the edit has no `op`")),
    }
}

// ---- Autosave, revert and save as (ledger #3954, section 5A "Persistence", section 7 proposal 7) ----

/// What a shared workspace's page says under its heading before anything is changed (section
/// 5A "A shared workspace"), [`compose_viewed`]'s note.
pub const SHARED_NOTE: &str = "This workspace is shared with you, not yours to change. Your first change makes your own copy and is saved there; this one stays as it is.";

/// What a workspace's page says under its heading when the viewer may write neither it nor a
/// copy of it (section 5A "A viewer who cannot write"), [`compose_viewed`]'s note for
/// [`Viewer::ReadOnly`]: every structural control is disabled and points at it.
pub const WRITE_OFF_NOTE: &str = "This session cannot change this workspace or save a copy of it: it does not hold the write. Sign in with write access to make changes; you can still read.";

/// What `#status` says, once, when an edit was made against a version that is no longer the
/// latest (section 5A "The edit"): the page then shows the latest layout.
pub const CHANGED_ELSEWHERE: &str =
    "This workspace changed in another window. Showing the latest; your last change was not saved.";

/// `if-version` against the store's latest version (section 5A "The edit"), as every edit,
/// revert and copy-and-edit Sink checks it before it writes: the same number is fine; an older
/// (or newer) one is refused as [`Error::Conflict`] (HTTP 409) saying [`CHANGED_ELSEWHERE`], so
/// the shell's script can tell "changed in another window" from any other refusal; none, or not
/// a whole number, is an `InvalidArgument` naming `if-version`.
pub fn check_version(args: &BTreeMap<String, String>, latest: u64) -> Result<(), Error> {
    match args.get("if-version").map(|v| v.trim().parse::<u64>()) {
        Some(Ok(n)) if n == latest => Ok(()),
        Some(Ok(_)) => Err(Error::Conflict(CHANGED_ELSEWHERE.into())),
        _ => Err(Error::InvalidArgument {
            name: "if-version".into(),
            detail: "the edit says no version it was made against".into(),
        }),
    }
}

/// The label a copy gets when nobody names it: "{label} (copy)", within [`MAX_LABEL`] bytes.
pub fn copy_label(label: &str) -> String {
    const TAIL: &str = " (copy)";
    let mut base = label.trim().to_string();
    while base.len() + TAIL.len() > MAX_LABEL {
        base.pop();
    }
    format!("{}{TAIL}", base.trim_end())
}

/// A copy of `workspace` labeled `label` (section 1, "Shared"): the same layout, panes and
/// saved selection, validated as the atom. A host's copy Sink stores [`atom`] of it as version
/// 1 of [`copy_name`] in the CALLER's partition, never the owner's. An empty label, or one past
/// [`MAX_LABEL`], is refused naming it.
pub fn copied(workspace: &Workspace, label: &str) -> Result<Workspace, Error> {
    let label = label.trim();
    if label.is_empty() {
        return Err(refuse("a copy needs a label: what is it called?"));
    }
    if label.len() > MAX_LABEL {
        return Err(refuse(format!(
            "a label is at most {MAX_LABEL} bytes: this one is {}",
            label.len()
        )));
    }
    validate(&atom(&Workspace {
        label: label.to_string(),
        ..workspace.clone()
    }))
}

/// The name a copy is saved under in `person`'s partition: its label as a key (`[a-z0-9-]`, at
/// most 24 bytes, "workspace" when nothing is left), with `-2`, `-3`… until `taken` says it is
/// free. Returns the copy's workspace IRI.
pub fn copy_name(person: &str, label: &str, taken: impl Fn(&str) -> bool) -> Result<String, Error> {
    let mut base: String = label
        .chars()
        .map(|c| {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                '-'
            }
        })
        .collect();
    base = base
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    base.truncate(24);
    let base = base.trim_end_matches('-').to_string();
    let base = if base.is_empty() {
        "workspace".to_string()
    } else {
        base
    };
    let mut n = 1u32;
    loop {
        let key = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        let iri = name(person, &key)?;
        if !taken(&iri) {
            return Ok(iri);
        }
        n += 1;
    }
}

/// The one sentence the first change to someone else's workspace says (section 5A "A shared
/// workspace"), in `#status` and in the workspace's header, once: "This is Alice's workspace.
/// Your change is saved in your own copy, "Item 3941 (copy)". Alice's is unchanged."
pub fn shared_sentence(owner: &str, copy_label: &str) -> String {
    format!(
        "This is {owner}'s workspace. Your change is saved in your own copy, \u{201c}{copy_label}\u{201d}. {owner}'s is unchanged."
    )
}

/// What a copy Sink answers (section 5A "Save as a new workspace"): the sentence in a status
/// paragraph marked `data-ui-said`, and a link to the copy's page marked `data-ui-workspace`
/// with the copy's IRI (the one link the shell's script reads to know where the copy is), so a
/// form posted with no script opens it with one more click.
pub fn copied_html(copy: &str, sentence: &str) -> String {
    use ikigai_fn::html::{attr, html_text, url_reserved};
    format!(
        "<p role=\"status\" data-ui-said>{}</p><p><a href=\"/workspace/{}\" data-ui-workspace=\"{}\">Open the copy</a></p>",
        html_text(sentence),
        attr(&url_reserved(copy)),
        attr(copy)
    )
}

/// The workspace toolbar's version forms (section 5A "Persistence"): "Revert to version {m}"
/// and "Save as a new workspace", a label (default [`copy_label`]) posting to the copy Sink.
/// Both work with no script. The revert form posts `if-version` (the version this page was
/// composed over, `v`) and `to-version`: `v - 1`, so with no script, where every page is
/// composed over the latest, it goes back one change rather than writing the latest again.
/// None at version 1 (nothing is earlier), and none on a shared workspace. The shell's script
/// moves `to-version` to `v` itself once the page has saved a change (the version in force
/// when the page was opened).
fn version_forms(whole: &Whole<'_>, viewer: Viewer) -> Vec<Node> {
    let mut out = Vec::new();
    let v = whole.version;
    if viewer == Viewer::Owner && v > 1 {
        let m = (v - 1).to_string();
        out.push(node(
            "form",
            vec![
                text("label", format!("Version {m}")),
                text("method", "post"),
                text("resource", revert(whole.iri)),
                text("verb", "sink"),
                text(
                    "description",
                    format!(
                        "Every change is saved as it is made. Reverting writes version {m}'s layout as a new version."
                    ),
                ),
            ],
            vec![
                hidden("Made against version", "if-version", v.to_string()),
                hidden("Version to go back to", "to-version", m.clone()),
                button(format!("Revert to version {m}")),
            ],
        ));
    }
    let copy_form = node(
        "form",
        vec![
            text("label", "Save as a new workspace"),
            text("method", "post"),
            text("resource", copy(whole.iri)),
            text("verb", "sink"),
            text(
                "description",
                "Copies this layout into a new workspace of your own, then opens it.",
            ),
        ],
        vec![
            node(
                "field",
                vec![
                    text("label", "New workspace's label"),
                    text("name", "label"),
                    text("input", "text"),
                    text("value", copy_label(&whole.workspace.label)),
                    ("required".into(), Value::Bool(true)),
                ],
                vec![],
            ),
            button("Save as a new workspace"),
        ],
    );
    if viewer != Viewer::ReadOnly {
        out.push(copy_form);
    }
    out
}

#[cfg(test)]
mod contract_tests {
    use super::screen_endpoint;
    use ikigai_core::{Arguments, Endpoint, Verb};

    #[test]
    fn workspace_screen_contract_covers_its_arguments() {
        let description = screen_endpoint().describe();
        let action = description
            .action_specs()
            .into_iter()
            .find(|a| a.verb == Verb::Source)
            .unwrap();
        for name in ["maximize", "version", "at-version"] {
            let input = action
                .inputs
                .iter()
                .find(|input| input.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert!(!input.required, "{name} must be optional");
        }
        assert!(action.inputs.iter().any(|input| input.name == "iri"));
        assert!(
            matches!(&action.arguments, Arguments::Open(summary) if summary.contains("select.{role}"))
        );
    }
}
