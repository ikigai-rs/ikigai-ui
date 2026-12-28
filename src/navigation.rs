//! A page's navigation (ledger #5313, design `docs/design/ui-config.md`, "Navigation"): the
//! HOST states once what its pages are, and the active ui-config says how they are arranged,
//! by picking one of four forms ([`Form`]).
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:navigation` | composition, bound by the host ([`space`]) | the entries the CALLER may use, in the host's groups and order, as JSON |
//! | `urn:iki:ui:navigation:entry:name:{e}` | data, bound by the host | one entry: label, href, group, and optionally a count (a resource's name and the words that go with its number); NotFound for a caller who may not use it |
//! | the arrangement, part of `urn:iki:ui:config:name:{c}` | data | form, group order and labels, entry order ([`crate::config::Arrangement`]) |
//! | `urn:iki:ui:navigation:arranged:page:{p}` | composition | the host's entries in the active config's arrangement, page `p` current, as JSON |
//! | `urn:iki:ui:html:navigation:page:{p}` | composition | the same, as the markup the shell splices after `<header>` |
//! | `urn:iki:ui:navigation:family:{family}:page:{p}` | composition, bound by [`crate::space`] for ANY family | what the shell splices: the family's override when it turned navigation on ([`crate::Pages::navigation`]), else nothing, so a family without it serves what it served before |
//! | `urn:iki:ui:navigation.css` | artifact | the forms' stylesheet, linked from inside the navigation itself |
//!
//! No atom: nothing here holds state.
//!
//! ## What the caller may use
//!
//! An entry may name the grants it requires ([`Entry::requires`]). An entry whose grants the
//! caller's capability does not satisfy is ABSENT: from the listing, from its own name
//! (NotFound) and from every form. Each answer is computed under the caller's capability.
//!
//! ## The forms
//!
//! - [`Form::Bar`]: the groups on one line that wraps. The default, when the active config has
//!   no `navigation` part: then the host's groups and order hold.
//! - [`Form::Board`]: the entries with a count are tiles across the top (one list, "Counts":
//!   label, number, words); every group then lists the rest as a plain line of links.
//! - [`Form::Rail`]: the groups in a column at the start side of the page, each entry with its
//!   count, inside one `<details>` named "Pages", sent CLOSED: where the page is narrow it is
//!   a disclosure above the page whose summary says the counts; where it is wide (72em of the page's own text size) and the
//!   browser has `::details-content`, its content shows whatever the open state and the summary
//!   is hidden. A browser without `::details-content` keeps the disclosure at every width.
//! - [`Form::Place`]: the groups are the first row, each a link to its first entry with the
//!   sum of its counts; the second row holds the entries of the current page's group.
//!
//! **No page is lost.** An entry the host offers and the config does not name is drawn in a
//! last group, "More" ([`MORE`]).
//!
//! **A sum adds only counts with the same meaning** (the same words). A group whose counts have
//! different words shows no sum; nor does a group holding a count that could not be read (its
//! sum would be read as the total), nor a sum that overflows. The rail's summary leaves out the
//! words of a count that could not be read the same way. A count that cannot be read (refused, not found, not a whole
//! number) shows its entry without a number: never 0, never a broken page.
//!
//! **The current page.** The entry whose [`Entry::page`] is the page's name says so with
//! `aria-current="page"` in every form; in `place`, its group's link says `aria-current="true"`.
//!
//! **A "Go to" box** ([`GoTo`]): a plain GET form with one text field, in `rail` and `place`
//! only, and only when the host declares one. The library does not decide what it searches.

use std::collections::BTreeMap;
use std::sync::Arc;

use ikigai_core::{
    ArgSpec, AsyncFnEndpoint, Description, EndpointSpace, Error, Exact, Invocation, InvokeFuture,
    Iri, ReprType, Representation, Request, UriTemplate, Verb,
};
use ikigai_fn::html::{attr, html_text, safe_href};

use crate::config::{Arrangement, Configs};
use crate::ConfigError;

/// The host's navigation: the entries the caller may use.
pub const NAVIGATION: &str = "urn:iki:ui:navigation";
/// One entry is `{ENTRY}{e}`.
pub const ENTRY: &str = "urn:iki:ui:navigation:entry:name:";
/// The navigation arranged for page `p` is `{ARRANGED}{p}`, as JSON.
pub const ARRANGED: &str = "urn:iki:ui:navigation:arranged:page:";
/// The navigation arranged for page `p` is `{HTML}{p}`, as markup.
pub const HTML: &str = "urn:iki:ui:html:navigation:page:";
/// What the shell splices for family `f` and page `p`: `{FAMILY}{f}:page:{p}`.
pub const FAMILY: &str = "urn:iki:ui:navigation:family:";
/// A family's own navigation, which [`FAMILY`] reads: `{OVERRIDE}{f}:page:{p}`.
pub const OVERRIDE: &str = "urn:iki:ui:navigation-override:";
/// The forms' stylesheet.
pub const CSS: &str = "urn:iki:ui:navigation.css";
/// Where the door serves [`CSS`] under the usual `/ui/{+rest}` route.
pub const CSS_HREF: &str = "/ui/navigation.css";
/// The group of the entries a config leaves out: drawn last, labelled "More".
pub const MORE: &str = "more";
/// The label of [`MORE`].
pub const MORE_LABEL: &str = "More";
/// The navigation landmark's name.
pub const LANDMARK: &str = "Pages";
const JSON: &str = "application/json";
const HTML_TYPE: &str = "text/html; charset=utf-8";
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";

/// One of the four forms a config picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Form {
    /// Groups on one line that wraps.
    #[default]
    Bar,
    /// Tiles for the entries with a count, then a plain line of links.
    Board,
    /// Groups in a column at the start side.
    Rail,
    /// Groups first, then the current group's entries.
    Place,
}

impl Form {
    /// Every form, in order.
    pub const ALL: [Form; 4] = [Form::Bar, Form::Board, Form::Rail, Form::Place];

    /// The form named `word`.
    pub fn parse(word: &str) -> Option<Form> {
        Form::ALL.into_iter().find(|f| f.word() == word)
    }

    /// Its word.
    pub fn word(self) -> &'static str {
        match self {
            Form::Bar => "bar",
            Form::Board => "board",
            Form::Rail => "rail",
            Form::Place => "place",
        }
    }
}

/// A count an entry shows: the resource whose answer is a whole number, and the words that go
/// with it ("waiting on you"). Two counts with the same words have the same meaning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    /// The resource, read with Source under the caller's capability.
    pub resource: String,
    /// The words after the number.
    pub words: String,
}

/// One page the host offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its name, one segment of `a-z 0-9 -`.
    pub name: String,
    /// What a person is shown.
    pub label: String,
    /// Where it goes: a path on the page's own origin, or `http(s)://`.
    pub href: String,
    /// The host group it is in.
    pub group: String,
    /// The page family's page name it is current on (`gallery` for `{base}page:gallery`).
    pub page: Option<String>,
    /// Whether [`Entry::page`] is matched as the END of a page's name
    /// ([`Entry::page_ending`]), for a page whose name carries state before it.
    pub ending: bool,
    /// Its count, if it has one.
    pub count: Option<Count>,
    /// The grants the caller must hold for the entry to be there at all.
    pub requires: Vec<String>,
}

impl Entry {
    /// An entry `name`, shown as `label`, going to `href`, in host group `group`.
    pub fn new(name: &str, label: &str, href: &str, group: &str) -> Self {
        Entry {
            name: name.into(),
            label: label.into(),
            href: href.into(),
            group: group.into(),
            page: None,
            ending: false,
            count: None,
            requires: Vec::new(),
        }
    }

    /// This entry, current on the family's page `page`.
    pub fn page(mut self, page: &str) -> Self {
        self.page = Some(page.into());
        self
    }

    /// This entry, current on every page whose name ends with `suffix`: a workspace page's name
    /// is `workspace:[select:…:][version:{n}:]resource:{iri}`, so its entry ends with
    /// `resource:{iri}`.
    pub fn page_ending(mut self, suffix: &str) -> Self {
        self.page = Some(suffix.into());
        self.ending = true;
        self
    }

    /// Whether page `page` is this entry's.
    pub fn current_on(&self, page: &str) -> bool {
        match &self.page {
            Some(p) if self.ending => page.ends_with(p.as_str()),
            Some(p) => p == page,
            None => false,
        }
    }

    /// This entry, with a count read from `resource` and said with `words`.
    pub fn count(mut self, resource: &str, words: &str) -> Self {
        self.count = Some(Count {
            resource: resource.into(),
            words: words.into(),
        });
        self
    }

    /// This entry, there only for a caller whose capability satisfies `scope`.
    pub fn requires(mut self, scope: &str) -> Self {
        self.requires.push(scope.into());
        self
    }

    fn usable(&self, inv: &Invocation<'_>) -> bool {
        self.requires.iter().all(|s| inv.capability.satisfies(s))
    }

    fn json(&self, label: &str) -> serde_json::Value {
        serde_json::json!({
            "@id": format!("{ENTRY}{}", self.name),
            "name": self.name,
            "label": self.label,
            "href": self.href,
            "group": self.group,
            "groupLabel": label,
            "page": self.page,
            "count": self.count.as_ref().map(|c| serde_json::json!({"resource": c.resource, "words": c.words})),
        })
    }
}

/// A "Go to" box: a plain GET form with one text field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoTo {
    /// The field's label.
    pub label: String,
    /// The form's address.
    pub action: String,
    /// The text field's name.
    pub field: String,
}

/// What a host declares: its groups (name and label, in order) and its entries (in order).
/// Refused in words by [`Navigation::new`] when it does not hold together.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Navigation {
    groups: Vec<(String, String)>,
    entries: Vec<Entry>,
    goto: Option<GoTo>,
}

fn segment_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Navigation {
    /// The host's navigation: `groups` as `(name, label)` in order, and `entries` in order.
    /// Refused in words: a name that is not one segment of `a-z 0-9 -`, a name twice, the group
    /// name `more` ([`MORE`]), an entry in a group not declared, an href that is not a path on
    /// the page's own origin or `http(s)://`, an empty label.
    pub fn new(groups: &[(&str, &str)], entries: Vec<Entry>) -> Result<Self, ConfigError> {
        let e = |s: String| Err(ConfigError(s));
        let mut seen = Vec::new();
        for (name, label) in groups {
            if !segment_ok(name) || *name == MORE {
                return e(format!(
                    "navigation group `{}`: a group's name is one segment of a-z, 0-9 and -, \
                     and not `{MORE}`",
                    crate::echo::echo(name)
                ));
            }
            if seen.contains(name) {
                return e(format!("navigation group `{name}` is declared twice"));
            }
            if label.trim().is_empty() {
                return e(format!("navigation group `{name}` has no label"));
            }
            seen.push(*name);
        }
        let mut names = Vec::new();
        for entry in &entries {
            if !segment_ok(&entry.name) {
                return e(format!(
                    "navigation entry `{}`: an entry's name is one segment of a-z, 0-9 and -",
                    crate::echo::echo(&entry.name)
                ));
            }
            if names.contains(&&entry.name) {
                return e(format!(
                    "navigation entry `{}` is declared twice",
                    entry.name
                ));
            }
            names.push(&entry.name);
            if !seen.contains(&entry.group.as_str()) {
                return e(format!(
                    "navigation entry `{}` is in the group `{}`, which is not declared",
                    entry.name,
                    crate::echo::echo(&entry.group)
                ));
            }
            if entry.label.trim().is_empty() {
                return e(format!("navigation entry `{}` has no label", entry.name));
            }
            if safe_href(&entry.href).is_none() {
                return e(format!(
                    "navigation entry `{}`: its href is a path on this origin or http(s)://",
                    entry.name
                ));
            }
        }
        Ok(Navigation {
            groups: groups
                .iter()
                .map(|(n, l)| (n.to_string(), l.to_string()))
                .collect(),
            entries,
            goto: None,
        })
    }

    /// This navigation with a "Go to" box: its label, the address of a plain GET form, and the
    /// name of its one text field. Refused in words when the address is not a path on this
    /// origin or `http(s)://`, or the label or field is empty.
    pub fn goto(mut self, label: &str, action: &str, field: &str) -> Result<Self, ConfigError> {
        if label.trim().is_empty() || field.trim().is_empty() || safe_href(action).is_none() {
            return Err(ConfigError(
                "a \"Go to\" box has a label, a field name, and an address on this origin or \
                 http(s)://"
                    .into(),
            ));
        }
        self.goto = Some(GoTo {
            label: label.into(),
            action: action.into(),
            field: field.into(),
        });
        Ok(self)
    }

    /// The host's entries' names, in order.
    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    /// The host's group names, in order.
    pub fn group_names(&self) -> Vec<String> {
        self.groups.iter().map(|(n, _)| n.clone()).collect()
    }

    /// The host's groups, `(name, label)`, in order.
    pub fn groups(&self) -> &[(String, String)] {
        &self.groups
    }

    /// The host's entries, in order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    fn group_label(&self, name: &str) -> String {
        self.groups
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| name.to_string())
    }
}

// --- arranging -------------------------------------------------------------------------------

/// A count as read: a whole number, or `None` when it could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The number.
    pub value: u64,
    /// Its words.
    pub words: String,
}

/// One entry, arranged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// Its name.
    pub name: String,
    /// Its label (the host's: a config never relabels an entry).
    pub label: String,
    /// Its href (the host's).
    pub href: String,
    /// Whether it is the current page.
    pub current: bool,
    /// Its count, when it has one that could be read.
    pub count: Option<Shown>,
    /// Whether it has a count at all (read or not).
    pub counted: bool,
    /// Its count's words, when it has a count, read or not.
    pub words: Option<String>,
}

/// One group, arranged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Its name.
    pub name: String,
    /// Its label.
    pub label: String,
    /// Its entries the caller may use, in order (never empty: an empty group is not drawn).
    pub entries: Vec<Placed>,
}

impl Group {
    /// Whether the current page is in it.
    pub fn current(&self) -> bool {
        self.entries.iter().any(|e| e.current)
    }

    /// The sum of its counts, when every entry with a count could be read, every count has the
    /// same words, and the addition does not overflow; `None` otherwise, or when it has no
    /// count. A count that could not be read leaves no sum, so a person never reads part of the
    /// total as the total.
    pub fn sum(&self) -> Option<Shown> {
        let counted: Vec<&Placed> = self.entries.iter().filter(|e| e.counted).collect();
        let first = counted.first()?.count.as_ref()?;
        let mut value: u64 = 0;
        for e in &counted {
            let s = e.count.as_ref()?;
            if s.words != first.words {
                return None;
            }
            value = value.checked_add(s.value)?;
        }
        Some(Shown {
            value,
            words: first.words.clone(),
        })
    }
}

/// The navigation, arranged for one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arranged {
    /// The form.
    pub form: Form,
    /// The groups, in order, "More" last.
    pub groups: Vec<Group>,
    /// The "Go to" box, when the host declares one.
    pub goto: Option<GoTo>,
}

/// Arrange the entries `usable` (the host's, already filtered to what the caller may use) by
/// `arrangement` (the active config's, or the host's own order with [`Form::Bar`] when `None`),
/// with page `page` current and each count's reading in `counts`.
pub fn arrange(
    navigation: &Navigation,
    usable: &[&Entry],
    arrangement: Option<&Arrangement>,
    page: &str,
    counts: &BTreeMap<String, Option<u64>>,
) -> Arranged {
    let place = |e: &Entry| Placed {
        name: e.name.clone(),
        label: e.label.clone(),
        href: e.href.clone(),
        current: e.current_on(page),
        counted: e.count.is_some(),
        words: e.count.as_ref().map(|c| c.words.clone()),
        count: e.count.as_ref().and_then(|c| {
            counts.get(&e.name).copied().flatten().map(|value| Shown {
                value,
                words: c.words.clone(),
            })
        }),
    };
    let find = |name: &str| usable.iter().find(|e| e.name == name).copied();
    let mut groups: Vec<Group> = Vec::new();
    let form = arrangement.map(|a| a.form).unwrap_or_default();
    match arrangement {
        None => {
            for (name, label) in &navigation.groups {
                groups.push(Group {
                    name: name.clone(),
                    label: label.clone(),
                    entries: usable
                        .iter()
                        .filter(|e| &e.group == name)
                        .map(|e| place(e))
                        .collect(),
                });
            }
        }
        Some(a) => {
            let mut named = Vec::new();
            for g in &a.groups {
                let label = g
                    .label
                    .clone()
                    .unwrap_or_else(|| navigation.group_label(&g.name));
                let entries = g
                    .entries
                    .iter()
                    .inspect(|e| named.push(e.name.clone()))
                    .filter_map(|e| find(&e.name))
                    .map(place)
                    .collect();
                groups.push(Group {
                    name: g.name.clone(),
                    label,
                    entries,
                });
            }
            // No page is lost: what the config does not name goes in a last group.
            let more: Vec<Placed> = usable
                .iter()
                .filter(|e| !named.contains(&e.name))
                .map(|e| place(e))
                .collect();
            groups.push(Group {
                name: MORE.into(),
                label: MORE_LABEL.into(),
                entries: more,
            });
        }
    }
    groups.retain(|g| !g.entries.is_empty());
    Arranged {
        form,
        groups,
        goto: navigation.goto.clone(),
    }
}

impl Arranged {
    /// As JSON: what `urn:iki:ui:navigation:arranged:page:{p}` answers.
    pub fn json(&self, page: &str) -> serde_json::Value {
        let shown = |s: &Option<Shown>| {
            s.as_ref()
                .map(|s| serde_json::json!({"value": s.value, "words": s.words}))
        };
        serde_json::json!({
            "@id": format!("{ARRANGED}{page}"),
            "form": self.form.word(),
            "label": LANDMARK,
            "groups": self.groups.iter().map(|g| serde_json::json!({
                "name": g.name,
                "label": g.label,
                "current": g.current(),
                "sum": shown(&g.sum()),
                "entries": g.entries.iter().map(|e| serde_json::json!({
                    "@id": format!("{ENTRY}{}", e.name),
                    "name": e.name,
                    "label": e.label,
                    "href": e.href,
                    "current": e.current,
                    "count": shown(&e.count),
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "goto": self.goto.as_ref().map(|g| serde_json::json!({"label": g.label, "action": g.action, "field": g.field})),
        })
    }

    /// As the markup the shell splices: ONE navigation landmark named "Pages", each group a
    /// list named by its label, the forms' stylesheet linked first. No script, no style text.
    pub fn html(&self) -> String {
        let mut out = format!(
            "<link rel=\"stylesheet\" href=\"{CSS_HREF}\">\n<nav class=\"ui-nav ui-nav-{}\" aria-label=\"{LANDMARK}\">\n",
            self.form.word()
        );
        match self.form {
            Form::Bar => {
                out.push_str("<div class=\"ui-nav-groups\">\n");
                for g in &self.groups {
                    group_html(&mut out, g, &g.entries, true);
                }
                out.push_str("</div>\n");
            }
            Form::Board => {
                let tiles: Vec<&Placed> = self
                    .groups
                    .iter()
                    .flat_map(|g| g.entries.iter())
                    .filter(|e| e.counted)
                    .collect();
                if !tiles.is_empty() {
                    out.push_str(
                        "<ul class=\"ui-nav-tiles\" role=\"list\" aria-label=\"Counts\">\n",
                    );
                    for e in tiles {
                        out.push_str("<li>");
                        link_html(&mut out, e, "ui-nav-tile");
                        out.push_str("</li>\n");
                    }
                    out.push_str("</ul>\n");
                }
                out.push_str("<div class=\"ui-nav-groups\">\n");
                for g in &self.groups {
                    let rest: Vec<Placed> =
                        g.entries.iter().filter(|e| !e.counted).cloned().collect();
                    if !rest.is_empty() {
                        group_html(&mut out, g, &rest, false);
                    }
                }
                out.push_str("</div>\n");
            }
            Form::Rail => {
                out.push_str("<details class=\"ui-nav-pages\">\n<summary>");
                out.push_str(LANDMARK);
                let sums: Vec<String> = sums(&self.groups)
                    .into_iter()
                    .filter(|s| s.value > 0)
                    .map(|s| format!("{} {}", s.value, html_text(&s.words)))
                    .collect();
                if !sums.is_empty() {
                    out.push_str(&format!(
                        "<span class=\"ui-nav-summary-count\">: {}</span>",
                        sums.join(", ")
                    ));
                }
                out.push_str("</summary>\n");
                goto_html(&mut out, self.goto.as_ref());
                for g in &self.groups {
                    group_html(&mut out, g, &g.entries, true);
                }
                out.push_str("</details>\n");
            }
            Form::Place => {
                out.push_str("<ul class=\"ui-nav-places\" role=\"list\" aria-label=\"Places\">\n");
                for g in &self.groups {
                    let first = &g.entries[0];
                    let current = if g.current() {
                        " aria-current=\"true\""
                    } else {
                        ""
                    };
                    out.push_str(&format!(
                        "<li><a class=\"ui-nav-place\" href=\"{}\"{current}><span class=\"ui-nav-text\">{}</span>",
                        attr(safe_href(&first.href).unwrap_or("#")),
                        html_text(&g.label)
                    ));
                    if let Some(s) = g.sum() {
                        count_html(&mut out, &s);
                    }
                    out.push_str("</a></li>\n");
                }
                out.push_str("</ul>\n");
                if let Some(g) = self.groups.iter().find(|g| g.current()) {
                    group_html(&mut out, g, &g.entries, true);
                }
                goto_html(&mut out, self.goto.as_ref());
            }
        }
        out.push_str("</nav>");
        out
    }
}

/// The sum of each meaning's counts across `groups`, in first-seen order. A meaning one of
/// whose counts could not be read, or whose sum overflows, is left out.
fn sums(groups: &[Group]) -> Vec<Shown> {
    // (words, the sum so far, or None once a count of these words is unreadable or overflows)
    let mut out: Vec<(String, Option<u64>)> = Vec::new();
    for e in groups.iter().flat_map(|g| g.entries.iter()) {
        let Some(words) = e.words.as_ref() else {
            continue;
        };
        let read = e.count.as_ref().map(|s| s.value);
        match out.iter_mut().find(|(w, _)| w == words) {
            Some((_, sum)) => *sum = sum.zip(read).and_then(|(a, b)| a.checked_add(b)),
            None => out.push((words.clone(), read)),
        }
    }
    out.into_iter()
        .filter_map(|(words, value)| value.map(|value| Shown { value, words }))
        .collect()
}

fn count_html(out: &mut String, s: &Shown) {
    out.push_str(&format!(
        " <span class=\"ui-nav-count\"><span class=\"ui-nav-number\">{}</span> {}</span>",
        s.value,
        html_text(&s.words)
    ));
}

fn link_html(out: &mut String, e: &Placed, class: &str) {
    let current = if e.current {
        " aria-current=\"page\""
    } else {
        ""
    };
    out.push_str(&format!(
        "<a class=\"{class}\" href=\"{}\"{current}><span class=\"ui-nav-text\">{}</span>",
        attr(safe_href(&e.href).unwrap_or("#")),
        html_text(&e.label)
    ));
    if let Some(s) = &e.count {
        count_html(out, s);
    }
    out.push_str("</a>");
}

fn group_html(out: &mut String, g: &Group, entries: &[Placed], counts: bool) {
    let id = format!("ui-nav-group-{}", g.name);
    out.push_str(&format!(
        "<div class=\"ui-nav-group\"><span class=\"ui-nav-label\" id=\"{id}\">{}</span>\n<ul role=\"list\" aria-labelledby=\"{id}\">\n",
        html_text(&g.label)
    ));
    for e in entries {
        out.push_str("<li>");
        if counts {
            link_html(out, e, "ui-nav-link");
        } else {
            let plain = Placed {
                count: None,
                ..e.clone()
            };
            link_html(out, &plain, "ui-nav-link");
        }
        out.push_str("</li>\n");
    }
    out.push_str("</ul></div>\n");
}

fn goto_html(out: &mut String, goto: Option<&GoTo>) {
    let Some(g) = goto else {
        return;
    };
    out.push_str(&format!(
        "<form class=\"ui-nav-goto\" role=\"search\" method=\"get\" action=\"{}\"><label for=\"ui-nav-goto-field\">{}</label> <input id=\"ui-nav-goto-field\" type=\"search\" name=\"{}\" autocomplete=\"off\"> <button type=\"submit\">Go</button></form>\n",
        attr(safe_href(&g.action).unwrap_or("#")),
        html_text(&g.label),
        attr(&g.field),
    ));
}

// --- the host's space ----------------------------------------------------------------------

/// Read entry `e`'s count under the caller's capability: a whole number, or `None` for any
/// refusal or any answer that is not one. The read is this answer's dependency either way.
async fn read_count(inv: &Invocation<'_>, count: &Count) -> Option<u64> {
    let iri = Iri::parse(count.resource.clone()).ok()?;
    let rep = inv.issue(Request::new(Verb::Source, iri)).await.ok()?;
    let text = std::str::from_utf8(&rep.bytes).ok()?.trim();
    match serde_json::from_str::<serde_json::Value>(text).ok()? {
        serde_json::Value::Number(n) => n.as_u64(),
        _ => None,
    }
}

/// The navigation for `inv`, arranged for `page`: the host's entries the caller may use, in the
/// active config's arrangement (from `configs`, when the host has ui-configs), counts read.
pub async fn arranged(
    inv: &Invocation<'_>,
    navigation: &Navigation,
    configs: Option<&Configs>,
    page: &str,
) -> Arranged {
    let usable: Vec<&Entry> = navigation
        .entries
        .iter()
        .filter(|e| e.usable(inv))
        .collect();
    let arrangement = match configs {
        Some(c) => c.arrangement(inv).await,
        None => None,
    };
    let mut counts = BTreeMap::new();
    for e in &usable {
        if let Some(c) = &e.count {
            counts.insert(e.name.clone(), read_count(inv, c).await);
        }
    }
    arrange(navigation, &usable, arrangement.as_ref(), page, &counts)
}

#[derive(Clone)]
enum Kind {
    Listing,
    Entry,
    Arranged,
    Html,
}

fn endpoint(
    id: &'static str,
    navigation: Arc<Navigation>,
    configs: Option<Configs>,
    kind: Kind,
) -> AsyncFnEndpoint {
    let page_arg = || {
        ArgSpec::new("page")
            .summary("the page family's page name that is current")
            .class(XSD_STRING)
            .binding()
    };
    let description = match kind {
        Kind::Listing => Description::new(id)
            .title("The navigation")
            .summary("The host's navigation entries the caller may use, in its groups and order, as JSON.")
            .output(JSON),
        Kind::Entry => Description::new(id)
            .title("A navigation entry")
            .summary("One navigation entry the caller may use: label, href, group and its count, as JSON.")
            .input(ArgSpec::new("e").summary("the entry").class(XSD_STRING).binding())
            .output(JSON),
        Kind::Arranged => Description::new(id)
            .title("The navigation, arranged")
            .summary("The host's entries the caller may use, in the active ui-config's arrangement, with the page current and the counts read, as JSON.")
            .input(page_arg())
            .output(JSON),
        Kind::Html => Description::new(id)
            .title("The navigation, arranged, as markup")
            .summary("The arranged navigation as one navigation landmark named Pages, in the active ui-config's form.")
            .input(page_arg())
            .output(HTML_TYPE),
    }
    .verb(Verb::Source)
    .verb(Verb::Meta);
    AsyncFnEndpoint::new(id, move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        let navigation = navigation.clone();
        let configs = configs.clone();
        let kind = kind.clone();
        Box::pin(async move {
            let json = |v: serde_json::Value| {
                serde_json::to_vec(&v)
                    .map(|b| Representation::new(ReprType::new(JSON), b).cacheable())
                    .map_err(|e| Error::Endpoint(e.to_string()))
            };
            match kind {
                Kind::Listing => {
                    let groups: Vec<serde_json::Value> = navigation
                        .groups
                        .iter()
                        .filter_map(|(name, label)| {
                            let entries: Vec<serde_json::Value> = navigation
                                .entries
                                .iter()
                                .filter(|e| &e.group == name && e.usable(inv))
                                .map(|e| e.json(label))
                                .collect();
                            (!entries.is_empty()).then(|| {
                                serde_json::json!({"name": name, "label": label, "entries": entries})
                            })
                        })
                        .collect();
                    json(serde_json::json!({
                        "@id": NAVIGATION,
                        "groups": groups,
                        "goto": navigation.goto.as_ref().map(|g| serde_json::json!({"label": g.label, "action": g.action, "field": g.field})),
                    }))
                }
                Kind::Entry => {
                    let name = inv.bindings.get("e").unwrap_or_default();
                    let entry = navigation
                        .entries
                        .iter()
                        .find(|e| e.name == name && e.usable(inv))
                        .ok_or_else(|| Error::NotFound(format!("{ENTRY}{name}")))?;
                    json(entry.json(&navigation.group_label(&entry.group)))
                }
                Kind::Arranged | Kind::Html => {
                    let page = inv.bindings.get("page").unwrap_or_default().to_string();
                    let arranged = arranged(inv, &navigation, configs.as_ref(), &page).await;
                    if matches!(kind, Kind::Arranged) {
                        json(arranged.json(&page))
                    } else {
                        Ok(Representation::new(
                            ReprType::new(HTML_TYPE),
                            arranged.html().into_bytes(),
                        )
                        .cacheable())
                    }
                }
            }
        })
    })
    .with_description(description)
}

/// The host's navigation names: the listing, each entry, the arranged navigation for a page as
/// JSON and as markup, under the active config of `configs` when the host has ui-configs. A
/// host places it ahead of [`crate::space`]; a family shows it with
/// [`crate::Pages::navigation`].
pub fn space(navigation: Navigation, configs: Option<Configs>) -> EndpointSpace {
    let navigation = Arc::new(navigation);
    let t = |s: String| UriTemplate::parse(s).expect("a template");
    EndpointSpace::new()
        .bind(
            Exact::new(NAVIGATION),
            endpoint(
                "ui-navigation",
                navigation.clone(),
                configs.clone(),
                Kind::Listing,
            ),
        )
        .bind(
            t(format!("{ENTRY}{{e}}")),
            endpoint(
                "ui-navigation-entry",
                navigation.clone(),
                configs.clone(),
                Kind::Entry,
            ),
        )
        .bind(
            t(format!("{ARRANGED}{{page}}")),
            endpoint(
                "ui-navigation-arranged",
                navigation.clone(),
                configs.clone(),
                Kind::Arranged,
            ),
        )
        .bind(
            t(format!("{HTML}{{page}}")),
            endpoint("ui-navigation-html", navigation, configs, Kind::Html),
        )
}

/// `{FAMILY}{family}:page:{page}`, for ANY family: the family's own navigation at
/// `{OVERRIDE}{family}:page:{page}` when it binds one ([`crate::Pages::navigation`]), else
/// nothing. As the theme chooser's, the fallback is taken only on the override's own NotFound
/// or Unresolved; anything else passes through.
pub(crate) fn family_endpoint() -> AsyncFnEndpoint {
    let id = "ui-navigation-family";
    AsyncFnEndpoint::new(id, |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let family = inv.bindings.get("family").unwrap_or_default();
            let page = inv.bindings.get("page").unwrap_or_default();
            let own = Iri::parse(format!("{OVERRIDE}{family}:page:{page}"))
                .map_err(|e| Error::NotFound(e.to_string()))?;
            let bytes = match inv.issue(Request::new(Verb::Source, own)).await {
                Ok(rep) => rep.bytes,
                Err(Error::NotFound(_)) | Err(Error::Unresolved(_)) => Vec::new(),
                Err(other) => return Err(other),
            };
            Ok(Representation::new(ReprType::new(HTML_TYPE), bytes).cacheable())
        })
    })
    .with_description(
        Description::new(id)
            .title("A page family's navigation")
            .summary(
                "What the shell splices after <header>: the family's navigation at \
                 urn:iki:ui:navigation-override:{family}:page:{page} when it turned navigation \
                 on, else nothing.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                ArgSpec::new("family")
                    .summary("the page family")
                    .class(XSD_STRING)
                    .binding(),
            )
            .input(
                ArgSpec::new("page")
                    .summary("the page's name")
                    .class(XSD_STRING)
                    .binding(),
            )
            .output(HTML_TYPE),
    )
}

/// `{OVERRIDE}{family}:page:{page}` for a family that turned navigation on: the arranged
/// navigation's markup for the page.
pub(crate) fn override_endpoint(family: &str) -> AsyncFnEndpoint {
    let id = format!("ui-navigation-{family}");
    AsyncFnEndpoint::new(id.clone(), |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let page = inv.bindings.get("page").unwrap_or_default();
            let iri =
                Iri::parse(format!("{HTML}{page}")).map_err(|e| Error::NotFound(e.to_string()))?;
            match inv.issue(Request::new(Verb::Source, iri)).await {
                Ok(rep) => Ok(Representation::new(ReprType::new(HTML_TYPE), rep.bytes).cacheable()),
                // A host that turned navigation on but binds none draws none: never a broken page.
                Err(Error::NotFound(_)) | Err(Error::Unresolved(_)) => {
                    Ok(Representation::new(ReprType::new(HTML_TYPE), Vec::new()).cacheable())
                }
                Err(other) => Err(other),
            }
        })
    })
    .with_description(
        Description::new(id.as_str())
            .title("A page family's navigation, turned on")
            .summary(format!(
                "The `{family}` family's pages show the host's navigation, arranged by the active ui-config."
            ))
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                ArgSpec::new("page")
                    .summary("the page's name")
                    .class(XSD_STRING)
                    .binding(),
            )
            .output(HTML_TYPE),
    )
}
