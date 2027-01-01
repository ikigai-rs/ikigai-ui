//! `ikigai-ui-demo`: the UI demo host (ledger #3356). One kernel, one ikigai-web door:
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:uidemo:contact` | the service | a Sink: name, email, topic ([`TOPICS`]), message; validates, stores |
//! | `urn:iki:uidemo:submission` | data | a Source: every stored submission, as JSON |
//! | `urn:iki:uidemo:submission:id:{id}` | data | one submission, the demo's only stored state |
//! | `urn:iki:ui:screen:name:{screen}:source` | resource | a screen's outline ([`SCREENS`]): `contact` (the form, generated from the contract) and `write` (the same in short names) |
//! | `urn:iki:ui:screen:name:{screen}` | composition | the outline compiled by ikigai-ui ([`ikigai_ui::screen`]) |
//! | `urn:iki:uidemo:inbox` | data | a UI node: the latest submission's sender, readable only under [`SUBMISSION_READ`]; the contact screen references it, so a caller without the grant sees it withheld ([`INBOX_WITHHELD`]) |
//! | `urn:iki:uidemo:prefixes` | data | the demo's prefix table, `demo:` for `urn:iki:uidemo:` ([`PREFIXES`]) |
//! | `urn:iki:uidemo:example:rating` | data | a rating element node, which `write` references as `demo:example:rating` |
//! | `urn:iki:uidemo:page:{name}` | composition | the shell over a fragment ([`ikigai_ui::Pages`]): `gallery`, `elements`, `contact`, `support` |
//! | `urn:iki:uidemo:fragment:{name}` | composition | the page's body: a note and the screen it shows |
//! | `urn:iki:uidemo:page:lens:{lens}:resource:{iri}` | composition | a lensed view of `{iri}` in the shell ([`ikigai_ui::Pages::lenses`]); the door's `/lens/name/{lens}/resource/{iri}` |
//! | `urn:iki:ui:workspace:person:urn:person:demo:name:contacts` | data | the demo's one workspace atom ([`WORKSPACE`]), a fixture over the example lenses |
//! | `urn:iki:ui:workspace:person:{who}:name:{name}` with `:edit`, `:revert`, `:copy`, `:version:{n}`, `:addable` | service, data | the workspaces' edit, revert and copy Sinks over an in-memory store of every version of every workspace ([`Layouts`], ledgers #3952, #3954), and each version: the demo's own, Alice's shared one ([`SHARED_WORKSPACE`], readable, never writable here) and the viewer's copies |
//! | `urn:iki:ui:preference:person:{p}` | resource | a person's preferences, one resource whose body holds the pairs ([`ikigai_ui::preference`]), held in memory; the door's `/preference` posts the demo person's, under that person's principal ([`PREFERENCE_PATH`]) |
//! | `urn:iki:ui:screen:name:preferences` | composition | the demo person's preferences screen ([`ikigai_ui::preference::screen_at`]), read fresh from their preferences and hanging from that one resource, so a change recomputes it; the page `preferences` shows it |
//! | `urn:iki:ui:inventory`, `urn:iki:ui:config:name:template` | composition | what a ui-config here may use, under the viewer's capability ([`inventory`]), and the starting template generated from it; the page `inventory` (`/page/inventory`) shows the one and links the other (ledger #5533) |
//! | `urn:iki:uidemo:page:workspace:{iri}` | composition | a workspace in the shell ([`ikigai_ui::Pages::workspaces`]); the door's `/workspace/{iri}` ([`WORKSPACE_PATH`]) |
//!
//! | `urn:iki:uidemo:person` | service | with `--person-step` only (ledger #5205): the "choose a demo person" step, a demonstration and NOT authentication ([`people`]); the door's `/person` |
//! | `urn:iki:uidemo:page:preview:{c}:{set}` | composition | with `--person-step` (ledger #5534): config `c` previewed as the demo person `set` ([`ikigai_ui::config::GrantSet`], [`people::People::grant_sets`]), in the shell; the door's `/preview/config/{c}/grant/{set}`, linked from the preferences page |
//! | `urn:iki:uidemo:my:workspace` | composition | with `--person-step`: the viewer's own `contacts` workspace in the shell ([`MY_WORKSPACE`]); the door's `/my/workspace` |
//!
//! With the step off the demo has one fixed person ([`PERSON`]) and no sign-in. With it on,
//! every request composes under the chosen demo person's capability, resolved per request by
//! the door ([`people::People::cap_fn`]); [`viewer`] reads who that is from the capability.
//!
//! The contact form is not written by hand: it is the `form` node ikigai-ui generates from the
//! contact resource's own contract (the same model its OpenAPI description is projected from),
//! rendered by the html target and submitted to the Sink that contract describes.

#![forbid(unsafe_code)]

pub mod people;

use std::sync::{Arc, Mutex};

use ikigai_core::{
    ActionSpec, ArgRef, ArgSpec, AsyncFnEndpoint, Description, EndpointSpace, Error, Exact,
    Fallback, FnEndpoint, Invocation, InvokeFuture, Iri, Kernel, ReprType, Representation, Request,
    Space, UriTemplate, Verb,
};
use ikigai_fn::html::{form_pairs, html_text};
#[cfg(not(target_arch = "wasm32"))]
use ikigai_web::{fixed_cap, CapFn, EdgeConfig, Route, RouteTable};

macro_rules! config_artifact {
    ($name:literal) => {
        ikigai_ui::Artifact {
            iri: concat!("urn:iki:ui:config:name:", $name, ":source"),
            id: concat!("uidemo-config-", $name),
            file: concat!("config/", $name, ".outline"),
            media_type: ikigai_ui::config::OUTLINE,
            bytes: include_bytes!(concat!("../config/", $name, ".outline")),
        }
    };
}

/// The contact resource: its Sink takes a message.
pub const CONTACT: &str = "urn:iki:uidemo:contact";
/// Every stored submission.
pub const SUBMISSION: &str = "urn:iki:uidemo:submission";
/// One stored submission: `urn:iki:uidemo:submission:id:{id}`.
pub const SUBMISSION_ID: &str = "urn:iki:uidemo:submission:id:";
/// What a write to [`CONTACT`] requires; the door grants it.
pub const CONTACT_WRITE: &str = "urn:cap:uidemo:contact:write";
/// What reading the submissions requires; the door does NOT grant it (who wrote what is not
/// public, and sign-in comes later, ledger #2169).
pub const SUBMISSION_READ: &str = "urn:cap:uidemo:submission:read";
/// The latest submission's sender, as a UI node: read only under [`SUBMISSION_READ`] and
/// [`INBOX_READ`].
pub const INBOX: &str = "urn:iki:uidemo:inbox";
/// What reading the inbox requires beside [`SUBMISSION_READ`] (ledger #5205): the narrow demo
/// person may read the stored messages but not the inbox. The door grants neither.
pub const INBOX_READ: &str = "urn:cap:uidemo:inbox:read";
/// What reading a stored message's `email` field requires (ledger #5205): a caller without it
/// reads every message with that field absent.
pub const EMAIL_READ: &str = "urn:cap:uidemo:submission:field:email:read";
/// The contact form, read only under [`CONTACT_WRITE`]: the contact screen references it, so a
/// caller who may not send a message sees [`FORM_WITHHELD`] and no form (ledger #5205).
pub const CONTACT_FORM: &str = "urn:iki:uidemo:contact:form";
/// What the contact screen shows of [`CONTACT_FORM`] to a caller without the write grant.
pub const FORM_WITHHELD: &str = "Sending a message needs the contact write grant.";
/// What the contact screen shows of [`INBOX`] to a caller without the grant: its reference's
/// fallback text (ledger #3361). The door grants no read, so every visitor sees this.
pub const INBOX_WITHHELD: &str =
    "Recent messages are withheld: reading them needs the submission read grant.";
/// The values `topic` takes.
pub const TOPICS: [&str; 3] = ["question", "feedback", "support"];
/// The demo's pages.
pub const PAGES: [(&str, &str); 5] = [
    ("gallery", "Gallery"),
    ("elements", "Elements"),
    (LENSES_PAGE, "Lenses"),
    ("contact", "Contact"),
    ("support", "Support"),
];
/// The demo's one workspace (ledger #3967): one fixed person, as there is no sign-in yet
/// (ledger #2169). Its atom ([`WORKSPACE_ATOM`]) tiles the example lenses over the contact graph.
pub const WORKSPACE: &str = "urn:iki:ui:workspace:person:urn:person:demo:name:contacts";
/// The workspace atom: the contact list beside a tab list of the dashboard and the table, each
/// pane following `graph`.
pub const WORKSPACE_ATOM: &str = include_str!("../assets/workspace.json");
/// What the demo's workspace can open in a new pane (ledger #3953): its `addable` list, the
/// three example contact lenses over the selected graph.
pub const WORKSPACE_ADDABLE: &str = include_str!("../assets/addable.json");
/// The kernel debugger's workspace (ledger #4775), served at `/workspace/{DEBUG_WORKSPACE}`.
pub const DEBUG_WORKSPACE: &str = "urn:iki:ui:workspace:person:urn:person:demo:name:debug";

/// The debugger, mounted for the demo's person over its own contact service.
pub fn debugger() -> (ikigai_core::EndpointSpace, String) {
    ikigai_ui::debug::mount("urn:person:demo", CONTACT).expect("the debugger mounts")
}

/// The demo's selection workspace (ledger #3955): the contact list, emitting `part` and
/// following it (so it marks the part selected), beside the part it selects and the field
/// table, which follows only `graph`. Read only: a fixed atom,
/// version 1, with no store and no edit Sink behind it.
pub const SELECTION_WORKSPACE: &str = "urn:iki:ui:workspace:person:urn:person:demo:name:selection";
/// The selection workspace's atom.
pub const SELECTION_WORKSPACE_ATOM: &str = include_str!("../assets/selection-workspace.json");
/// Where the door serves [`WORKSPACE`]: the path its "Panes" list links to.
pub const WORKSPACE_PATH: &str =
    "/workspace/urn:iki:ui:workspace:person:urn:person:demo:name:contacts";
/// The page family's base.
pub const BASE: &str = "urn:iki:uidemo:";
/// What the contact page says it demonstrates.
pub const GENERATED_NOTE: &str = "This form is a client generated from the service's model, \
not written by hand. The model is the contact service's own contract, the one its OpenAPI \
description is projected from; the same generation works from an OpenAPI document or another \
model. Submitting it calls the Sink that contract describes.";

const LENSES_PAGE: &str = "lenses";
/// The preferences page (ledger #5203): served at `/page/preferences`, not in the header.
pub const PREFERENCES_PAGE: (&str, &str) = ("preferences", "Preferences");
/// Where the door posts the demo person's preferences.
pub const PREFERENCE_PATH: &str = "/preference";
/// The demo person's preferences screen.
pub const PREFERENCES_SCREEN: &str = "urn:iki:ui:screen:name:preferences";
/// The entry page (ledger #5204): the active ui-config's entry screen, `urn:iki:ui:screen:name:home`.
/// The door's root shows it when the host's ui-config policy is not the default one; with the
/// default policy (switching off, the `default` config) the root is the gallery, as before.
pub const HOME_PAGE: (&str, &str) = ("home", "Home");
/// The host's entry screen, which shows the active config's `home`, else the gallery.
pub const ENTRY_SCREEN: &str = "home";
/// The host screens a ui-config may replace.
pub const REPLACEABLE: [&str; 1] = ["contact"];
/// The demo's seven ui-configs, each an outline compiled in, or `config/{c}.outline` under
/// [`DIR`], which wins. Each has an s-expression twin under `demo/config/` that a test holds
/// equal to it. The last three (ledger #5313) arrange the navigation: `board`, `rail`, `place`.
pub const CONFIGS: [ikigai_ui::Artifact; 7] = [
    config_artifact!("default"),
    config_artifact!("compact"),
    config_artifact!("simplified"),
    config_artifact!("focus"),
    config_artifact!("board"),
    config_artifact!("rail"),
    config_artifact!("place"),
];
/// The s-expression form of each of [`CONFIGS`], by name.
pub const CONFIG_SEXPRS: [(&str, &str); 7] = [
    ("default", include_str!("../config/default.sexpr")),
    ("compact", include_str!("../config/compact.sexpr")),
    ("simplified", include_str!("../config/simplified.sexpr")),
    ("focus", include_str!("../config/focus.sexpr")),
    ("board", include_str!("../config/board.sexpr")),
    ("rail", include_str!("../config/rail.sexpr")),
    ("place", include_str!("../config/place.sexpr")),
];

/// How many messages the contact service holds, as a whole number: the contact entry's count.
pub const MESSAGE_COUNT: &str = "urn:iki:uidemo:count:name:message";
/// How many example lenses the lenses page lists, as a whole number: the lenses entry's count.
pub const LENS_COUNT: &str = "urn:iki:uidemo:count:name:lens";
/// The viewer's own workspace page (ledger #5205), served at [`people::MY_WORKSPACE_PATH`].
pub const MY_WORKSPACE: &str = "urn:iki:uidemo:my:workspace";
/// The "Go to" box's address: a plain GET form whose field `q` names a page.
pub const GOTO_PATH: &str = "/goto";
/// The page "Go to" shows when no page has the name asked for.
pub const GOTO_PAGE: (&str, &str) = ("goto", "Go to");
/// The inventory page (ledger #5533): what a ui-config here may use, for the viewer, and links
/// to the starting template. Served at `/page/inventory`, not in the header.
pub const INVENTORY_PAGE: (&str, &str) = ("inventory", "What a layout may use");
/// The starting template's written forms the inventory page links: what a link says, and the
/// query that asks for it.
pub const TEMPLATE_FORMS: [(&str, &str); 2] = [
    ("outline", "text/plain"),
    ("s-expression", "text/x-ikigai-ui-sexpr"),
];

/// The demo's declared navigation (ledger #5313): its pages in two groups, two of them with a
/// count, and a "Go to" box. Shown, arranged by the active ui-config, when a person may switch
/// ui-config, or when the config the host opens in arranges one; otherwise the demo serves its
/// hand-written header as before.
pub fn navigation() -> ikigai_ui::navigation::Navigation {
    navigation_for(false)
}

/// [`navigation`]; with the person step on (`step`, ledger #5205) its Workspace entry is the
/// viewer's own workspace ([`people::MY_WORKSPACE_PATH`]).
pub fn navigation_for(step: bool) -> ikigai_ui::navigation::Navigation {
    use ikigai_ui::navigation::{Entry, Navigation};
    let workspace = if step {
        people::MY_WORKSPACE_PATH
    } else {
        WORKSPACE_PATH
    };
    Navigation::new(
        &[("explore", "Explore"), ("talk", "Talk to us")],
        vec![
            Entry::new("gallery", "Gallery", &page_href("gallery"), "explore").page("gallery"),
            Entry::new("elements", "Elements", &page_href("elements"), "explore").page("elements"),
            Entry::new("lenses", "Lenses", &page_href(LENSES_PAGE), "explore")
                .page(LENSES_PAGE)
                .count(LENS_COUNT, "lenses to try"),
            Entry::new("workspace", "Workspace", workspace, "explore")
                .page_ending(&format!(":resource:{WORKSPACE}")),
            Entry::new("contact", "Contact", &page_href("contact"), "talk")
                .page("contact")
                .count(MESSAGE_COUNT, "messages received"),
            Entry::new("support", "Support", &page_href("support"), "talk").page("support"),
        ],
    )
    .and_then(|n| n.goto("Go to", GOTO_PATH, "q"))
    .expect("the demo's navigation holds together")
}

/// The demo's ui-configs under `policy` (ledger #5204), checked against its navigation (ledger
/// #5313), refused in words when the policy's default is not one of them or does not load.
pub fn configs(
    policy: ikigai_ui::config::Policy,
) -> Result<ikigai_ui::config::Configs, ikigai_ui::ConfigError> {
    Ok(
        ikigai_ui::config::Configs::new(&CONFIGS, &REPLACEABLE, ENTRY_SCREEN, "gallery", policy)?
            .navigation(&navigation())?
            .inventory(inventory()),
    )
}

/// What a ui-config in the demo may use beside the kinds (ledger #5533): ikigai-ui's custom
/// elements, three example lenses over the contact graph, the inbox (a view only a caller with
/// [`SUBMISSION_READ`] and [`INBOX_READ`] reads) and the contact form (an action only a caller
/// with [`CONTACT_WRITE`] reads). `urn:iki:ui:inventory` lists each one only for a caller whose
/// read of it succeeds.
pub fn inventory() -> ikigai_ui::inventory::Inventory {
    use ikigai_ui::{inventory::Inventory, scene::EXAMPLE_GRAPH};
    let mut inv = Inventory::new();
    for (iri, label) in [
        ("urn:iki:ui:element:name:card", "Card"),
        ("urn:iki:ui:element:name:key-value", "Key and value"),
        ("urn:iki:ui:element:name:tag-list", "Tag list"),
        ("urn:iki:ui:element:name:disclosure", "Disclosure"),
        ("urn:iki:ui:element:name:meter", "Meter"),
        ("urn:iki:ui:element:name:rating", "Rating"),
    ] {
        inv = inv.element(iri, label).expect("an element");
    }
    for (lens, label) in [
        ("contact-list", "Contact list"),
        ("contact-table", "Contact table"),
        ("contact-dashboard", "Contact dashboard"),
    ] {
        inv = inv.lens(lens, EXAMPLE_GRAPH, label).expect("a lens");
    }
    inv.view(INBOX, "The latest message's sender")
        .and_then(|i| i.action(CONTACT_FORM, "Send a message"))
        .expect("the demo's inventory holds together")
}

/// The inventory page's body: what it is, links to the starting template in each written form,
/// and the inventory's own fragment, read under the viewer's capability.
async fn inventory_fragment(inv: &Invocation<'_>) -> Result<Representation, Error> {
    let iri = Iri::parse(ikigai_ui::inventory::INVENTORY).expect("an IRI");
    let listed = inv.issue(Request::new(Verb::Source, iri)).await?;
    let links: Vec<String> = TEMPLATE_FORMS
        .iter()
        .map(|(word, as_)| {
            format!(
                "<li><a href=\"{}\">The starting template as an {word}</a></li>",
                html_text(&written_form_href(ikigai_ui::inventory::TEMPLATE, as_))
            )
        })
        .collect();
    let mut body = format!(
        "<h1>What a layout may use</h1>\n<p>Everything a ui-config on this host may use, for you: \
         the kinds, the structural nodes, and the custom elements, lenses, views and actions your grants \
         let you read, each with \
         what using it takes. What you may not use is not listed.</p>\n\
         <section aria-labelledby=\"template\">\n<h2 id=\"template\">A starting file</h2>\n\
         <p>A ui-config generated from this list. It works as it stands; its comments say what to \
         change.</p>\n\
         <ul>\n{}\n</ul>\n</section>\n",
        links.join("\n")
    )
    .into_bytes();
    body.extend_from_slice(&listed.bytes);
    Ok(html(body))
}

/// What one demo host holds beside its store: its ui-configs and policy, and every person's
/// preferences, offered those configs.
#[derive(Debug, Clone)]
pub struct Host {
    /// The ui-configs and the policy.
    pub configs: ikigai_ui::config::Configs,
    /// The preferences, offering the configs a person may choose.
    pub preferences: ikigai_ui::preference::Preferences,
    /// The "choose a demo person" step (ledger #5205) and its people, when `--person-step`
    /// turns it on; `None` (the default) is the demo as before, its one fixed person included.
    pub people: Option<people::People>,
}

impl Host {
    /// A host under `policy`.
    pub fn new(policy: ikigai_ui::config::Policy) -> Result<Self, ikigai_ui::ConfigError> {
        let configs = configs(policy)?;
        Ok(Host {
            preferences: ikigai_ui::preference::Preferences::new().offering(configs.clone()),
            configs,
            people: None,
        })
    }

    /// This host with config `name` selected for one run ([`ikigai_ui::config::Configs::select`]):
    /// pages open in it, nothing is written, the configured default is unchanged and a person may
    /// still choose another. Refused in words when `name` is not available here.
    pub fn select(&self, name: &str) -> Result<Self, ikigai_ui::ConfigError> {
        let configs = self.configs.select(name)?;
        Ok(Host {
            preferences: ikigai_ui::preference::Preferences::new().offering(configs.clone()),
            configs,
            people: self.people.clone(),
        })
    }

    /// This host with the "choose a demo person" step on, over the shipped people.
    ///
    /// Each person is also a grant set (ledger #5534, [`people::People::grant_sets`]): a viewer
    /// holding a person's grants previews each config as that person would see it, at
    /// [`preview_href`], linked from the preferences page beside each config's written forms.
    pub fn with_people(mut self) -> Self {
        let people = people::People::shipped();
        self.configs = self
            .configs
            .grants(people.grant_sets())
            .expect("the demo people are distinct grant sets");
        self.preferences = ikigai_ui::preference::Preferences::new().offering(self.configs.clone());
        self.people = Some(people);
        self
    }
}

impl Default for Host {
    /// The host as it was before ui-configs: the `default` config, switching off.
    fn default() -> Self {
        Host::new(Default::default()).expect("the demo's configs load")
    }
}
const NAV_SCRIPT_PATH: &str = "/demo-nav.js";
const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json";
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const XSD_INTEGER: &str = "http://www.w3.org/2001/XMLSchema#integer";
const MAX_FIELD: usize = 200;
const MAX_MESSAGE: usize = 5000;

/// One accepted message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submission {
    /// Its id, from 1.
    pub id: u64,
    /// Who wrote.
    pub name: String,
    /// Where to answer.
    pub email: String,
    /// One of [`TOPICS`].
    pub topic: String,
    /// What they said.
    pub message: String,
}

impl Submission {
    /// As JSON; `email` is absent unless `email` (the caller holds [`EMAIL_READ`]).
    fn json(&self, email: bool) -> serde_json::Value {
        let mut v = serde_json::json!({
            "@id": format!("{SUBMISSION_ID}{}", self.id),
            "id": self.id,
            "name": self.name,
            "topic": self.topic,
            "message": self.message,
        });
        if email {
            v["email"] = self.email.clone().into();
        }
        v
    }
}

/// The demo's stored state: the submissions, in order.
pub type Store = Arc<Mutex<Vec<Submission>>>;

fn invalid(name: &str, detail: impl Into<String>) -> Error {
    Error::InvalidArgument {
        name: name.into(),
        detail: detail.into(),
    }
}

/// The fields of a call: named arguments, or the body (`content`) a form POST carries,
/// `application/x-www-form-urlencoded` or a JSON object.
fn fields(inv: &Invocation<'_>) -> Result<Vec<(String, String)>, Error> {
    let mut named = Vec::new();
    for name in ["name", "email", "topic", "message"] {
        if let Some(value) = inv.optional_str(name)? {
            named.push((name.to_string(), value.to_string()));
        }
    }
    const FORM: &str = "application/x-www-form-urlencoded";
    let media_type = inv
        .optional_str("content-type")?
        .map(|s| s.split_once(';').map_or(s, |(base, _)| base).trim())
        .unwrap_or(FORM);
    let json = media_type.eq_ignore_ascii_case(JSON);
    if !json && !media_type.eq_ignore_ascii_case(FORM) {
        return Err(invalid("content-type", format!("use {FORM} or {JSON}")));
    }
    let Some(body) = inv.optional_str("content")? else {
        return Ok(named);
    };
    if !named.is_empty() {
        return Err(invalid(
            "content",
            "the body is given twice: as `content` and as its fields; give one",
        ));
    }
    if json {
        let v: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(body).map_err(|e| invalid("content", format!("{e}")))?;
        return Ok(v
            .into_iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_string())))
            .collect());
    }
    form_pairs(body).map_err(|e| invalid("content", e.to_string()))
}

/// The submission the fields describe, or `InvalidArgument` naming the first field that is
/// wrong.
pub fn validate(fields: &[(String, String)]) -> Result<Submission, Error> {
    let get = |k: &str| {
        fields
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.trim().to_string())
            .unwrap_or_default()
    };
    let (name, email, topic, message) = (get("name"), get("email"), get("topic"), get("message"));
    if name.is_empty() {
        return Err(invalid("name", "say who you are"));
    }
    if name.chars().count() > MAX_FIELD {
        return Err(invalid("name", format!("at most {MAX_FIELD} characters")));
    }
    let email_ok = email.chars().count() <= MAX_FIELD
        && !email.chars().any(char::is_whitespace)
        && matches!(email.split_once('@'), Some((l, d)) if !l.is_empty() && d.contains('.') && !d.contains('@') && !d.starts_with('.') && !d.ends_with('.'));
    if !email_ok {
        return Err(invalid("email", "an address like ada@example.org"));
    }
    if !TOPICS.contains(&topic.as_str()) {
        return Err(invalid("topic", format!("one of {}", TOPICS.join(", "))));
    }
    if message.is_empty() {
        return Err(invalid("message", "say what you want to say"));
    }
    if message.chars().count() > MAX_MESSAGE {
        return Err(invalid(
            "message",
            format!("at most {MAX_MESSAGE} characters"),
        ));
    }
    Ok(Submission {
        id: 0,
        name,
        email,
        topic,
        message,
    })
}

fn contact_description() -> Description {
    let field = |name: &str, summary: &str| ArgSpec::new(name).summary(summary).class(XSD_STRING);
    Description::new("uidemo-contact")
        .title("Contact")
        .summary("The demo's contact service.")
        .verb(Verb::Sink)
        .verb(Verb::Meta)
        .action(
            ActionSpec::new(Verb::Sink)
                .summary("Send us a message.")
                .requires(CONTACT_WRITE)
                .input(field("name", "Who is writing."))
                .input(field("email", "Where to answer you."))
                .input(field("topic", "What it is about.").one_of(TOPICS))
                .input(
                    ArgSpec::new("message")
                        .summary("What you want to say.")
                        .class("https://schema.org/Text"),
                )
                // The body a form POST is: the fields above arrive inside it.
                .input(ArgSpec::new("content").class(XSD_STRING).summary(
                    "the submission itself: a urlencoded or JSON body carrying the fields above",
                ))
                .envelope("content")
                .output(HTML),
        )
}

fn contact(store: Store) -> FnEndpoint {
    FnEndpoint::new("uidemo-contact", move |inv: &Invocation<'_>| {
        let mut submission = validate(&fields(inv)?)?;
        let mut held = store
            .lock()
            .map_err(|_| Error::Endpoint("poisoned".into()))?;
        submission.id = held.len() as u64 + 1;
        let body = format!(
            "<p role=\"status\">Thank you, {}. Your message is stored as {}.</p>",
            html_text(&submission.name),
            html_text(&format!("{SUBMISSION_ID}{}", submission.id)),
        );
        held.push(submission);
        Ok(Representation::new(ReprType::new(HTML), body.into_bytes()))
    })
    .with_description(contact_description())
}

/// [`CONTACT_FORM`]: the form generated from the contact contract, read only by a caller who may
/// send a message. The contact screen references it, so a caller without [`CONTACT_WRITE`] gets
/// the withheld text and no control (ledger #5205).
fn contact_form() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "uidemo-contact-form",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let form = format!("{}{CONTACT}", ikigai_ui::FORM_RESOURCE);
                inv.issue(Request::new(Verb::Source, Iri::parse(form).expect("an IRI")))
                    .await
            })
        },
    )
    .with_description(
        Description::new("uidemo-contact-form")
            .title("The contact form")
            .summary("The form generated from the contact service's contract, for a caller who may send a message.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .requires(CONTACT_WRITE)
            .output(ikigai_ui::model::MEDIA_TYPE),
    )
}

fn submissions(store: Store) -> FnEndpoint {
    FnEndpoint::new("uidemo-submission", move |inv: &Invocation<'_>| {
        let held = store
            .lock()
            .map_err(|_| Error::Endpoint("poisoned".into()))?;
        let email = inv.capability.satisfies(EMAIL_READ);
        let all: Vec<_> = held.iter().map(|s| s.json(email)).collect();
        Ok(Representation::new(
            ReprType::new(JSON),
            serde_json::to_vec(&all).map_err(|e| Error::Endpoint(e.to_string()))?,
        ))
    })
    .with_description(
        Description::new("uidemo-submission")
            .title("Submissions")
            .summary("Every stored submission, in order, as JSON.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .requires(SUBMISSION_READ)
            .output(JSON),
    )
}

fn submission(store: Store) -> FnEndpoint {
    FnEndpoint::new("uidemo-submission-id", move |inv: &Invocation<'_>| {
        let id = inv.bindings.get("id").unwrap_or_default();
        let held = store
            .lock()
            .map_err(|_| Error::Endpoint("poisoned".into()))?;
        let found = id
            .parse::<u64>()
            .ok()
            .and_then(|n| held.iter().find(|s| s.id == n))
            .ok_or_else(|| Error::NotFound(format!("no submission `{id}`")))?;
        Ok(Representation::new(
            ReprType::new(JSON),
            serde_json::to_vec(&found.json(inv.capability.satisfies(EMAIL_READ)))
                .map_err(|e| Error::Endpoint(e.to_string()))?,
        ))
    })
    .with_description(
        Description::new("uidemo-submission-id")
            .title("A submission")
            .summary("One stored submission, as JSON.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .requires(SUBMISSION_READ)
            .input(ArgSpec::new("id").class(XSD_INTEGER).binding())
            .output(JSON),
    )
}

fn inbox(store: Store) -> FnEndpoint {
    FnEndpoint::new("uidemo-inbox", move |inv: &Invocation<'_>| {
        let held = store
            .lock()
            .map_err(|_| Error::Endpoint("poisoned".into()))?;
        let content = match held.last() {
            Some(s) if inv.capability.satisfies(EMAIL_READ) => format!(
                "Latest message from {} ({}), about {}.",
                s.name, s.email, s.topic
            ),
            Some(s) => format!("Latest message from {}, about {}.", s.name, s.topic),
            None => "No messages yet.".to_string(),
        };
        let node = serde_json::json!({"kind": "text", "properties": {"content": content}});
        Ok(Representation::new(
            ReprType::new(ikigai_ui::model::MEDIA_TYPE),
            serde_json::to_vec(&node).map_err(|e| Error::Endpoint(e.to_string()))?,
        ))
    })
    .with_description(
        Description::new("uidemo-inbox")
            .title("The inbox")
            .summary("The latest submission's sender, as a UI text node.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .requires(SUBMISSION_READ)
            .requires(INBOX_READ)
            .output(ikigai_ui::model::MEDIA_TYPE),
    )
}

/// The demo's workspace store (ledger #3952, #3954): every version of every workspace's atom,
/// by workspace IRI, version `n` at `n - 1`, never rewritten. It starts with [`WORKSPACE`] and
/// [`SHARED_WORKSPACE`] at version 1; a copy adds a name. In memory: a restart starts again from
/// the fixtures.
pub type Layouts = Arc<Mutex<Versions>>;
/// Every workspace's versions, by workspace IRI.
pub type Versions = std::collections::BTreeMap<String, Vec<Vec<u8>>>;

/// What a write to the demo's workspace requires (design section 1): the person's own
/// partition. The door grants it, as the demo has one fixed person and no sign-in (ledger #2169).
pub const WORKSPACE_WRITE: &str = "urn:cap:ui:workspace:write:person:urn:person:demo";
/// The demo's one viewer (no sign-in yet, ledger #2169): every copy is saved in this partition.
pub const PERSON: &str = "urn:person:demo";
/// Another person's workspace shared with the demo's viewer (ledger #3954, decision 5): a
/// read grant and no write, so the viewer's first change makes their own copy. The door never
/// grants [`SHARED_WRITE`].
pub const SHARED_WORKSPACE: &str = "urn:iki:ui:workspace:person:urn:person:alice:name:contacts";
/// What a write to [`SHARED_WORKSPACE`]'s partition requires: Alice's own write, which the
/// demo's door never grants, so Alice's atom is never written.
pub const SHARED_WRITE: &str = "urn:cap:ui:workspace:write:person:urn:person:alice";
/// Any person's workspace write, the copy's declared need with the person step on (ledger
/// #5205): a required scope ending in `*` is held by any scope it prefixes. The copy itself
/// then requires the viewer's own write ([`ikigai_ui::workspace::write_scope`]).
pub const ANY_WORKSPACE_WRITE: &str = "urn:cap:ui:workspace:write:person:*";
/// Where the door serves [`SHARED_WORKSPACE`].
pub const SHARED_PATH: &str =
    "/workspace/urn:iki:ui:workspace:person:urn:person:alice:name:contacts";
/// The people the demo knows, by IRI, and what they are called in a sentence.
const PEOPLE: [(&str, &str); 2] = [("urn:person:demo", "Demo"), ("urn:person:alice", "Alice")];

fn shared_atom() -> Vec<u8> {
    let ws = ikigai_ui::workspace::validate(WORKSPACE_ATOM.as_bytes()).expect("the fixture");
    let ws = ikigai_ui::workspace::copied(&ws, "Alice's contacts").expect("a label");
    ikigai_ui::workspace::atom(&ws)
}

/// The store at start: the demo's workspace and Alice's, and with the person step on, each
/// demo person's own `contacts` workspace, from the same fixture (ledger #5205).
fn layouts(people: Option<&people::People>) -> Layouts {
    let own = people.into_iter().flat_map(|p| p.all()).map(|p| {
        (
            own_workspace(&p.iri),
            vec![WORKSPACE_ATOM.as_bytes().to_vec()],
        )
    });
    Arc::new(Mutex::new(
        [
            (
                WORKSPACE.to_string(),
                vec![WORKSPACE_ATOM.as_bytes().to_vec()],
            ),
            (SHARED_WORKSPACE.to_string(), vec![shared_atom()]),
        ]
        .into_iter()
        .chain(own)
        .collect(),
    ))
}

/// The viewer a request composes for: the person its capability names, else the demo's one
/// fixed person ([`PERSON`]), who is the viewer with the step off and for nobody chosen.
/// Resolved per request from the capability, never from a global.
pub fn viewer(cap: &ikigai_core::Capability) -> &str {
    cap.principal().unwrap_or(PERSON)
}

/// `person`'s kernel debugger workspace: their `debug`, as [`DEBUG_WORKSPACE`] is the demo
/// person's. With the person step on, each demo person's is mounted (ledger #5205).
pub fn own_debug_workspace(person: &str) -> String {
    ikigai_ui::workspace::name(person, ikigai_ui::debug::WORKSPACE_NAME).expect("a person's IRI")
}

/// `person`'s own workspace: their `contacts`, as [`WORKSPACE`] is the demo person's.
pub fn own_workspace(person: &str) -> String {
    ikigai_ui::workspace::name(person, "contacts").expect("a person's IRI")
}

fn held(layouts: &Layouts) -> Result<std::sync::MutexGuard<'_, Versions>, Error> {
    layouts
        .lock()
        .map_err(|_| Error::Endpoint("poisoned".into()))
}

/// The workspace a binding names (`who`, `name`), as its IRI, when the store holds it.
fn bound(inv: &Invocation<'_>, partition: &str) -> Result<String, Error> {
    // A binding in one person's own partition names no `who`: it is `partition`.
    let who = inv.bindings.get("who").unwrap_or(partition);
    let name = inv.bindings.get("name").unwrap_or_default();
    let iri = ikigai_ui::workspace::name(who, name)?;
    match ikigai_ui::workspace::parse_name(&iri) {
        Some(_) => Ok(iri),
        None => Err(Error::NotFound(format!("no workspace `{iri}`"))),
    }
}

/// One version as the store answers it: the atom, its type saying which version it is. The
/// bare name's answer is never cached (the next edit changes it); a saved version's is
/// ([`saved_rep`]).
fn version_rep(n: usize, bytes: &[u8]) -> Representation {
    Representation::new(
        ReprType::new(JSON).with_param("version", n.to_string()),
        bytes.to_vec(),
    )
}

/// One saved version, `…:version:{n}`: never rewritten, so its answer is cacheable (ledger
/// #4483), and the workspace page composed over it is too.
fn saved_rep(n: usize, bytes: &[u8]) -> Representation {
    version_rep(n, bytes).cacheable()
}

fn workspace_atom(layouts: Layouts) -> FnEndpoint {
    FnEndpoint::new("uidemo-workspace", move |inv: &Invocation<'_>| {
        let iri = bound(inv, PERSON)?;
        let held = held(&layouts)?;
        let versions = held
            .get(&iri)
            .ok_or_else(|| Error::NotFound(format!("no workspace `{iri}`")))?;
        Ok(version_rep(
            versions.len(),
            versions.last().expect("version 1"),
        ))
    })
    .with_description(
        Description::new("uidemo-workspace")
            .title("The demo's workspaces")
            .summary(
                "A workspace atom (fixtures only): the contact list beside a tab list of the \
                 dashboard and the table, each pane following the selected graph; the demo's \
                 own, Alice's shared one, or a copy. The latest version, its type saying which \
                 (application/json; version=n).",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(ArgSpec::new("who").class(XSD_STRING).binding())
            .input(ArgSpec::new("name").class(XSD_STRING).binding())
            .output(JSON),
    )
}

fn workspace_version(layouts: Layouts) -> FnEndpoint {
    FnEndpoint::new("uidemo-workspace-version", move |inv: &Invocation<'_>| {
        let iri = bound(inv, PERSON)?;
        let n = inv.bindings.get("n").unwrap_or_default();
        let held = held(&layouts)?;
        let versions = held
            .get(&iri)
            .ok_or_else(|| Error::NotFound(format!("no workspace `{iri}`")))?;
        let at = n
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=versions.len()).contains(n))
            .ok_or_else(|| Error::NotFound(format!("no version `{n}`")))?;
        Ok(saved_rep(at, &versions[at - 1]))
    })
    .with_description(
        Description::new("uidemo-workspace-version")
            .title("One version of a demo workspace")
            .summary(
                "One saved version of the workspace atom, never rewritten, so its answer is \
                 cacheable.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(ArgSpec::new("who").class(XSD_STRING).binding())
            .input(ArgSpec::new("name").class(XSD_STRING).binding())
            .input(ArgSpec::new("n").class(XSD_INTEGER).binding())
            .output(JSON),
    )
}

/// A Sink's form body, as pairs.
fn body_pairs(inv: &Invocation<'_>) -> Result<std::collections::BTreeMap<String, String>, Error> {
    let body = inv
        .inline_arg("content")
        .map_err(|_| invalid("content", "no body"))?;
    let body = std::str::from_utf8(body).map_err(|_| invalid("content", "not UTF-8"))?;
    Ok(form_pairs(body)
        .map_err(|e| invalid("content", e.to_string()))?
        .into_iter()
        .collect())
}

/// `partition`: the one person whose partition the binding's template writes out (it names no
/// `{who}`), else `None` for a template that binds `{who}`.
fn workspace_edit(id: &str, layouts: Layouts, write: &str, partition: Option<&str>) -> FnEndpoint {
    let who = partition.is_none();
    let partition = partition.unwrap_or(PERSON).to_string();
    FnEndpoint::new(id, move |inv: &Invocation<'_>| {
        let iri = bound(inv, &partition)?;
        let args = body_pairs(inv)?;
        let mut held = held(&layouts)?;
        let versions = held
            .get_mut(&iri)
            .ok_or_else(|| Error::NotFound(format!("no workspace `{iri}`")))?;
        ikigai_ui::workspace::check_version(&args, versions.len() as u64)?;
        let latest = ikigai_ui::workspace::validate(versions.last().expect("version 1"))?;
        let list = ikigai_ui::workspace::addable(WORKSPACE_ADDABLE.as_bytes())?;
        let edited = ikigai_ui::workspace::apply_with(&latest, &args, &list)?;
        versions.push(ikigai_ui::workspace::atom(&edited.workspace));
        let body = ikigai_ui::workspace::edited_html(&iri, edited.pane.as_deref(), &edited.said);
        Ok(Representation::new(ReprType::new(HTML), body.into_bytes()))
    })
    .with_description(edit_description(
        id,
        "Edit a workspace's layout",
        "Applies one edit (resize, move, reorder, collapse, expand, close or add) to the latest \
         version and writes the next one; refused, naming why, when the result breaks a bound, \
         and as a conflict (409) when if-version is not the latest.",
        write,
        who,
    ))
}

/// `partition`: the one person whose partition the binding's template writes out (it names no
/// `{who}`), else `None` for a template that binds `{who}`.
fn workspace_revert(
    id: &str,
    layouts: Layouts,
    write: &str,
    partition: Option<&str>,
) -> FnEndpoint {
    let who = partition.is_none();
    let partition = partition.unwrap_or(PERSON).to_string();
    FnEndpoint::new(id, move |inv: &Invocation<'_>| {
        let iri = bound(inv, &partition)?;
        let args = body_pairs(inv)?;
        let mut held = held(&layouts)?;
        let versions = held
            .get_mut(&iri)
            .ok_or_else(|| Error::NotFound(format!("no workspace `{iri}`")))?;
        // The toolbar's form says the version it was made against; a revert posted by hand
        // need not.
        if args.contains_key("if-version") {
            ikigai_ui::workspace::check_version(&args, versions.len() as u64)?;
        }
        let to = args
            .get("to-version")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|n| (1..=versions.len()).contains(n))
            .ok_or_else(|| invalid("to-version", "not a version of this workspace"))?;
        let bytes = versions[to - 1].clone();
        versions.push(bytes);
        let body = ikigai_ui::workspace::edited_html(
            &iri,
            None,
            &format!(
                "Reverted to version {to}, saved as version {}.",
                versions.len()
            ),
        );
        Ok(Representation::new(ReprType::new(HTML), body.into_bytes()))
    })
    .with_description(edit_description(
        id,
        "Revert a workspace",
        "Writes the next version with the layout of an earlier one, to-version. History is \
         never rewritten.",
        write,
        who,
    ))
}

/// `{workspace}:copy` (ledger #3954): version 1 of a new name in the viewer's own partition
/// ([`viewer`]), with the latest version's layout and the body's `label`. A copy of someone
/// else's workspace says the one sentence for a shared workspace; the owner's atom is read,
/// never written.
///
/// With the person step on (`step`, ledger #5205) the copy is declared under any person's
/// workspace write ([`ANY_WORKSPACE_WRITE`]), since a contract cannot name the caller, and the
/// endpoint itself requires the viewer's OWN write: a person with no workspace write (the
/// reader) is not offered it, and one who holds only someone else's is refused here.
fn workspace_copy(layouts: Layouts, step: bool) -> FnEndpoint {
    FnEndpoint::new("uidemo-workspace-copy", move |inv: &Invocation<'_>| {
        let from = bound(inv, PERSON)?;
        let args = body_pairs(inv)?;
        let mut held = held(&layouts)?;
        let latest = held
            .get(&from)
            .and_then(|v| v.last())
            .ok_or_else(|| Error::NotFound(format!("no workspace `{from}`")))?;
        let latest = ikigai_ui::workspace::validate(latest)?;
        let label = args
            .get("label")
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| ikigai_ui::workspace::copy_label(&latest.label));
        let copy = ikigai_ui::workspace::copied(&latest, &label)?;
        // Into the viewer's own partition (ledger #5205), which they must be able to write.
        let me = viewer(inv.capability);
        if !inv
            .capability
            .satisfies(&ikigai_ui::workspace::write_scope(me))
        {
            let scope = ikigai_ui::workspace::write_scope(me);
            return Err(Error::Denied(ikigai_core::Denial::lacking(
                format!("a copy is written in your own partition, which you may not write ({me})"),
                vec![scope],
            )));
        }
        let iri = ikigai_ui::workspace::copy_name(me, &label, |n| held.contains_key(n))?;
        held.insert(iri.clone(), vec![ikigai_ui::workspace::atom(&copy)]);
        let owner = ikigai_ui::workspace::parse_name(&from).map(|(p, _)| p);
        let sentence = match owner.filter(|p| *p != me) {
            Some(p) => {
                let who = PEOPLE
                    .iter()
                    .find(|(iri, _)| *iri == p)
                    .map(|(_, n)| *n)
                    .unwrap_or("Someone else");
                ikigai_ui::workspace::shared_sentence(who, &label)
            }
            None => format!("Saved as a new workspace, \u{201c}{label}\u{201d}."),
        };
        let body = ikigai_ui::workspace::copied_html(&iri, &sentence);
        Ok(Representation::new(ReprType::new(HTML), body.into_bytes()))
    })
    .with_description(edit_description(
        "uidemo-workspace-copy",
        "Copy a workspace into your own",
        "Writes version 1 of a new workspace in your own partition with this one's latest \
         layout and the label given (label); the workspace copied is only read.",
        if step {
            ANY_WORKSPACE_WRITE
        } else {
            WORKSPACE_WRITE
        },
        true,
    ))
}

/// `{WORKSPACE}:addable`: the demo's [`WORKSPACE_ADDABLE`] list, as JSON. A constant compiled
/// in, so its answer is cacheable (ledger #4483): every workspace screen reads it, and an
/// uncacheable list would keep the page composed over a saved version from being cached.
fn workspace_addable() -> FnEndpoint {
    FnEndpoint::new("uidemo-workspace-addable", |_: &Invocation<'_>| {
        Ok(
            Representation::new(ReprType::new(JSON), WORKSPACE_ADDABLE.as_bytes().to_vec())
                .cacheable(),
        )
    })
    .with_description(
        Description::new("uidemo-workspace-addable")
            .title("What the demo's workspace can open")
            .summary(
                "The workspace's addable list (fixtures only): the example contact lenses over \
                 the selected graph. The workspace screen offers only those the viewer can read.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(ArgSpec::new("who").class(XSD_STRING).binding())
            .input(ArgSpec::new("name").class(XSD_STRING).binding())
            .output(JSON),
    )
}

/// The selection workspace's atom ([`SELECTION_WORKSPACE`]) at its bare name and at
/// `…:version:1`: compiled in, version 1, never rewritten, so cacheable.
fn selection_workspace(id: &'static str) -> FnEndpoint {
    FnEndpoint::new(id, |_: &Invocation<'_>| {
        Ok(version_rep(1, SELECTION_WORKSPACE_ATOM.as_bytes()).cacheable())
    })
    .with_description(
        Description::new(id)
            .title("The demo's selection workspace")
            .summary(
                "A workspace atom (fixtures only): the contact list, emitting the part it \
                 selects, beside that part and the field table, which follows only the graph.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(JSON),
    )
}

/// A workspace Sink's contract. `who` is whether its template names the person (`{who}`): the
/// demo's own partition is bound with the person written out.
fn edit_description(id: &str, title: &str, summary: &str, write: &str, who: bool) -> Description {
    let mut action = ActionSpec::new(Verb::Sink).summary(summary).requires(write);
    if who {
        action = action.input(ArgSpec::new("who").class(XSD_STRING).binding());
    }
    Description::new(id)
        .title(title)
        .summary(summary)
        .verb(Verb::Sink)
        .verb(Verb::Meta)
        .action(
            action
                .input(ArgSpec::new("name").class(XSD_STRING).binding())
                .input(ArgSpec::new("content").class(XSD_STRING).summary(
                    "the edit: a urlencoded body with op, if-version and the op's own arguments",
                ))
                .envelope("content")
                .output(HTML),
        )
}

/// The service: the contact Sink and the submissions, over `store`; and the workspace atom.
pub fn service(store: Store) -> EndpointSpace {
    service_for(store, None)
}

/// [`service`], and with `people` (the person step, ledger #5205) each demo person's own
/// partition, seeded with their `contacts` workspace and written only under their own write
/// ([`ikigai_ui::workspace::write_scope`]): a person without it sees no edit control.
pub fn service_for(store: Store, people: Option<&people::People>) -> EndpointSpace {
    let layouts = layouts(people);
    let p = "urn:iki:ui:workspace:person:";
    let t = |s: String| UriTemplate::parse(s).expect("a template");
    let mut space = EndpointSpace::new();
    for person in people.into_iter().flat_map(|p| p.all()) {
        let (iri, write) = (&person.iri, ikigai_ui::workspace::write_scope(&person.iri));
        let id = |op: &str| format!("uidemo-workspace-{op}-person-{}", person.name);
        space = space
            .bind(
                t(format!("{p}{iri}:name:{{name}}:edit")),
                workspace_edit(&id("edit"), layouts.clone(), &write, Some(iri)),
            )
            .bind(
                t(format!("{p}{iri}:name:{{name}}:revert")),
                workspace_revert(&id("revert"), layouts.clone(), &write, Some(iri)),
            );
    }
    // First match wins, so each suffix is bound before the bare name its `{name}` would
    // otherwise swallow. The demo's own partition is written under its own write; Alice's
    // under hers, which the door never grants (ledger #3954).
    space
        // The selection workspace is read only: its bare name and its one saved version are
        // bound before the templates, and no store holds it, so no edit is ever written.
        .bind(
            Exact::new(SELECTION_WORKSPACE),
            selection_workspace("uidemo-selection-workspace"),
        )
        .bind(
            Exact::new(format!("{SELECTION_WORKSPACE}:version:1")),
            selection_workspace("uidemo-selection-workspace-version"),
        )
        .bind(
            t(format!("{p}urn:person:demo:name:{{name}}:edit")),
            workspace_edit(
                "uidemo-workspace-edit",
                layouts.clone(),
                WORKSPACE_WRITE,
                Some(PERSON),
            ),
        )
        .bind(
            t(format!("{p}{{who}}:name:{{name}}:edit")),
            workspace_edit("uidemo-shared-edit", layouts.clone(), SHARED_WRITE, None),
        )
        .bind(
            t(format!("{p}{{who}}:name:{{name}}:addable")),
            workspace_addable(),
        )
        .bind(
            t(format!("{p}urn:person:demo:name:{{name}}:revert")),
            workspace_revert(
                "uidemo-workspace-revert",
                layouts.clone(),
                WORKSPACE_WRITE,
                Some(PERSON),
            ),
        )
        .bind(
            t(format!("{p}{{who}}:name:{{name}}:revert")),
            workspace_revert("uidemo-shared-revert", layouts.clone(), SHARED_WRITE, None),
        )
        .bind(
            t(format!("{p}{{who}}:name:{{name}}:copy")),
            workspace_copy(layouts.clone(), people.is_some()),
        )
        .bind(
            t(format!("{p}{{who}}:name:{{name}}:version:{{n}}")),
            workspace_version(layouts.clone()),
        )
        .bind(
            t(format!("{p}{{who}}:name:{{name}}")),
            workspace_atom(layouts),
        )
        .bind(Exact::new(CONTACT), contact(store.clone()))
        .bind(Exact::new(CONTACT_FORM), contact_form())
        .bind(Exact::new(INBOX), inbox(store.clone()))
        .bind(Exact::new(SUBMISSION), submissions(store.clone()))
        .bind(
            UriTemplate::parse(format!("{SUBMISSION_ID}{{id}}")).expect("a template"),
            submission(store),
        )
}

fn html(body: Vec<u8>) -> Representation {
    Representation::new(ReprType::new(HTML), body)
}

fn page_name(inv: &Invocation<'_>) -> Result<(&'static str, &'static str), Error> {
    let name = inv.bindings.get("name").unwrap_or_default();
    PAGES
        .iter()
        .copied()
        .chain([PREFERENCES_PAGE, HOME_PAGE, GOTO_PAGE, INVENTORY_PAGE])
        .find(|(n, _)| *n == name)
        .ok_or_else(|| Error::NotFound(format!("no demo page `{name}`")))
}

fn by_name(id: &str, summary: &str) -> Description {
    Description::new(id)
        .title(id)
        .summary(summary)
        .verb(Verb::Source)
        .verb(Verb::Meta)
        .input(ArgSpec::new("name").class(XSD_STRING).binding())
        .output(HTML)
}

fn page_href(name: &str) -> String {
    format!("/page/{name}")
}

/// A preview page's name starts so: `preview:{c}:{set}` is config `c` previewed under the grant
/// set `set` (ledger #5534), in the shell.
pub const PREVIEW_PAGE: &str = "preview:";

/// Where the door serves the preview of config `c` as the demo person `set`: the page
/// `preview:{c}:{set}` (a door's route variable carries no `:`, so not `/page/…`).
pub fn preview_href(c: &str, set: &str) -> String {
    format!("/preview/config/{c}/grant/{set}")
}

/// A preview page's config and set, each `[a-z0-9-]`, when `name` is one.
fn preview_parts(name: &str) -> Option<(&str, &str)> {
    let (c, set) = name.strip_prefix(PREVIEW_PAGE)?.split_once(':')?;
    let ok = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    (ok(c) && ok(set)).then_some((c, set))
}

/// A preview page's body: ikigai-ui's html face of the preview, read under the viewer's
/// capability (refused unless it holds every grant of the set). Its first line, a level-1
/// heading, says it is a preview and as whom; the page adds no heading of its own before it.
async fn preview_fragment(
    inv: &Invocation<'_>,
    c: &str,
    set: &str,
) -> Result<Representation, Error> {
    let screen = ikigai_ui::config::preview_name(c, set).replace(':', "%3a");
    let iri = Iri::parse(format!("urn:iki:ui:html:screen:{screen}")).expect("an IRI");
    let inner = inv.issue(Request::new(Verb::Source, iri)).await?;
    Ok(html(inner.bytes))
}

/// The gallery's links. `viewer` ([`viewer`]) opens their own workspace and debugger: with the
/// step off, and for nobody chosen, that is the demo person's, as before (ledger #5205).
fn gallery_links(viewer: &str) -> String {
    let workspace = format!("/workspace/{}", own_workspace(viewer));
    let debug = own_debug_workspace(viewer);
    format!(
        "<section aria-labelledby=\"explore-demo\">\n<h2 id=\"explore-demo\">Explore the demo</h2>\n<ul>\n\
         <li><a href=\"{workspace}\">Workspace</a> — Arrange contact views with tabs and panes you can resize, collapse, maximize or add.</li>\n\
         <li><a href=\"{}\">Lenses</a> — See the same contact data as a graph, table, list, dashboard or validation report.</li>\n\
         <li><a href=\"/workspace/{debug}\">Kernel debugger</a> — See what this host's kernel binds, what it caches and what you may do, and how a name resolves, in six linked panes.</li>\n\
         </ul>\n</section>",
        page_href(LENSES_PAGE)
    )
}

/// The "Go to" page when no page has the name asked for: every page, by name, and the
/// viewer's own workspace.
fn goto_fragment(viewer: &str) -> String {
    let mut body =
        String::from("<h1>Go to</h1>\n<p>No page has that name. These are the pages:</p>\n<ul>\n");
    for (name, title) in PAGES {
        body.push_str(&format!(
            "<li><a href=\"{}\">{title}</a></li>\n",
            page_href(name)
        ));
    }
    body.push_str(&format!(
        "<li><a href=\"/workspace/{}\">Workspace</a></li>\n</ul>",
        own_workspace(viewer)
    ));
    body
}

async fn lenses_fragment(inv: &Invocation<'_>) -> Result<Representation, Error> {
    use ikigai_ui::{lens, scene::EXAMPLE_GRAPH};

    let instance = Iri::parse(format!("{}{EXAMPLE_GRAPH}", lens::INSTANCE)).expect("an IRI");
    let registered = inv.issue(Request::new(Verb::Source, instance)).await?;
    let names: Vec<String> = serde_json::from_slice(&registered.bytes)
        .map_err(|e| invalid("lenses", format!("invalid contact lens list: {e}")))?;
    let mut body = String::from("<h1>Lenses</h1>\n<p>Different views of the demo contact graph.</p>\n<ul class=\"demo-lenses\">\n");
    for name in lens::precedence(&[names]) {
        let iri = Iri::parse(format!("{}{name}", lens::NAME))
            .map_err(|e| invalid("lens", e.to_string()))?;
        let definition = inv.issue(Request::new(Verb::Source, iri)).await?;
        let lens = lens::Lens::parse(&definition.bytes, &name)?;
        let href = lens::html_href(&name, EXAMPLE_GRAPH, &Default::default());
        body.push_str(&format!(
            "<li><a href=\"{}\">{}</a> — {}.</li>\n",
            html_text(&href),
            html_text(&name),
            html_text(&lens.legend)
        ));
    }
    body.push_str("</ul>");
    Ok(html(body.into_bytes()))
}

/// Each written form a ui-config answers with `as=` (ledger #5217), what a link to it says, and
/// the query that asks for it.
pub const WRITTEN_FORMS: [(&str, &str); 5] = [
    ("outline", "text/plain"),
    ("s-expression", "text/x-ikigai-ui-sexpr"),
    ("Turtle", "text/turtle"),
    ("JSON-LD", "application/ld%2Bjson"),
    ("JSON", "application/json"),
];

/// Where the door answers config `name` in the form `as` names: `/ui/config:name:{name}?as=…`.
pub fn written_form_href(name: &str, query_as: &str) -> String {
    format!("/ui/config:name:{name}?as={query_as}")
}

/// The preferences page's list of every ui-config this caller may choose here, each linking
/// to each of its written forms (ledger #5217). Read from the listing, under the caller's
/// capability, so it names only the configs this host offers and that load.
///
/// With the person step (ledger #5534), each config also links its preview as each demo person
/// (`previews`) whose grants this viewer holds, at [`preview_href`].
async fn written_forms(
    inv: &Invocation<'_>,
    previews: &[ikigai_ui::config::GrantSet],
) -> Result<String, Error> {
    // Only the people this viewer may preview as: any other link would answer a refusal.
    let previews: Vec<_> = previews
        .iter()
        .filter(|set| ikigai_ui::config::holds(inv.capability, set).is_ok())
        .collect();
    let listing = Iri::parse(ikigai_ui::config::LISTING).expect("an IRI");
    let Ok(listed) = inv.issue(Request::new(Verb::Source, listing)).await else {
        return Ok(String::new());
    };
    let configs: Vec<serde_json::Value> = serde_json::from_slice(&listed.bytes)
        .map_err(|e| invalid("config", format!("the listing is not JSON: {e}")))?;
    let mut out = String::from(
        "\n<section aria-labelledby=\"written-forms\">\n<h2 id=\"written-forms\">Each layout, written out</h2>\n<ul class=\"demo-written-forms\">\n",
    );
    for c in &configs {
        let (Some(name), Some(label)) = (c["name"].as_str(), c["label"].as_str()) else {
            continue;
        };
        let links: Vec<String> = WRITTEN_FORMS
            .iter()
            .map(|(word, as_)| {
                format!(
                    "<a href=\"{}\">{} as {}</a>",
                    html_text(&written_form_href(name, as_)),
                    html_text(label),
                    html_text(word)
                )
            })
            .collect();
        out.push_str(&format!("<li>{}</li>\n", links.join(", ")));
        if !previews.is_empty() {
            let people: Vec<String> = previews
                .iter()
                .map(|set| {
                    format!(
                        "<a href=\"{}\">{}</a>",
                        html_text(&preview_href(name, &set.name)),
                        html_text(&set.label)
                    )
                })
                .collect();
            out.push_str(&format!(
                "<li>Preview {} as {}</li>\n",
                html_text(label),
                people.join(", ")
            ));
        }
    }
    out.push_str(&format!(
        "</ul>\n<p><a href=\"{}\">What a layout may use, and a starting file</a></p>\n</section>\n",
        page_href(INVENTORY_PAGE.0)
    ));
    Ok(out)
}

/// What a page's fragment shows: a note, and the resource (and its `as=`) it splices.
fn fragment_parts(name: &str) -> (&'static str, &'static str, Option<&'static str>) {
    match name {
        "gallery" => (
            "<h1>Gallery</h1>\n<p>Every UI node kind, rendered by the html target's templates.</p>",
            "urn:iki:ui:html:screen:gallery",
            None,
        ),
        "elements" => (
            "<h1>Elements</h1>\n<p>Custom elements, each a composition of core kinds: expanded by the html target, or native where it claims one (disclosure and meter).</p>",
            "urn:iki:ui:html:screen:elements",
            None,
        ),
        "contact" => ("<h1>Contact</h1>", "urn:iki:ui:html:screen:contact", None),
        "home" => ("<h1>Home</h1>", "urn:iki:ui:html:screen:home", None),
        "preferences" => (
            "<h1>Preferences</h1>\n<p>Each setting you state holds on every screen: neither this host nor a request overrides it. A preference is yours alone.</p>",
            "urn:iki:ui:html:screen:preferences",
            None,
        ),
        _ => (
            "<h1>Support</h1>\n<p>What each target renders of each node kind.</p>",
            ikigai_ui::target::SUPPORT,
            Some("text/html"),
        ),
    }
}

/// What the page splices of `inner`: all of it, except the support page, whose resource is a
/// whole document (`<!doctype html>` to `</html>`, its own `<h1>`) and goes inside this page's
/// `<main>` as the body's content after that heading.
fn support_body<'a>(name: &str, inner: &'a [u8]) -> &'a [u8] {
    if name != "support" {
        return inner;
    }
    let text = std::str::from_utf8(inner).unwrap_or_default();
    let body = text
        .split_once("<body>")
        .and_then(|(_, rest)| rest.rsplit_once("</body>"))
        .map(|(body, _)| body)
        .unwrap_or(text);
    let body = body
        .strip_prefix("<h1>")
        .and_then(|rest| rest.split_once("</h1>"))
        .map(|(_, rest)| rest)
        .unwrap_or(body);
    body.as_bytes()
}

/// The demo's one image: the gallery's image example names `/img/lighthouse.jpg`.
const LIGHTHOUSE: &[u8] = include_bytes!("../assets/lighthouse.jpg");

/// The link the header carries beside the theme chooser when a person may switch ui-config
/// (ledger #5204): to the preferences screen, whose one form holds the layout choice.
pub const LAYOUT_LINK: &str =
    "<a class=\"ui-layout-link\" href=\"/page/preferences\">Layout and preferences</a>";

/// The demo pages' own names: a header, titles and fragments under [`BASE`].
pub fn site() -> EndpointSpace {
    site_with(false)
}

/// The navigation's two counts (ledger #5313), each a whole number as JSON: how many messages
/// the contact service holds ([`MESSAGE_COUNT`]; a number, never who wrote), and how many
/// example lenses there are ([`LENS_COUNT`]); and the "Go to" box's answer ([`GOTO_PATH`]).
pub fn counts(store: Store) -> EndpointSpace {
    let count = |id: &str, summary: &str| {
        Description::new(id)
            .title(id)
            .summary(summary)
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(JSON)
    };
    EndpointSpace::new()
        .bind(
            Exact::new(MESSAGE_COUNT),
            FnEndpoint::new("uidemo-count-message", move |_: &Invocation<'_>| {
                let n = store.lock().map_err(|_| Error::Endpoint("the store is poisoned".into()))?.len();
                // Not cacheable: a new message changes it and nothing records that here.
                Ok(Representation::new(ReprType::new(JSON), n.to_string().into_bytes()))
            })
            .with_description(count("uidemo-count-message", "How many messages the contact service holds.")),
        )
        .bind(
            Exact::new(LENS_COUNT),
            AsyncFnEndpoint::new("uidemo-count-lens", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
                Box::pin(async move {
                    let instance = Iri::parse(format!(
                        "{}{}",
                        ikigai_ui::lens::INSTANCE,
                        ikigai_ui::scene::EXAMPLE_GRAPH
                    ))
                    .expect("an IRI");
                    let registered = inv.issue(Request::new(Verb::Source, instance)).await?;
                    let names: Vec<String> = serde_json::from_slice(&registered.bytes)
                        .map_err(|e| invalid("lenses", format!("invalid contact lens list: {e}")))?;
                    let n = ikigai_ui::lens::precedence(&[names]).len();
                    Ok(Representation::new(ReprType::new(JSON), n.to_string().into_bytes()).cacheable())
                })
            })
            .with_description(count("uidemo-count-lens", "How many example lenses the lenses page lists.")),
        )
        .bind(
            Exact::new(format!("{BASE}goto")),
            AsyncFnEndpoint::new("uidemo-goto", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
                Box::pin(async move {
                    let asked = inv.optional_str("q")?.unwrap_or_default().trim().to_lowercase();
                    let found = PAGES.iter().find(|(name, title)| {
                        !asked.is_empty() && (*name == asked || title.to_lowercase() == asked)
                    });
                    let name = found.map(|(n, _)| *n).unwrap_or(GOTO_PAGE.0);
                    let mut request = Request::new(
                        Verb::Source,
                        Iri::parse(format!("{BASE}page:{name}")).expect("an IRI"),
                    );
                    if let Some(theme) = inv.optional_str("theme")? {
                        request = request.with_arg("theme", ArgRef::Inline(theme.into()));
                    }
                    inv.issue(request).await
                })
            })
            .with_description(
                Description::new("uidemo-goto")
                    .title("Go to")
                    .summary("The page whose name is q (its name or its title, any case), else a page that lists every page.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .input(ArgSpec::new("q").summary("a page's name").class(XSD_STRING).optional())
                    .input(ArgSpec::new("theme").summary("the palette").class(XSD_STRING).optional())
                    .output(HTML),
            ),
        )
}

/// [`site`], with the layout link beside the theme chooser when `switching`. Its hand-written
/// header holds when neither switching is on nor the config the host opens in arranges a
/// navigation ([`site_declared`]).
pub fn site_with(switching: bool) -> EndpointSpace {
    site_declared(switching, switching)
}

/// [`site`], with the layout link beside the theme chooser when `switching`, and the
/// hand-written header left out when `declared`: the declared navigation draws the pages then.
pub fn site_declared(switching: bool, declared: bool) -> EndpointSpace {
    site_for(switching, declared, None)
}

/// [`site_declared`], and with `people` (the person step, ledger #5205) the host's own header
/// carries the chosen person, "Switch person" and "Leave", on every page.
pub fn site_for(switching: bool, declared: bool, people: Option<&people::People>) -> EndpointSpace {
    let space = site_space(!declared, switching, people.cloned());
    if !switching {
        return space;
    }
    space.bind(
        UriTemplate::parse(format!("{}uidemo:{{theme}}", ikigai_ui::CHOOSER_OVERRIDE))
            .expect("a template"),
        FnEndpoint::new("uidemo-chooser", |inv: &Invocation<'_>| {
            let theme = inv.bindings.get("theme").unwrap_or_default();
            let chooser = ikigai_ui::theme_chooser(theme)
                .ok_or_else(|| Error::NotFound(format!("no theme `{theme}`")))?;
            Ok(html(format!("{chooser}\n{LAYOUT_LINK}").into_bytes()).cacheable())
        })
        .with_description(
            Description::new("uidemo-chooser")
                .title("The demo's header chooser")
                .summary("The theme chooser, and a link to the preferences screen where the layout is chosen.")
                .verb(Verb::Source)
                .verb(Verb::Meta)
                .input(
                    ArgSpec::new("theme")
                        .summary("the theme selected")
                        .class(XSD_STRING)
                        .binding()
                        .one_of(ikigai_ui::THEMES),
                )
                .output(HTML),
        ),
    )
}

/// The host's person bar (ledger #5205): who is chosen, labeled a demonstration, with
/// "Switch person" (the step) and "Leave" (a form choosing nobody), reachable on every page.
pub fn person_bar(chosen: Option<&people::Person>) -> String {
    let who = match chosen {
        Some(p) => format!("<strong>{}</strong>", html_text(&p.label)),
        None => "nobody chosen".to_string(),
    };
    format!(
        "<div class=\"uidemo-person\" role=\"group\" aria-label=\"Demo person\">\
         <span>Demo person (a demonstration, not sign-in): {who}.</span> \
         <a href=\"{step}\">Switch person</a> \
         <form method=\"post\" action=\"{step}\" class=\"uidemo-leave\">\
         <input type=\"hidden\" name=\"person\" value=\"\">\
         <button type=\"submit\">Leave</button></form></div>",
        step = people::STEP_PATH,
    )
}

/// The site's navigation, also available when the door draws an error page.
fn site_header(person_step: bool) -> String {
    let header = PAGES
        .iter()
        .map(|(name, title)| (page_href(name), *title, *name == "gallery"))
        .chain(std::iter::once((
            if person_step {
                people::MY_WORKSPACE_PATH
            } else {
                WORKSPACE_PATH
            }
            .to_string(),
            "Workspace",
            false,
        )))
        .map(|(href, title, home)| {
            let alias = if home { " data-home-link" } else { "" };
            format!("<li><a href=\"{href}\"{alias}>{title}</a></li>")
        })
        .collect::<String>();
    format!("<nav aria-label=\"Site\"><ul role=\"list\">{header}</ul></nav>")
}

/// The demo's own names; `header` keeps its hand-written header (no declared navigation). Without it
/// the header holds nothing of the demo's: the declared navigation draws the pages instead.
/// `switching`: the preferences page lists each config with its written forms (ledger #5217);
/// with switching off it is as before, byte for byte.
fn site_space(header: bool, switching: bool, people: Option<people::People>) -> EndpointSpace {
    // Each demo person a config may be previewed as (ledger #5534): with the person step only.
    let previews = people.as_ref().map(|p| p.grant_sets()).unwrap_or_default();
    let header = if header {
        site_header(people.is_some())
    } else {
        String::new()
    };
    EndpointSpace::new()
        .bind(
            Exact::new(format!("{BASE}header")),
            FnEndpoint::new("uidemo-header", move |inv: &Invocation<'_>| {
                let Some(people) = &people else {
                    return Ok(html(header.clone().into_bytes()).cacheable());
                };
                // Per request, under the caller's capability (whose principal partitions the
                // cache): who is chosen, and the two ways out, always here.
                let bar = person_bar(people.of(inv.capability));
                Ok(html(format!("{bar}{header}").into_bytes()).cacheable())
            })
            .with_description(
                Description::new("uidemo-header")
                    .title("uidemo-header")
                    .summary("The demo's header: its pages.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output(HTML),
            ),
        )
        .bind(
            Exact::new(format!("{BASE}nav.js")),
            FnEndpoint::new("uidemo-nav-script", |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new("text/javascript"),
                    include_bytes!("../assets/nav.js").to_vec(),
                )
                .cacheable())
            })
            .with_description(
                Description::new("uidemo-nav-script")
                    .title("The demo's site navigation script")
                    .summary("Marks the active page's link in the site navigation.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output("text/javascript"),
            ),
        )
        .bind(
            Exact::new(format!("{BASE}img:lighthouse.jpg")),
            FnEndpoint::new("uidemo-img", |_: &Invocation<'_>| {
                Ok(
                    Representation::new(ReprType::new("image/jpeg"), LIGHTHOUSE.to_vec())
                        .cacheable(),
                )
            })
            .with_description(
                Description::new("uidemo-img")
                    .title("uidemo-img")
                    .summary("The gallery's image example: a lighthouse at dusk.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output("image/jpeg"),
            ),
        )
        .bind(
            UriTemplate::parse(format!("{BASE}title:{{name}}")).expect("a template"),
            FnEndpoint::new("uidemo-title", |inv: &Invocation<'_>| {
                let name = inv.bindings.get("name").unwrap_or_default();
                if let Some((c, set)) = preview_parts(name) {
                    let title = format!("Preview: {c} as {set}");
                    return Ok(html(html_text(&title).into_bytes()).cacheable());
                }
                Ok(html(page_name(inv)?.1.as_bytes().to_vec()).cacheable())
            })
            .with_description(by_name("uidemo-title", "A demo page's title, as text.")),
        )
        .bind(
            UriTemplate::parse(format!("{BASE}fragment:{{name}}")).expect("a template"),
            AsyncFnEndpoint::new(
                "uidemo-fragment",
                move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
                    let previews = previews.clone();
                    Box::pin(async move {
                        let asked = inv.bindings.get("name").unwrap_or_default();
                        if let Some((c, set)) = preview_parts(asked) {
                            return preview_fragment(inv, c, set).await;
                        }
                        let (name, _) = page_name(inv)?;
                        if name == LENSES_PAGE {
                            return lenses_fragment(inv).await;
                        }
                        if name == INVENTORY_PAGE.0 {
                            return inventory_fragment(inv).await;
                        }
                        if name == GOTO_PAGE.0 {
                            return Ok(html(goto_fragment(viewer(inv.capability)).into_bytes()));
                        }
                        let (head, iri, face) = fragment_parts(name);
                        let mut request =
                            Request::new(Verb::Source, Iri::parse(iri).expect("an IRI"));
                        if let Some(face) = face {
                            request = request.with_arg("as", ArgRef::Inline(face.into()));
                        }
                        let inner = inv.issue(request).await?;
                        let mut body = head.to_string();
                        if name == "contact" {
                            body.push_str(&format!("\n<p>{}</p>", html_text(GENERATED_NOTE)));
                        } else if name == "gallery" {
                            body.push('\n');
                            body.push_str(&gallery_links(viewer(inv.capability)));
                        }
                        body.push('\n');
                        let mut bytes = body.into_bytes();
                        bytes.extend_from_slice(support_body(name, &inner.bytes));
                        if switching && name == PREFERENCES_PAGE.0 {
                            bytes
                                .extend_from_slice(written_forms(inv, &previews).await?.as_bytes());
                        }
                        Ok(html(bytes))
                    })
                },
            )
            .with_description(by_name(
                "uidemo-fragment",
                "A demo page's fragment: a note and the screen it shows.",
            )),
        )
}

/// The demo's prefix table: `demo:` for `urn:iki:uidemo:`.
pub const PREFIXES: &str = "urn:iki:uidemo:prefixes";
/// Where the demo's screens and table are overridden from: a host binds its screens directory
/// here (nothing is bound in this demo, so the compiled-in copies answer).
pub const DIR: &str = "urn:iki:uidemo:dir:";

/// The demo's screen outlines and its prefix table: files under [`DIR`], else compiled in.
pub const SCREENS: [ikigai_ui::Artifact; 3] = [
    ikigai_ui::Artifact {
        iri: "urn:iki:ui:screen:name:contact:source",
        id: "uidemo-screen-contact-source",
        file: "screens/contact.outline",
        media_type: "text/plain; charset=utf-8",
        bytes: include_bytes!("../screens/contact.outline"),
    },
    ikigai_ui::Artifact {
        iri: "urn:iki:ui:screen:name:write:source",
        id: "uidemo-screen-write-source",
        file: "screens/write.outline",
        media_type: "text/plain; charset=utf-8",
        bytes: include_bytes!("../screens/write.outline"),
    },
    ikigai_ui::Artifact {
        iri: PREFIXES,
        id: "uidemo-prefixes",
        file: "prefixes.ttl",
        media_type: "text/turtle",
        bytes: include_bytes!("../assets/prefixes.ttl"),
    },
];

/// The screens' sources, the prefix table and the rating node `write` references.
pub fn screens() -> EndpointSpace {
    let rating = ikigai_ui::element::EXAMPLES[0];
    ikigai_ui::artifacts(&SCREENS, DIR)
        .expect("the demo's screens are a valid set")
        .bind(
            Exact::new(format!("{BASE}example:rating")),
            FnEndpoint::new("uidemo-example-rating", move |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new(ikigai_ui::model::MEDIA_TYPE),
                    rating.as_bytes().to_vec(),
                )
                .cacheable())
            })
            .with_description(
                Description::new("uidemo-example-rating")
                    .title("A rating")
                    .summary("A rating element node, unexpanded.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output(ikigai_ui::model::MEDIA_TYPE),
            ),
        )
}

/// The corridor the demo's short names resolve in: ikigai-ui's default table (`ui:`) and the
/// demo's own ([`PREFIXES`], `demo:`), each an ikigai-fn prefix space read through `kernel` and
/// checked by `prefix_check`. The host injects it with `Kernel::issue_in` around the requests
/// that read a screen written in short names.
#[cfg(not(target_arch = "wasm32"))]
pub async fn prefixes(kernel: &Kernel) -> Result<ikigai_core::Scope, ikigai_core::DynamicRefusal> {
    let mut scope = ikigai_core::Scope::empty();
    for table in [ikigai_ui::screen::PREFIXES, PREFIXES] {
        let space = ikigai_ui::screen::prefix_space(table);
        space
            .refresh(kernel, &ikigai_core::Capability::root())
            .await?;
        scope = scope.with(Arc::new(space));
    }
    Ok(scope)
}

/// Where the door takes `person`'s preferences: [`PREFERENCE_PATH`] for the demo's fixed
/// person, else `/preference/person/{iri}` ([`people::PREFERENCE_PERSON_PATH`], ledger #5205).
pub fn preference_path(person: &str) -> String {
    if person == PERSON {
        PREFERENCE_PATH.to_string()
    } else {
        format!("{}{person}", people::PREFERENCE_PERSON_PATH)
    }
}

/// The viewer's preferences ([`viewer`]: the chosen demo person, else [`PERSON`]): the one resource
/// every person's preferences are (readable and writable by that person only), and the
/// preferences screen, built per read from the person's stated pairs.
pub fn preferences(prefs: ikigai_ui::preference::Preferences) -> EndpointSpace {
    use ikigai_ui::preference;
    let store = prefs.clone();
    let settings = prefs.clone();
    EndpointSpace::new()
        // The demo person's chosen ui-config (ledger #5204), through the setting stack: the
        // host's policy and their stored choice, hanging from their one preferences resource so
        // a save recomputes every page that read it. Where the choice is not available here
        // (its file no longer loads), the host's screens show the default and say so. One fixed
        // person and no sign-in (ledger #2169), as the preferences screen below; a host with
        // people injects `Preferences::scope` per person instead.
        .bind(
            Exact::new(format!(
                "{}{}",
                ikigai_ui::setting::PREFIX,
                ikigai_ui::setting::CONFIG
            )),
            FnEndpoint::new("uidemo-setting-config", move |inv: &Invocation<'_>| {
                let person = viewer(inv.capability);
                inv.depends_on(preference::name(person)?);
                let value = settings
                    .stack(person, ikigai_ui::setting::Stack::new())
                    .resolve(ikigai_ui::setting::CONFIG)
                    .map(|r| r.value)
                    .unwrap_or_default();
                Ok(Representation::new(
                    ReprType::new(ikigai_ui::setting::MEDIA_TYPE),
                    value.into_bytes(),
                )
                .cacheable())
            })
            .with_description(
                Description::new("uidemo-setting-config")
                    .title("The active ui-config")
                    .summary("The demo person's active ui-config, through the setting stack.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output(ikigai_ui::setting::MEDIA_TYPE),
            ),
        )
        .bind(
            UriTemplate::parse(format!("{}{{p}}", preference::PREFIX)).expect("a template"),
            prefs.endpoint(),
        )
        .bind(
            Exact::new(PREFERENCES_SCREEN),
            FnEndpoint::new("uidemo-preferences-screen", move |inv: &Invocation<'_>| {
                // Hang from the person's one preferences resource: a Sink or Delete cuts it.
                let person = viewer(inv.capability);
                inv.depends_on(preference::name(person)?);
                let action = preference_path(person);
                let node = preference::screen_offering(
                    person,
                    &store.of(person),
                    Some(&action),
                    &store.config_choices(),
                )?;
                Ok(Representation::new(
                    ReprType::new(ikigai_ui::model::MEDIA_TYPE),
                    serde_json::to_vec(&node).map_err(|e| Error::Endpoint(e.to_string()))?,
                )
                .cacheable())
            })
            .with_description(
                Description::new("uidemo-preferences-screen")
                    .title("Preferences")
                    .summary("The demo person's preferences screen, from the settings' contracts.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .output(ikigai_ui::model::MEDIA_TYPE),
            ),
        )
}

/// The root space: ikigai-ui, the page family, the site, the service, the screens' sources,
/// and last ikigai-ui's screens, each compiled from its source.
pub fn root(store: Store) -> Arc<dyn Space> {
    root_with(store, &Host::default())
}

/// [`root`] for `host`: its ui-configs (ledger #5204) and its preferences, offering them. With
/// switching allowed, the header carries a link to the preferences screen beside the theme
/// chooser, where the layout is chosen.
pub fn root_with(store: Store, host: &Host) -> Arc<dyn Space> {
    let switching = host.configs.offers_choice();
    // The declared navigation (ledger #5313) where a person may choose a layout, or where the
    // config this host opens in arranges one (`--config-default rail` with switching off). The
    // shipped default has no navigation part, so a host with switching off serves its
    // hand-written header, byte for byte.
    let declared = host.configs.declares_navigation();
    let people = host.people.as_ref();
    let family = ikigai_ui::Pages::new("uidemo", BASE)
        .lenses(true)
        .workspaces(true)
        // A resource's own view as a page (ledger #5404), where `ikigai_ui::view::href` links.
        .views(true)
        .navigation(declared)
        // The demo has no look of its own, so it takes ikigai-ui's.
        .stylesheet("/ui/base.css")
        .script(NAV_SCRIPT_PATH)
        .build()
        .expect("a valid family");
    #[allow(unused_mut)]
    let mut spaces: Vec<Arc<dyn Space>> = vec![
        Arc::new(ikigai_ui::navigation::space(
            navigation_for(people.is_some()),
            Some(host.configs.clone()),
        )),
        Arc::new(preferences(host.preferences.clone())),
        Arc::new(
            host.configs
                .space(DIR)
                .expect("the demo's configs are a valid set"),
        ),
        Arc::new(ikigai_ui::space()),
        // The kernel debugger (ledger #4775): six lenses over the kernel's readouts and the
        // `debug` workspace, its selection starting on the demo's own contact service.
        Arc::new(debugger().0),
        Arc::new(family),
        Arc::new(site_for(switching, declared, people)),
        Arc::new(counts(store.clone())),
        Arc::new(service_for(store, people)),
        Arc::new(screens()),
        // The example lenses over the contact graph, and the SPARQL store they run on (#3518).
        Arc::new(ikigai_ui::lens::examples()),
        Arc::new(ikigai_sparql::space()),
    ];
    // What the SHACL and asserted-vs-derived lenses join (#3521).
    #[cfg(not(target_arch = "wasm32"))]
    spaces.extend([
        Arc::new(ikigai_shacl::space()) as Arc<dyn Space>,
        Arc::new(ikigai_reason::space()),
    ]);
    // The person step (ledger #5205): the host's own page, the viewer's own workspace, and
    // each person's own kernel debugger, which the gallery opens for them.
    if let Some(people) = people {
        for person in people.all() {
            let (space, _) =
                ikigai_ui::debug::mount(&person.iri, CONTACT).expect("the debugger mounts");
            spaces.insert(0, Arc::new(space));
        }
        spaces.insert(0, Arc::new(people.space().bind(
            Exact::new(MY_WORKSPACE),
            AsyncFnEndpoint::new("uidemo-my-workspace", |inv: &Invocation<'_>| -> InvokeFuture<'_> {
                Box::pin(async move {
                    let page = format!("{BASE}page:workspace:{}", own_workspace(viewer(inv.capability)));
                    let mut request = Request::new(Verb::Source, Iri::parse(page).expect("an IRI"));
                    if let Some(theme) = inv.optional_str("theme")? {
                        request = request.with_arg("theme", ArgRef::Inline(theme.into()));
                    }
                    inv.issue(request).await
                })
            })
            .with_description(
                Description::new("uidemo-my-workspace")
                    .title("Your workspace")
                    .summary("The viewer's own contacts workspace, in the shell: the chosen demo person's, else the demo's.")
                    .verb(Verb::Source)
                    .verb(Verb::Meta)
                    .input(ArgSpec::new("theme").summary("the palette").class(XSD_STRING).optional())
                    .output(HTML),
            ),
        )));
    }
    spaces.push(Arc::new(ikigai_ui::screen::screens()));
    Arc::new(Fallback::new(spaces))
}

/// A kernel over [`root`], with the Meta renderer that reads a contract as JSON.
pub fn kernel(root: Arc<dyn Space>) -> Kernel {
    Kernel::with_meta_renderer(root, Arc::new(ikigai_vocab::TurtleRenderer))
}

#[cfg(not(target_arch = "wasm32"))]
fn route(pattern: &str, iri_template: &str) -> Route {
    Route {
        pattern: pattern.into(),
        iri_template: iri_template.into(),
        redirect: None,
        cap: None,
        cors: None,
        csp: None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// The door's routes: `/` and `/page/{name}` to the pages, `/lens/name/{lens}/resource/{+iri}`
/// to a lensed view's page ([`ikigai_ui::lens::html_href`]), `/workspace/{+iri}` to a
/// workspace's page ([`WORKSPACE_PATH`]), `/ui/view/resource/{+iri}` to a resource's view's
/// page ([`ikigai_ui::view::href`]), `/ui/{…}` to ikigai-ui's
/// artifacts (where the shell links them), and the html target's submit rule
/// (`/resolution/iri/{+iri}`, [`ikigai_ui::target::SUBMIT`]).
pub fn door() -> EdgeConfig {
    door_with(&Default::default())
}

#[cfg(not(target_arch = "wasm32"))]
/// [`door_with`] for `host`: the root shows the entry page also when a config other than the
/// default is selected for the run (`--config NAME`), so the run opens in that config.
pub fn door_for(host: &Host) -> EdgeConfig {
    let policy = host.configs.policy();
    let root = match host.configs.selected() {
        Some(c) if c != policy.default => HOME_PAGE.0,
        _ => root_page(policy),
    };
    match &host.people {
        Some(people) => with_person_step(root, people),
        None => door_with_root(root, Vec::new(), None),
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// `door` with the person step (ledger #5205): its page at [`people::STEP_PATH`], the viewer's
/// workspace and preferences, the chosen person read from the cookie per request as the
/// principal ([`people::People::principal_fn`]), and `Set-Cookie` accepted from an endpoint.
/// A demonstration, not authentication: see [`people`].
fn with_person_step(root: &str, people: &people::People) -> EdgeConfig {
    let routes: Vec<Route> = vec![
        route(people::STEP_PATH, people::STEP),
        route(people::MY_WORKSPACE_PATH, MY_WORKSPACE),
        Route {
            pattern: format!("{}{{+p}}", people::PREFERENCE_PERSON_PATH),
            iri_template: format!("{}{{+p}}", ikigai_ui::preference::PREFIX),
            redirect: Some(format!("{BASE}page:{}", PREFERENCES_PAGE.0)),
            cap: None,
            cors: None,
            csp: None,
        },
    ];
    let mut door = door_with_root(root, routes, Some(people.clone()));
    door.principal_fn = Some(people.principal_fn());
    door.endpoint_headers
        .push(ikigai_web::EndpointHeader::SetCookie);
    door
}

#[cfg(not(target_arch = "wasm32"))]
/// [`door`] under a ui-config `policy` (ledger #5204): the root shows the entry page
/// ([`HOME_PAGE`]) unless the policy is the default one, where it is the gallery as before.
pub fn door_with(policy: &ikigai_ui::config::Policy) -> EdgeConfig {
    door_with_root(root_page(policy), Vec::new(), None)
}

#[cfg(not(target_arch = "wasm32"))]
/// The page `/` shows under `policy`.
fn root_page(policy: &ikigai_ui::config::Policy) -> &'static str {
    if *policy == ikigai_ui::config::Policy::default() {
        "gallery"
    } else {
        HOME_PAGE.0
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// The door keeps the typed 404 and negotiates this page for browsers.
fn view_error_page(people: Option<people::People>) -> ikigai_web::ErrorPageFn {
    let header = site_header(people.is_some());
    // Never echo the endpoint's diagnostic or change a different refusal.
    Arc::new(move |req, error| {
        if !matches!(error.error, Some(Error::NotFound(_))) {
            return None;
        }
        let given = req.path.strip_prefix("/ui/view/resource/")?;
        let iri = ikigai_ui::view::page_resource(given).ok()?;
        let sentence = html_text(&ikigai_ui::view::not_found_sentence(&iri));
        let bar = people
            .as_ref()
            .map(|p| person_bar(p.chosen(req)))
            .unwrap_or_default();
        let theme = req
            .query
            .iter()
            .find(|(key, _)| key == "theme")
            .map_or("auto", |(_, value)| value.as_str());
        let chooser = ikigai_ui::theme_chooser(theme)?;
        Some(format!(
            r##"<!doctype html>
<html lang="en" data-theme="{theme}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Resource not found</title>
<link rel="stylesheet" href="/ui/tokens.css">
<link rel="stylesheet" href="/ui/base.css">
<script src="/ui/shell.js"></script>
</head>
<body>
<a class="ui-skip" href="#main">Skip to content</a>
<header>{bar}{header}{chooser}</header>
<div id="status" role="status" aria-live="polite"></div>
<main id="main" tabindex="-1">
<h1>Resource not found</h1>
<p>{sentence}</p>
</main>
</body>
</html>"##
        ))
    })
}

#[cfg(not(target_arch = "wasm32"))]
/// The door's routes with `/` on the page `root`, `first` before the rest.
fn door_with_root(root: &str, first: Vec<Route>, people: Option<people::People>) -> EdgeConfig {
    EdgeConfig {
        error_page: Some(view_error_page(people)),
        routes: RouteTable::new(
            first
                .into_iter()
                .chain([
                    route("/", &format!("{BASE}page:{root}")),
                    route(NAV_SCRIPT_PATH, &format!("{BASE}nav.js")),
                    route(GOTO_PATH, &format!("{BASE}goto")),
                    route("/page/{name}", &format!("{BASE}page:{{name}}")),
                    // A ui-config's preview as a demo person (ledger #5534).
                    route(
                        "/preview/config/{c}/grant/{set}",
                        &format!("{BASE}page:{PREVIEW_PAGE}{{c}}:{{set}}"),
                    ),
                    // A lensed view as a page in the shell (ledger #3538), the IRI one segment.
                    route(
                        "/lens/name/{lens}/resource/{+iri}",
                        &format!("{BASE}page:lens:{{lens}}:resource:{{+iri}}"),
                    ),
                    // A workspace as a page in the shell (ledger #3967), where its "Panes" list links.
                    route(
                        "/workspace/{+iri}",
                        &format!("{BASE}page:workspace:{{+iri}}"),
                    ),
                    // The demo person's preference (ledger #5203): this route alone carries their
                    // principal, which the preference's Sink requires; a post without script goes back
                    // to the page.
                    Route {
                        pattern: PREFERENCE_PATH.to_string(),
                        iri_template: format!("{}{PERSON}", ikigai_ui::preference::PREFIX),
                        redirect: Some(format!("{BASE}page:{}", PREFERENCES_PAGE.0)),
                        cap: Some(vec![format!("urn:cap:principal:{PERSON}")]),
                        cors: None,
                        csp: None,
                    },
                    // A resource's own view as a page (ledger #5404), where `ikigai_ui::view::href`
                    // links. Ahead of `/ui/{+rest}`, whose `{+rest}` is one segment, so without this
                    // route the door's mechanical default read `urn:ui:view:resource:…` and found nothing.
                    route(
                        "/ui/view/resource/{+iri}",
                        &format!("{BASE}page:view:resource:{{+iri}}"),
                    ),
                    route("/ui/{+rest}", "urn:iki:ui:{+rest}"),
                    route("/img/{name}", &format!("{BASE}img:{{name}}")),
                    route("/resolution/iri/{+iri}", "{+iri}"),
                ])
                .collect(),
        ),
        ..EdgeConfig::default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// What the door grants every request: a write to the contact service and to the demo
/// person's workspaces, nothing more.
pub fn cap() -> CapFn {
    fixed_cap(vec![CONTACT_WRITE.to_string(), WORKSPACE_WRITE.to_string()])
}

#[cfg(not(target_arch = "wasm32"))]
/// Serve the demo on `listener` until it fails.
pub async fn serve(listener: tokio::net::TcpListener, store: Store) -> std::io::Result<()> {
    ikigai_web::serve_with_listener(Arc::new(kernel(root(store))), cap(), listener, door()).await
}

#[cfg(not(target_arch = "wasm32"))]
/// Serve the demo for `host` on `listener` until it fails. The host's default ui-config is read
/// through the kernel first (a directory's file wins): one that does not load stops the host,
/// the reason in words, before it listens.
pub async fn serve_with(
    listener: tokio::net::TcpListener,
    store: Store,
    host: Host,
) -> std::io::Result<()> {
    let kernel = kernel(root_with(store, &host));
    host.configs
        .check(&kernel)
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.0))?;
    let mut door = door_for(&host);
    let cap = match &host.people {
        Some(people) => {
            // The step is a demonstration whose cookie is a bearer value: never off loopback.
            let at = listener.local_addr()?;
            people::refuse_unless_loopback(at)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::PermissionDenied, e))?;
            // Only this door's own loopback names, and no write another site started.
            people::door::guard(&mut door, at.port());
            people.cap_fn()
        }
        None => cap(),
    };
    ikigai_web::serve_with_listener(Arc::new(kernel), cap, listener, door).await
}

/// The person step's option, as `--help` says it (ledger #5205).
pub const PERSON_OPTIONS: &str = "\
demonstration options:
  --person-step             turn on the \"choose a demo person\" step at /person: three demo
                            people with different grants. A demonstration, NOT authentication:
                            refused unless ADDR is a loopback address
";

/// The five ui-config options both demo hosts take (ledger #5204), as their `--help` says them.
/// One text, so the HTML demo and the native one never say them differently.
pub const CONFIG_OPTIONS: &str = "\
ui-config options:
  --config-file PATH        read the host's configuration (a TOML file with ui.config.default
                            and ui.config.switch)
  --config-default NAME     the config a run opens in when a person has chosen none
                            (ui.config.default)
  --config-switch off|shipped
                            whether a person may choose another config (ui.config.switch)
  --config-list             print the configs that can be chosen here, one per line, and exit
  --config NAME, --config=NAME
                            open this run in config NAME; nothing is written and the
                            configured default does not change
";

/// A demo host's command line (ledger #5204): its ui-config policy, a config selected for this
/// run, whether to list the configs or print help, and every other argument, in order.
#[derive(Debug, Clone, Default)]
pub struct Command {
    /// `--config-file`, then `--config-default` and `--config-switch` over it.
    pub policy: ikigai_ui::config::Policy,
    /// `--config NAME` or `--config=NAME`: the config this run opens in.
    pub select: Option<String>,
    /// `--config-list`: list the configs and exit.
    pub list: bool,
    /// `--help` or `-h`.
    pub help: bool,
    /// `--person-step`: turn on the "choose a demo person" step (ledger #5205), served only on
    /// a loopback address. A demonstration, not authentication.
    pub person_step: bool,
    /// The arguments that are none of these, in order.
    pub rest: Vec<String>,
}

impl Command {
    /// The host this command line asks for: [`Host::new`] under its policy, with its selection
    /// ([`Host::select`]). Refused in words: a policy whose default is not shipped, a selection
    /// that is not available here (the sentence lists the ones that are).
    pub fn host(&self) -> Result<Host, String> {
        let mut host = Host::new(self.policy.clone()).map_err(|e| e.0)?;
        if self.person_step {
            host = host.with_people();
        }
        match &self.select {
            Some(name) => host.select(name).map_err(|e| format!("--config: {}", e.0)),
            None => Ok(host),
        }
    }
}

/// What the native demo says when given `--person-step` (ledger #5205).
pub const NATIVE_PERSON_STEP: &str = "--person-step is refused here: the \"choose a demo \
person\" step is in the web demo only (ikigai-ui-demo), whose door checks that it listens on \
loopback and applies the chosen person's grants. The native demo serves its door under its \
one fixed person.";

/// Read the NATIVE demo host's command line (`ikigai-ui-demo-native`): [`command_from_args`],
/// refusing `--person-step` ([`NATIVE_PERSON_STEP`]). The native host serves its web door
/// itself, under the fixed [`cap`], so it neither checks the loopback address nor applies a
/// chosen person's grants: the step is in the web demo only (ledger #5205).
pub fn native_command_from_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let command = command_from_args(args)?;
    if command.person_step {
        return Err(NATIVE_PERSON_STEP.to_string());
    }
    Ok(command)
}

/// Read a demo host's command line (ledger #5204). `--config-file PATH` (the host's
/// configuration, `[ui.config]` with `default` and `switch`), then `--config-default NAME` and
/// `--config-switch off|shipped`, each over the file; `--config NAME` (or `=NAME`), `--config-list`
/// and `--help`. Every option with a value takes it as the next argument or after `=`.
pub fn command_from_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut command = Command::default();
    let mut flags: Vec<(String, String)> = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--config") => (f.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        match flag.as_str() {
            "--help" | "-h" if inline.is_none() => command.help = true,
            "--person-step" if inline.is_none() => command.person_step = true,
            "--config-list" => {
                if inline.is_some() {
                    return Err("--config-list takes no value".into());
                }
                command.list = true
            }
            "--config-file" | "--config-default" | "--config-switch" | "--config" => {
                let value = match inline {
                    Some(v) => v,
                    None => args.next().ok_or_else(|| format!("{flag} needs a value"))?,
                };
                if value.is_empty() {
                    return Err(format!("{flag} needs a value"));
                }
                if flag == "--config" {
                    if command.select.is_some() {
                        return Err("--config is given twice: a run opens in one config".into());
                    }
                    command.select = Some(value);
                } else {
                    flags.push((flag, value));
                }
            }
            _ => command.rest.push(arg),
        }
    }
    if let Some((_, path)) = flags.iter().find(|(f, _)| f == "--config-file") {
        let shown = ikigai_ui::config::repeat(path);
        let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
        command.policy =
            ikigai_ui::config::Policy::from_toml(&text).map_err(|e| format!("{shown}: {}", e.0))?;
    }
    for (flag, value) in flags.iter().filter(|(f, _)| f != "--config-file") {
        let key = match flag.as_str() {
            "--config-default" => "ui.config.default",
            _ => "ui.config.switch",
        };
        command.policy.set(key, value).map_err(|e| e.0)?;
    }
    Ok(command)
}

/// The list's text (ledger #5204): one line per config, its name, label and summary, the
/// default marked by the word "default"; with switching off, a last line that says so. Plain
/// words, no color and no table drawing, so it reads line by line.
pub fn list_text(
    configs: &[ikigai_ui::config::Config],
    policy: &ikigai_ui::config::Policy,
) -> String {
    let mut text = String::new();
    for c in configs {
        let mut line = c.name.clone();
        if c.name == policy.default {
            line.push_str(" (default)");
        }
        line.push_str(": ");
        line.push_str(&c.label);
        if !c.summary.is_empty() {
            if !c.label.ends_with(['.', '!', '?']) {
                line.push('.');
            }
            line.push(' ');
            line.push_str(&c.summary);
        }
        text.push_str(&line);
        text.push('\n');
    }
    if policy.switch != ikigai_ui::config::Switch::Shipped {
        text.push_str(&format!(
            "Switching is off (ui.config.switch = \"off\"): this host opens only `{}`.\n",
            policy.default
        ));
    }
    text
}

/// `--config-list` for `host`, read through `kernel` as a start reads the configs (a directory's
/// file wins): the list's text for stdout, and one sentence for stderr per config that does not
/// load, which is left out. Refused in words, as a start is, when the default does not load.
pub async fn list(host: &Host, kernel: &Kernel) -> Result<(String, Vec<String>), String> {
    let (loaded, broken) = host.configs.list(kernel).await.map_err(|e| e.0)?;
    let warnings = broken
        .into_iter()
        .map(|(name, reason)| {
            format!("the ui-config `{name}` does not load, so it is not listed: {reason}")
        })
        .collect();
    Ok((list_text(&loaded, host.configs.policy()), warnings))
}

/// Run `--config-list` for `host` over its own kernel and store: print the list on stdout and
/// each config that does not load on stderr, each line led by `who`; the process's exit code
/// (0, or 2 when the default does not load). No server starts and no window opens.
pub async fn run_list(who: &str, host: &Host) -> i32 {
    let kernel = kernel(root_with(Store::default(), host));
    match list(host, &kernel).await {
        Ok((text, warnings)) => {
            for w in warnings {
                eprintln!("{who}: {w}");
            }
            print!("{text}");
            0
        }
        Err(e) => {
            eprintln!("{who}: {e}");
            2
        }
    }
}
