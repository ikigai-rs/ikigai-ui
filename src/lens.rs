//! Lenses (ledger #3518, stage 1 of #3517): what a view of a resource shows is driven by a
//! read-only SPARQL query, rendered by a NAMED TEMPLATE.
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:lens:name:{lens}` | data (a module's or host's) | the lens, [`Lens`] as JSON: its query IRI, renderer, focus variable, bound, legend |
//! | `urn:iki:ui:lens:name:{lens}:query` | data (a module's or host's) | the lens's query, SPARQL text, its default query IRI |
//! | `urn:iki:ui:lens:prepare` | transreptor | a query (`content`, [`QUERY`]) to its prepared form, [`PREPARED`]: its words read, checked read-only, every SERVICE resolved to an IRI ([`prepare`]); pure, so the same text is prepared once |
//! | `urn:iki:ui:lens:name:{lens}:prepared` | data | the lens's query source prepared by `urn:iki:ui:lens:prepare` and its SERVICEs checked against the lens's list: CODE AS A RESOURCE, cached and golden-threaded from the source, so an edit to the query (a Sink to it) re-prepares exactly the lenses over it and cuts the results over them (ledger #3530) |
//! | `urn:iki:ui:lens:name:{lens}:focus:{iri}` | data | the lens's result for `{iri}`: the lens's PREPARED query ([`Prepared`]), `{iri}` bound to the focus variable as a TERM through `urn:sparql:*`'s `bindings=` (never spliced), run under the CALLER's capability |
//! | `urn:iki:ui:lens:type:{class}` | data (a module's or host's) | a JSON list of lens names for a type |
//! | `urn:iki:ui:lens:instance:{iri}` | data (a host's) | a JSON list of lens names for one resource |
//! | `urn:iki:ui:lens:dataset` | data (a host's) | a JSON list of lens names for the whole dataset |
//! | `urn:iki:ui:lens:resource:{iri}` | data | `{iri}`'s lenses in precedence: instance, dataset, each type, then `graph` ([`precedence`]) |
//! | `urn:iki:ui:renderer:name:{name}` | data | a renderer, a model template: `graph`, `table`, `list`, `thread`, `board`, `tree`, `timeline` (ledger #3519), `map` (ledger #3887, [`crate::map`]), `violations` and `split` (ledger #3521) are compiled in; a host's binding of the same name, placed first, wins. `construct` is no template and is never read here ([`CONSTRUCT`]) |
//! | `urn:iki:ui:view:lens:{lens}:resource:{iri}` | data | the lensed view: the legend, a radio chooser among `{iri}`'s lenses, the renderer filled with the result |
//! | `urn:iki:ui:lens:title:lens:{lens}:resource:{iri}` | text | a lensed page's title: the legend and the resource; a family with [`crate::Pages::lenses`] serves `{base}page:lens:{lens}:resource:{iri}` in the shell, at the door's `/lens/name/{lens}/resource/{iri}` ([`html_href`]) |
//! | `urn:iki:ui:lens:report:{graph}` | data | `{graph}`'s SHACL validation report, Turtle: `urn:shacl:validate` over `{graph}` (as Turtle, read through `urn:sparql:construct`) against `urn:iki:ui:lens:shapes:{graph}` (a host's binding), every read under the CALLER's capability; a lens joins it to the data by naming it in `graphs` (ledger #3521) |
//! | `urn:iki:ui:lens:readout:name:{readout}`, `…:name:{readout}:subject:{iri}` | data, live | a kernel readout's Turtle face as a source a lens names in `graphs` (ledger #4775): `urn:kernel:{readout}` read `as=text/turtle`, `{iri}` passed as the one argument that readout declares (`thread` for `dependents`, `target` for `explain`), issued through the invocation so the CALLER's capability decides; never cached ([`READOUTS`]) |
//! | `urn:iki:ui:lens:turtle:{iri}` | data | any resource's Turtle face as a source a lens names in `graphs` (ledger #5647): `{iri}` read `as=text/turtle`, issued through the invocation so the CALLER's capability decides, its answer kept with the resource's own expiry (cached when it is, live when it is); an answer in any other type is refused, never loaded as Turtle, and so is a name under this prefix ([`TURTLE`]) |
//! | `urn:iki:ui:lens:shapes:{graph}` | data (a host's) | the SHACL shapes `{graph}` is held to, Turtle |
//! | `urn:iki:ui:lens:inferred:{graph}` | data | what OWL 2 RL derives from `{graph}` and `{graph}` does not assert: `urn:reason:inferred` over it, Turtle, under the CALLER's capability (ledger #3521) |
//! | `urn:iki:ui:lens:name:{lens}:action:extend`, `:action:connect` | data / Sink | configured by the lens's `actions` map: a fixed graph, generated forms, the caller's narrow graph-write capability, SHACL pre-flight when shapes exist ([`actions`]) |
//! | `urn:iki:ui:lens:name:operations` | composition descriptor | capability-scoped operations over a request-local personal `dropped` set; its view is an ordinary screen of linked values and generated forms ([`actions::Dropped`]) |
//! | `urn:iki:ui:lens:operation:{iri}` | Sink | validates submitted form values through `urn:kernel:validate` before invoking `{iri}` under the caller's capability |
//! | `urn:iki:ui:home` | data (a host's) | the home mapping, a JSON prefix table `[{"prefix", "href"}]`, longest prefix wins |
//! | `urn:iki:ui:home:resource:{iri}` | data | where `{iri}` links: its home by the table, else its own view ([`crate::view::href`]) |
//!
//! **A lensed view issued in a named context** (ledger #3943, [`crate::context`]) reads the
//! context in force: its as-of instant bound as an `xsd:dateTime` TERM to the variable the
//! lens declares in `as-of` (a lens that declares none refuses an as-of context in words, and
//! runs nothing, rather than show the present), its query read under the caller's capability
//! attenuated to the context's scopes, over the lens's graphs in the context's corpus.
//!
//! **A lens query is read-only.** SELECT, CONSTRUCT or ASK, nothing else; an UPDATE keyword
//! anywhere, or a SERVICE the lens does not list in `services`, is refused as
//! `InvalidArgument` before anything runs. The store's time and answer budgets apply as for any
//! caller. A [`Large`] rule can switch templates on the authorized answer before expansion.
//! A row or node limit raises the read window to at least that limit, leaving the display
//! bound unchanged. Otherwise graph/table/list ask for `bound + 1` rows. Structured renderers
//! ask for [`MAX_BOUND`] + 1 rows. The extra row detects an incomplete window, said
//! in words. Counts and thread endpoints describe that window. A query's own LIMIT still holds.
//!
//! **One graph per row** ([`PerRow`]): an ordinary SELECT lens supplies an ordered set of
//! rows including a graph IRI column. The per-row SELECT runs concurrently over the first
//! `bound` graphs (at most [`MAX_ROW_GRAPHS`], even for structured renderers). Each row keeps
//! its place and gains the bindings from at most one match. The overflow row is never queried.
//!
//! **An empty answer** can have its own sentence ([`Lens::empty`]). The view fills it as
//! plain text from the context of a successful query with no rows or constructed nodes.
//!
//! **A withheld result is said in words.** When the caller may not read what the lens reads, the
//! lensed view says so in a `text`, never an empty renderer.
//!
//! **Templates repeat, boundedly.** A renderer is a model tree with data constructs beside
//! ordinary nodes, all data, nothing code ([`expand`]):
//!
//! - `{"repeat": "rows", "each": T}` — `T` once per result row, at most the lens's bound;
//!   with `"group": "v"`, once per distinct value of `?v` (first-seen order), and inside it
//!   `{"repeat": "group", "each": T}` repeats over that group's rows;
//! - `{"repeat": "vars", "each": T}` — once per projected variable (`{?var}` is its name);
//!   `{"repeat": "cells", "each": T}` — once per variable of the current row (`{?value}`);
//! - `{"repeat": "edges", "each": T}` — once per edge of a CONSTRUCT's result graph (`{?from}`,
//!   `{?edge}`, `{?to}`, as labels), every one, within the scene's [`crate::scene::MAX_EDGES`];
//! - `{"past": "words"}` — a `text` only when the result had more rows than the bound: what the
//!   renderer does past its bound is to show the first `bound` rows and say so.
//!
//! A `hint` whose value fills to nothing is dropped, so a row's own `?role` (`danger`,
//! `asserted`, `derived`) marks it through [`crate::model::ROLE`] only when the query says so: the
//! QUERY decides what is marked, the renderer only where the mark goes.
//!
//! **Structured templates (stage 2, ledger #3519)** use these additional data operations:
//! - A rows repeat's `distinct: "v"` keeps the first row per value; `order: "v"` orders it.
//!   With `day: "v"`, order is chronological (RFC 3339 offsets honored), `?day` is the UTC
//!   date, and invalid/unbound dates form Undated. `window: true` allows a repeat over the
//!   answer window, still capped at [`MAX_BOUND`].
//! - A grouped repeat carries `?groupCount` and `?pages`; a group repeat with `page: true`
//!   uses the board's one-based page, at most `bound` rows per column. `{page}` names it.
//! - `{"hierarchy": "parent", "id": "item", "each": T}` nests node template `T` by
//!   identity/parent, supplies `?count` (unique descendants), and stops at `bound` nodes or
//!   16 levels with words. Missing parents start roots; disconnected cycles stay visible.
//!   With `collapse: true`, a thread past `bound` keeps its root and first/last replies by
//!   `?time`, plus its reply count. Participants and full linked selection are separate lists.
//!
//! `{"when":"v","each":...}` includes its template only when the row binds `?v`.
//!
//! **Linked selection (ledger #3942).** A lensed screen's request-local `selected=` is a SET of
//! IRIs ([`selected_set`]: space-separated, at most [`MAX_SELECTED`], each an RDF IRI). The
//! expansion marks what holds one, in every renderer, the host's included, without the template
//! saying so: a `link` whose `href` is `{home:?v}` or `{lens:name:?v}` and whose `?v` is selected
//! says "(selected)" after its label ([`model::SELECTED_WORDS`]) and carries
//! [`model::SELECTED`]; so does each row instance (`repeat: rows` without `group`, `repeat:
//! group`, and a hierarchy's node) whose row binds one. The focus is never marked (the view is
//! about it). A `construct` lens's node whose `href` is a selected IRI's home link is marked
//! the same way, with the list item or table row that holds it. The view then says how many of
//! the selection it holds (the focus and what it renders marked: a board's other pages are not
//! counted), as a `text` carrying [`HOLDS`]. The words carry the selection; the hint only
//! repeats it, so color never does. A workspace gives each lensed pane only the IRIs of the
//! roles it follows ([`crate::workspace::content`]). A request's set is sorted when it is folded
//! into its screen ([`fold`]), so one set is one cache entry. The vocabulary gestures' first
//! term is one IRI, filled from the set only when it holds exactly one.
//!
//! In any string, `{?v}` is the row's value of `?v`, `{home:?v}` its home link,
//! `{geo:?v}` its coordinates in words ([`crate::map::describe`]),
//! and `{lens:name:?v}` a link to the named lens for the row's IRI. The lens supplies
//! `{lens}`, `{legend}`, `{focus}`, `{bound}`, and `{shown}`.
//!
//! **The `graph` renderer draws the lens's own result** (ledger #3532). A CONSTRUCT lens's
//! result is its graph as JSON-LD; its rows are the graph's nodes (`?node`, `?label`, by label)
//! and its edges are the graph's. The renderer's scene is
//! `urn:iki:ui:scene:graph:urn:iki:ui:lens:name:{lens}:focus:{iri}`, the scene of that result
//! ([`crate::scene`]), laid out by the seeded layout and cached, golden-threaded from the
//! result; the selection beside it is the same nodes as links, and its replacement a table of
//! every edge. A SELECT lens drawn as a graph is its `?node`s, with no edges. A `link` whose value is not an IRI is its text.
//! A bound past [`MAX_BOUND`], or an expansion past [`crate::element::MAX_NODES`] nodes, is
//! refused, never unbounded.
//!
//! **A `construct` lens builds the model itself** (ledger #3520, stage 3 of #3517). Its renderer
//! is [`CONSTRUCT`], no template: its query is a CONSTRUCT (anything else is refused before it
//! runs) whose graph IS the UI model in the model's own vocabulary ([`model::CONTEXT`]): each
//! node `a urn:iki:ui:kind:name:{kind}` (a core kind), its properties
//! `urn:iki:ui:property:name:{p}` (one value each; an xsd integer is a number, an xsd boolean a
//! boolean), its children [`CHILD`] in [`ORDER`] (an integer, then IRI), its [`REPLACEMENT`].
//! [`frame`] frames it to the model's JSON by that context: one root, each other node one
//! parent's child, no cycle, no other predicate. The result is then bounded and validated by
//! [`model::parse`] exactly as any screen is, so a lens cannot construct what a screen could
//! not contain: a fault refuses the view as `InvalidArgument`. A `href` written as an IRI (not a
//! literal) links through the home mapping, so every rendered resource keeps its IRI. Its
//! bound is the most nodes it constructs; past it, a constructed model is shown whole or not at
//! all, so nothing of it is shown and the view says so. The example is `contact-dashboard`, a
//! small dashboard of counts over the contact graph.

pub mod actions;
mod large;
pub use large::Large;
mod per_row;
pub use per_row::{PerRow, MAX_ROW_GRAPHS};

use std::collections::BTreeMap;

use ikigai_core::{
    ArgRef, AsyncFnEndpoint, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation,
    InvokeFuture, Iri, ReprType, Representation, Request, Verb,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::context;
use crate::echo::echo;
use crate::model::{self, Node};

/// A lens, by name.
pub const NAME: &str = "urn:iki:ui:lens:name:";
/// A type's lens names.
pub const TYPE: &str = "urn:iki:ui:lens:type:";
/// One resource's own lens names.
pub const INSTANCE: &str = "urn:iki:ui:lens:instance:";
/// The dataset's lens names.
pub const DATASET: &str = "urn:iki:ui:lens:dataset";
/// A resource's lenses, in precedence.
pub const RESOURCE: &str = "urn:iki:ui:lens:resource:";
/// A renderer, by name.
pub const RENDERER: &str = "urn:iki:ui:renderer:name:";
/// The lensed view.
pub const VIEW: &str = "urn:iki:ui:view:lens:";
/// The home mapping's prefix table.
pub const HOME_TABLE: &str = "urn:iki:ui:home";
/// A resource's home.
pub const HOME: &str = "urn:iki:ui:home:resource:";
/// The lens every resource has last.
pub const DEFAULT: &str = "graph";
/// A graph's SHACL validation report is this plus the graph's IRI.
pub const REPORT: &str = "urn:iki:ui:lens:report:";
/// A kernel readout as a lens source: `{READOUT}{readout}`, or `{READOUT}{readout}:subject:{iri}`.
pub const READOUT: &str = "urn:iki:ui:lens:readout:name:";
/// The kernel readouts [`READOUT`] reads, each with the argument its subject is passed as (none:
/// it takes no subject). `uncached` is not here: it has no Turtle face yet (ledger #4782).
pub const READOUTS: [(&str, Option<&str>); 6] = [
    ("topology", None),
    ("catalog", None),
    ("actions", None),
    ("cache", None),
    ("dependents", Some("thread")),
    ("explain", Some("target")),
];
/// Any resource's Turtle face as a lens source: `{TURTLE}{iri}`, `{iri}` read `as=text/turtle`
/// under the caller's capability, cached or live as `{iri}`'s own answer says.
pub const TURTLE: &str = "urn:iki:ui:lens:turtle:";
/// The shapes a graph is held to (a host's) are this plus the graph's IRI.
pub const SHAPES: &str = "urn:iki:ui:lens:shapes:";
/// What OWL 2 RL derives from a graph, and the graph does not assert, is this plus its IRI.
pub const INFERRED: &str = "urn:iki:ui:lens:inferred:";
/// The largest bound a lens may state.
pub const MAX_BOUND: usize = 1000;
/// The largest lens or query read, in bytes.
pub const MAX_BYTES: usize = 64 * 1024;
/// A lens's prepared query is its name plus this.
pub const PREPARED_SUFFIX: &str = ":prepared";
/// The lens query preparer, a transreptor from [`QUERY`] to [`PREPARED`].
pub const PREPARE: &str = "urn:iki:ui:lens:prepare";
/// A lens query's source media type.
pub const QUERY: &str = "application/sparql-query";
/// A prepared lens query's media type, [`Prepared`] as JSON.
pub const PREPARED: &str = "application/vnd.ikigai.ui.lens-query+json";
/// The SPARQL result media type.
pub const RESULTS: &str = "application/sparql-results+json";
/// A CONSTRUCT lens's result media type: the result graph, as node objects.
pub const GRAPH: &str = "application/ld+json";

/// Demo discussions, work items, concepts and places used by the four structured lenses and
/// the map.
pub const DEMO_GRAPH: &str = "urn:iki:ui:example:graph:lenses";

fn structured(renderer: &str) -> bool {
    matches!(renderer, "thread" | "board" | "tree" | "timeline")
}

const XSD_ANY_URI: &str = "http://www.w3.org/2001/XMLSchema#anyURI";

/// The lens every resource has last, compiled in: its JSON and its query.
pub const DEFAULT_LENS: (&str, &str) = (
    include_str!("../assets/lens/graph.json"),
    include_str!("../assets/lens/graph.rq"),
);

/// Example lenses over the contact graph ([`crate::scene::EXAMPLE_GRAPH`]) and [`DEMO_GRAPH`]:
/// (name, lens, query). Shipped by this crate, which owns that graph; a host places
/// [`examples`].
pub const EXAMPLES: [(&str, &str, &str); 18] = [
    (
        "contact-part",
        include_str!("../assets/lens/contact-part.json"),
        include_str!("../assets/lens/contact-part.rq"),
    ),
    (
        "contact-graph",
        include_str!("../assets/lens/contact-graph.json"),
        include_str!("../assets/lens/contact-graph.rq"),
    ),
    (
        "contact-table",
        include_str!("../assets/lens/contact-table.json"),
        include_str!("../assets/lens/contact-table.rq"),
    ),
    (
        "contact-list",
        include_str!("../assets/lens/contact-list.json"),
        include_str!("../assets/lens/contact-list.rq"),
    ),
    (
        "demo-thread",
        include_str!("../assets/lens/demo-thread.json"),
        include_str!("../assets/lens/demo-thread.rq"),
    ),
    (
        "demo-board",
        include_str!("../assets/lens/demo-board.json"),
        include_str!("../assets/lens/demo-board.rq"),
    ),
    (
        "demo-tree",
        include_str!("../assets/lens/demo-tree.json"),
        include_str!("../assets/lens/demo-tree.rq"),
    ),
    (
        "demo-timeline",
        include_str!("../assets/lens/demo-timeline.json"),
        include_str!("../assets/lens/demo-timeline.rq"),
    ),
    (
        "demo-map",
        include_str!("../assets/lens/demo-map.json"),
        include_str!("../assets/lens/demo-map.rq"),
    ),
    (
        "demo-session",
        include_str!("../assets/lens/demo-session.json"),
        include_str!("../assets/lens/demo-session.rq"),
    ),
    (
        "contact-dashboard",
        include_str!("../assets/lens/contact-dashboard.json"),
        include_str!("../assets/lens/contact-dashboard.rq"),
    ),
    (
        "shacl-violations",
        include_str!("../assets/lens/shacl-violations.json"),
        include_str!("../assets/lens/shacl-violations.rq"),
    ),
    (
        "asserted-vs-derived",
        include_str!("../assets/lens/asserted-vs-derived.json"),
        include_str!("../assets/lens/asserted-vs-derived.rq"),
    ),
    (
        "answer",
        include_str!("../assets/lens/answer.json"),
        include_str!("../assets/lens/answer.rq"),
    ),
    (
        "passage",
        include_str!("../assets/lens/passage.json"),
        include_str!("../assets/lens/passage.rq"),
    ),
    (
        "entity-card",
        include_str!("../assets/lens/entity-card.json"),
        include_str!("../assets/lens/entity-card.rq"),
    ),
    (
        "disagreement-list",
        include_str!("../assets/lens/disagreement-list.json"),
        include_str!("../assets/lens/disagreement-list.rq"),
    ),
    (
        "entity-neighborhood",
        include_str!("../assets/lens/entity-neighborhood.json"),
        include_str!("../assets/lens/entity-neighborhood.rq"),
    ),
];

/// The shapes the example lens `shacl-violations` holds the contact graph to, Turtle, at
/// `urn:iki:ui:lens:shapes:urn:iki:ui:example:graph:contact`.
pub const EXAMPLE_SHAPES: &str = include_str!("../assets/lens/contact-shapes.ttl");

/// The example log segment `asserted-vs-derived` is shown on: two entries, a summary PROV-O
/// records as derived from them, and the axiom OWL 2 RL derives each entry's `prov:Entity` from.
pub const EXAMPLE_LOG: &str = "urn:iki:ui:example:graph:log";
/// [`EXAMPLE_LOG`], JSON-LD.
pub const EXAMPLE_LOG_JSON_LD: &str = include_str!("../assets/lens/log.jsonld");

/// The compiled-in renderers, by name.
pub const RENDERERS: [(&str, &str); 16] = [
    ("graph", include_str!("../assets/renderer/graph.json")),
    ("table", include_str!("../assets/renderer/table.json")),
    ("diff", include_str!("../assets/renderer/diff.json")),
    ("list", include_str!("../assets/renderer/list.json")),
    ("thread", include_str!("../assets/renderer/thread.json")),
    ("board", include_str!("../assets/renderer/board.json")),
    ("tree", include_str!("../assets/renderer/tree.json")),
    ("timeline", include_str!("../assets/renderer/timeline.json")),
    ("map", include_str!("../assets/renderer/map.json")),
    ("session", include_str!("../assets/renderer/session.json")),
    (
        "violations",
        include_str!("../assets/renderer/violations.json"),
    ),
    ("split", include_str!("../assets/renderer/split.json")),
    ("answer", include_str!("../assets/renderer/answer.json")),
    ("passage", include_str!("../assets/renderer/passage.json")),
    (
        "entity-card",
        include_str!("../assets/renderer/entity-card.json"),
    ),
    (
        "disagreement-list",
        include_str!("../assets/renderer/disagreement-list.json"),
    ),
];

/// A lens's data.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lens {
    /// Its query's IRI; `{lens}:query` when absent.
    #[serde(default)]
    pub query: Option<String>,
    /// The renderer's name, `urn:iki:ui:renderer:name:{renderer}`.
    pub renderer: String,
    /// An optional second template for large answers. See [`Large`].
    #[serde(default)]
    pub large: Option<Large>,
    /// The variable the resource is bound to.
    #[serde(default = "focus")]
    pub focus: String,
    /// The most rows it renders.
    pub bound: usize,
    /// What it shows, in words.
    pub legend: String,
    /// Plain text for a successful empty answer. Slots are `{lens}`, `{legend}`, `{focus}`,
    /// `{context}` (the context label), `{as-of}` and `{facet:name}` (a chosen value).
    /// If a value is absent, the view keeps its usual empty sentence.
    #[serde(default)]
    pub empty: Option<String>,
    /// The graphs it queries (`urn:sparql:*`'s `graph=`).
    #[serde(default)]
    pub graphs: Vec<String>,
    /// One graph per displayed row of another SELECT lens, in place of static graphs.
    #[serde(default, rename = "per-row")]
    pub per_row: Option<PerRow>,
    /// The SERVICE IRIs it may name.
    #[serde(default)]
    pub services: Vec<String>,
    /// Its facets: each a checkbox per allowed value, bound into the query as a term.
    #[serde(default)]
    pub facets: Vec<Facet>,
    /// Named vocabulary gestures (`extend` and `connect`), each fixing its target graph.
    #[serde(default)]
    pub actions: BTreeMap<String, actions::Action>,
    /// The variable its query binds to a context's as-of instant, an `xsd:dateTime` TERM
    /// (ledger #3943). Declared only by a lens whose sources only append; a lens without it
    /// refuses an as-of context ([`crate::context`]).
    #[serde(default, rename = "as-of")]
    pub as_of: Option<String>,
}

/// A facet (ledger #3531): a query parameter `name` whose value, one of `values`, is bound to
/// `?variable` as a TERM through `bindings=`; absent, the variable is unbound.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facet {
    /// The query parameter it reads.
    pub name: String,
    /// What it is, in words.
    pub label: String,
    /// The variable its value binds; `name` when absent.
    #[serde(default)]
    pub variable: Option<String>,
    /// The values it allows.
    pub values: Vec<String>,
    /// `uri` binds an IRI; anything else (the default, `literal`) a plain literal.
    #[serde(default, rename = "type")]
    pub term: Option<String>,
}

impl Facet {
    /// The variable its value binds.
    pub fn variable(&self) -> &str {
        self.variable.as_deref().unwrap_or(&self.name)
    }

    fn term(&self, value: &str) -> Json {
        if self.term.as_deref() == Some("uri") {
            json!({"type": "uri", "value": value})
        } else {
            json!(value)
        }
    }
}

/// The most facets a lens declares, and the most values a facet allows.
pub const MAX_FACETS: usize = 8;
/// The most values one facet allows.
pub const MAX_VALUES: usize = 32;
/// Arguments a lensed view reads that are not facets.
const RESERVED: [&str; 4] = ["lens", "as", "theme", "bindings"];

/// What an open argument set says its other names are where a request's facets are read
/// (ledger #5353): a lens's facets are named in its definition, so no contract can list them.
pub(crate) const FACET_ARGUMENTS: &str = "every other name is a facet of the lens: a name its \
    definition's `facets` lists, its value one of that facet's values (empty chooses none)";

/// `lens`, the lens a lensed screen's form picks instead of the one its name gives.
pub(crate) fn lens_arg() -> ikigai_core::ArgSpec {
    ikigai_core::ArgSpec::new("lens")
        .summary("on a lensed screen, the lens to show instead; with it the request's facets are the selection")
        .class("http://www.w3.org/2001/XMLSchema#string")
        .optional()
}

/// `dropped`, the operations lens's personal dropped set, as its form sends it.
pub(crate) fn dropped_arg() -> ikigai_core::ArgSpec {
    ikigai_core::ArgSpec::new("dropped")
        .summary("the operations lens's dropped set, a JSON array of IRIs and literals")
        .class("http://www.w3.org/2001/XMLSchema#string")
        .optional()
}

/// `selected`, what a lensed screen's gestures fold into its name (an empty value drops it).
pub(crate) fn selected_arg() -> ikigai_core::ArgSpec {
    ikigai_core::ArgSpec::new("selected")
        .summary("on a lensed screen, the selected terms, IRIs separated by spaces")
        .class("http://www.w3.org/2001/XMLSchema#string")
        .optional()
}

/// `target`, a gesture's second term, folded into a lensed screen's name as `selected` is.
pub(crate) fn target_arg() -> ikigai_core::ArgSpec {
    ikigai_core::ArgSpec::new("target")
        .summary("on a lensed screen, a gesture's second term")
        .class(XSD_ANY_URI)
        .optional()
}

/// `page`, the board renderer's column page, as its form sends it (1 to [`MAX_BOUND`]).
pub(crate) fn page_arg() -> ikigai_core::ArgSpec {
    ikigai_core::ArgSpec::new("page")
        .summary("on a board lens, the column page, an integer from 1 to 1000")
        .class("http://www.w3.org/2001/XMLSchema#integer")
        .optional()
}

/// `emits`, the selection role a workspace pane's lensed view emits ([`EMITS`]).
pub(crate) fn emits_arg() -> ikigai_core::ArgSpec {
    ikigai_core::ArgSpec::new(EMITS)
        .summary("on a lensed view, the workspace selection role its result links emit ([a-z0-9-])")
        .class("http://www.w3.org/2001/XMLSchema#string")
        .optional()
}

fn variable_name(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// A facet selection: facet name → its chosen value, in name order.
pub type Selection = BTreeMap<String, String>;

impl Lens {
    /// `get`'s value for each facet, held to its allowed values: one outside them, or a
    /// parameter the lens does not declare, is `InvalidArgument`.
    pub fn select<'a>(
        &self,
        given: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Selection, Error> {
        let mut out = Selection::new();
        for (name, value) in given {
            if RESERVED.contains(&name) {
                continue;
            }
            if name == "page" {
                let page: usize = value
                    .parse()
                    .map_err(|_| refuse("page", "a page is a positive integer"))?;
                if !(1..=MAX_BOUND).contains(&page) {
                    return Err(refuse("page", "a page is in 1..=1000"));
                }
                if self.uses_board() && out.insert(name.into(), page.to_string()).is_some() {
                    return Err(refuse("page", "choose one page"));
                }
                continue;
            }
            let facet = self
                .facets
                .iter()
                .find(|f| f.name == name)
                .ok_or_else(|| refuse(name, format!("the lens has no facet `{name}`")))?;
            if value.is_empty() {
                continue;
            }
            if !facet.values.iter().any(|v| v == value) {
                return Err(refuse(
                    name,
                    format!(
                        "`{value}` is not one of the facet's values ({})",
                        facet.values.join(", ")
                    ),
                ));
            }
            if out.insert(name.to_string(), value.to_string()).is_some() {
                return Err(refuse(name, "a facet binds one term: choose one value"));
            }
        }
        Ok(out)
    }
}

/// The facet arguments of a request, as (name, value).
fn given<'a>(inv: &'a Invocation<'_>) -> Result<Vec<(&'a str, &'a str)>, Error> {
    let mut out = Vec::new();
    for name in crate::args::names(inv) {
        if RESERVED.contains(&name.as_str()) {
            continue;
        }
        out.push((name.as_str(), crate::args::inline_str(inv, name)?));
    }
    Ok(out)
}

fn focus() -> String {
    "focus".into()
}

fn refuse(name: &str, detail: impl std::fmt::Display) -> Error {
    Error::InvalidArgument {
        name: name.into(),
        detail: detail.to_string(),
    }
}

fn iri(s: &str) -> Result<Iri, Error> {
    // The parser's message repeats the code point it stopped at, so it is escaped too.
    Iri::parse(s).map_err(|e| {
        refuse(
            "iri",
            format!("`{}` is not an IRI: {}", echo(s), echo(&e.to_string())),
        )
    })
}

impl Lens {
    /// A bounded lens.
    pub fn parse(bytes: &[u8], lens: &str) -> Result<Self, Error> {
        if bytes.len() > MAX_BYTES {
            return Err(refuse("lens", format!("{lens}: the lens is too large")));
        }
        let l: Self = serde_json::from_slice(bytes)
            .map_err(|e| refuse("lens", format!("{lens}: not a lens: {e}")))?;
        if l.bound == 0 || l.bound > MAX_BOUND {
            return Err(refuse(
                "lens",
                format!("{lens}: its bound {} is not in 1..={MAX_BOUND}", l.bound),
            ));
        }
        if let Some(per_row) = &l.per_row {
            per_row.check(&l)?;
        }
        if let Some(large) = &l.large {
            large.check(lens, &l.renderer)?;
        }
        if let (Some(_), Some(large)) = (&l.per_row, &l.large) {
            large.check_per_row(lens, l.bound)?;
        }
        for (name, action) in &l.actions {
            if !matches!(name.as_str(), "extend" | "connect") {
                return Err(refuse("action", format!("{lens}: unknown gesture {name}")));
            }
            actions::graph_term(&action.graph)?;
        }
        if l.facets.len() > MAX_FACETS {
            return Err(refuse(
                "lens",
                format!("{lens}: more than {MAX_FACETS} facets"),
            ));
        }
        for f in &l.facets {
            if !variable_name(&f.name)
                || !variable_name(f.variable())
                || f.variable() == l.focus
                || RESERVED.contains(&f.name.as_str())
                || matches!(f.name.as_str(), "page" | "selected" | "target" | "dropped")
                || f.values.is_empty()
                || f.values.len() > MAX_VALUES
            {
                return Err(refuse(
                    "lens",
                    format!(
                        "{lens}: facet `{}` needs a name and variable (letters, digits, `_`, not the focus) and 1..={MAX_VALUES} values",
                        f.name
                    ),
                ));
            }
        }
        if !variable_name(&l.focus) {
            return Err(refuse(
                "lens",
                format!("{lens}: `{}` is not a variable", l.focus),
            ));
        }
        if let Some(v) = &l.as_of {
            if !variable_name(v) || *v == l.focus || l.facets.iter().any(|f| f.variable() == v) {
                return Err(refuse(
                    "lens",
                    format!(
                        "{lens}: `as-of` names a variable (letters, digits, `_`), not the focus or a facet's"
                    ),
                ));
            }
        }
        if let Some(template) = &l.empty {
            if template.trim().is_empty() {
                return Err(refuse("lens", format!("{lens}: `empty` needs words")));
            }
            empty_text(template, |key| {
                if matches!(key, "lens" | "legend" | "focus" | "context" | "as-of")
                    || key
                        .strip_prefix("facet:")
                        .is_some_and(|name| l.facets.iter().any(|f| f.name == name))
                {
                    Ok(Some(""))
                } else {
                    Err(refuse(
                        "lens",
                        format!("{lens}: unknown slot `{}` in `empty`", echo(key)),
                    ))
                }
            })?;
        }
        Ok(l)
    }

    /// Only data already in the view can fill the sentence. No reads or row bindings.
    fn empty_node(
        &self,
        name: &str,
        resource: &str,
        context: Option<&context::Context>,
        chosen: &Selection,
    ) -> Result<Node, Error> {
        if let Some(template) = &self.empty {
            let words = empty_text(template, |key| {
                Ok(match key {
                    "lens" => Some(name),
                    "legend" => Some(self.legend.as_str()),
                    "focus" => Some(resource),
                    "context" => context.map(|c| c.label.as_str()),
                    "as-of" => context.and_then(|c| c.as_of.as_deref()),
                    _ => key
                        .strip_prefix("facet:")
                        .and_then(|f| chosen.get(f))
                        .map(String::as_str),
                })
            })?;
            if let Some(words) = words.filter(|s| !s.trim().is_empty()) {
                return Ok(words_node(words));
            }
        }
        let verb = if self.renderer == CONSTRUCT {
            "constructed"
        } else {
            "found"
        };
        Ok(words_node(format!(
            "{}: the query {verb} nothing for {resource}.",
            self.legend
        )))
    }
}

/// Walk the template once. A value is text, never another template. The same walk checks
/// the slots at definition time and fills them only after a successful empty result.
fn empty_text<'a>(
    mut rest: &str,
    mut lookup: impl FnMut(&str) -> Result<Option<&'a str>, Error>,
) -> Result<Option<String>, Error> {
    let mut out = String::new();
    let unbalanced = || refuse("lens", "unmatched brace in `empty`");
    let too_large = || refuse("lens", "the filled `empty` sentence is too large");
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let slot = rest[at..].strip_prefix('{').ok_or_else(unbalanced)?;
        let (key, after) = slot.split_once('}').ok_or_else(unbalanced)?;
        let Some(value) = lookup(key)? else {
            return Ok(None);
        };
        if out.len() + value.len() > MAX_BYTES {
            return Err(too_large());
        }
        out.push_str(value);
        rest = after;
    }
    out.push_str(rest);
    if out.len() > MAX_BYTES {
        return Err(too_large());
    }
    Ok(Some(out))
}

/// A read-only query's form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    /// SELECT.
    Select,
    /// CONSTRUCT.
    Construct,
    /// ASK.
    Ask,
}

impl Form {
    /// Its `urn:sparql:*` endpoint.
    pub fn endpoint(self) -> &'static str {
        match self {
            Form::Select => "urn:sparql:select",
            Form::Construct => "urn:sparql:construct",
            Form::Ask => "urn:sparql:ask",
        }
    }
}

const UPDATE: [&str; 11] = [
    "INSERT", "DELETE", "LOAD", "CLEAR", "CREATE", "DROP", "COPY", "MOVE", "ADD", "WITH", "USING",
];

/// The words of a query, its strings and comments dropped, its IRIs one `<…>` word each.
fn words(q: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = q.chars().peekable();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(std::mem::take(cur));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '#' => {
                flush(&mut cur, &mut out);
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' | '\'' => {
                flush(&mut cur, &mut out);
                let mut escaped = false;
                for d in chars.by_ref() {
                    if escaped {
                        escaped = false;
                    } else if d == '\\' {
                        escaped = true;
                    } else if d == c {
                        break;
                    }
                }
                out.push("\"\"".into());
            }
            '<' if cur.is_empty() => {
                let mut i = String::from("<");
                let mut closed = false;
                while let Some(&d) = chars.peek() {
                    if d.is_whitespace() {
                        break;
                    }
                    chars.next();
                    i.push(d);
                    if d == '>' {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    out.push("<".into());
                    cur = i[1..].to_string();
                } else {
                    out.push(i);
                }
            }
            c if c.is_alphanumeric() || "_:?$-.".contains(c) => cur.push(c),
            _ => {
                flush(&mut cur, &mut out);
                if !c.is_whitespace() {
                    out.push(c.to_string());
                }
            }
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// A lens query, prepared ([`prepare`]): what [`PREPARE`] answers, as [`PREPARED`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prepared {
    /// SELECT, CONSTRUCT or ASK.
    pub form: Form,
    /// The query's text, as written.
    pub query: String,
    /// Every SERVICE it names, resolved to a full IRI (a prefixed name through the query's own
    /// PREFIX), in the order written, each once.
    pub services: Vec<String>,
    /// Whether it states its own LIMIT.
    pub limit: bool,
}

static PREPARED_COUNT: AtomicUsize = AtomicUsize::new(0);

/// How many times [`PREPARE`] has prepared a query in this process: the prepared form is cached
/// and golden-threaded from the query's source, so an unchanged query is prepared once.
pub fn prepared_count() -> usize {
    PREPARED_COUNT.load(Ordering::SeqCst)
}

/// `query` prepared, when it is read-only: SELECT, CONSTRUCT or ASK, no update keyword, every
/// SERVICE naming an IRI (written `<…>` or as a prefixed name the query declares). Anything
/// else is `InvalidArgument`. Which SERVICEs a lens may name is the lens's ([`Prepared::services`]
/// checked against [`Lens::services`]).
pub fn prepare(query: &str) -> Result<Prepared, Error> {
    if query.len() > MAX_BYTES {
        return Err(refuse("query", "the lens query is too large"));
    }
    let w = words(query);
    let mut i = 0;
    let mut form = None;
    let mut prefixes: BTreeMap<String, String> = BTreeMap::new();
    while i < w.len() {
        match w[i].to_ascii_uppercase().as_str() {
            "PREFIX" => {
                if let (Some(p), Some(ns)) = (w.get(i + 1), w.get(i + 2)) {
                    if let Some(ns) = ns.strip_prefix('<').and_then(|n| n.strip_suffix('>')) {
                        prefixes.insert(p.clone(), ns.to_string());
                    }
                }
                i += 3
            }
            "BASE" => i += 2,
            "SELECT" => {
                form = Some(Form::Select);
                break;
            }
            "CONSTRUCT" => {
                form = Some(Form::Construct);
                break;
            }
            "ASK" => {
                form = Some(Form::Ask);
                break;
            }
            other => {
                return Err(refuse(
                    "query",
                    format!("a lens query is SELECT, CONSTRUCT or ASK, not `{other}`"),
                ))
            }
        }
    }
    let form = form.ok_or_else(|| refuse("query", "a lens query is SELECT, CONSTRUCT or ASK"))?;
    let mut services: Vec<String> = Vec::new();
    let mut limit = false;
    for (j, word) in w.iter().enumerate() {
        let up = word.to_ascii_uppercase();
        if UPDATE.contains(&up.as_str()) {
            return Err(refuse(
                "query",
                format!("a lens query is read-only: `{up}` is an update"),
            ));
        }
        if up == "LIMIT" {
            limit = true;
        }
        if up == "SERVICE" {
            let mut k = j + 1;
            if w.get(k).is_some_and(|s| s.eq_ignore_ascii_case("SILENT")) {
                k += 1;
            }
            let named = w.get(k).map(String::as_str).unwrap_or("(none)");
            let resolved =
                if let Some(i) = named.strip_prefix('<').and_then(|n| n.strip_suffix('>')) {
                    Some(i.to_string())
                } else {
                    named.find(':').and_then(|at| {
                        prefixes
                            .get(&named[..=at])
                            .map(|ns| format!("{ns}{}", &named[at + 1..]))
                    })
                };
            let Some(resolved) = resolved else {
                return Err(refuse(
                    "query",
                    format!("SERVICE {named} names no IRI a lens may list"),
                ));
            };
            if !services.contains(&resolved) {
                services.push(resolved);
            }
        }
    }
    Ok(Prepared {
        form,
        query: query.to_string(),
        services,
        limit,
    })
}

impl Prepared {
    /// Its form, when every SERVICE it names is one `allowed` lists; else `InvalidArgument`.
    pub fn check(&self, allowed: &[String]) -> Result<Form, Error> {
        if let Some(s) = self.services.iter().find(|s| !allowed.contains(s)) {
            return Err(refuse(
                "query",
                format!("SERVICE {s} is not one the lens lists"),
            ));
        }
        Ok(self.form)
    }
}

/// `query`'s form when it is read-only ([`prepare`]) and names no SERVICE but those `services`
/// lists. Anything else is `InvalidArgument`.
pub fn read_only(query: &str, services: &[String]) -> Result<Form, Error> {
    prepare(query)?.check(services)
}

/// One result row: variable → value.
pub type Row = BTreeMap<String, String>;

/// A result read: its variables, its rows, whether it was past the bound.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rows {
    /// The projected variables.
    pub vars: Vec<String>,
    /// The rows, at most the bound.
    pub rows: Vec<Row>,
    /// Whether there were more.
    pub past: bool,
}

/// A SPARQL results JSON document as rows, the first `bound` kept.
pub fn rows(bytes: &[u8], bound: usize) -> Result<Rows, Error> {
    let doc: Json = serde_json::from_slice(bytes)
        .map_err(|e| refuse("result", format!("not SPARQL results JSON: {e}")))?;
    result_rows(&doc, bound)
}

fn result_rows(doc: &Json, bound: usize) -> Result<Rows, Error> {
    let vars = doc["head"]["vars"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    if let Some(b) = doc.get("boolean").and_then(Json::as_bool) {
        let mut r = Row::new();
        r.insert("answer".into(), if b { "yes" } else { "no" }.into());
        return Ok(Rows {
            vars: vec!["answer".into()],
            rows: vec![r],
            past: false,
        });
    }
    let all = doc["results"]["bindings"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| refuse("result", "expected SPARQL result bindings or a boolean"))?;
    let past = all.len() > bound;
    let rows = all
        .iter()
        .take(bound)
        .map(|b| {
            b.as_object()
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v["value"].as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    Ok(Rows { vars, rows, past })
}

/// The home mapping: (prefix, href), longest prefix first.
#[derive(Debug, Clone, Default)]
pub struct Home(Vec<(String, String)>);

impl Home {
    /// A prefix table, `[{"prefix": …, "href": …}]`.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let t: Vec<BTreeMap<String, String>> = serde_json::from_slice(bytes)
            .map_err(|e| refuse("home", format!("not a prefix table: {e}")))?;
        let mut v: Vec<(String, String)> = t
            .into_iter()
            .filter_map(|mut e| Some((e.remove("prefix")?, e.remove("href")?)))
            .collect();
        v.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        Ok(Home(v))
    }

    /// Where `iri` links: its home, else its own view. `None` when it is not an IRI.
    pub fn href(&self, iri: &str) -> Option<String> {
        if !iri.contains(':') || Iri::parse(iri).is_err() {
            return None;
        }
        for (prefix, href) in &self.0 {
            if let Some(rest) = iri.strip_prefix(prefix.as_str()) {
                return Some(format!(
                    "{href}{}",
                    crate::view::href(rest).trim_start_matches("/ui/view/resource/")
                ));
            }
        }
        Some(crate::view::href(iri))
    }
}

/// What a template is filled with.
pub struct Fill<'a> {
    /// The lens's name.
    pub lens: &'a str,
    /// The lens's legend.
    pub legend: &'a str,
    /// The resource.
    pub focus: &'a str,
    /// The lens's bound.
    pub bound: usize,
    /// One-based board page (the same page in each column).
    pub page: usize,
    /// The result.
    pub rows: &'a Rows,
    /// The result graph's edges (`?from`, `?edge`, `?to`, as labels): a CONSTRUCT's; a
    /// SELECT names none.
    pub edges: &'a Rows,
    /// The home mapping.
    pub home: &'a Home,
}

/// The request's selection a walk marks (ledger #3942), and the IRIs of it the walk marked:
/// only what is rendered (a board's other pages, a collapsed thread's hidden replies are not).
/// Kept out of [`Fill`], whose fields are all public, so adding it broke no host (0.6.x).
#[derive(Default)]
struct Marks {
    selected: std::collections::BTreeSet<String>,
    focus: String,
    held: std::cell::RefCell<std::collections::BTreeSet<String>>,
}

impl Marks {
    /// Whether `value` is one of the selection's IRIs, and not the focus.
    fn is_selected(&self, value: &str) -> bool {
        value != self.focus && self.selected.contains(value)
    }

    /// Mark `value` held, when it is selected; whether it is.
    fn hold(&self, value: &str) -> bool {
        let yes = self.is_selected(value);
        if yes {
            self.held.borrow_mut().insert(value.to_string());
        }
        yes
    }

    /// Whether a row binds any of the selection's IRIs, each it binds then held.
    fn holds(&self, row: &Row) -> bool {
        let mut any = false;
        for v in row.values() {
            any |= self.hold(v);
        }
        any
    }
}

/// A [`Fill`] with the selection it marks: what the walk is given.
struct Filling<'a> {
    fill: Fill<'a>,
    marks: &'a Marks,
}

impl<'a> std::ops::Deref for Filling<'a> {
    type Target = Fill<'a>;
    fn deref(&self) -> &Fill<'a> {
        &self.fill
    }
}

/// Mark every node in `nodes` as holding the selection ([`model::SELECTED`]).
fn mark(nodes: &mut [Json]) {
    for n in nodes {
        if let Some(o) = n.as_object_mut().filter(|o| o.contains_key("kind")) {
            let hint = o.entry("hint").or_insert_with(|| json!({}));
            if let Some(h) = hint.as_object_mut() {
                h.insert(model::SELECTED.into(), json!("selected"));
            }
        }
    }
}

/// The variable a link template's `href` links: `{home:?v}` or `{lens:name:?v}`, whole.
fn linked_var(template: &serde_json::Map<String, Json>) -> Option<&str> {
    let href = template.get("properties")?.get("href")?.as_str()?;
    let inner = href.strip_prefix('{')?.strip_suffix('}')?;
    if inner.contains(['{', '}']) {
        return None;
    }
    inner.strip_prefix("home:?").or_else(|| {
        inner
            .strip_prefix("lens:")
            .and_then(|r| r.split_once(":?").map(|(_, v)| v))
    })
}

fn sub(s: &str, fill: &Fill<'_>, row: Option<&Row>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let key = &rest[open + 1..open + close];
        let value = |v: &str| row.and_then(|r| r.get(v)).cloned().unwrap_or_default();
        let got = match key {
            "lens" => Some(fill.lens.to_string()),
            "legend" => Some(fill.legend.to_string()),
            "focus" => Some(fill.focus.to_string()),
            "bound" => Some(fill.bound.to_string()),
            "page" => Some(fill.page.to_string()),
            "shown" => Some(fill.rows.rows.len().to_string()),
            k if k.starts_with("lens:") => k[5..].split_once(":?").map(|(lens, var)| {
                let target = value(var);
                if Iri::parse(&target).is_ok() {
                    html_href(lens, &target, &Selection::new())
                } else {
                    String::new()
                }
            }),
            k if k.starts_with("home:?") => {
                Some(fill.home.href(&value(&k[6..])).unwrap_or_default())
            }
            // The row's coordinates in words (ledger #3887): where it is, or why it is not drawn.
            k if k.starts_with("geo:?") => Some(crate::map::describe(&value(&k[5..]))),
            k if k.starts_with('?') => Some(value(&k[1..])),
            _ => None,
        };
        match got {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[open..=open + close]),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// A `link` with no href (its value is not an IRI) becomes its text; an empty label its value.
fn tidy(mut n: Json) -> Json {
    if n["kind"] == "link" && n["properties"]["href"].as_str().unwrap_or("").is_empty() {
        let label = n["properties"]["label"].as_str().unwrap_or("").to_string();
        n = json!({"kind": "text", "properties": {"content": if label.is_empty() { "(none)".into() } else { label }}});
    }
    for key in ["label", "content", "caption"] {
        if n["properties"][key].as_str() == Some("") {
            n["properties"][key] = json!("(none)");
        }
    }
    // A hint the row fills with nothing is no hint: the query did not mark this row.
    if let Some(hints) = n.get_mut("hint").and_then(Json::as_object_mut) {
        hints.retain(|_, v| v.as_str() != Some(""));
        if hints.is_empty() {
            n.as_object_mut().expect("a node").remove("hint");
        }
    }
    n
}

fn instant(value: Option<&String>) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    value.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
}

fn time_order(a: Option<&String>, b: Option<&String>) -> std::cmp::Ordering {
    match (instant(a), instant(b)) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.cmp(&b),
    }
}

/// A hierarchy is data: the identity/parent columns and a node template. Cycles are
/// disclosed, depth is bounded, and counts are unique reachable descendants in this answer.
fn hierarchy(t: &Json, fill: &Filling<'_>, count: &mut usize) -> Result<Vec<Json>, Error> {
    if fill.rows.rows.len() > MAX_BOUND {
        return Err(refuse("renderer", "a hierarchy passes the answer window"));
    }
    let parent = t["hierarchy"]
        .as_str()
        .ok_or_else(|| refuse("renderer", "hierarchy names a parent variable"))?;
    let id = t["id"].as_str().unwrap_or("item");
    let each = t
        .get("each")
        .ok_or_else(|| refuse("renderer", "hierarchy needs each"))?;
    let mut nodes: BTreeMap<String, Row> = BTreeMap::new();
    let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in &fill.rows.rows {
        let Some(key) = row.get(id) else { continue };
        nodes.entry(key.clone()).or_insert_with(|| row.clone());
        if let Some(p) = row.get(parent) {
            let siblings = children.entry(p.clone()).or_default();
            if !siblings.contains(key) {
                siblings.push(key.clone());
            }
        }
    }
    fn descendants(key: &str, children: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        let mut seen = std::collections::BTreeSet::from([key.to_string()]);
        let mut todo = children.get(key).cloned().unwrap_or_default();
        let mut out = Vec::new();
        while let Some(k) = todo.pop() {
            if seen.insert(k.clone()) {
                todo.extend(children.get(&k).into_iter().flatten().cloned());
                out.push(k);
            }
        }
        out
    }
    struct Tree<'a, 'b> {
        nodes: &'a BTreeMap<String, Row>,
        children: &'a BTreeMap<String, Vec<String>>,
        each: &'a Json,
        fill: &'a Filling<'b>,
        count: &'a mut usize,
        visited: std::collections::BTreeSet<String>,
        shown: usize,
    }
    impl Tree<'_, '_> {
        fn draw(&mut self, key: &str, path: &mut Vec<String>) -> Result<Vec<Json>, Error> {
            if *self.count > crate::element::MAX_NODES {
                return Err(refuse("renderer", "the hierarchy passes the node budget"));
            }
            if path.iter().any(|p| p == key) {
                *self.count += 1;
                return Ok(vec![
                    json!({"kind":"text", "properties":{"content":format!("Cycle back to {key}; see the selection link.")}}),
                ]);
            }
            self.visited.insert(key.into());
            if path.len() >= 16 || self.shown >= self.fill.bound {
                // These descendants are omitted deliberately, not disconnected cycles.
                self.visited.extend(descendants(key, self.children));
                *self.count += 1;
                return Ok(vec![
                    json!({"kind":"text", "properties":{"content":format!("Hierarchy bound reached at {key}; see the selection link.")}}),
                ]);
            }
            let Some(source) = self.nodes.get(key) else {
                return Ok(Vec::new());
            };
            let mut row = source.clone();
            row.insert(
                "count".into(),
                descendants(key, self.children).len().to_string(),
            );
            self.shown += 1;
            let mut result = walk(self.each, self.fill, Some(&row), &[], self.count)?;
            path.push(key.into());
            let mut nested = Vec::new();
            for child in self.children.get(key).into_iter().flatten() {
                nested.extend(self.draw(child, path)?);
            }
            path.pop();
            if !nested.is_empty() {
                *self.count += 1;
                result.push(json!({"kind":"list", "properties":{"label":format!("Under {key}")}, "children":nested}));
            }
            *self.count += 1;
            let mut wrapper =
                vec![json!({"kind":"group", "properties":{"label":key}, "children":result})];
            if self.fill.marks.holds(&row) {
                mark(&mut wrapper);
            }
            Ok(wrapper)
        }
    }
    let roots: Vec<String> = nodes
        .iter()
        .filter(|(_, r)| r.get(parent).is_none_or(|p| !nodes.contains_key(p)))
        .map(|(k, _)| k.clone())
        .collect();
    let collapse = t["collapse"].as_bool().unwrap_or(false);
    let mut tree = Tree {
        nodes: &nodes,
        children: &children,
        each,
        fill,
        count,
        visited: Default::default(),
        shown: 0,
    };
    let mut out = Vec::new();
    // The second pass exposes disconnected cycles rather than silently losing their nodes.
    for key in roots.iter().chain(nodes.keys()) {
        if tree.visited.contains(key) {
            continue;
        }
        if !roots.contains(key) {
            *tree.count += 1;
            out.push(json!({"kind":"text", "properties":{"content":format!("No root for {key}: this component contains a cycle.")}}));
        }
        let mut below = descendants(key, &children);
        if collapse && below.len() + 1 > fill.bound {
            below.sort_by(|a, b| {
                time_order(nodes[a].get("time"), nodes[b].get("time")).then(a.cmp(b))
            });
            let mut kept = vec![key.clone()];
            if let Some(first) = below.first() {
                kept.push(first.clone());
            }
            if let Some(last) = below.last() {
                if !kept.contains(last) {
                    kept.push(last.clone());
                }
            }
            let mut replies = Vec::new();
            for k in &kept {
                let mut row = nodes[k].clone();
                row.insert("count".into(), descendants(k, &children).len().to_string());
                let mut reply = walk(each, fill, Some(&row), &[], tree.count)?;
                if fill.marks.holds(&row) {
                    mark(&mut reply);
                }
                replies.extend(reply);
            }
            replies.push(json!({"kind":"text", "properties":{"content":format!("{} replies in this answer; collapsed to the first and last replies.", below.len())}}));
            *tree.count += 2;
            out.push(json!({"kind":"group", "properties":{"label":key}, "children":replies}));
            tree.visited.extend(below);
            tree.visited.insert(key.clone());
        } else {
            if collapse {
                tree.shown = 0;
            }
            out.extend(tree.draw(key, &mut Vec::new())?);
        }
    }
    Ok(out)
}

fn walk(
    t: &Json,
    fill: &Filling<'_>,
    row: Option<&Row>,
    group: &[&Row],
    count: &mut usize,
) -> Result<Vec<Json>, Error> {
    if *count > crate::element::MAX_NODES {
        return Err(refuse(
            "renderer",
            format!(
                "the expansion passes {} nodes; show the list a page at a time",
                crate::element::MAX_NODES
            ),
        ));
    }
    match t {
        Json::String(s) => Ok(vec![Json::String(sub(s, fill, row))]),
        Json::Array(a) => {
            let mut out = Vec::new();
            for x in a {
                out.extend(walk(x, fill, row, group, count)?);
            }
            Ok(vec![Json::Array(out)])
        }
        Json::Object(o) if o.contains_key("when") => {
            let var = o["when"]
                .as_str()
                .ok_or_else(|| refuse("renderer", "when names a result variable"))?;
            let each = o
                .get("each")
                .ok_or_else(|| refuse("renderer", "when needs each"))?;
            if row.is_some_and(|r| r.contains_key(var)) {
                walk(each, fill, row, group, count)
            } else {
                Ok(Vec::new())
            }
        }
        Json::Object(o) if o.contains_key("hierarchy") => hierarchy(t, fill, count),
        Json::Object(o) if o.contains_key("past") => {
            if !fill.rows.past {
                return Ok(Vec::new());
            }
            *count += 1;
            let words = sub(o["past"].as_str().unwrap_or(""), fill, row);
            Ok(vec![
                json!({"kind": "text", "properties": {"content": words}}),
            ])
        }
        Json::Object(o)
            if o.contains_key("repeat")
                && (o.contains_key("order")
                    || o.contains_key("day")
                    || o.contains_key("distinct")) =>
        {
            let mut data = fill.rows.clone();
            if let Some(key) = o.get("order").and_then(Json::as_str) {
                data.rows.sort_by(|a, b| {
                    if o.get("day").and_then(Json::as_str) == Some(key) {
                        time_order(a.get(key), b.get(key))
                    } else {
                        a.get(key).cmp(&b.get(key))
                    }
                });
            }
            if let Some(key) = o.get("day").and_then(Json::as_str) {
                for r in &mut data.rows {
                    let day = instant(r.get(key))
                        .map(|t| t.with_timezone(&chrono::Utc).date_naive().to_string())
                        .unwrap_or_else(|| "Undated".into());
                    r.insert("day".into(), day);
                }
            }
            if let Some(key) = o.get("distinct").and_then(Json::as_str) {
                let mut seen = std::collections::BTreeSet::new();
                data.rows.retain(|r| seen.insert(r.get(key).cloned()));
            }
            let mut next = t.clone();
            for key in ["order", "day", "distinct"] {
                next.as_object_mut().unwrap().remove(key);
            }
            let nested = Filling {
                fill: Fill {
                    rows: &data,
                    ..fill.fill
                },
                marks: fill.marks,
            };
            walk(&next, &nested, row, group, count)
        }
        Json::Object(o) if o.contains_key("repeat") => {
            let each = o
                .get("each")
                .ok_or_else(|| refuse("renderer", "a repeat has no `each`"))?;
            let owned: Vec<Row>;
            let over: Vec<(&Row, Vec<&Row>)> = match o["repeat"].as_str() {
                Some("rows") => match o.get("group").and_then(Json::as_str) {
                    None => fill.rows.rows.iter().map(|r| (r, vec![r])).collect(),
                    Some(var) => {
                        let mut groups: Vec<(&Row, Vec<&Row>)> = Vec::new();
                        for r in &fill.rows.rows {
                            match groups.iter_mut().find(|(g, _)| g.get(var) == r.get(var)) {
                                Some((_, members)) => members.push(r),
                                None => groups.push((r, vec![r])),
                            }
                        }
                        groups
                    }
                },
                Some("group") => {
                    let start = if o.get("page").and_then(Json::as_bool) == Some(true) {
                        fill.page.saturating_sub(1).saturating_mul(fill.bound)
                    } else {
                        0
                    };
                    if o.get("page").and_then(Json::as_bool) == Some(true) && start >= group.len() {
                        *count += 1;
                        return Ok(vec![
                            json!({"kind":"text", "properties":{"content":format!("No cards on column page {} in this answer.", fill.page)}}),
                        ]);
                    }
                    group
                        .iter()
                        .skip(start)
                        .take(fill.bound)
                        .map(|r| (*r, vec![*r]))
                        .collect()
                }
                Some("edges") => {
                    // Every edge, never the first few: the replacement says what the picture
                    // draws. The scene's own bound holds them.
                    if fill.edges.rows.len() > crate::scene::MAX_EDGES {
                        return Err(refuse(
                            "renderer",
                            "an edge repeat passes the scene's bound",
                        ));
                    }
                    fill.edges.rows.iter().map(|r| (r, vec![r])).collect()
                }
                Some("vars") => {
                    owned = fill
                        .rows
                        .vars
                        .iter()
                        .map(|v| Row::from([("var".to_string(), v.clone())]))
                        .collect();
                    owned.iter().map(|r| (r, vec![r])).collect()
                }
                Some("cells") => {
                    owned = fill
                        .rows
                        .vars
                        .iter()
                        .map(|v| {
                            let value = row.and_then(|r| r.get(v)).cloned().unwrap_or_default();
                            Row::from([("value".to_string(), value)])
                        })
                        .collect();
                    owned.iter().map(|r| (r, vec![r])).collect()
                }
                other => {
                    return Err(refuse(
                        "renderer",
                        format!("`repeat` is rows, group, edges, vars or cells, not {other:?}"),
                    ))
                }
            };
            if o["repeat"] != "edges"
                && over.len()
                    > (if o.contains_key("group") || o.get("window") == Some(&json!(true)) {
                        MAX_BOUND
                    } else {
                        fill.bound.max(fill.rows.vars.len())
                    })
            {
                return Err(refuse("renderer", "a repeat passes the lens's bound"));
            }
            // A row instance (not a group of rows, a column or a cell) that binds a selected IRI
            // is marked as holding the selection (ledger #3942).
            let rowwise = match o["repeat"].as_str() {
                Some("rows") => !o.contains_key("group"),
                Some("group") => true,
                _ => false,
            };
            let mut out = Vec::new();
            for (r, members) in over {
                let mut metadata = r.clone();
                metadata.insert("groupCount".into(), members.len().to_string());
                metadata.insert(
                    "pages".into(),
                    members.len().div_ceil(fill.bound.max(1)).to_string(),
                );
                let mut instance = walk(each, fill, Some(&metadata), &members, count)?;
                if rowwise && fill.marks.holds(r) {
                    mark(&mut instance);
                }
                out.extend(instance);
            }
            Ok(out)
        }
        Json::Object(o) => {
            let mut n = serde_json::Map::new();
            for (k, v) in o {
                let mut got = walk(v, fill, row, group, count)?;
                n.insert(k.clone(), got.pop().unwrap_or(Json::Null));
            }
            if n.contains_key("kind") {
                *count += 1;
                // A link to a selected IRI says so in its label and carries the mark, so the
                // words, not a color, say which (ledger #3942).
                let selected = o.get("kind").and_then(Json::as_str) == Some("link")
                    && linked_var(o)
                        .and_then(|v| row.and_then(|r| r.get(v)))
                        .is_some_and(|v| fill.marks.hold(v));
                let mut n = vec![tidy(Json::Object(n))];
                if selected {
                    for key in ["label", "content"] {
                        if let Some(Json::String(l)) = n[0]["properties"].get_mut(key) {
                            l.push_str(model::SELECTED_WORDS);
                        }
                    }
                    mark(&mut n);
                }
                Ok(n)
            } else {
                Ok(vec![Json::Object(n)])
            }
        }
        v => Ok(vec![v.clone()]),
    }
}

/// A renderer template filled with a result: a model node, validated.
pub fn expand(template: &Json, fill: &Fill<'_>) -> Result<Node, Error> {
    expand_marked(template, fill, &Marks::default())
}

/// [`expand`], marking what holds one of `marks`' selection (ledger #3942).
fn expand_marked(template: &Json, fill: &Fill<'_>, marks: &Marks) -> Result<Node, Error> {
    if fill.bound == 0 || fill.bound > MAX_BOUND {
        return Err(refuse("renderer", format!("a bound past {MAX_BOUND}")));
    }
    let fill = &Filling {
        fill: Fill { ..*fill },
        marks,
    };
    let mut count = 0;
    let mut out = walk(template, fill, None, &[], &mut count)?;
    if count > crate::element::MAX_NODES {
        return Err(refuse(
            "renderer",
            "the expansion passes the node budget; show the list a page at a time",
        ));
    }
    let one = out
        .pop()
        .filter(|_| out.is_empty())
        .ok_or_else(|| refuse("renderer", "a renderer is one node"))?;
    let node: Node = serde_json::from_value(one)
        .map_err(|e| refuse("renderer", format!("not a model node: {e}")))?;
    model::validate(&node)?;
    Ok(node)
}

/// The precedence of a resource's lenses: instance, dataset, each type, then [`DEFAULT`];
/// each name once, at its first place.
pub fn precedence(lists: &[Vec<String>]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in lists
        .iter()
        .flatten()
        .chain(std::iter::once(&DEFAULT.to_string()))
    {
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    out
}

async fn optional(inv: &Invocation<'_>, at: &str) -> Result<Option<Vec<u8>>, Error> {
    match inv.issue(Request::new(Verb::Source, iri(at)?)).await {
        Ok(r) => Ok(Some(r.bytes)),
        Err(Error::NotFound(_) | Error::Unresolved(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn names(bytes: Option<Vec<u8>>, at: &str) -> Result<Vec<String>, Error> {
    match bytes {
        None => Ok(Vec::new()),
        Some(b) => serde_json::from_slice(&b)
            .map_err(|e| refuse("lens", format!("{at}: not a list of lens names: {e}"))),
    }
}

async fn read_lens(inv: &Invocation<'_>, lens: &str) -> Result<Lens, Error> {
    let at = format!("{NAME}{lens}");
    let rep = inv.issue(Request::new(Verb::Source, iri(&at)?)).await?;
    Lens::parse(&rep.bytes, &at)
}

async fn lenses_of(inv: &Invocation<'_>, resource: &str) -> Result<Vec<String>, Error> {
    let mut lists = vec![
        names(
            optional(inv, &format!("{INSTANCE}{resource}")).await?,
            resource,
        )?,
        names(optional(inv, DATASET).await?, DATASET)?,
    ];
    // Its types, from its own data; a resource the caller may not read has none here.
    let types: Vec<String> = match inv.issue(Request::new(Verb::Source, iri(resource)?)).await {
        Ok(r) => match serde_json::from_slice::<Json>(&r.bytes).ok() {
            Some(d) => match &d["@type"] {
                Json::String(s) => vec![s.clone()],
                Json::Array(a) => a
                    .iter()
                    .filter_map(|t| t.as_str().map(String::from))
                    .collect(),
                _ => Vec::new(),
            },
            None => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    for class in types {
        let at = format!("{TYPE}{class}");
        lists.push(names(optional(inv, &at).await?, &at)?);
    }
    Ok(precedence(&lists))
}

async fn result(
    inv: &Invocation<'_>,
    name: &str,
    lens: &Lens,
    resource: &str,
    chosen: &Selection,
) -> Result<Representation, Error> {
    let context = context::in_force(inv).await?;
    if let Some(words) = context
        .as_ref()
        .and_then(|c| context_refusal(c, lens, resource))
    {
        // Refused before anything runs: never the present in place of the past.
        return Err(refuse("context", words));
    }
    let prepared = read_prepared(inv, name).await?;
    let form = prepared.form;
    // One row beyond the display bound (or structured answer window) detects overflow.
    // The store REFUSES an
    // answer past `max_rows=` rather than cutting it, so the bound is a LIMIT the lens appends to
    // its own query (a query with its own LIMIT keeps it, inside the store's answer budget).
    let answer_bound = if lens.per_row.is_some() {
        if form != Form::Select {
            return Err(refuse("per-row", "A per-row query must be a SELECT."));
        }
        // A second match is ambiguous.
        1
    } else {
        lens.answer_bound()
    };
    let text = if form == Form::Select && !prepared.limit {
        format!("{}\nLIMIT {}", prepared.query, answer_bound + 1)
    } else {
        prepared.query
    };
    let mut bindings = json!({ lens.focus.clone(): {"type": "uri", "value": resource} });
    // Each chosen facet value is a TERM bound to its variable, never text in the query.
    for f in &lens.facets {
        if let Some(v) = chosen.get(&f.name) {
            bindings[f.variable()] = f.term(v);
        }
    }
    // The context's instant, a TERM bound to the variable the lens declares for it.
    if let (Some(at), Some(v)) = (context.as_ref().and_then(|c| c.as_of.as_ref()), &lens.as_of) {
        bindings[v.as_str()] =
            json!({"type": "literal", "value": at, "datatype": context::XSD_DATE_TIME});
    }
    let mut request = Request::new(Verb::Source, iri(form.endpoint())?)
        .with_arg("query", ArgRef::Inline(text.into_bytes()))
        .with_arg(
            "bindings",
            ArgRef::Inline(bindings.to_string().into_bytes()),
        );
    if form == Form::Construct {
        // The result graph as node objects: what the `graph` renderer's scene reads.
        request = request.with_arg("as", ArgRef::Inline(GRAPH.into()));
    }
    if let Some(per_row) = &lens.per_row {
        return per_row
            .read(
                inv,
                (name, lens),
                resource,
                chosen,
                context.as_ref(),
                request,
            )
            .await;
    }
    // `{focus}` names the resource itself as a source, and inside an IRI a resource made
    // from it (`urn:iki:ui:lens:report:{focus}`, its validation report): a graph argument,
    // resolved through the kernel under the caller's capability, never text in the query. A
    // context's corpus narrows them ([`context::Context::graphs`]).
    let graphs = graphs_in(context.as_ref(), lens, resource);
    if !graphs.is_empty() {
        for g in &graphs {
            iri(g)?;
            // urn:sparql:* splits `graph=` on a comma and on whitespace. `iri` above refuses
            // whitespace, so a comma, legal in an IRI, is the one that reaches here: a
            // `{focus}` holding one would add a graph of the caller's choosing to the lens's
            // own. A graph name holding one is refused, never joined.
            if let Some(e) = comma_refusal(&lens.legend, g) {
                return Err(e);
            }
        }
        request = request.with_arg("graph", ArgRef::Inline(graphs.join(" ").into_bytes()));
    }
    issue_query(inv, context.as_ref(), request).await
}

async fn issue_query(
    inv: &Invocation<'_>,
    context: Option<&context::Context>,
    request: Request,
) -> Result<Representation, Error> {
    // A context's narrowed principal: the caller's own grant attenuated, never a wider one.
    match context.and_then(|c| c.scopes.clone()) {
        Some(scopes) => inv.issue_attenuated(request, scopes).await,
        None => inv.issue(request).await,
    }
}

/// The refusal of a graph name holding a comma, which `urn:sparql:*` would read as two graphs.
/// The name is repeated as [`echo`] repeats it: bounded and escaped.
fn comma_refusal(legend: &str, g: &str) -> Option<Error> {
    if !g.contains(',') {
        return None;
    }
    let shown = echo(g);
    Some(refuse(
        "graph",
        format!(
            "{legend}: the graph `{shown}` holds a comma, which separates graphs in a \
             `graph=` list, so this lens cannot read it as one graph."
        ),
    ))
}

/// The graphs `lens` reads for `resource`, `{focus}` filled, narrowed by `context`'s corpus.
fn graphs_in(context: Option<&context::Context>, lens: &Lens, resource: &str) -> Vec<String> {
    let own: Vec<String> = lens
        .graphs
        .iter()
        .map(|g| g.replace("{focus}", resource))
        .collect();
    match context {
        Some(c) => c.graphs(&own),
        None => own,
    }
}

/// Why `lens` refuses to show `resource` in `context`, in words, or `None` when it may: an
/// as-of context and a lens that declares no `as-of` variable (it would show the present), or
/// a corpus holding none of the graphs the lens reads.
pub fn context_refusal(context: &context::Context, lens: &Lens, resource: &str) -> Option<String> {
    if let (Some(at), None) = (&context.as_of, &lens.as_of) {
        return Some(as_of_refusal(&lens.legend, at));
    }
    if context.corpus.is_some() && graphs_in(Some(context), lens, resource).is_empty() {
        return Some(format!(
            "{}: not shown in the context “{}”. None of the graphs this lens reads for \
             {resource} is in the context's corpus.",
            lens.legend, context.label
        ));
    }
    None
}

fn as_of_refusal(legend: &str, at: &str) -> String {
    format!(
        "{legend}: not shown as of {at}. This lens reads only the present, so it refuses an \
         as-of context rather than show now in its place."
    )
}

async fn read_template(inv: &Invocation<'_>, renderer: &str) -> Result<Json, Error> {
    let at = format!("{RENDERER}{renderer}");
    let rep = inv.issue(Request::new(Verb::Source, iri(&at)?)).await?;
    serde_json::from_slice(&rep.bytes).map_err(|e| refuse("renderer", format!("{at}: {e}")))
}

async fn read_prepared(inv: &Invocation<'_>, name: &str) -> Result<Prepared, Error> {
    let at = format!("{NAME}{name}{PREPARED_SUFFIX}");
    let rep = inv.issue(Request::new(Verb::Source, iri(&at)?)).await?;
    serde_json::from_slice(&rep.bytes)
        .map_err(|e| Error::Endpoint(format!("{at}: not a prepared query: {e}")))
}

/// A CONSTRUCT's result graph as rows: its nodes (`?node`, `?label`), by label, the first
/// `bound` kept; and every edge (`?from`, `?edge`, `?to`, as labels), in the graph's order.
pub fn graph_rows(bytes: &[u8], bound: usize) -> Result<(Rows, Rows), Error> {
    Ok(graph_data(crate::scene::read_graph(bytes)?, bound))
}

fn graph_data(graph: crate::scene::Graph, bound: usize) -> (Rows, Rows) {
    let mut nodes: Vec<(&String, &String)> = graph
        .nodes
        .iter()
        .map(|(id, (label, _))| (label, id))
        .collect();
    nodes.sort();
    let label = |id: &str| {
        graph
            .nodes
            .get(id)
            .map(|(l, _)| l.clone())
            .unwrap_or_default()
    };
    let past = nodes.len() > bound;
    let all: Vec<Row> = nodes
        .iter()
        .take(bound)
        .map(|(label, id)| {
            Row::from([
                ("node".to_string(), (*id).clone()),
                ("label".to_string(), (*label).clone()),
            ])
        })
        .collect();
    let rows = Rows {
        vars: vec!["node".into(), "label".into()],
        rows: all,
        past,
    };
    let edges = Rows {
        vars: vec!["from".into(), "edge".into(), "to".into()],
        rows: graph
            .edges
            .iter()
            .map(|(from, p, to)| {
                Row::from([
                    ("from".to_string(), label(from)),
                    ("edge".to_string(), crate::scene::short(p)),
                    ("to".to_string(), label(to)),
                ])
            })
            .collect(),
        past: false,
    };
    (rows, edges)
}

/// The renderer that is no template (ledger #3520): the lens's CONSTRUCT builds the model.
pub const CONSTRUCT: &str = "construct";
/// A constructed node's child, as the model's context names `children`.
pub const CHILD: &str = "urn:iki:ui:property:name:child";
/// A constructed child's place among its siblings: an integer, 0 when absent, ties by IRI.
/// Framing reads it; it is no property of the model.
pub const ORDER: &str = "urn:iki:ui:property:name:order";
/// A constructed node's replacement, as the model's context names it.
pub const REPLACEMENT: &str = "urn:iki:ui:property:name:replacement";

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

/// What a `construct` lens's graph framed to: the model, nothing, or a graph past the bound.
#[derive(Debug, Clone, PartialEq)]
pub enum Framed {
    /// The model, bounded and validated as any screen is.
    Model(Node),
    /// The graph constructed no node.
    Empty,
    /// The graph constructed this many nodes, more than the lens's bound.
    Past(usize),
}

/// One constructed node, read from its node object.
#[derive(Default)]
struct Built {
    kind: Option<String>,
    properties: serde_json::Map<String, Json>,
    children: Vec<String>,
    order: i64,
    replacement: Option<String>,
    /// Its `href` is the home link of a selected IRI (ledger #3942).
    selected: bool,
}

fn object_id(v: &Json) -> Option<&str> {
    match v {
        Json::Object(o) if o.len() == 1 => o.get("@id").and_then(Json::as_str),
        _ => None,
    }
}

fn values(v: &Json) -> Vec<&Json> {
    match v {
        Json::Array(a) => a.iter().collect(),
        one => vec![one],
    }
}

/// One literal or IRI as a model value: an xsd integer a number, an xsd boolean a boolean,
/// anything else text; an IRI its text, and an IRI `href` through the home mapping.
fn literal(name: &str, v: &Json, home: &Home, at: &str) -> Result<Json, Error> {
    if let Some(id) = object_id(v) {
        return Ok(Json::String(if name == "href" {
            home.href(id).unwrap_or_else(|| id.to_string())
        } else {
            id.to_string()
        }));
    }
    let (value, datatype) = match v {
        Json::Object(o) => (
            o.get("@value").cloned().unwrap_or(Json::Null),
            o.get("@type").and_then(Json::as_str).unwrap_or(""),
        ),
        other => (other.clone(), ""),
    };
    let local = datatype.strip_prefix(XSD).unwrap_or("");
    Ok(match (value, local) {
        (
            Json::String(s),
            "integer" | "int" | "long" | "short" | "byte" | "nonNegativeInteger"
            | "positiveInteger",
        ) => {
            json!(s.parse::<i64>().map_err(|_| refuse(
                "construct",
                format!("{at}: `{name}` is not an integer: {s}")
            ))?)
        }
        (Json::String(s), "boolean") => json!(s == "true" || s == "1"),
        (v @ (Json::String(_) | Json::Number(_) | Json::Bool(_)), _) => v,
        _ => {
            return Err(refuse(
                "construct",
                format!("{at}: `{name}` is not a literal or an IRI"),
            ))
        }
    })
}

/// A `construct` lens's result graph (JSON-LD node objects, as `urn:sparql:construct` answers
/// `as=application/ld+json`) framed to the model's JSON by the model's own context
/// ([`model::CONTEXT`]): each node's `rdf:type` is its kind (`urn:iki:ui:kind:name:{kind}`,
/// exactly one, a core kind), each `urn:iki:ui:property:name:{p}` its property `p` (one value),
/// its [`CHILD`]ren in [`ORDER`], its [`REPLACEMENT`]. The one node no other names is the root;
/// a node named twice, a cycle, a child not constructed, or any other predicate is refused.
/// Past `bound` nodes it frames nothing ([`Framed::Past`]). The model is then bounded and
/// validated by [`model::parse`], exactly as any screen is.
pub fn frame(bytes: &[u8], bound: usize, home: &Home) -> Result<Framed, Error> {
    frame_marked(bytes, bound, home, &Marks::default())
}

/// [`frame`], marking what holds one of `marks`' selection (ledger #3942): a node whose `href`
/// is a selected IRI's home link says "(selected)" after its label and carries
/// [`model::SELECTED`], and so does the list item or table row that holds it.
fn frame_marked(bytes: &[u8], bound: usize, home: &Home, marks: &Marks) -> Result<Framed, Error> {
    model::bound(bytes)?;
    let doc: Json = serde_json::from_slice(bytes)
        .map_err(|e| refuse("construct", format!("not JSON-LD: {e}")))?;
    let objects: Vec<&Json> = match &doc {
        Json::Array(a) => a.iter().collect(),
        Json::Object(o) => match o.get("@graph") {
            Some(Json::Array(a)) => a.iter().collect(),
            _ => vec![&doc],
        },
        _ => return Err(refuse("construct", "not JSON-LD node objects")),
    };
    if objects.is_empty() {
        return Ok(Framed::Empty);
    }
    if objects.len() > bound.min(MAX_BOUND) {
        return Ok(Framed::Past(objects.len()));
    }
    let mut built: BTreeMap<String, Built> = BTreeMap::new();
    for object in objects {
        let Json::Object(o) = object else {
            return Err(refuse("construct", "a node object is an object"));
        };
        let id = o
            .get("@id")
            .and_then(Json::as_str)
            .ok_or_else(|| refuse("construct", "a constructed node has an IRI"))?
            .to_string();
        let mut b = Built::default();
        for (key, v) in o {
            match key.as_str() {
                "@id" => {}
                "@type" | RDF_TYPE => {
                    for t in values(v) {
                        let t = t.as_str().or_else(|| object_id(t)).unwrap_or("");
                        let k = t
                            .strip_prefix(model::KIND_PREFIX)
                            .filter(|k| model::kind(k).is_some())
                            .ok_or_else(|| {
                                refuse("construct", format!("{id}: `{t}` is not a kind"))
                            })?;
                        if b.kind.replace(k.to_string()).is_some_and(|was| was != k) {
                            return Err(refuse("construct", format!("{id}: a node is one kind")));
                        }
                    }
                }
                CHILD => {
                    for c in values(v) {
                        let c = object_id(c).ok_or_else(|| {
                            refuse("construct", format!("{id}: a child is a node, by IRI"))
                        })?;
                        b.children.push(c.to_string());
                    }
                }
                ORDER | REPLACEMENT => {
                    let [one] = values(v)[..] else {
                        return Err(refuse(
                            "construct",
                            format!("{id}: `{key}` takes one value"),
                        ));
                    };
                    if key == ORDER {
                        b.order = match literal("order", one, home, &id)? {
                            Json::Number(n) => n.as_i64(),
                            Json::String(s) => s.parse().ok(),
                            _ => None,
                        }
                        .ok_or_else(|| {
                            refuse("construct", format!("{id}: `order` is an integer"))
                        })?;
                    } else {
                        b.replacement = Some(
                            object_id(one)
                                .ok_or_else(|| {
                                    refuse(
                                        "construct",
                                        format!("{id}: a replacement is a node, by IRI"),
                                    )
                                })?
                                .to_string(),
                        );
                    }
                }
                _ => {
                    let name = key.strip_prefix(model::PROPERTY_PREFIX).ok_or_else(|| {
                        refuse(
                            "construct",
                            format!("{id}: `{key}` is not a property the model's context names"),
                        )
                    })?;
                    let [one] = values(v)[..] else {
                        return Err(refuse(
                            "construct",
                            format!("{id}: `{name}` takes one value"),
                        ));
                    };
                    if name == "href" && object_id(one).is_some_and(|t| marks.hold(t)) {
                        b.selected = true;
                    }
                    b.properties
                        .insert(name.to_string(), literal(name, one, home, &id)?);
                }
            }
        }
        if b.kind.is_none() {
            return Err(refuse(
                "construct",
                format!("{id}: a constructed node has a kind"),
            ));
        }
        built.insert(id, b);
    }
    let mut named: BTreeMap<&str, usize> = BTreeMap::new();
    for b in built.values() {
        for c in b.children.iter().chain(&b.replacement) {
            if !built.contains_key(c) {
                return Err(refuse(
                    "construct",
                    format!("{c}: a child it does not construct"),
                ));
            }
            *named.entry(c.as_str()).or_default() += 1;
        }
    }
    if let Some((c, _)) = named.iter().find(|(_, n)| **n > 1) {
        return Err(refuse(
            "construct",
            format!("{c}: a node is one parent's child"),
        ));
    }
    let roots: Vec<&String> = built
        .keys()
        .filter(|id| !named.contains_key(id.as_str()))
        .collect();
    let [root] = roots[..] else {
        return Err(refuse(
            "construct",
            format!(
                "a model has one root, not {} (a cycle has none)",
                roots.len()
            ),
        ));
    };
    /// The node `id`, and whether it or a node under it links a selected IRI.
    fn tree(
        id: &str,
        built: &BTreeMap<String, Built>,
        depth: usize,
        seen: &mut usize,
    ) -> Result<(Json, bool), Error> {
        *seen += 1;
        if depth > model::MAX_DEPTH {
            return Err(refuse(
                "construct",
                format!("nested past the bound of {}", model::MAX_DEPTH),
            ));
        }
        let b = &built[id];
        let mut children: Vec<&String> = b.children.iter().collect();
        children.sort_by_key(|c| (built[c.as_str()].order, c.as_str()));
        let mut n = json!({"kind": b.kind, "properties": b.properties});
        let mut within = b.selected;
        if b.selected {
            for key in ["label", "content"] {
                if let Some(Json::String(l)) = n["properties"].get_mut(key) {
                    l.push_str(model::SELECTED_WORDS);
                }
            }
            mark(std::slice::from_mut(&mut n));
        }
        // A list's item and a table's row that hold a selected link are marked too: the face
        // draws its mark there, as for a renderer's row.
        let rows = matches!(b.kind.as_deref(), Some("list" | "nav" | "table"));
        if !children.is_empty() {
            let mut out = Vec::new();
            for c in children {
                let (mut child, holds) = tree(c, built, depth + 1, seen)?;
                if holds && rows {
                    mark(std::slice::from_mut(&mut child));
                }
                within |= holds;
                out.push(child);
            }
            n["children"] = Json::Array(out);
        }
        if let Some(r) = &b.replacement {
            n["replacement"] = tree(r, built, depth + 1, seen)?.0;
        }
        Ok((n, within))
    }
    // One root and every other node named once: the walk visits each node at most once, and
    // a node it never reaches is on a cycle apart from the root.
    let mut seen = 0;
    let (json, _) = tree(root, &built, 0, &mut seen)?;
    if seen != built.len() {
        return Err(refuse(
            "construct",
            "a node the root never reaches: the children make a cycle",
        ));
    }
    let bytes = serde_json::to_vec(&json).expect("a model serializes");
    Ok(Framed::Model(model::parse(&bytes)?))
}

fn words_node(content: impl Into<String>) -> Node {
    serde_json::from_value(json!({"kind": "text", "properties": {"content": content.into()}}))
        .expect("a text node")
}

/// The lensed view of `resource` through lens `name`, its facets `chosen`.
pub async fn lensed(
    inv: &Invocation<'_>,
    name: &str,
    resource: &str,
    chosen: &Selection,
) -> Result<Node, Error> {
    let context = context::in_force(inv).await?;
    if name == "operations" {
        // The operations view reads the present (what may be done now): it declares no
        // as-of variable, so it refuses an as-of context in words.
        if let Some(at) = context.as_ref().and_then(|c| c.as_of.as_ref()) {
            let view = json!({"kind": "group", "properties": {"label": "Operations"}, "children": [
                {"kind": "heading", "properties": {"content": "Operations", "level": 2}},
                {"kind": "text", "properties": {"content": as_of_refusal("Operations", at)}},
            ]});
            let view: Node = serde_json::from_value(view).map_err(|e| refuse("lens", e))?;
            model::validate(&view)?;
            return Ok(view);
        }
        return actions::operations(inv, resource, chosen).await;
    }
    let lens = read_lens(inv, name).await?;
    let marks = Marks {
        selected: match chosen.get("selected") {
            Some(v) => selected_set(v)?.into_iter().collect(),
            None => Default::default(),
        },
        focus: resource.to_string(),
        held: Default::default(),
    };
    let selection: Selection = chosen
        .iter()
        .filter(|(k, _)| matches!(k.as_str(), "selected" | "target"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    // A workspace pane that emits a role (ledger #3955) names it as `emits=`: the view is the
    // same, and each link it renders to a result resource's home is marked with the role and
    // the resource ([`SELECTS`]) for the workspace to make a selection link of.
    let emits = match chosen.get(EMITS) {
        Some(role) if crate::workspace::is_key(role) => Some(role.as_str()),
        Some(role) => {
            return Err(refuse(
                EMITS,
                format!("`{role}` is not a selection role ([a-z0-9-])"),
            ))
        }
        None => None,
    };
    let chosen = lens.select(
        chosen
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "selected" | "target" | EMITS))
            .map(|(k, v)| (k.as_str(), v.as_str())),
    )?;
    let choices = lenses_of(inv, resource).await?;
    let home = match optional(inv, HOME_TABLE).await? {
        Some(b) => Home::parse(&b)?,
        None => Home::default(),
    };
    let construct = lens.renderer == CONSTRUCT;
    let mut template = if construct {
        if read_prepared(inv, name).await?.form != Form::Construct {
            return Err(refuse(
                "renderer",
                format!("{name}: a construct lens's query is a CONSTRUCT"),
            ));
        }
        Json::Null
    } else {
        read_template(inv, &lens.renderer).await?
    };
    let mut renderer = lens.renderer.as_str();
    let mut explanation = None;
    // Each facet combination is its own request, so its own cached result.
    let request = result_request(name, resource, &chosen)?;
    let mut candidates = std::collections::BTreeSet::new();
    let mut refused = context
        .as_ref()
        .and_then(|c| context_refusal(c, &lens, resource));
    if refused.is_none() {
        if let (Some(c), Some(per_row)) = (&context, &lens.per_row) {
            let driver = read_lens(inv, &per_row.lens).await?;
            refused = context_refusal(c, &driver, resource);
        }
    }
    let answer = match refused.clone() {
        // Refused in words before anything runs: never the present in place of the past.
        Some(words) => Err(words),
        None => Ok(inv.issue(request).await),
    };
    // A denied result is never counted, and its counts are never asked for: a denial is not
    // cached, so each would be one more denied request a render.
    let denied = matches!(answer, Ok(Err(Error::Denied(_))));
    let mut current_count = None;
    let mut unavailable_words = None;
    let empty = || lens.empty_node(name, resource, context.as_ref(), &chosen);
    let body = match answer {
        Err(words) => words_node(words),
        Ok(answer) => match answer {
            Ok(r) if construct => match frame_marked(&r.bytes, lens.bound, &home, &marks)? {
                Framed::Model(n) => n,
                Framed::Empty => empty()?,
                // A constructed model is shown whole or not at all: a cut tree is not the model
                // the lens meant.
                Framed::Past(n) => words_node(format!(
                "{}: the query constructed {n} nodes for {resource}, past the lens's bound of {}; \
                 a constructed model is shown whole or not at all, so nothing is shown.",
                lens.legend, lens.bound
            )),
            },
            Ok(r) => {
                if lens.per_row.is_some() {
                    if let Ok(doc) = serde_json::from_slice::<Json>(&r.bytes) {
                        let n = doc["unavailable"].as_u64().unwrap_or(0);
                        let total = doc["results"]["bindings"]
                            .as_array()
                            .map_or(0, |a| a.len().min(lens.bound));
                        if n > 0 {
                            unavailable_words =
                                Some(format!("{n} of {total} rows could not be read."));
                        }
                    }
                }
                let large::Answer {
                    mut rows,
                    edges,
                    choice,
                } = lens.answer(&r)?;
                if lens.per_row.is_some() {
                    current_count = Some(count_words(&rows));
                }
                if let Some((selected, words)) = choice {
                    renderer = selected;
                    template = read_template(inv, renderer).await?;
                    explanation = Some(words_node(words));
                }
                for row in &rows.rows {
                    for (key, value) in row {
                        if key != &lens.focus
                            && value.contains(':')
                            && actions::graph_term(value).is_ok()
                        {
                            candidates.insert(value.clone());
                        }
                    }
                }
                // The focus is the resource the view is about, said in the heading, not a column.
                // So is the as-of instant, said in the context's words.
                rows.vars
                    .retain(|v| *v != lens.focus && Some(v) != lens.as_of.as_ref());
                let fill = Fill {
                    lens: name,
                    legend: &lens.legend,
                    focus: resource,
                    bound: lens.bound,
                    page: chosen.get("page").and_then(|p| p.parse().ok()).unwrap_or(1),
                    rows: &rows,
                    edges: &edges,
                    home: &home,
                };
                if rows.rows.is_empty() {
                    empty()?
                } else {
                    expand_marked(&template, &fill, &marks)?
                }
            }
            Err(Error::Denied(d)) => words_node(withheld(&lens.legend, resource, &d)),
            Err(e) => return Err(e),
        },
    };
    let mut controls = vec![chooser_node(&choices, name)];
    let mut counted = 0;
    for f in &lens.facets {
        for v in &f.values {
            let mut field = json!({"kind": "field", "properties": {
                "label": format!("{}: {v}", f.label), "name": f.name, "input": "checkbox", "value": v}});
            if !construct && refused.is_none() {
                let said = if denied {
                    NOT_READABLE.to_string()
                } else if let Some(current) = &current_count {
                    // An alternative's count would probe hidden rows. Counting just
                    // the driver could disclose a count for a withheld answer.
                    if chosen.get(&f.name) == Some(v) {
                        current.clone()
                    } else {
                        "Not counted: this lens reads only the rows shown.".into()
                    }
                } else if counted >= MAX_COUNTS {
                    "Not counted: too many facet values to count.".to_string()
                } else {
                    counted += 1;
                    count(inv, name, resource, &lens, &chosen, f, v).await
                };
                field["properties"]["description"] = json!(said);
            }
            if chosen.get(&f.name) == Some(v) {
                field["hint"] = json!({ CHECKED: "checked", GPUI_CHECKED: "checked" });
            }
            controls.push(field);
        }
    }
    if renderer == "board" {
        controls.push(json!({"kind": "field", "properties": {"label": "Column page (1–1000)", "name": "page", "input": "number", "value": chosen.get("page").map(String::as_str).unwrap_or("1")}}));
    }
    controls.push(json!({"kind": "button", "properties": {"label": "Show"}}));
    let mut children = vec![
        json!({"kind": "heading", "properties": {"content": lens.legend, "level": 2}}),
        // Before the form, never against its button: a link under the button would crowd
        // its target (WCAG 2.2 SC 2.5.8, axe target-size; ledger #3538).
        json!({"kind": "link", "properties": {"label": "The resource's own view", "href": crate::view::href(resource)}}),
        // A GET form with no action submits to the page it is on: the lens and the facets
        // arrive as query parameters, and the page's route reads them.
        json!({"kind": "form", "properties": {"label": "Lens and facets", "method": "get", "action": html_href(name, resource, &Selection::new())}, "children": controls}),
    ];
    if chosen.keys().any(|k| k != "page") {
        let said: Vec<String> = lens
            .facets
            .iter()
            .filter_map(|f| chosen.get(&f.name).map(|v| format!("{}: {v}", f.label)))
            .collect();
        children.push(json!({"kind": "text", "properties": {"content": format!("Showing only {}.", said.join("; "))}}));
    }
    if let Some(c) = &context {
        // The context said in words, so nobody mistakes as-of for now, or a narrowed read
        // for their whole one.
        children.push(json!({"kind": "text", "properties": {"content": c.words()}}));
    }
    if !marks.selected.is_empty() {
        // What this view holds of the selection: its focus, and what it renders that is
        // marked (on this page; a board's other pages and a thread's collapsed replies are not
        // counted).
        let mut held = marks.held.borrow().clone();
        if marks.selected.contains(resource) {
            held.insert(resource.to_string());
        }
        children.push(holds_node(&lens.legend, &marks.selected, &held));
    }
    let view = json!({"kind": "group", "properties": {"label": lens.legend}, "children": children});
    let mut view: Node = serde_json::from_value(view).map_err(|e| refuse("lens", e))?;
    let body = match emits {
        Some(role) => {
            let homes: BTreeMap<String, String> = candidates
                .iter()
                .filter_map(|iri| Some((home.href(iri)?, iri.clone())))
                .collect();
            mark_selects(body, role, &homes)
        }
        None => body,
    };
    view.children.extend(explanation);
    if let Some(words) = unavailable_words {
        view.children.push(words_node(words));
    }
    view.children.push(body);
    view.children.extend(
        actions::controls(inv, name, &lens, &home, &selection, resource, &candidates).await?,
    );
    model::validate(&view)?;
    Ok(view)
}

/// The most IRIs one `selected=` set holds (ledger #3942): a workspace's roles, one IRI each
/// ([`crate::workspace::MAX_ROLES`]).
pub const MAX_SELECTED: usize = crate::workspace::MAX_ROLES;
/// A view's sentence of how many of the selection it holds (ledger #3942), value
/// `{held} {of} {view}`: the html face carries it as `data-ui-holds` and `data-ui-view`, and the shell's script says every
/// view's count in one `#status` sentence when the page arrives.
pub const HOLDS: &str = "urn:iki:ui:hint:role:holds";

/// A request-local `selected=` set (ledger #3942): IRIs separated by spaces (as a URL's `+` or
/// `%20`), each one RDF IRI, at most [`MAX_SELECTED`], in the order given, each once. An empty
/// value is the empty set.
pub fn selected_set(value: &str) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = Vec::new();
    for v in value.split_ascii_whitespace() {
        actions::graph_term(v)?;
        if !out.iter().any(|o| o == v) {
            out.push(v.to_string());
        }
    }
    if out.len() > MAX_SELECTED {
        return Err(refuse(
            "selected",
            format!(
                "{} IRIs are selected; a selection holds at most {MAX_SELECTED}",
                out.len()
            ),
        ));
    }
    Ok(out)
}

/// A `selected=` value in its canonical form (ledger #3942): its IRIs sorted, each once,
/// separated by one space, so one set is one screen name and one cache entry. What is not an
/// IRI is kept, for [`selected_set`] to refuse in words.
pub fn canonical_selected(value: &str) -> String {
    value
        .split_ascii_whitespace()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words a view says about the selection: how many of it the view holds, and which.
fn holds_node(
    legend: &str,
    selected: &std::collections::BTreeSet<String>,
    held: &std::collections::BTreeSet<String>,
) -> Json {
    let of = selected.len();
    let n = held.len();
    let which = if n == 0 {
        String::new()
    } else {
        format!(": {}", held.iter().cloned().collect::<Vec<_>>().join(", "))
    };
    // The hint's text is bounded; the view's name in it is cut at a character, never mid one.
    let mut hint = format!("{n} {of} {legend}");
    while hint.len() > model::MAX_HINT_BYTES {
        hint.pop();
    }
    json!({"kind": "text", "hint": {HOLDS: hint}, "properties": {"content":
        format!("{legend} holds {n} of {of} selected{which}.")}})
}

/// A lensed screen's facet naming the selection role its pane emits (ledger #3955):
/// `lens:{lens}:facets:emits={role}:resource:{iri}`. It changes no row of the view.
pub const EMITS: &str = "emits";
/// The hint on a link to a result resource's home in a view that emits a role (ledger
/// #3955): `{role} {iri}`. A workspace makes it a selection link ([`crate::workspace`]).
pub const SELECTS: &str = "urn:iki:ui:hint:selection:selects";

/// Every link in `node` whose `href` is one of `homes` (a result resource's home link), marked
/// [`SELECTS`] with `role` and that resource.
fn mark_selects(mut node: Node, role: &str, homes: &BTreeMap<String, String>) -> Node {
    if node.kind == "link" {
        if let Some(model::Value::Text(href)) = node.properties.get("href") {
            if let Some(iri) = homes.get(href) {
                node.hint.insert(
                    SELECTS.into(),
                    model::Hint::Plain(model::Value::Text(format!("{role} {iri}"))),
                );
            }
        }
    }
    node.children = node
        .children
        .into_iter()
        .map(|c| mark_selects(c, role, homes))
        .collect();
    node.replacement = node
        .replacement
        .map(|r| Box::new(mark_selects(*r, role, homes)));
    node
}

/// The request for a lensed view's result, `chosen` its facets: one resource per combination,
/// so each is its own cached result. The column page is presentation, never part of it.
fn result_request(name: &str, resource: &str, chosen: &Selection) -> Result<Request, Error> {
    let mut request = Request::new(
        Verb::Source,
        iri(&format!("{NAME}{name}:focus:{resource}"))?,
    );
    for (k, v) in chosen.iter().filter(|(k, _)| k.as_str() != "page") {
        request = request.with_arg(k.clone(), ArgRef::Inline(v.clone().into_bytes()));
    }
    Ok(request)
}

/// The most facet values one render counts: each count is a query, and a cut recomputes them.
pub const MAX_COUNTS: usize = 64;

/// What a facet value says when the caller may not read what the lens reads.
const NOT_READABLE: &str = "Not counted: you may not read what this lens reads.";

/// A facet value's live count in words (ledger #3945): how many rows the view would show with
/// `value` chosen for `facet` in place of its current choice, the other facets kept. It is the
/// same result request the view makes when that value is chosen, so the same query, context
/// and the caller's capability, and the same cached result: a value over what the caller may
/// not read is never counted, only said to be not counted. A count never fails the view: one
/// that cannot be read for any other reason says so.
async fn count(
    inv: &Invocation<'_>,
    name: &str,
    resource: &str,
    lens: &Lens,
    chosen: &Selection,
    facet: &Facet,
    value: &str,
) -> String {
    const UNREAD: &str = "Not counted: the count could not be read.";
    let mut with = chosen.clone();
    with.insert(facet.name.clone(), value.to_string());
    let Ok(request) = result_request(name, resource, &with) else {
        return UNREAD.into();
    };
    let r = match inv.issue(request).await {
        Ok(r) => r,
        Err(Error::Denied(_)) => return NOT_READABLE.into(),
        Err(_) => return UNREAD.into(),
    };
    // What the view would show of the same result, past a `large` limit too.
    let Ok(large::Answer { rows, .. }) = lens.answer(&r) else {
        return UNREAD.into();
    };
    count_words(&rows)
}

fn count_words(rows: &Rows) -> String {
    match (rows.rows.len(), rows.past) {
        (n, true) => format!("Selects more than {n} rows."),
        (0, _) => "Selects no rows.".into(),
        (1, _) => "Selects 1 row.".into(),
        (n, _) => format!("Selects {n} rows."),
    }
}

/// The html face's hint that a checkbox starts checked.
pub const CHECKED: &str = "urn:iki:ui:hint:html:checked";
/// The native face's hint that a facet checkbox starts checked.
pub const GPUI_CHECKED: &str = "urn:iki:ui:hint:gpui:checked";

fn chooser_node(choices: &[String], chosen: &str) -> Json {
    let options: Vec<Json> = choices
        .iter()
        .map(|c| json!({"kind": "option", "properties": {"label": c, "value": c}}))
        .collect();
    // Radio buttons where the face claims the hint (ledger #3537), else its select.
    json!({"kind": "choice", "properties": {"label": "Lens", "name": "lens", "value": chosen},
        "hint": { model::RADIO: "radio" }, "children": options})
}

/// The lenses a resource declares (instance, dataset, types), without the default; empty
/// when it declares none.
pub async fn declared(inv: &Invocation<'_>, resource: &str) -> Result<Vec<String>, Error> {
    let all = lenses_of(inv, resource).await?;
    Ok(if all.len() == 1 { Vec::new() } else { all })
}

/// The lens chooser a resource's own view offers when it declares lenses: a GET form to the
/// html route of its first lens, whose `lens=` picks any of them.
pub async fn chooser(inv: &Invocation<'_>, resource: &str) -> Result<Option<Node>, Error> {
    let names = declared(inv, resource).await?;
    let Some(first) = names.first() else {
        return Ok(None);
    };
    let form = json!({"kind": "form", "properties": {
        "label": "Lenses", "method": "get", "action": html_href(first, resource, &Selection::new()),
        "description": "See this resource through one of its lenses."}, "children": [
        chooser_node(&names, first),
        {"kind": "button", "properties": {"label": "Open"}},
    ]});
    Ok(Some(
        serde_json::from_value(form).map_err(|e| refuse("lens", e))?,
    ))
}

/// The html screen name of a lensed view: `lens:{lens}[:facets:{k=v&…}]:resource:{iri}`,
/// the facet values percent-encoded.
pub fn screen_name(lens: &str, resource: &str, chosen: &Selection) -> String {
    if chosen.is_empty() {
        return format!("lens:{lens}:resource:{resource}");
    }
    let facets: Vec<String> = chosen
        .iter()
        .map(|(k, v)| format!("{k}={}", pct(v)))
        .collect();
    format!(
        "lens:{lens}:facets:{}:resource:{resource}",
        facets.join("&")
    )
}

/// Where a browser opens a lensed view as a PAGE, in the shell (ledger #3538):
/// `/lens/name/{lens}/resource/{iri}`, the IRI percent-encoded as one segment, and the chosen
/// facets (with `lens=`, so they are read) as the query. A host's door routes it onto its page
/// family's `{base}page:lens:{lens}:resource:{+iri}` ([`crate::Pages::lenses`]).
pub fn html_href(lens: &str, resource: &str, chosen: &Selection) -> String {
    let mut out = format!("{PAGE_PATH}{}/resource/{}", pct(lens), pct(resource));
    if !chosen.is_empty() {
        out.push_str(&format!("?lens={}", pct(lens)));
        for (k, v) in chosen {
            out.push_str(&format!("&{}={}", pct(k), pct(v)));
        }
    }
    out
}

/// A lensed page link as a screen name, for faces which navigate without a web door.
/// The same route and percent encoding as [`html_href`]; other routes are refused.
pub fn screen_from_href(href: &str) -> Result<String, Error> {
    let (path, query) = href.split_once('?').unwrap_or((href, ""));
    let (name, resource) = path
        .strip_prefix(PAGE_PATH)
        .and_then(|p| p.split_once("/resource/"))
        .ok_or_else(|| refuse("href", "not a lensed page route"))?;
    let mut name = unpct(name)?;
    let resource = unpct(resource)?;
    iri(&resource)?;
    if resource
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '?' | '#' | '%' | '<' | '>' | '"'))
    {
        return Err(refuse(
            "href",
            "a lensed page resource carries no ? # % or space",
        ));
    }
    let mut chosen = Selection::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair
            .split_once('=')
            .ok_or_else(|| refuse("href", "a query parameter needs a value"))?;
        let k = unpct(&k.replace('+', " "))?;
        let v = unpct(&v.replace('+', " "))?;
        if !variable_name(&k) {
            return Err(refuse("href", "a parameter needs a variable name"));
        }
        if k == "lens" {
            name = v;
        } else if !v.is_empty() && chosen.insert(k, v).is_some() {
            return Err(refuse("href", "choose one value per parameter"));
        }
    }
    if !lens_name_ok(&name) {
        return Err(refuse("lens", "not a lens name"));
    }
    Ok(screen_name(&name, &resource, &chosen))
}

/// The door path a lensed page is served at, before its lens's name: `/lens/name/`.
pub const PAGE_PATH: &str = "/lens/name/";

/// Where htmx swaps a lensed view in as a FRAGMENT, no shell: the html face of its screen,
/// `/ui/html:screen:lens:…` (the door's `/ui/{+rest}` route).
pub fn fragment_href(lens: &str, resource: &str, chosen: &Selection) -> String {
    let name = screen_name(lens, resource, chosen);
    let mut out = String::from("/ui/html:screen:");
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~:@!$'()*+,;=".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn lens_name_ok(lens: &str) -> bool {
    !lens.is_empty()
        && !matches!(lens, "." | "..")
        && lens
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

/// The screen a lensed PAGE shows: its name (`lens:{lens}[:facets:{…}]:resource:{iri}`, the
/// IRI as the door gave it, percent-encoded or not) read, the IRI decoded and checked (an
/// absolute IRI with no `?`, `#`, `%` or space, so it stays one name), and the request's `lens=`
/// and facets folded in ([`fold`]). Anything else is refused with `InvalidArgument` before
/// anything is read.
pub fn page_screen(inv: &Invocation<'_>, name: &str) -> Result<String, Error> {
    let (lens, chosen, resource) = parse_screen(name).ok_or_else(|| {
        refuse(
            "name",
            format!("`{name}` is not lens:{{lens}}:resource:{{iri}}"),
        )
    })??;
    if !lens_name_ok(&lens) {
        return Err(refuse("lens", format!("`{lens}` is not a lens name")));
    }
    let resource = unpct(&resource)?;
    if resource
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '?' | '#' | '%' | '<' | '>' | '"'))
    {
        return Err(refuse(
            "iri",
            format!("`{resource}`: a lensed page's resource carries no ? # % or space"),
        ));
    }
    iri(&resource)?;
    fold(inv, &screen_name(&lens, &resource, &chosen))
}

/// `urn:iki:ui:lens:title:lens:{lens}[:facets:{…}]:resource:{iri}`: a lensed page's title,
/// the lens's legend and the resource (its name when the lens cannot be read).
pub const TITLE: &str = "urn:iki:ui:lens:title:";

/// The door of a lensed name, `{prefix}lens:{lens}[:facets:{…}]:resource:{iri}`, as a core
/// template: `{prefix}lens:{lens}:resource:{iri}`. A grammar of our own would be
/// `ik:matchKind "custom"`, which core's declarations refuse to rebuild, so a host that writes
/// its arrangement out and builds it again (`urn:iki:host:arrangement`) could not (ledger
/// #3814). The template matches every lensed name: on one with facets, `{lens}` captures
/// `{lens}:facets:{…}` too. So the endpoint never reads `lens` alone; it joins the captures
/// back into the name with [`lensed_name`] and reads that with [`parse_screen`].
pub(crate) fn lensed_door(prefix: &str) -> ikigai_core::UriTemplate {
    ikigai_core::UriTemplate::parse(format!("{prefix}lens:{{lens}}:resource:{{iri}}"))
        .expect("a lensed template")
}

/// The lensed screen name (`lens:{lens}[:facets:{…}]:resource:{iri}`) a [`lensed_door`]
/// matched, joined from its captures exactly as it came. `NotFound` for one [`parse_screen`]
/// does not read as a lensed name (`lens:a:b:resource:x`, say), and its refusal for one whose
/// facets are malformed.
pub(crate) fn lensed_name(inv: &Invocation<'_>) -> Result<String, Error> {
    let lens = inv.bindings.get("lens").unwrap_or_default();
    let resource = inv.bindings.get("iri").unwrap_or_default();
    let name = format!("lens:{lens}:resource:{resource}");
    match parse_screen(&name) {
        Some(Ok(_)) => Ok(name),
        Some(Err(e)) => Err(e),
        None => Err(Error::NotFound(name)),
    }
}

pub(crate) fn pct(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub(crate) fn unpct(v: &str) -> Result<String, Error> {
    let b = v.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = v
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or_else(|| refuse("facets", "a bad percent escape"))?;
            out.push(h);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| refuse("facets", "not UTF-8"))
}

/// A lensed screen name as a compose template expands it (`{screen}`, its `:` escaped),
/// unescaped once; any other name as it is.
pub fn unescape_screen(name: &str) -> String {
    let lower = name.get(..12).unwrap_or(name).to_ascii_lowercase();
    // A workspace's face name (ledger #3950) and a view's (ledger #5404) escape the same way.
    // A ui-config's preview (ledger #5534) too.
    if lower.starts_with("lens%3a")
        || lower.starts_with("workspace%3a")
        || lower.starts_with("view%3a")
        || lower.starts_with("config%3a")
    {
        unpct(name).unwrap_or_else(|_| name.to_string())
    } else {
        name.to_string()
    }
}

/// A lensed screen name parsed: (lens, facets, resource). `None` when it is not one.
pub fn parse_screen(name: &str) -> Option<Result<(String, Selection, String), Error>> {
    let rest = name.strip_prefix("lens:")?;
    let (lens, rest) = rest.split_once(':')?;
    let (facets, resource) = match rest.strip_prefix("facets:") {
        Some(r) => r.split_once(":resource:")?,
        None => ("", rest.strip_prefix("resource:")?),
    };
    if lens.is_empty() || resource.is_empty() {
        return None;
    }
    let mut chosen = Selection::new();
    for pair in facets.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = match pair.split_once('=') {
            Some(kv) => kv,
            None => return Some(Err(refuse("facets", format!("`{pair}` is not name=value")))),
        };
        match unpct(v) {
            Ok(v) => {
                chosen.insert(k.to_string(), v);
            }
            Err(e) => return Some(Err(e)),
        }
    }
    Some(Ok((lens.to_string(), chosen, resource.to_string())))
}

/// The screen a browser's request names: a lensed screen with the request's `lens=` and facet
/// parameters folded in (the form sends `lens` always, so with it the facets are exactly the
/// request's), else `screen` itself.
pub fn fold(inv: &Invocation<'_>, screen: &str) -> Result<String, Error> {
    let screen = &unescape_screen(screen);
    let Some(parsed) = parse_screen(screen) else {
        return Ok(screen.to_string());
    };
    let (mut lens, mut chosen, resource) = parsed?;
    if crate::args::given(inv, "lens") {
        lens = crate::args::inline_str(inv, "lens")?.to_string();
        if lens.is_empty()
            || !lens
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return Err(refuse("lens", format!("`{lens}` is not a lens name")));
        }
        chosen = given(inv)?
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
    }
    for key in ["selected", "target", "dropped"] {
        if crate::args::given(inv, key) {
            let value = crate::args::inline_str(inv, key)?;
            if value.is_empty() {
                chosen.remove(key);
            } else {
                chosen.insert(key.into(), value.into());
            }
        }
    }
    // One set, one screen: "a b" and "b a" are one request, so one cache entry (ledger #3942).
    if let Some(v) = chosen.get_mut("selected") {
        *v = canonical_selected(v);
    }
    Ok(screen_name(&lens, &resource, &chosen))
}

/// A lensed screen's `Exists` (ledger #3953): whether its lens is there for the caller, asked
/// with `Exists` of the lens's definition, without reading the resource or running the lens.
/// The operations lens is ikigai-ui's own, always there. A denial or a missing lens is the
/// definition's error, as for `Source`. Undeclared, as [`crate::screen`]'s screens' `Exists`:
/// the kernel routes it here under `Source`'s requires.
async fn lens_exists(inv: &Invocation<'_>, lens: &str) -> Result<Representation, Error> {
    if lens == "operations" {
        return Ok(crate::screen::exists_answer(true).with_expiry(ikigai_core::Expiry::Always));
    }
    let at = format!("{NAME}{lens}");
    let answer = inv.issue(Request::new(Verb::Exists, iri(&at)?)).await?;
    let yes = answer.bytes.trim_ascii() != b"false";
    Ok(crate::screen::exists_answer(yes).with_expiry(answer.expiry))
}

/// The lensed screens, in [`crate::space`].
pub(crate) fn bind_screens(space: EndpointSpace) -> EndpointSpace {
    space.bind(
        lensed_door(TITLE),
        AsyncFnEndpoint::new("ui-lens-title", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let name = lensed_name(inv)?;
                let (lens, _, resource) =
                    parse_screen(&name).ok_or_else(|| Error::NotFound(name.clone()))??;
                let legend = match read_lens(inv, &lens).await {
                    Ok(l) => l.legend,
                    Err(_) => lens,
                };
                Ok(Representation::new(
                    ReprType::new(crate::HTML),
                    format!("{legend}: {resource}").into_bytes(),
                )
                .cacheable())
            })
        })
        .with_description(
            Description::new("ui-lens-title")
                .input(ikigai_core::ArgSpec::new("lens").summary("the lens's name").class("http://www.w3.org/2001/XMLSchema#string").binding().example("contact-list"))
                .input(ikigai_core::ArgSpec::new("iri").summary("the resource").class(XSD_ANY_URI).binding().example(crate::scene::EXAMPLE_GRAPH))
                .title("A lensed page's title")
                .summary("The title a lensed page's shell shows: the lens's legend and the resource, as text.")
                .verb(Verb::Source)
                .output(crate::HTML),
        ),
    )
    .bind(
        lensed_door(crate::screen::SCREEN_PREFIX),
        AsyncFnEndpoint::new("ui-screen-lens", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let name = lensed_name(inv)?;
                let (lens, chosen, resource) =
                    parse_screen(&name).ok_or_else(|| Error::NotFound(name.clone()))??;
                iri(&resource)?;
                if inv.request.verb == Verb::Exists {
                    return lens_exists(inv, &lens).await;
                }
                let n = lensed(inv, &lens, &resource, &chosen).await?;
                let rep = crate::model_face(inv, &n)?;
                Ok(if lens == "operations" { rep.with_expiry(ikigai_core::Expiry::Always) } else { rep })
            })
        })
        .with_description(
            Description::new("ui-screen-lens")
                .input(ikigai_core::ArgSpec::new("lens").summary("the lens's name").class("http://www.w3.org/2001/XMLSchema#string").binding().example("contact-list"))
                .input(ikigai_core::ArgSpec::new("iri").summary("the resource").class(XSD_ANY_URI).binding().example(crate::scene::EXAMPLE_GRAPH))
                .input(dropped_arg())
                .title("A lensed view as a screen")
                .summary("The lensed view, named as a screen so the html face renders it: urn:iki:ui:html:screen:lens:{lens}:resource:{iri} opens it in a browser, and its form's lens= and facet parameters pick another.")
                .verb(Verb::Source)
                .output(model::MEDIA_TYPE)
                .output(model::JSON_LD),
        ),
    )
}

fn data(bytes: Vec<u8>, media: &str) -> Representation {
    Representation::new(ReprType::new(media), bytes).cacheable()
}

/// `urn:iki:ui:lens:name:{lens}:focus:{iri}`.
pub(crate) fn result_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-lens-result", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let name = inv.bindings.get("lens").unwrap_or_default().to_string();
            let resource = inv.bindings.get("iri").unwrap_or_default().to_string();
            iri(&resource)?;
            let lens = read_lens(inv, &name).await?;
            let chosen = lens.select(given(inv)?)?;
            result(inv, &name, &lens, &resource, &chosen).await
        })
    })
    .with_description(
        Description::new("ui-lens-result").input(ikigai_core::ArgSpec::new("lens").summary("the lens's name").class("http://www.w3.org/2001/XMLSchema#string").binding().example("graph")).input(ikigai_core::ArgSpec::new("iri").summary("the resource").class(XSD_ANY_URI).binding().example(crate::scene::EXAMPLE_GRAPH))
            .input(page_arg())
            .open_arguments(FACET_ARGUMENTS)
            .title("A lens's result for a resource")
            .summary("The lens's read-only query run for the resource, bound as a term to its focus variable, under the caller's capability. A SELECT or ASK answers with SPARQL results JSON; a CONSTRUCT with its result graph as JSON-LD (application/ld+json), the face the graph renderer's scene reads.")
            .verb(Verb::Source)
            .output(RESULTS),
    )
}

/// [`PREPARE`]: a lens query (`content`, SPARQL) to its prepared form, [`PREPARED`].
pub(crate) fn prepare_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "ui-lens-prepare",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let text = std::str::from_utf8(crate::args::inline_arg(inv, "content")?)
                    .map_err(|_| refuse("content", "a lens query is UTF-8"))?;
                let prepared = prepare(text)?;
                PREPARED_COUNT.fetch_add(1, Ordering::SeqCst);
                Ok(data(
                    serde_json::to_vec(&prepared).expect("a prepared query"),
                    PREPARED,
                ))
            })
        },
    )
    .with_description(
        Description::new("ui-lens-prepare")
            .title("The lens query preparer")
            .summary(
                "A lens's SPARQL query prepared: its words read, checked read-only (SELECT, \
                 CONSTRUCT or ASK, no update keyword), and every SERVICE it names resolved to \
                 an IRI. Pure: the same text is prepared once and cached.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .transreptor([QUERY], [PREPARED])
            .lossy()
            .input(
                ikigai_core::ArgSpec::new("content")
                    .summary("the query, SPARQL text")
                    .class("http://www.w3.org/2001/XMLSchema#string"),
            )
            .output(PREPARED),
    )
}

/// `urn:iki:ui:lens:name:{lens}:prepared`.
pub(crate) fn prepared_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-lens-prepared", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let name = inv.bindings.get("lens").unwrap_or_default().to_string();
            if name.is_empty() || name.contains(':') {
                return Err(Error::NotFound(inv.request.target.as_str().to_string()));
            }
            let lens = read_lens(inv, &name).await?;
            let query_at = lens
                .query
                .clone()
                .unwrap_or_else(|| format!("{NAME}{name}:query"));
            let source = inv
                .issue(Request::new(Verb::Source, iri(&query_at)?))
                .await?;
            let source_expiry = source.expiry;
            if source.bytes.len() > MAX_BYTES {
                return Err(refuse("query", format!("{query_at}: the lens query is too large")));
            }
            let prepared = inv
                .issue(
                    Request::new(Verb::Source, iri(PREPARE)?)
                        .with_arg("as", ArgRef::Inline(PREPARED.into()))
                        .with_arg("content", ArgRef::Inline(source.bytes)),
                )
                .await
                .map_err(|e| match e {
                    Error::InvalidArgument { name: n, detail } => {
                        refuse(&n, format!("{query_at}: {detail}"))
                    }
                    other => other,
                })?;
            let p: Prepared = serde_json::from_slice(&prepared.bytes)
                .map_err(|e| Error::Endpoint(format!("{PREPARE}: {e}")))?;
            p.check(&lens.services)
                .map_err(|e| match e {
                    Error::InvalidArgument { name: n, detail } => {
                        refuse(&n, format!("{query_at}: {detail}"))
                    }
                    other => other,
                })?;
            // A per-row lens's rows also hold its source's columns. A source that is itself
            // per-row is refused when the lens is read, so it is never followed here.
            let mut columns = large::projection(&p);
            if let (Some(per_row), Some(_)) = (&lens.per_row, &lens.large) {
                let source = read_lens(inv, &per_row.lens).await?;
                if source.per_row.is_none() {
                    columns.extend(large::projection(&read_prepared(inv, &per_row.lens).await?));
                }
            }
            lens.check_large_over(&name, &columns)?;
            let mut rep = data(prepared.bytes, PREPARED);
            // No fresher than its source and its preparation.
            rep.expiry = rep
                .expiry
                .most_restrictive(source_expiry)
                .most_restrictive(prepared.expiry);
            Ok(rep)
        })
    })
    .with_description(
        Description::new("ui-lens-prepared")
            .input(ikigai_core::ArgSpec::new("lens").summary("the lens's name").class("http://www.w3.org/2001/XMLSchema#string").binding().example("graph"))
            .title("A lens's query, prepared")
            .summary("The lens's query source (urn:iki:ui:lens:name:{lens}:query, or the IRI its query names) prepared by urn:iki:ui:lens:prepare, its SERVICEs checked against the lens's list. Cached and golden-threaded from the source: an edit to the query re-prepares exactly the lenses over it.")
            .verb(Verb::Source)
            .output(PREPARED),
    )
}

/// `urn:iki:ui:lens:resource:{iri}`.
pub(crate) fn resource_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-lens-resource", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let resource = inv.bindings.get("iri").unwrap_or_default().to_string();
            iri(&resource)?;
            let names = lenses_of(inv, &resource).await?;
            Ok(data(serde_json::to_vec(&names).expect("names"), "application/json"))
        })
    })
    .with_description(
        Description::new("ui-lens-resource").input(ikigai_core::ArgSpec::new("iri").summary("the resource").class(XSD_ANY_URI).binding().example(crate::scene::EXAMPLE_GRAPH))
            .title("A resource's lenses")
            .summary("Its lens names in precedence: the instance's, the dataset's, each type's, then graph.")
            .verb(Verb::Source)
            .output("application/json"),
    )
}

/// `urn:iki:ui:renderer:name:{name}`: the compiled-in renderers.
pub(crate) fn renderer_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-renderer", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let name = inv.bindings.get("name").unwrap_or_default().to_string();
            let (_, t) = RENDERERS
                .iter()
                .find(|(n, _)| *n == name)
                .ok_or_else(|| Error::NotFound(format!("{RENDERER}{name}")))?;
            Ok(data(t.as_bytes().to_vec(), "application/json"))
        })
    })
    .with_description(
        Description::new("ui-renderer").input(ikigai_core::ArgSpec::new("name").summary("the renderer's name").class("http://www.w3.org/2001/XMLSchema#string").binding().example("graph"))
            .title("A renderer, a named template")
            .summary("A model template that repeats, boundedly, over a lens's result rows: graph, table, list, thread, board, tree, timeline, map, session, violations, split, answer, passage, entity-card, disagreement-list. A lens whose renderer is construct has no template: its CONSTRUCT builds the model.")
            .verb(Verb::Source)
            .output("application/json"),
    )
}

/// `urn:iki:ui:home:resource:{iri}`.
pub(crate) fn home_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-home", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let resource = inv.bindings.get("iri").unwrap_or_default().to_string();
            let home = match optional(inv, HOME_TABLE).await? {
                Some(b) => Home::parse(&b)?,
                None => Home::default(),
            };
            let href = home
                .href(&resource)
                .ok_or_else(|| refuse("iri", format!("`{resource}` is not an IRI")))?;
            Ok(data(href.into_bytes(), "text/plain"))
        })
    })
    .with_description(
        Description::new("ui-home")
            .input(
                ikigai_core::ArgSpec::new("iri")
                    .summary("the resource")
                    .class(XSD_ANY_URI)
                    .binding()
                    .example(crate::scene::EXAMPLE_GRAPH),
            )
            .title("Where a resource links")
            .summary("The home mapping's longest matching prefix, else the resource's own view.")
            .verb(Verb::Source)
            .output("text/plain"),
    )
}

/// `urn:iki:ui:lens:report:{iri}`: `{iri}`'s SHACL report, a graph a lens joins to the data.
pub(crate) fn report_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-lens-report", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let graph = inv.bindings.get("iri").unwrap_or_default().to_string();
            iri(&graph)?;
            // The data as Turtle, read under the caller's capability (one the caller may not
            // read is refused here, and the lens says so in words) through the store the lens
            // runs on, which reads any RDF face, within its time and answer budgets.
            let data = inv
                .issue(
                    Request::new(Verb::Source, iri("urn:sparql:construct")?)
                        .with_arg(
                            "query",
                            ArgRef::Inline(b"CONSTRUCT { ?s ?p ?o } WHERE { ?s ?p ?o }".to_vec()),
                        )
                        .with_arg("graph", ArgRef::Inline(graph.clone().into_bytes()))
                        .with_arg("as", ArgRef::Inline(b"text/turtle".to_vec())),
                )
                .await?
                .bytes;
            // The shapes by reference, so the report follows their golden thread as well.
            inv.issue(
                Request::new(Verb::Source, iri("urn:shacl:validate")?)
                    .with_arg("data", ArgRef::Inline(data))
                    .with_arg("shapes", ArgRef::Inline(format!("{SHAPES}{graph}").into_bytes()))
                    .with_arg("as", ArgRef::Inline(b"text/turtle".to_vec())),
            )
            .await
        })
    })
    .with_description(
        Description::new("ui-lens-report")
            .input(
                ikigai_core::ArgSpec::new("iri")
                    .summary("the data graph")
                    .class(XSD_ANY_URI)
                    .binding()
                    .example(crate::scene::EXAMPLE_GRAPH),
            )
            .title("A graph's SHACL report")
            .summary("urn:shacl:validate over the graph, as Turtle through urn:sparql:construct, against urn:iki:ui:lens:shapes:{iri}: the report graph, every read under the caller's capability.")
            .verb(Verb::Source)
            .output("text/turtle"),
    )
}

/// What a lensed view says when the caller may not read what the lens reads: the scopes the
/// denial names, when it names any.
/// The denial's scopes when it lists them, else its own words (the kernel's say which scope the
/// capability does not grant).
fn withheld(legend: &str, resource: &str, denial: &ikigai_core::Denial) -> String {
    let mut words =
        format!("{legend}: withheld. You may not read what this lens reads for {resource}.");
    let scopes = denial.scopes();
    if !scopes.is_empty() {
        let s = if scopes.len() == 1 { "" } else { "s" };
        words.push_str(&format!(" It needs the scope{s} {}.", scopes.join(", ")));
    } else if denial.message().contains("urn:cap:") {
        words.push_str(&format!(" The kernel says: {}.", denial.message()));
    }
    words
}

/// `urn:iki:ui:lens:readout:name:{readout}[:subject:{iri}]`: a kernel readout's Turtle face, live.
/// `subject`: the door with `:subject:{iri}` (its own id, so each door's contract is its own).
pub(crate) fn readout_endpoint(subject: bool) -> AsyncFnEndpoint {
    let id = if subject {
        "ui-lens-readout-subject"
    } else {
        "ui-lens-readout"
    };
    let description = Description::new(id).input(
        ikigai_core::ArgSpec::new("readout")
            .summary("the kernel readout: topology, catalog, actions, cache, dependents or explain")
            .class("http://www.w3.org/2001/XMLSchema#string")
            .binding()
            .example(if subject { "explain" } else { "cache" }),
    );
    let description = if subject {
        description.input(
            ikigai_core::ArgSpec::new("iri")
                .summary("the subject, passed as `thread` to dependents and `target` to explain")
                .class("http://www.w3.org/2001/XMLSchema#anyURI")
                .binding()
                .example("urn:kernel:actions"),
        )
    } else {
        description
    };
    AsyncFnEndpoint::new(id, |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let name = inv.bindings.get("readout").unwrap_or_default().to_string();
            let subject = inv.bindings.get("iri").map(str::to_string);
            let (op, argument) = READOUTS
                .iter()
                .find(|(op, _)| *op == name)
                .ok_or_else(|| {
                    refuse("readout", format!("`{name}` is not a kernel readout a lens reads"))
                })?;
            let mut request = Request::new(Verb::Source, iri(&format!("urn:kernel:{op}"))?)
                .with_arg("as", ArgRef::Inline(b"text/turtle".to_vec()));
            match (argument, subject) {
                (Some(arg), Some(s)) => {
                    iri(&s)?;
                    request = request.with_arg(*arg, ArgRef::Inline(s.into_bytes()));
                }
                (None, None) => {}
                (Some(arg), None) => {
                    return Err(refuse(
                        "iri",
                        format!("urn:kernel:{op} needs a subject, passed as `{arg}`"),
                    ))
                }
                (None, Some(_)) => {
                    return Err(refuse("iri", format!("urn:kernel:{op} takes no subject")))
                }
            }
            // Through the invocation: the caller's capability decides, and a denial is the
            // lens's withheld sentence, naming the scope. Live: never a cached composite.
            let rep = inv.issue(request).await?;
            Ok(rep.with_expiry(ikigai_core::Expiry::Always))
        })
    })
    .with_description(
        description
            .title("A kernel readout as a lens source")
            .summary("urn:kernel:{readout} as Turtle, with the subject passed as the argument the readout declares, read under the caller's capability and never cached.")
            .verb(Verb::Source)
            .output("text/turtle"),
    )
}

/// `urn:iki:ui:lens:turtle:{iri}`: `{iri}`'s Turtle face, as its own expiry says (ledger #5647).
///
/// `urn:sparql:*` asks a `graph=` source for Turtle only when its default face is plain JSON;
/// a resource whose default is a model, a page or a JSON type of its own, and which answers
/// Turtle when asked, is read here, the request carrying `as=text/turtle`. Issued through the
/// invocation, so the caller's capability decides and a denial is the lens's withheld sentence;
/// the kernel keys what it caches on that capability. The answer is returned as it came, its
/// expiry the resource's own, so a cacheable resource stays cached (cut when it is written) and a
/// live one stays live.
pub(crate) fn turtle_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-lens-turtle", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let resource = inv.bindings.get("iri").unwrap_or_default().to_string();
            let target = iri(&resource)?;
            if resource.starts_with(TURTLE) {
                return Err(refuse(
                    "iri",
                    format!("`{}` is already a Turtle face; name the resource itself", echo(&resource)),
                ));
            }
            let rep = inv
                .issue(
                    Request::new(Verb::Source, target)
                        .with_arg("as", ArgRef::Inline(b"text/turtle".to_vec())),
                )
                .await?;
            let media = rep.repr_type.media_type.as_str();
            let base = media.split(';').next().unwrap_or_default().trim();
            if !base.eq_ignore_ascii_case("text/turtle") {
                return Err(refuse(
                    "iri",
                    format!(
                        "`{}` has no Turtle face: asked for text/turtle, it answered {}",
                        echo(&resource),
                        if base.is_empty() { "no type".to_string() } else { echo(base) }
                    ),
                ));
            }
            Ok(rep)
        })
    })
    .with_description(
        Description::new("ui-lens-turtle")
            .input(
                ikigai_core::ArgSpec::new("iri")
                    .summary("the resource whose Turtle face is read")
                    .class(XSD_ANY_URI)
                    .binding()
                    .example("urn:kernel:actions"),
            )
            .title("Any resource's Turtle face as a lens source")
            .summary("The resource read as text/turtle under the caller's capability, cached or live as its own answer says; an answer in another type is refused.")
            .verb(Verb::Source)
            .output("text/turtle"),
    )
}

/// `urn:iki:ui:lens:inferred:{iri}`: what OWL 2 RL derives from `{iri}` and it does not assert.
pub(crate) fn inferred_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-lens-inferred", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let graph = inv.bindings.get("iri").unwrap_or_default().to_string();
            iri(&graph)?;
            inv.issue(
                Request::new(Verb::Source, iri("urn:reason:inferred")?)
                    .with_arg("graph", ArgRef::Inline(graph.into_bytes()))
                    .with_arg("omit-thing", ArgRef::Inline(b"true".to_vec())),
            )
            .await
        })
    })
    .with_description(
        Description::new("ui-lens-inferred")
            .input(
                ikigai_core::ArgSpec::new("iri")
                    .summary("the asserted graph")
                    .class(XSD_ANY_URI)
                    .binding()
                    .example(crate::scene::EXAMPLE_GRAPH),
            )
            .title("What a graph's reasoning derives")
            .summary("urn:reason:inferred over the graph: the OWL 2 RL entailments it does not assert, owl:Thing omitted, read under the caller's capability.")
            .verb(Verb::Source)
            .output("text/turtle"),
    )
}

/// `urn:iki:ui:view:lens:{lens}:resource:{iri}`.
pub(crate) fn view_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new("ui-view-lens", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        Box::pin(async move {
            let name = inv.bindings.get("lens").unwrap_or_default().to_string();
            let resource = inv.bindings.get("iri").unwrap_or_default().to_string();
            iri(&resource)?;
            let chosen: Selection = given(inv)?
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            let n = lensed(inv, &name, &resource, &chosen).await?;
            let rep = crate::model_face(inv, &n)?;
            Ok(if name == "operations" { rep.with_expiry(ikigai_core::Expiry::Always) } else { rep })
        })
    })
    .with_description(
        Description::new("ui-view-lens").input(ikigai_core::ArgSpec::new("lens").summary("the lens's name").class("http://www.w3.org/2001/XMLSchema#string").binding().example("graph")).input(ikigai_core::ArgSpec::new("iri").summary("the resource").class(XSD_ANY_URI).binding().example(crate::scene::EXAMPLE_GRAPH))
            .input(page_arg())
            .input(emits_arg())
            .input(selected_arg())
            .input(target_arg())
            .input(dropped_arg())
            .open_arguments(FACET_ARGUMENTS)
            .title("A resource through a lens")
            .summary("The lens's legend, a chooser among the resource's lenses, and its renderer filled with the lens's result.")
            .verb(Verb::Source)
            .output(model::MEDIA_TYPE)
            .output(model::JSON_LD),
    )
}

pub(crate) fn fixed(
    id: &str,
    title: &str,
    media: &'static str,
    bytes: impl Into<Vec<u8>>,
) -> FnEndpoint {
    let bytes: Vec<u8> = bytes.into();
    FnEndpoint::new(id, move |_: &Invocation<'_>| Ok(data(bytes.clone(), media))).with_description(
        Description::new(id)
            .title(title)
            .summary(title)
            .verb(Verb::Source)
            .output(media),
    )
}

pub(crate) fn bind_lens(
    space: EndpointSpace,
    name: &str,
    lens: &'static str,
    query: &'static str,
) -> EndpointSpace {
    space
        .bind(
            Exact::new(format!("{NAME}{name}")),
            fixed(
                &format!("ui-lens-{name}"),
                "A lens",
                "application/json",
                lens,
            ),
        )
        .bind(
            Exact::new(format!("{NAME}{name}:query")),
            fixed(
                &format!("ui-lens-{name}-query"),
                "A lens's query",
                "application/sparql-query",
                query,
            ),
        )
}

/// `urn:iki:ui:lens:name:graph`: the default lens, in [`crate::space`].
pub(crate) fn default_lens() -> FnEndpoint {
    fixed(
        "ui-lens-graph",
        "The default lens",
        "application/json",
        DEFAULT_LENS.0,
    )
}

/// `urn:iki:ui:lens:name:graph:query`: the default lens's query.
pub(crate) fn default_query() -> FnEndpoint {
    fixed(
        "ui-lens-graph-query",
        "The default lens's query",
        "application/sparql-query",
        DEFAULT_LENS.1,
    )
}

/// The example lenses ([`EXAMPLES`]), their demo graph ([`DEMO_GRAPH`]) and its instance list;
/// the contact graph's instance list, which names them, and its shapes ([`EXAMPLE_SHAPES`]); the
/// example log segment ([`EXAMPLE_LOG`]) and its list. The `shacl-violations` and
/// `asserted-vs-derived` lenses need `urn:shacl:validate` and `urn:reason:inferred` bound beside
/// it.
/// A host places it AFTER its own lenses, so a host's binding of the same name wins.
pub fn examples() -> EndpointSpace {
    let mut space = EndpointSpace::new();
    for (name, lens, query) in EXAMPLES {
        space = bind_lens(space, name, lens, query);
    }
    knowledge_examples(space)
        .bind(
            Exact::new(DEMO_GRAPH),
            fixed(
                "ui-lens-demo-graph",
                "Lens renderer demo data",
                "text/turtle",
                include_str!("../assets/lens/demo.ttl"),
            ),
        )
        .bind(
            Exact::new(format!("{INSTANCE}{DEMO_GRAPH}")),
            fixed(
                "ui-lens-demo-instance",
                "Demo lenses",
                "application/json",
                r#"["demo-thread", "demo-board", "demo-tree", "demo-timeline", "demo-map"]"#,
            ),
        )
        .bind(
            Exact::new(format!("{INSTANCE}{}", crate::scene::EXAMPLE_GRAPH)),
            fixed(
                "ui-lens-instance-contact",
                "The contact graph's lenses",
                "application/json",
                include_str!("../assets/lens/contact-instance.json"),
            ),
        )
        .bind(
            Exact::new(format!("{SHAPES}{}", crate::scene::EXAMPLE_GRAPH)),
            fixed(
                "ui-lens-shapes-contact",
                "The shapes the contact graph is held to",
                "text/turtle",
                EXAMPLE_SHAPES,
            ),
        )
        .bind(
            Exact::new(EXAMPLE_LOG),
            fixed(
                "ui-example-graph-log",
                "An example log segment, in PROV-O",
                "application/ld+json",
                EXAMPLE_LOG_JSON_LD,
            ),
        )
        .bind(
            Exact::new(format!("{INSTANCE}{EXAMPLE_LOG}")),
            fixed(
                "ui-lens-instance-log",
                "The example log segment's lenses",
                "application/json",
                include_str!("../assets/lens/log-instance.json"),
            ),
        )
}

const KNOWLEDGE_EXAMPLE: &str = "urn:iki:ui:example:knowledge:";

fn knowledge_examples(mut space: EndpointSpace) -> EndpointSpace {
    for (resource, lenses) in [
        ("answer", r#"["answer"]"#),
        ("abstain", r#"["answer"]"#),
        ("answer#claim-1", r#"["passage"]"#),
        ("answer#claim-2", r#"["passage"]"#),
        ("passage-a", r#"["passage"]"#),
        ("passage-b", r#"["passage"]"#),
        ("passage-c", r#"["passage"]"#),
        ("entity", r#"["entity-card", "entity-neighborhood"]"#),
        ("disagreements", r#"["disagreement-list"]"#),
    ] {
        space = space.bind(
            Exact::new(format!("{INSTANCE}{KNOWLEDGE_EXAMPLE}{resource}")),
            fixed(
                &format!("ui-knowledge-lenses-{}", resource.replace('#', "-")),
                "Knowledge lenses",
                "application/json",
                lenses,
            ),
        );
    }
    for (revision, bytes) in [
        (
            "timetable-v2",
            include_str!("../assets/lens/timetable-v2.jsonld"),
        ),
        (
            "bulletin-v1",
            include_str!("../assets/lens/bulletin-v1.jsonld"),
        ),
        ("guide-v3", include_str!("../assets/lens/guide-v3.jsonld")),
    ] {
        space = space.bind(
            Exact::new(format!("{KNOWLEDGE_EXAMPLE}{revision}")),
            fixed(
                &format!("ui-knowledge-{revision}"),
                "Source document revision",
                GRAPH,
                bytes,
            ),
        );
    }
    space.bind(
        Exact::new("urn:iki:ui:example:graph:knowledge"),
        fixed(
            "ui-knowledge-graph",
            "Knowledge lens fixture",
            "text/turtle",
            include_str!("../assets/lens/knowledge.ttl"),
        ),
    )
}

#[cfg(test)]
mod tests {

    /// Ledger #4775: of the separators `urn:sparql:*` splits `graph=` on, only the comma is
    /// legal in an IRI. Space, tab and newline are refused as "not an IRI" before the
    /// separator check, so that check names the comma alone.
    #[test]
    fn only_a_comma_reaches_the_separator_refusal() {
        for g in ["urn:a urn:b", "urn:a\turn:b", "urn:a\nurn:b"] {
            let e = iri(g).expect_err(g).to_string();
            assert!(e.contains("is not an IRI"), "{g:?}: {e}");
        }
        assert!(iri("urn:a,urn:b").is_ok(), "a comma is legal in an IRI");
        assert!(comma_refusal("L", "urn:a").is_none());
        assert_eq!(
            comma_refusal("L", "urn:a,urn:b").unwrap().to_string(),
            "invalid argument `graph`: L: the graph `urn:a,urn:b` holds a comma, which \
             separates graphs in a `graph=` list, so this lens cannot read it as one graph."
        );
    }

    /// Ledger #4775, review of 77b5b2e: U+202E (RIGHT-TO-LEFT OVERRIDE) is a format
    /// character, not a control one, and passes `iri`; each refusal escapes it.
    #[test]
    fn the_refusals_escape_a_right_to_left_override() {
        let e = comma_refusal("L", "urn:a,\u{202e}x").unwrap().to_string();
        assert!(!e.contains('\u{202e}'), "{e:?}");
        assert!(e.contains("`urn:a,\\u{202e}x`"), "{e}");
        for c in ['\u{2028}', '\u{2029}'] {
            let e = comma_refusal("L", &format!("urn:a,{c}x"))
                .unwrap()
                .to_string();
            assert!(!e.contains(c), "{:x}: {e:?}", c as u32);
        }
        let e = iri("urn:a\u{202e} x").expect_err("a space").to_string();
        assert!(!e.contains('\u{202e}'), "{e:?}");
        assert!(e.contains("`urn:a\\u{202e} x` is not an IRI"), "{e}");
    }

    /// Ledger #4775, review of add937d: the parser's own message repeated the code point it
    /// stopped at, raw. ESC, U+009B (a C1 control) and U+E0001 (a tag character) appear in
    /// no `iri` refusal. (U+2028 and U+2029 are legal IRI characters, so `iri` accepts them;
    /// the refusals that repeat them are tested beside `comma_refusal` and in `echo`.)
    #[test]
    fn the_iri_refusal_escapes_the_parsers_message() {
        for c in [
            '\u{0}',
            '\u{1b}',
            '\u{7f}',
            '\u{85}',
            '\u{9b}',
            '\u{e0001}',
            '\u{e007f}',
        ] {
            let e = iri(&format!("urn:a{c}x"))
                .expect_err("not an IRI")
                .to_string();
            assert!(!e.contains(c), "{:x}: {e:?}", c as u32);
            assert!(e.contains(&format!("\\u{{{:x}}}", c as u32)), "{e}");
        }
    }

    /// Ledger #4775, review of 77b5b2e: `iri`'s refusal repeated a 20,000-character name
    /// whole. It is bounded as the other refusals are.
    #[test]
    fn the_iri_refusal_echoes_a_bounded_name() {
        let long = format!("urn:a {}", "b".repeat(20_000));
        let e = iri(&long).expect_err("a space").to_string();
        let shown = e.split('`').nth(3).unwrap();
        assert_eq!(shown.chars().count(), crate::echo::ECHO + 1, "{shown}");
        assert!(shown.ends_with('…'));
        assert!(e.len() < 1_000, "{} bytes", e.len());
    }

    #[test]
    fn the_separator_refusal_echoes_a_bounded_escaped_name() {
        use crate::echo::ECHO;
        let long = format!("urn:a,{}", "b".repeat(500));
        let e = comma_refusal("L", &long).unwrap().to_string();
        let shown = e.split('`').nth(3).unwrap();
        assert_eq!(shown.chars().count(), ECHO + 1, "{shown}");
        assert!(shown.ends_with('…'));
        let e = comma_refusal("L", "urn:a,\u{1b}[2J\u{7}")
            .unwrap()
            .to_string();
        assert!(e.contains("urn:a,\\u{1b}[2J\\u{7}"), "{e}");
        assert!(!e.chars().any(|c| c.is_control()), "{e:?}");
    }
    use super::*;

    /// A denial that lists the scopes the caller lacked is said with them (ledger #4775); one
    /// that does not, with the kernel's own words when they name a scope, else with neither.
    #[test]
    fn withheld_says_the_scopes_a_denial_lists() {
        let listed = ikigai_core::Denial::lacking(
            "refused",
            vec!["urn:cap:a".to_string(), "urn:cap:b".to_string()],
        );
        assert_eq!(
            withheld("Lens", "urn:r", &listed),
            "Lens: withheld. You may not read what this lens reads for urn:r. It needs the \
             scopes urn:cap:a, urn:cap:b."
        );
        let one = ikigai_core::Denial::lacking("refused", vec!["urn:cap:a".to_string()]);
        assert_eq!(
            withheld("Lens", "urn:r", &one),
            "Lens: withheld. You may not read what this lens reads for urn:r. It needs the \
             scope urn:cap:a."
        );
        let said = ikigai_core::Denial::from("capability does not grant `urn:cap:kernel:inspect`");
        assert_eq!(
            withheld("Lens", "urn:r", &said),
            "Lens: withheld. You may not read what this lens reads for urn:r. The kernel says: \
             capability does not grant `urn:cap:kernel:inspect`."
        );
        let bare = ikigai_core::Denial::from("no");
        assert_eq!(
            withheld("Lens", "urn:r", &bare),
            "Lens: withheld. You may not read what this lens reads for urn:r."
        );
    }

    #[test]
    fn a_lens_query_is_read_only() {
        assert_eq!(
            read_only("PREFIX ex: <urn:ex:> SELECT * WHERE { ?focus ?p ?o }", &[]).unwrap(),
            Form::Select
        );
        assert_eq!(
            read_only("CONSTRUCT { ?focus ?p ?o } WHERE { ?focus ?p ?o }", &[]).unwrap(),
            Form::Construct
        );
        assert_eq!(read_only("ASK { ?focus a ?t }", &[]).unwrap(), Form::Ask);
        for bad in [
            "INSERT DATA { <urn:a> <urn:b> <urn:c> }",
            "SELECT * WHERE { ?s ?p ?o } ; DELETE WHERE { ?s ?p ?o }",
            "DESCRIBE ?focus",
            "SELECT * WHERE { SERVICE <http://evil.example/sparql> { ?s ?p ?o } }",
            "PREFIX x: <urn:x:> DROP ALL",
        ] {
            assert!(
                matches!(read_only(bad, &[]), Err(Error::InvalidArgument { .. })),
                "{bad}"
            );
        }
        // Words in strings, comments, IRIs and prefixed names are not keywords.
        read_only(
            "SELECT * WHERE { ?s <urn:delete> \"insert\" . ?s ex:drop ?o } # DELETE",
            &[],
        )
        .unwrap();
        // A listed SERVICE is allowed.
        read_only(
            "SELECT * WHERE { SERVICE <urn:ok> { ?s ?p ?o } }",
            &["urn:ok".into()],
        )
        .unwrap();
    }

    fn sample(n: usize, bound: usize) -> Rows {
        let mut doc =
            json!({"head": {"vars": ["item", "label", "group"]}, "results": {"bindings": []}});
        for i in 0..n {
            doc["results"]["bindings"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "item": {"type": "uri", "value": format!("urn:ex:item:{i}")},
                    "label": {"type": "literal", "value": format!("Item {i}")},
                    "group": {"type": "literal", "value": if i % 2 == 0 { "even" } else { "odd" }},
                }));
        }
        rows(doc.to_string().as_bytes(), bound).unwrap()
    }

    fn render(name: &str, rows: &Rows, bound: usize) -> Node {
        let t: Json =
            serde_json::from_str(RENDERERS.iter().find(|r| r.0 == name).unwrap().1).unwrap();
        let home = Home::parse(br#"[{"prefix": "urn:ex:", "href": "/ex/"}]"#).unwrap();
        expand(
            &t,
            &Fill {
                lens: "items",
                legend: "Items",
                focus: "urn:ex:root",
                bound,
                page: 1,
                rows,
                edges: &Rows::default(),
                home: &home,
            },
        )
        .unwrap()
    }

    #[test]
    fn a_view_holds_only_the_selection_it_renders() {
        // Ledger #3942: the count is of what the expansion marks, never of the whole answer.
        let rows = sample(4, 10);
        let home = Home::default();
        let fill = Fill {
            lens: "items",
            legend: "Items",
            focus: "urn:ex:root",
            bound: 10,
            page: 1,
            rows: &rows,
            edges: &Rows::default(),
            home: &home,
        };
        let marks = || Marks {
            selected: ["urn:ex:item:1".to_string(), "urn:ex:root".to_string()].into(),
            focus: "urn:ex:root".into(),
            held: Default::default(),
        };
        // A template that renders no row: the answer binds item 1, the view shows none.
        let words = json!({"kind": "text", "properties": {"content": "{shown} rows"}});
        let m = marks();
        expand_marked(&words, &fill, &m).unwrap();
        assert!(m.held.borrow().is_empty());
        // One that links every row: item 1 is marked and held; the focus never is.
        let links = json!({"kind": "list", "properties": {"label": "Rows"}, "children": [
            {"repeat": "rows", "each": {"kind": "link", "properties": {"label": "{?label}", "href": "{home:?item}"}}}
        ]});
        let m = marks();
        let n = expand_marked(&links, &fill, &m).unwrap();
        assert_eq!(*m.held.borrow(), ["urn:ex:item:1".to_string()].into());
        let marked: Vec<_> = all(&n, "link")
            .into_iter()
            .filter(model::is_selected)
            .collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(
            marked[0].properties["label"],
            crate::model::Value::Text("Item 1 (selected)".into())
        );
        // `expand` marks nothing.
        let n = expand(&links, &fill).unwrap();
        assert!(all(&n, "link").iter().all(|l| !model::is_selected(l)));
    }

    fn all(n: &Node, kind: &str) -> Vec<Node> {
        let mut out: Vec<Node> = n.children.iter().flat_map(|c| all(c, kind)).collect();
        if n.kind == kind {
            out.insert(0, n.clone());
        }
        out
    }

    #[test]
    fn diff_renderer_names_and_marks_each_change() {
        let r = records(&[
            json!({"key":"urn:e:1", "change":"Added", "role":"added", "before":"None", "after":"label: new"}),
            json!({"key":"urn:e:2", "change":"Removed", "role":"removed", "before":"label: old", "after":"None"}),
            json!({"key":"urn:e:3", "change":"Changed", "role":"changed", "before":"label: old", "after":"label: new"}),
        ]);
        let n = render("diff", &r, 10);
        let table = &all(&n, "table")[0];
        let header: Vec<_> = table.children[0]
            .children
            .iter()
            .map(|c| c.properties["content"].clone())
            .collect();
        assert_eq!(
            header,
            ["Key", "Change", "Before", "After"].map(|h| model::Value::Text(h.into()))
        );
        let first = &table.children[1].children;
        assert_eq!(
            first[0].properties["content"],
            model::Value::Text("urn:e:1".into())
        );
        assert_eq!(
            first[3].properties["content"],
            model::Value::Text("label: new".into())
        );
        let groups = all(&n, "group");
        for role in ["added", "removed", "changed"] {
            assert!(groups.iter().any(|n| model::role(n) == Some(role)));
        }
        let words = format!("{:?}", all(&n, "text"));
        for change in ["Added", "Removed", "Changed"] {
            assert!(words.contains(change));
        }
        model::parse(&serde_json::to_vec(&n).unwrap()).unwrap();
    }

    #[test]
    fn the_list_renderer_groups_and_links_home() {
        let n = render("list", &sample(4, 10), 10);
        let lists = all(&n, "list");
        assert_eq!(lists.len(), 3, "the outer list and one per group");
        let links = all(&n, "link");
        assert_eq!(links.len(), 4);
        assert_eq!(
            links[0].properties["href"],
            model::Value::Text("/ex/item:0".into())
        );
        assert!(all(&n, "text").is_empty(), "nothing past the bound");
    }

    #[test]
    fn past_its_bound_a_renderer_shows_the_first_rows_and_says_so() {
        let r = sample(7, 3);
        assert!(r.past);
        let n = render("table", &r, 3);
        assert_eq!(
            all(&n, "group").len(),
            1 + 1 + 3,
            "the renderer, a header and three rows"
        );
        let words = all(&n, "text");
        let said = format!("{:?}", words.last().unwrap().properties["content"]);
        assert!(said.contains("first 3"), "{said}");
    }

    #[test]
    fn the_graph_renderer_is_a_scene_with_the_selection_beside_it() {
        let n = render("graph", &sample(2, 5), 5);
        let scene = &all(&n, "scene")[0];
        assert!(scene.replacement.is_some());
        assert_eq!(
            all(&n, "link").len(),
            0,
            "rows name ?node, the sample has none: text, not links"
        );
    }

    #[test]
    fn a_repeat_past_the_bound_is_refused() {
        let r = sample(5, 100);
        let t = json!({"kind": "list", "properties": {"label": "x"}, "children": [
            {"repeat": "rows", "each": {"kind": "text", "properties": {"content": "{?label}"}}}]});
        let home = Home::default();
        let e = expand(
            &t,
            &Fill {
                lens: "items",
                legend: "x",
                focus: "urn:a",
                bound: 2,
                page: 1,
                rows: &r,
                edges: &Rows::default(),
                home: &home,
            },
        );
        assert!(matches!(e, Err(Error::InvalidArgument { .. })));
        let e = expand(
            &t,
            &Fill {
                lens: "items",
                legend: "x",
                focus: "urn:a",
                bound: MAX_BOUND + 1,
                page: 1,
                rows: &r,
                edges: &Rows::default(),
                home: &home,
            },
        );
        assert!(matches!(e, Err(Error::InvalidArgument { .. })));
    }

    #[test]
    fn a_constructed_graph_frames_in_order_with_home_links() {
        let k = |n: &str| format!("{}{n}", model::KIND_PREFIX);
        let p = |n: &str| format!("{}{n}", model::PROPERTY_PREFIX);
        let graph = json!([
            {"@id": "urn:x:b", RDF_TYPE: [{"@id": k("link")}], p("label"): [{"@value": "B"}],
             p("href"): [{"@id": "urn:ex:b"}], ORDER: [{"@value": "2", "@type": format!("{XSD}integer")}]},
            {"@id": "urn:x:root", "@type": [k("list")], p("label"): "Root",
             CHILD: [{"@id": "urn:x:b"}, {"@id": "urn:x:a"}, {"@id": "urn:x:c"}]},
            {"@id": "urn:x:a", RDF_TYPE: [{"@id": k("heading")}], p("content"): [{"@value": "A"}],
             p("level"): [{"@value": "2", "@type": format!("{XSD}integer")}],
             ORDER: [{"@value": "1", "@type": format!("{XSD}integer")}]},
            {"@id": "urn:x:c", RDF_TYPE: [{"@id": k("text")}], p("content"): [{"@value": "C"}],
             ORDER: [{"@value": "2", "@type": format!("{XSD}integer")}]},
        ]);
        let home = Home::parse(br#"[{"prefix": "urn:ex:", "href": "/ex/"}]"#).unwrap();
        let bytes = graph.to_string().into_bytes();
        let Framed::Model(n) = frame(&bytes, 10, &home).unwrap() else {
            panic!("a model")
        };
        let kinds: Vec<&str> = n.children.iter().map(|c| c.kind.as_str()).collect();
        assert_eq!(kinds, ["heading", "link", "text"], "by order, then IRI");
        assert_eq!(n.children[0].properties["level"], model::Value::Number(2));
        assert_eq!(
            n.children[1].properties["href"],
            model::Value::Text("/ex/b".into())
        );
        assert_eq!(frame(&bytes, 3, &home).unwrap(), Framed::Past(4));
        assert_eq!(frame(b"[]", 3, &home).unwrap(), Framed::Empty);
    }

    #[test]
    fn precedence_is_instance_dataset_types_then_graph() {
        let p = precedence(&[
            vec!["mine".into()],
            vec!["all".into(), "mine".into()],
            vec!["typed".into()],
        ]);
        assert_eq!(p, ["mine", "all", "typed", "graph"]);
    }

    #[test]
    fn a_lens_states_a_bound() {
        assert!(Lens::parse(br#"{"renderer": "table", "bound": 0, "legend": "x"}"#, "l").is_err());
        assert!(Lens::parse(
            br#"{"renderer": "table", "bound": 5000, "legend": "x"}"#,
            "l"
        )
        .is_err());
        let l = Lens::parse(br#"{"renderer": "table", "bound": 50, "legend": "x"}"#, "l").unwrap();
        assert_eq!(l.focus, "focus");
    }

    fn records(values: &[Json]) -> Rows {
        rows(&json!({"head":{"vars":["item", "label", "time", "broader"]}, "results":{"bindings": values.iter().map(|v| {
            v.as_object().unwrap().iter().map(|(k,v)| (k.clone(), json!({"type":"literal", "value":v}))).collect::<serde_json::Map<_,_>>()
        }).collect::<Vec<_>>()}}).to_string().into_bytes(), MAX_BOUND).unwrap()
    }

    #[test]
    fn timeline_orders_instants_and_groups_days_in_utc() {
        let r = records(&[
            json!({"item":"urn:late", "label":"Later", "time":"2026-11-10T23:30:00-02:00"}),
            json!({"item":"urn:early", "label":"Earlier", "time":"2026-11-11T00:00:00+02:00"}),
            json!({"item":"urn:missing", "label":"No time"}),
        ]);
        let n = render("timeline", &r, 5);
        let groups = all(&n, "group");
        let dated: Vec<String> = groups
            .iter()
            .filter_map(|g| match &g.properties["label"] {
                model::Value::Text(s)
                    if s == "2026-11-10" || s == "2026-11-11" || s == "Undated" =>
                {
                    Some(s.clone())
                }
                _ => None,
            })
            .collect();
        assert_eq!(dated, ["2026-11-10", "2026-11-11", "Undated"]);
        let links = all(&n, "link");
        assert_eq!(
            links[0].properties["label"],
            model::Value::Text("Earlier".into())
        );
        assert_eq!(
            links[1].properties["label"],
            model::Value::Text("Later".into())
        );
    }

    #[test]
    fn a_cyclic_hierarchy_is_visible_and_counts_unique_descendants() {
        let r = records(&[
            json!({"item":"urn:a", "label":"A", "broader":"urn:b"}),
            json!({"item":"urn:b", "label":"B", "broader":"urn:a"}),
            json!({"item":"urn:orphan", "label":"Orphan", "broader":"urn:absent"}),
        ]);
        let n = render("tree", &r, 10);
        let words = format!("{:?}", all(&n, "text"));
        assert!(words.contains("contains a cycle"), "{words}");
        assert!(words.contains("Cycle back"), "{words}");
        assert!(words.contains("1 descendants"), "{words}");
        assert!(all(&n, "link")
            .iter()
            .any(|l| l.properties["label"] == model::Value::Text("Orphan".into())));
    }

    #[test]
    fn a_deep_hierarchy_stops_before_the_faces_depth_budget() {
        let values: Vec<Json> = (0..80)
            .map(|i| {
                let mut r = json!({"item":format!("urn:n{i:03}"), "label":format!("Node {i}")});
                if i > 0 {
                    r["broader"] = json!(format!("urn:n{:03}", i - 1));
                }
                r
            })
            .collect();
        let n = render("tree", &records(&values), 100);
        model::parse(&serde_json::to_vec(&n).unwrap())
            .expect("the faces can parse the stopped hierarchy");
        let words = format!("{:?}", all(&n, "text"));
        assert!(words.contains("Hierarchy bound reached"));
        assert!(
            !words.contains("contains a cycle"),
            "a depth cutoff is not a cycle"
        );
    }

    #[test]
    fn an_incomplete_answer_window_never_claims_global_counts_or_endpoints() {
        let values: Vec<Json> = (0..MAX_BOUND + 5)
            .map(|i| {
                let mut row =
                    json!({"item":format!("urn:r:{i:04}"), "label":format!("Reply {i:04}")});
                if i > 0 {
                    row["replyTo"] = json!("urn:r:0000");
                }
                row
            })
            .collect();
        let r = records(&values);
        assert!(r.past);
        assert_eq!(r.rows.len(), MAX_BOUND);
        let n = render("thread", &r, 3);
        let words = format!("{:?}", all(&n, "text"));
        assert!(words.contains("999 replies in this answer"));
        assert!(words.contains("Counts and thread endpoints describe this window only"));
        let labels = format!("{:?}", all(&n, "link"));
        assert!(labels.contains("Reply 0999"));
        assert!(!labels.contains("Reply 1000"));
    }
}
