//! The `html` target as one compose template per node kind (ledger #3355).
//!
//! | name | what it is |
//! |---|---|
//! | `urn:iki:ui:template:kind:{kind}` | the kind's ikigai-fn compose template, `assets/template/kind/{kind}.html`, overridable from `template/kind/{kind}.html` in the UI directory |
//! | `urn:iki:ui:html:screen:{screen}` | the screen's HTML: its root node's view |
//! | `urn:iki:ui:html:screen:{screen}:node:{node}` | one node's view: its kind's template, composed |
//! | `urn:iki:ui:html:screen:{screen}:node:{node}:property:{property}` | one property's value, text |
//! | `urn:iki:ui:html:screen:{screen}:node:{node}:child` | the node's children's views, in order |
//! | `urn:iki:ui:html:empty` | nothing: the fallback a template names for an absent optional property |
//!
//! A node is named by its position (`{node}` is `n` for the root, `n.0.2` for the root's first
//! child's third child), so no node is blank and the name is a valid HTML id fragment.
//!
//! **What is a template, and what is Rust.** All markup a kind produces is in its template:
//! every value splices with `$h{…}` (escaped, never expanded) and only the composed child views
//! splice raw with `$r{…}`. The Rust is data selection, not markup:
//!
//! - the node view picks the template by the node's kind and binds `{screen}` and `{node}`: a
//!   compose template names a template by a fixed IRI, so the dispatch on data (the kind) is
//!   the one step a composition cannot take;
//! - the property face answers one property as text, with the kind's documented defaults
//!   (`input` is `text`, `required` and `invalid` are `false`) and `fallback`, the kind's
//!   fallback text, so a template needs no conditional;
//! - the child face joins the children's views in order. A compose template has no loop over
//!   a computed list, and `each` takes its list and its template as inline arguments, which a
//!   template cannot compute from `{node}`. Where the parent's element needs one per child
//!   (`<li>` in a `list` and a `nav`; `<tr>`, `<td>` and `<th scope=…>` in a `table`) the
//!   child face writes that wrapper: it depends on the child's position, the row's `header`
//!   (see [`crate::model::SCOPES`]) and the child's role ([`crate::model::ROLE`], a
//!   `ui-role-{role}` class from a fixed set), which a template filled once per node cannot see.
//!   This is the table exception the item allows.
//!
//! An `option` outside a `choice` has no `<select>` to belong to, so it renders through the
//! `text` template, which shows the kind's fallback text (its label).

use std::collections::BTreeMap;
use std::sync::Arc;

use ikigai_core::{
    ArgSpec, AsyncFnEndpoint, Bindings, Bytes, Description, Endpoint, Error, FnEndpoint,
    Invocation, InvokeFuture, Iri, ReprType, Representation, Request, Verb,
};

use crate::echo::echo;
use crate::model::{self, Node, Value};

/// A kind's template is this plus the kind's name.
pub const TEMPLATE_PREFIX: &str = "urn:iki:ui:template:kind:";
/// A screen's HTML is this plus the screen's name.
pub const SCREEN_PREFIX: &str = "urn:iki:ui:html:screen:";
/// Nothing, the fallback for an absent optional property.
pub const EMPTY: &str = "urn:iki:ui:html:empty";

macro_rules! template {
    ($($kind:literal),*) => {
        [$(crate::Artifact {
            iri: concat!("urn:iki:ui:template:kind:", $kind),
            id: "ui-template-kind",
            file: concat!("template/kind/", $kind, ".html"),
            media_type: crate::HTML,
            bytes: include_bytes!(concat!("../assets/template/kind/", $kind, ".html")),
        }),*]
    };
}

/// The compiled-in templates, one per kind of [`model::KINDS`].
pub const TEMPLATES: [crate::Artifact; 16] = template!(
    "heading", "text", "field", "choice", "option", "button", "link", "list", "table", "form",
    "nav", "status", "image", "group", "visual", "scene"
);

/// An element's native template is this plus the element's name.
pub const ELEMENT_TEMPLATE_PREFIX: &str = "urn:iki:ui:template:element:";

/// The disclosure element's IRI, an element the html face claims natively.
pub const DISCLOSURE: &str = "urn:iki:ui:element:name:disclosure";

/// The compiled-in native templates of the elements the html descriptor claims
/// (`elements`): `<details>`/`<summary>` for disclosure and a labeled `<meter>`.
pub const ELEMENT_TEMPLATES: [crate::Artifact; 2] = [
    crate::Artifact {
        iri: "urn:iki:ui:template:element:disclosure",
        id: "ui-template-element",
        file: "template/element/disclosure.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/element/disclosure.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:element:meter",
        id: "ui-template-element",
        file: "template/element/meter.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/element/meter.html"),
    },
];

/// A hinted template is this plus its name: `{kind}-{presentation}`.
pub const HINT_TEMPLATE_PREFIX: &str = "urn:iki:ui:template:hint:";

/// The compiled-in templates of the presentation hints the html descriptor claims (`hints`):
/// a `choice` as radio buttons, a `<fieldset>` with its `<legend>`, and each of its options as
/// one radio input with its label (ledger #3537, [`model::RADIO`]); groups as wrapping columns;
/// plain GET navigation forms, which must not swap a page into the form alone; and the
/// workspace's layout hints (ledger #3950, [`crate::workspace::HINTS`]): a split as a flex row
/// or column sized by its shares, tabs as a real tab list, and a pane as a section with its
/// fragment id; and a field whose `input` is `hidden` as the hidden input alone, with no label,
/// hint or note (ledger #3967), since there is no control for a label to name; and a pane's
/// "Pane" menu as a `<details>` of its edit forms (ledger #3952); a pane's header toggle (its
/// Collapse or Expand with `aria-expanded`, its Maximize or Restore with `aria-pressed`) as a
/// one-button form, Restore's describing the sentence the maximized page says, which is
/// rendered at load as `#ui-said` (not a live change) and marked for the shell's script to move
/// focus to Restore, so a screen reader says its name, role and the sentence once (ledger
/// #3953); a shared workspace's note, marked `data-ui-shared`, and the note of a workspace
/// the viewer may write neither nor copy, marked `data-ui-write-note` (ledger #3954); a
/// view's count of the selection it holds (ledger #3942); and a selection link with the home
/// link kept beside it as "Open" (ledger #3955).
pub const HINT_TEMPLATES: [crate::Artifact; 18] = [
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:link-select",
        id: "ui-template-hint",
        file: "template/hint/link-select.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/link-select.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:choice-radio",
        id: "ui-template-hint",
        file: "template/hint/choice-radio.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/choice-radio.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:option-radio",
        id: "ui-template-hint",
        file: "template/hint/option-radio.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/option-radio.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:group-columns",
        id: "ui-template-hint",
        file: "template/hint/group-columns.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/group-columns.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:form-navigation",
        id: "ui-template-hint",
        file: "template/hint/form-navigation.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/form-navigation.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:text-cited",
        id: "ui-template-hint",
        file: "template/hint/text-cited.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/text-cited.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:group-split",
        id: "ui-template-hint",
        file: "template/hint/group-split.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/group-split.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:group-tabs",
        id: "ui-template-hint",
        file: "template/hint/group-tabs.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/group-tabs.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:group-pane",
        id: "ui-template-hint",
        file: "template/hint/group-pane.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/group-pane.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:field-textarea",
        id: "ui-template-hint",
        file: "template/hint/field-textarea.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/field-textarea.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:field-hidden",
        id: "ui-template-hint",
        file: "template/hint/field-hidden.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/field-hidden.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:group-menu",
        id: "ui-template-hint",
        file: "template/hint/group-menu.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/group-menu.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:form-toggle",
        id: "ui-template-hint",
        file: "template/hint/form-toggle.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/form-toggle.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:form-restore",
        id: "ui-template-hint",
        file: "template/hint/form-restore.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/form-restore.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:text-said",
        id: "ui-template-hint",
        file: "template/hint/text-said.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/text-said.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:text-shared",
        id: "ui-template-hint",
        file: "template/hint/text-shared.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/text-shared.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:text-write-off",
        id: "ui-template-hint",
        file: "template/hint/text-write-off.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/text-write-off.html"),
    },
    crate::Artifact {
        iri: "urn:iki:ui:template:hint:text-holds",
        id: "ui-template-hint",
        file: "template/hint/text-holds.html",
        media_type: crate::HTML,
        bytes: include_bytes!("../assets/template/hint/text-holds.html"),
    },
];

fn argument(name: &str, summary: &str) -> ArgSpec {
    ArgSpec::new(name)
        .summary(summary)
        .class(crate::XSD_STRING)
        .binding()
}

fn kind_names() -> Vec<&'static str> {
    model::KINDS.iter().map(|k| k.name).collect()
}

pub(crate) fn template_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "ui-template-kind",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let kind = inv.bindings.get("kind").unwrap_or_default();
                let artifact = TEMPLATES
                    .iter()
                    .find(|a| a.iri.strip_prefix(TEMPLATE_PREFIX) == Some(kind))
                    .ok_or_else(|| Error::NotFound(format!("{kind}: not a kind")))?;
                let file = Iri::parse(format!("{}{}", crate::DIR, artifact.file))
                    .map_err(|e| Error::Endpoint(e.to_string()))?;
                crate::artifact_endpoint(*artifact, file, crate::DIR)
                    .invoke(inv)
                    .await
            })
        },
    )
    .with_description(
        Description::new("ui-template-kind")
            .title("A UI kind's HTML template")
            .summary(
                "The ikigai-fn compose template the html target fills for one node kind: values \
                 splice escaped ($h), child views raw ($r). From template/kind/{kind}.html in \
                 the UI directory, else compiled in.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(argument("kind", "the kind").one_of(kind_names()))
            .output(crate::HTML),
    )
}

pub(crate) fn element_template_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "ui-template-element",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let name = inv.bindings.get("name").unwrap_or_default();
                let artifact = ELEMENT_TEMPLATES
                    .iter()
                    .find(|a| a.iri.strip_prefix(ELEMENT_TEMPLATE_PREFIX) == Some(name))
                    .ok_or_else(|| Error::NotFound(format!("{name}: no native html template")))?;
                let file = Iri::parse(format!("{}{}", crate::DIR, artifact.file))
                    .map_err(|e| Error::Endpoint(e.to_string()))?;
                crate::artifact_endpoint(*artifact, file, crate::DIR)
                    .invoke(inv)
                    .await
            })
        },
    )
    .with_description(
        Description::new("ui-template-element")
            .title("A UI element's native HTML template")
            .summary(
                "The ikigai-fn compose template the html target fills for a custom element it \
                 claims natively (its descriptor's elements): values splice escaped ($h), child \
                 views raw ($r). From template/element/{name}.html in the UI directory, else \
                 compiled in.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                argument("name", "the element's name").one_of(
                    ELEMENT_TEMPLATES
                        .iter()
                        .map(|a| &a.iri[ELEMENT_TEMPLATE_PREFIX.len()..]),
                ),
            )
            .output(crate::HTML),
    )
}

pub(crate) fn hint_template_endpoint() -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "ui-template-hint",
        |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let name = inv.bindings.get("name").unwrap_or_default();
                let artifact = HINT_TEMPLATES
                    .iter()
                    .find(|a| a.iri.strip_prefix(HINT_TEMPLATE_PREFIX) == Some(name))
                    .ok_or_else(|| Error::NotFound(format!("{name}: no hinted html template")))?;
                let file = Iri::parse(format!("{}{}", crate::DIR, artifact.file))
                    .map_err(|e| Error::Endpoint(e.to_string()))?;
                crate::artifact_endpoint(*artifact, file, crate::DIR)
                    .invoke(inv)
                    .await
            })
        },
    )
    .with_description(
        Description::new("ui-template-hint")
            .title("A UI kind's HTML template under a presentation hint")
            .summary(
                "The ikigai-fn compose template the html target fills for a node whose \
                 presentation hint it claims (its descriptor's hints), for example a choice as \
                 radio buttons: values splice escaped ($h), child views raw ($r). From \
                 template/hint/{name}.html in the UI directory, else compiled in.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                argument("name", "the template's name, {kind}-{presentation}").one_of(
                    HINT_TEMPLATES
                        .iter()
                        .map(|a| &a.iri[HINT_TEMPLATE_PREFIX.len()..]),
                ),
            )
            .output(crate::HTML),
    )
}

pub(crate) fn empty_endpoint() -> FnEndpoint {
    FnEndpoint::new("ui-html-empty", |_: &Invocation<'_>| {
        Ok(Representation::new(ReprType::new(crate::TEXT), Vec::new()).cacheable())
    })
    .with_description(
        Description::new("ui-html-empty")
            .title("Nothing")
            .summary(
                "Empty text: the fallback a kind template names for an absent optional property.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(crate::TEXT),
    )
}

/// The screen's model, read through the kernel so every view hangs from it.
async fn screen(inv: &Invocation<'_>) -> Result<Node, Error> {
    let name = crate::lens::unescape_screen(inv.bindings.get("screen").unwrap_or_default());
    refuse_reserved("screen", &name)?;
    // A ui-config's preview (ledger #5534) is the screen `config:name:{c}:preview:grant:{set}`:
    // its own name, `urn:iki:ui:config:name:{c}:preview:grant:{set}`, already composed under its
    // grant set, so the composition below finds nothing left to read under the caller's.
    let iri = match crate::config::preview_screen(&name) {
        Some(preview) => Iri::parse(preview),
        None => Iri::parse(format!("urn:iki:ui:screen:name:{name}")),
    }
    .map_err(|e| Error::InvalidArgument {
        name: "screen".into(),
        detail: e.to_string(),
    })?;
    let rep = inv.issue(Request::new(Verb::Source, iri)).await?;
    let node = model::parse(&rep.bytes)?;
    // Composed for the html descriptor (ledger #3358, #3361): references resolved under the
    // caller's capability (withheld when denied), regions in their narrowed spaces, custom
    // elements down the ladder (kept whole when the descriptor claims them, `disclosure` by
    // its <details> template; else expanded, else their fallback, else their fallback text) and write-only fields made their own forms.
    let descriptor = crate::target::read_descriptor(inv, "html").await?;
    let node = crate::target::compose(inv, &node, &descriptor).await?;
    // A workspace's selection links (ledger #3955): each result link an emitting pane's view
    // marked becomes a link to the workspace with that role selected, its home kept as "Open".
    let node = crate::workspace::select_links(node);
    // A descriptor that does not claim the choice hints (a host's override) keeps the select.
    let node = if descriptor.hints.iter().any(|ns| ns == model::CHOICE_HINTS) {
        node
    } else {
        without_hint_namespace(node, model::CHOICE_HINTS)
    };
    let node = if descriptor.hints.iter().any(|ns| ns == model::GROUP_HINTS) {
        node
    } else {
        without_hint_namespace(node, model::GROUP_HINTS)
    };
    // A descriptor that does not claim the map hints (ledger #3887) keeps the map's table alone,
    // which is the same places with the same links.
    let node = if descriptor.hints.iter().any(|ns| ns == crate::map::HINTS) {
        node
    } else {
        without_hint_namespace(node, crate::map::HINTS)
    };
    // The workspace's layout (ledger #3950): a descriptor that does not claim the layout hints
    // gets the linear form, the panes in reading order, each still its own labeled section.
    let node = if descriptor
        .hints
        .iter()
        .any(|ns| ns == crate::workspace::HINTS)
    {
        node
    } else {
        without_hint_namespace(node, crate::workspace::HINTS)
    };
    // A descriptor that does not claim `scene` (a host serving no WebGPU renderer) takes the
    // ladder's next rung for each one: its replacement, else its label as text (ledger #3514).
    if descriptor.renders.iter().any(|k| k == "scene") {
        return Ok(node);
    }
    Ok(without_scenes(node))
}

/// `node` as a face that does not claim the workspace's layout hints sees it (ledger #3950):
/// every `urn:iki:ui:hint:layout:` hint dropped, so splits and tabs are plain groups and the
/// panes come in reading order.
pub fn without_layout_hints(node: Node) -> Node {
    without_hint_namespace(node, crate::workspace::HINTS)
}

fn without_hint_namespace(mut node: Node, namespace: &str) -> Node {
    node.hint.retain(|key, _| !key.starts_with(namespace));
    node.children = node
        .children
        .into_iter()
        .map(|n| without_hint_namespace(n, namespace))
        .collect();
    node.replacement = node
        .replacement
        .map(|r| Box::new(without_hint_namespace(*r, namespace)));
    node
}

fn without_scenes(mut node: Node) -> Node {
    if node.kind == "scene" {
        return match node.replacement.take() {
            Some(replacement) => without_scenes(*replacement),
            None => Node {
                kind: "text".into(),
                hint: Default::default(),
                replacement: None,
                properties: node
                    .properties
                    .remove("label")
                    .map(|label| [("content".to_string(), label)].into_iter().collect())
                    .unwrap_or_default(),
                children: Vec::new(),
            },
        };
    }
    node.children = node.children.into_iter().map(without_scenes).collect();
    node
}

/// The node at `{node}` and its parent.
fn locate<'a>(root: &'a Node, at: &str) -> Result<(&'a Node, Option<&'a Node>), Error> {
    let missing = || Error::NotFound(format!("{at}: no such node"));
    let mut parts = at.split('.');
    if parts.next() != Some("n") {
        return Err(missing());
    }
    let (mut node, mut parent) = (root, None);
    for part in parts {
        // `r` is the node's replacement: a scene's accessible form, drawn beside its canvas.
        if part == "r" {
            let replacement = node.replacement.as_deref().ok_or_else(missing)?;
            parent = Some(node);
            node = replacement;
            continue;
        }
        let i: usize = part.parse().map_err(|_| missing())?;
        let child = node.children.get(i).ok_or_else(missing)?;
        parent = Some(node);
        node = child;
    }
    Ok((node, parent))
}

/// The model resource of node `at` of `screen` (ledger #4483):
/// `urn:iki:ui:html:screen:{screen}:model:{node}`. A lensed or workspace name is escaped the
/// way a compose template expands it, so every endpoint names the same resource and the
/// kernel's cache answers them all from one entry.
fn model_iri(screen: &str, at: &str) -> Result<Iri, Error> {
    let name = crate::lens::unescape_screen(screen);
    let name = if ["lens:", "workspace:", "view:", "config:"]
        .iter()
        .any(|p| name.starts_with(p))
    {
        crate::lens::pct(&name)
    } else {
        name
    };
    Iri::parse(format!("{SCREEN_PREFIX}{name}:model:{at}")).map_err(|e| Error::InvalidArgument {
        name: "screen".into(),
        detail: e.to_string(),
    })
}

/// A screen whose model is live, composed once for the one page being rendered (ledger #4775).
///
/// A live model (one that hangs from a source never cached, such as a kernel readout) has no
/// cache entry for each node's endpoints to share, so before this every node, property and
/// child view of the page read and composed the whole screen again: one debugger page ran
/// `urn:kernel:actions` 270 times. Now the page's root view reads the model ONCE, holds it
/// under a name made for this page (`render-{n}`, a counter, not a secret) in the table of the
/// one mounted face ([`Renders`]), and every node below composes from that one answer.
///
/// - **The kernel's own.** The table belongs to the space [`crate::space`] built, so a second
///   kernel in the process (or a second mount) has its own and cannot reach this one's.
/// - **The request's.** The entry is removed when the page's root view returns, answered,
///   failed, dropped or panicked ([`Rendering`]'s `Drop`).
/// - **The capability's.** A held name answers only a capability equal to the one the model
///   was read under: anything else is `NotFound`, as if nothing were rendering.
/// - **Never cached.** Every face under a held name, the model door's included, answers through
///   [`answer`], which marks it [`Expiry::Always`](ikigai_core::Expiry::Always), as the live
///   model it came from.
///
/// Why not a space bound for the request (`Invocation::confine`, as [`crate::region`] does):
/// confinement cuts the ROOT off (`Scope::confined` in ikigai-core 0.5.7, `src/space.rs`, sets
/// `severed`), and a page's views, templates and settings resolve from the root, so every one
/// would be `Unresolved`. Putting a corridor AHEAD of the root is `Kernel::issue_in`, which only
/// whoever holds the kernel can call, never an endpoint.
///
/// **Reserved.** No screen may be named `render-…`: the html face refuses one in words
/// ([`refuse_reserved`]), as do [`crate::pages`] and the screen compiler where a page or screen
/// is declared. So a held name can never be taken for a real screen's.
const RENDER: &str = "render-";

/// The refusal of a screen (or page) whose name begins with [`RENDER`], which the html face
/// keeps for the pages it is rendering.
pub(crate) fn refuse_reserved(argument: &str, name: &str) -> Result<(), Error> {
    if name.starts_with(RENDER) {
        Err(reserved(argument, name))
    } else {
        Ok(())
    }
}

fn reserved(argument: &str, name: &str) -> Error {
    let shown = echo(name);
    Error::InvalidArgument {
        name: argument.into(),
        detail: format!(
            "`{shown}`: a name beginning `{RENDER}` is reserved for a page the html face is \
             rendering, so no screen or page may be so named; name it otherwise"
        ),
    }
}

/// The most pages one face holds a live model for at once. Past it, a live page is refused in
/// words (try again), never rendered node by node: for a live screen that path re-reads the
/// whole screen per node, which can take minutes or overflow a small stack.
pub(crate) const MAX_HELD: usize = 64;

struct Held {
    at: Arc<str>,
    root: Arc<Node>,
    capability: ikigai_core::Capability,
}

/// Keep the 16 most recently used decoded answers per mount. Eviction only costs
/// another decode on the next read, never a refusal or a slot for a live page.
const MAX_DECODED: usize = 16;

struct Table {
    decoded: Vec<(Bytes, Arc<Node>)>,
    #[cfg(test)]
    decoded_nodes: usize,
    next: u64,
    max: usize,
    held: std::collections::HashMap<String, Held>,
}

/// One mounted html face's live pages and decoded kernel answers.
#[derive(Clone)]
pub(crate) struct Renders(Arc<std::sync::Mutex<Table>>);

/// A host's handle to its HTML face for a script-free form update. Mount the
/// space returned by [`forms`] in the same kernel as the form's Sink.
#[derive(Clone)]
pub struct FormRenderer(Renders);

/// [`crate::space`] together with a handle for rendering a [`crate::form::Submission::Update`]
/// directly in the response to a POST. No draft is stored in a URL or a session.
pub fn forms() -> (ikigai_core::EndpointSpace, FormRenderer) {
    let renders = Renders::default();
    (crate::space_holding(renders.clone()), FormRenderer(renders))
}

impl FormRenderer {
    /// Render a form generated in this invocation with the same templates as a
    /// screen. The live model belongs to this capability only and expires on return.
    /// Pass the form's original position in the composed screen, e.g. `n` for
    /// the whole screen or `n.1` for its second child. The host supplies this
    /// path, never a submitted field.
    pub async fn render(
        &self,
        inv: &Invocation<'_>,
        form: Node,
        at: &str,
    ) -> Result<Representation, Error> {
        let mut parts = at.split('.');
        if parts.next() != Some("n")
            || !parts.all(|part| {
                part == "r" || part.parse::<usize>().is_ok_and(|i| i.to_string() == part)
            })
        {
            return Err(Error::InvalidArgument {
                name: "at".into(),
                detail: "Expected a form position such as n or n.1.".into(),
            });
        }
        if form.kind != "form" {
            return Err(Error::InvalidArgument {
                name: "form".into(),
                detail: "Expected a form.".into(),
            });
        }
        model::validate(&form)?;
        let descriptor = crate::target::read_descriptor(inv, "html").await?;
        let root = crate::target::compose(inv, &form, &descriptor).await?;
        let rendering = self
            .0
            .hold_at(Arc::new(root), inv.capability, at)
            .ok_or_else(|| too_many_rendering(self.0.table().max))?;
        let iri = Iri::parse(format!("{SCREEN_PREFIX}{}:node:{at}", rendering.name))
            .expect("validated node path");
        inv.issue(Request::new(Verb::Source, iri)).await
    }
}

impl Default for Renders {
    fn default() -> Self {
        Self::at_most(MAX_HELD)
    }
}

impl Renders {
    /// A table that holds at most `max` pages at once ([`MAX_HELD`] for a mounted face).
    pub(crate) fn at_most(max: usize) -> Self {
        Renders(Arc::new(std::sync::Mutex::new(Table {
            decoded: Vec::new(),
            #[cfg(test)]
            decoded_nodes: 0,
            next: 0,
            max,
            held: Default::default(),
        })))
    }

    fn table(&self) -> std::sync::MutexGuard<'_, Table> {
        // A panic while holding the lock leaves the table whole: entries are only inserted and
        // removed, so a poisoned lock is read through.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The kernel shares an immutable buffer on cache hits. Keep it alive with
    /// the node so its address cannot be reused. Comparing slices by identity
    /// also checks their lengths, without hashing a whole subtree per child.
    fn decode(&self, bytes: Bytes, at: &str) -> Result<Arc<Node>, Error> {
        {
            let mut table = self.table();
            let entries = &mut table.decoded;
            if let Some(i) = entries
                .iter()
                .position(|(key, _)| std::ptr::eq(&key[..], &bytes[..]))
            {
                let entry = entries.remove(i);
                let node = entry.1.clone();
                entries.push(entry);
                return Ok(node);
            }
        }
        let node: Node = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Endpoint(format!("{at}: not a composed node: {e}")))?;
        let node = Arc::new(node);
        let mut table = self.table();
        #[cfg(test)]
        {
            fn count(node: &Node) -> usize {
                1 + node.children.iter().map(count).sum::<usize>()
                    + node.replacement.as_deref().map_or(0, count)
            }
            table.decoded_nodes += count(&node);
        }
        if table.decoded.len() == MAX_DECODED {
            table.decoded.remove(0);
        }
        table.decoded.push((bytes, node.clone()));
        Ok(node)
    }

    /// Hold `root`, read under `capability`, for one page; `None` when [`MAX_HELD`] are held.
    fn hold(&self, root: Arc<Node>, capability: &ikigai_core::Capability) -> Option<Rendering> {
        self.hold_at(root, capability, "n")
    }

    fn hold_at(
        &self,
        root: Arc<Node>,
        capability: &ikigai_core::Capability,
        at: &str,
    ) -> Option<Rendering> {
        let mut table = self.table();
        if table.held.len() >= table.max {
            return None;
        }
        let name = format!("{RENDER}{}", table.next);
        table.next += 1;
        table.held.insert(
            name.clone(),
            Held {
                at: at.into(),
                root,
                capability: capability.clone(),
            },
        );
        Some(Rendering {
            renders: self.clone(),
            name,
        })
    }

    /// Whether `screen` names a model a page holds now, not a screen.
    fn is_held(&self, screen: &str) -> bool {
        screen.starts_with(RENDER) && self.table().held.contains_key(screen)
    }

    /// The model held under `screen`, for `capability` only.
    fn get(
        &self,
        screen: &str,
        capability: &ikigai_core::Capability,
    ) -> Option<(Arc<Node>, Arc<str>)> {
        match self.table().held.get(screen) {
            Some(h) if &h.capability == capability => Some((h.root.clone(), h.at.clone())),
            _ => None,
        }
    }

    /// How many pages hold a model now.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.table().held.len()
    }
}

/// While one page renders, the model it read; removed when the page's root view returns,
/// whether it answered or failed.
struct Rendering {
    renders: Renders,
    name: String,
}

impl Drop for Rendering {
    fn drop(&mut self) {
        self.renders.table().held.remove(&self.name);
    }
}

/// A node of the page: its own composed model (read through the kernel), or a place in the
/// one model this page holds.
enum NodeRef {
    Shared(Arc<Node>),
    Held(Arc<Node>, String),
}

impl std::ops::Deref for NodeRef {
    type Target = Node;
    fn deref(&self) -> &Node {
        match self {
            NodeRef::Shared(node) => node,
            NodeRef::Held(root, at) => locate(root, at).expect("located when held").0,
        }
    }
}

/// The refusal of a live page past [`MAX_HELD`] pages in flight on one face.
fn too_many_rendering(held: usize) -> Error {
    Error::RetryAfter {
        delay: None,
        detail: format!(
            "{held} pages of a live screen are rendering on this face now, the most it \
             renders at once; try again when one has finished"
        ),
    }
}

/// What a face answers under `screen`: never cached when it composes a held, live model.
fn answer(inv: &Invocation<'_>, renders: &Renders, rep: Representation) -> Representation {
    if renders.is_held(inv.bindings.get("screen").unwrap_or_default()) {
        rep.with_expiry(ikigai_core::Expiry::Always)
    } else {
        rep
    }
}

/// Node `at` of the screen bound in `inv`, composed for the html face, with its subtree: read
/// through the kernel ([`model_endpoint`]), so a render composes the screen once and each
/// node's endpoints share one cached answer instead of each re-reading the whole screen; or,
/// when the page holds a live model ([`RENDER`]), the place `at` in that one answer.
async fn node_at(inv: &Invocation<'_>, renders: &Renders, at: &str) -> Result<NodeRef, Error> {
    let screen = inv.bindings.get("screen").unwrap_or_default();
    if renders.is_held(screen) {
        let Some((root, position)) = renders.get(screen, inv.capability) else {
            // Not this caller's page, or not rendering: to anyone else, only a reserved name.
            return Err(reserved("screen", screen));
        };
        // The templates use screen positions for ids. Only model lookup is
        // relative to the held subtree, whose own root is always n.
        let suffix = at
            .strip_prefix(position.as_ref())
            .filter(|s| s.is_empty() || s.starts_with('.'))
            .ok_or_else(|| Error::NotFound(format!("{at}: no such node")))?;
        let relative = format!("n{suffix}");
        locate(&root, &relative)?;
        return Ok(NodeRef::Held(root, relative));
    }
    let rep = inv
        .issue_body(Request::new(Verb::Source, model_iri(screen, at)?))
        .await?;
    let bytes = inv.collect(rep.bytes).await?;
    renders.decode(bytes, at).map(NodeRef::Shared)
}

/// The parent's position of `at`: `n.1.2` is in `n.1`; `n` has none.
fn parent_of(at: &str) -> Option<&str> {
    at.rsplit_once('.').map(|(parent, _)| parent)
}

/// A screen's node composed for the html face, as JSON, with its subtree (ledger #4483). The
/// root is [`screen`]: the screen's model read and composed once. Any other node is its
/// parent's answer, read through the kernel, narrowed to one child (or `r`, its replacement):
/// a node costs one read of its parent's subtree, never the whole screen.
pub(crate) fn model_endpoint(renders: Renders) -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "ui-html-model",
        move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            let renders = renders.clone();
            Box::pin(async move {
                let renders = &renders;
                let at = inv.bindings.get("node").unwrap_or_default();
                let root;
                let parent;
                let node = match at.rsplit_once('.') {
                    None => {
                        root = screen(inv).await?;
                        // Only `n` has no parent; anything else is no node.
                        locate(&root, at)?;
                        &root
                    }
                    Some((path, last)) => {
                        parent = node_at(inv, renders, path).await?;
                        let missing = || Error::NotFound(format!("{at}: no such node"));
                        match last {
                            "r" => parent.replacement.as_deref(),
                            i => parent
                                .children
                                .get(i.parse::<usize>().map_err(|_| missing())?),
                        }
                        .ok_or_else(missing)?
                    }
                };
                let bytes =
                    serde_json::to_vec(node).map_err(|e| Error::Endpoint(format!("{at}: {e}")))?;
                Ok(answer(
                    inv,
                    renders,
                    Representation::new(ReprType::new(model::MEDIA_TYPE), bytes).cacheable(),
                ))
            })
        },
    )
    .with_description(
        Description::new("ui-html-model")
            .title("A UI node as the html face composes it")
            .summary(
                "One node of a screen, with its subtree, as JSON: the screen composed for the \
                 html descriptor (references resolved under the caller's capability, the hints \
                 and scenes it does not claim dropped), the node every html view of it reads.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(screen_arg())
            .input(node_arg())
            .output(model::MEDIA_TYPE),
    )
}

fn screen_arg() -> ArgSpec {
    argument("screen", "the screen, urn:iki:ui:screen:name:{screen}")
}

/// What the html face's open set says its other names are (ledger #5353): what [`view`] folds
/// into a lensed or a workspace screen's name that no contract can list.
const FOLDED_ARGUMENTS: &str = "on a lensed screen, every other name is a facet of the lens: a \
    name its definition's `facets` lists, its value one of that facet's values (empty chooses \
    none); on a workspace screen, select.{role} chooses an IRI for a workspace selection role";

fn node_arg() -> ArgSpec {
    argument("node", "the node's position: n, then .{index} per level")
}

fn html_rep(bytes: Vec<u8>) -> Representation {
    Representation::new(ReprType::new(crate::HTML), bytes).cacheable()
}

/// One composer per kind template, and one per native element template keyed by the
/// element's IRI.
fn composers() -> Arc<BTreeMap<&'static str, ikigai_fn::ComposeOver>> {
    let kinds = model::KINDS.iter().map(|k| {
        let iri = Iri::parse(format!("{TEMPLATE_PREFIX}{}", k.name)).expect("an IRI");
        (k.name, ikigai_fn::compose_over(iri).named("ui-html-node"))
    });
    let elements = ELEMENT_TEMPLATES.iter().map(|a| {
        let name = &a.iri[ELEMENT_TEMPLATE_PREFIX.len()..];
        let element: &'static str = match name {
            "disclosure" => DISCLOSURE,
            "meter" => crate::meter::IRI,
            _ => unreachable!("every native template names its element"),
        };
        let iri = Iri::parse(a.iri).expect("an IRI");
        (element, ikigai_fn::compose_over(iri).named("ui-html-node"))
    });
    let hinted = HINT_TEMPLATES.iter().map(|a| {
        let iri = Iri::parse(a.iri).expect("an IRI");
        (
            &a.iri[HINT_TEMPLATE_PREFIX.len()..],
            ikigai_fn::compose_over(iri).named("ui-html-node"),
        )
    });
    Arc::new(kinds.chain(elements).chain(hinted).collect())
}

async fn view(
    inv: &Invocation<'_>,
    renders: &Renders,
    composers: &BTreeMap<&'static str, ikigai_fn::ComposeOver>,
    at: &str,
) -> Result<Representation, Error> {
    // A lensed screen folds the browser's `lens=` and facet parameters into its name, so every
    // node below is composed from the same, cacheable name (ledger #3531).
    let given = inv.bindings.get("screen").unwrap_or_default().to_string();
    let screen = crate::lens::fold(inv, &given)?;
    let screen = crate::workspace::fold(inv, &screen)?;
    // A workspace page is pinned to the version its bare name answers now (ledger #4483): the
    // page reads the moving name once, and its screen and nodes are composed over the saved
    // version, which the kernel's cache can answer.
    let screen = crate::workspace::pin(inv, &screen).await;
    // A view asked for directly (a page, or one node of it) reads the screen's model once. A
    // live one (never cached, so no node could share its read) is held for this request alone,
    // and every node below composes from it.
    let mut rendering = None;
    let mut held = None;
    let screen = if !renders.is_held(&screen) {
        let rep = inv
            .issue_body(Request::new(Verb::Source, model_iri(&screen, "n")?))
            .await?;
        if rep.expiry == ikigai_core::Expiry::Always {
            let root: Node = serde_json::from_slice(&inv.collect(rep.bytes).await?)
                .map_err(|e| Error::Endpoint(format!("n: not a composed node: {e}")))?;
            locate(&root, at)?;
            let root = Arc::new(root);
            match renders.hold(root.clone(), inv.capability) {
                Some(r) => {
                    held = Some(NodeRef::Held(root, at.to_string()));
                    let name = r.name.clone();
                    rendering = Some(r);
                    name
                }
                None => return Err(too_many_rendering(renders.table().max)),
            }
        } else {
            screen
        }
    } else {
        screen
    };
    let mut named = Bindings::new();
    named.insert("screen", screen.as_str());
    let inv = &inv.with_bindings(&named);
    let node = &match held {
        Some(node) => node,
        None => node_at(inv, renders, at).await?,
    };
    // Only an option asks for its parent: whether it is in a choice, and which kind of one.
    let parent = match parent_of(at) {
        Some(parent) if node.kind == "option" => Some(node_at(inv, renders, parent).await?),
        _ => None,
    };
    let parent = parent.as_ref();
    if !composers.contains_key(node.kind.as_str()) && node.kind != "option" {
        return Err(Error::NotFound(format!(
            "{at}: the html face has no template for {}",
            node.kind
        )));
    }
    // A choice the screen asks to show as radio buttons, its hint kept by [`screen`] only when
    // the descriptor claims it (ledger #3537): a fieldset, and a radio input per option.
    let in_choice = parent.filter(|p| p.kind == "choice");
    let kind = match node.kind.as_str() {
        "option" if in_choice.is_some_and(|p| model::is_radio(p)) => "option-radio",
        "option" if in_choice.is_none() => "text",
        "choice" if model::is_radio(node) => "choice-radio",
        "text" if model::role(node) == Some("cited") => "text-cited",
        "group" if model::is_columns(node) => "group-columns",
        "group" if layout(node, crate::workspace::SPLIT).is_some() => "group-split",
        "group" if layout(node, crate::workspace::TABS).is_some() => "group-tabs",
        "group" if layout(node, crate::workspace::PANE).is_some() => "group-pane",
        "group" if layout(node, crate::workspace::MENU).is_some() => "group-menu",
        "link" if select_link(node).is_some() => "link-select",
        "field" if text_of(node, "input") == Some("textarea") => "field-textarea",
        "field" if property(node, "input").as_deref() == Some("hidden") => "field-hidden",
        // Restore (only on a maximized page, which says its sentence as `#ui-said`) is described
        // by that sentence (ledger #3953).
        "form" if hint_text(node, crate::workspace::TOGGLE) == Some("pressed true") => {
            "form-restore"
        }
        "form" if hint_text(node, crate::workspace::TOGGLE).is_some() => "form-toggle",
        "text" if hint_text(node, crate::workspace::SAID).is_some() => "text-said",
        // A workspace that is not the viewer's to write (ledger #3954): its note, marked
        // `data-ui-shared` for the shell's script, which then copies before the first change.
        "text" if hint_text(node, crate::workspace::SHARED).is_some() => "text-shared",
        // One the viewer may write neither nor copy: its note, the one the shell's script
        // points every structural control at as it disables them.
        "text" if hint_text(node, crate::workspace::WRITE_OFF).is_some() => "text-write-off",
        // A view's count of the selection it holds (ledger #3942), for the shell's one sentence.
        "text" if holds(node).is_some() => "text-holds",
        // A read-only form without a Sink resource navigates. Enhancing it with
        // hx-target=this would put the returned page inside the controls alone.
        "form"
            if property(node, "method").as_deref() == Some("get")
                && !node.properties.contains_key("resource") =>
        {
            "form-navigation"
        }
        kind => kind,
    };
    let mut vars = Bindings::new();
    vars.insert("screen", screen.as_str());
    vars.insert("node", at);
    let rep = composers[kind].invoke(&inv.with_bindings(&vars)).await?;
    drop(rendering);
    Ok(answer(inv, renders, html_rep(rep.bytes)))
}

pub(crate) fn screen_endpoint(renders: Renders) -> AsyncFnEndpoint {
    let composers = composers();
    AsyncFnEndpoint::new(
        "ui-html-screen",
        move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            let composers = composers.clone();
            let renders = renders.clone();
            Box::pin(async move { view(inv, &renders, &composers, "n").await })
        },
    )
    .with_description(
        Description::new("ui-html-screen")
            .title("A screen as HTML")
            .summary(
                "The screen's html face: its root node's kind template, composed over the \
                 node's properties and its children's views.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(screen_arg())
            .input(crate::lens::lens_arg())
            .input(crate::lens::selected_arg())
            .input(crate::lens::target_arg())
            .input(crate::lens::dropped_arg())
            .input(crate::lens::page_arg())
            .input(crate::lens::emits_arg())
            .input(crate::workspace::maximize_arg())
            .open_arguments(FOLDED_ARGUMENTS)
            .output(crate::HTML),
    )
}

pub(crate) fn node_endpoint(renders: Renders) -> AsyncFnEndpoint {
    let composers = composers();
    AsyncFnEndpoint::new(
        "ui-html-node",
        move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            let composers = composers.clone();
            let renders = renders.clone();
            Box::pin(async move {
                let at = inv.bindings.get("node").unwrap_or_default().to_string();
                view(inv, &renders, &composers, &at).await
            })
        },
    )
    .with_description(
        Description::new("ui-html-node")
            .title("A UI node as HTML")
            .summary(
                "One node of a screen through its kind's compose template \
                 (urn:iki:ui:template:kind:{kind}).",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(screen_arg())
            .input(node_arg())
            .input(crate::lens::lens_arg())
            .input(crate::lens::selected_arg())
            .input(crate::lens::target_arg())
            .input(crate::lens::dropped_arg())
            .input(crate::lens::page_arg())
            .input(crate::lens::emits_arg())
            .input(crate::workspace::maximize_arg())
            .open_arguments(FOLDED_ARGUMENTS)
            .output(crate::HTML),
    )
}

/// A layout hint's text on a group (ledger #3950), kept by [`screen`] only when the descriptor
/// claims [`crate::workspace::HINTS`].
fn layout<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    match node.hint.get(key) {
        Some(model::Hint::Plain(Value::Text(s))) if node.kind == "group" => Some(s),
        _ => None,
    }
}

/// A selection link's role and home link (ledger #3955, [`crate::workspace::SELECT_LINK`]):
/// the role only `[a-z0-9-]`.
fn select_link(node: &Node) -> Option<(&str, &str)> {
    let (role, home) = hint_text(node, crate::workspace::SELECT_LINK)?.split_once(' ')?;
    crate::workspace::is_key(role).then_some((role, home))
}

/// A workspace hint's text on a node of any kind (a pane's header toggle, ledger #3953).
fn hint_text<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    match node.hint.get(key) {
        Some(model::Hint::Plain(Value::Text(s))) => Some(s),
        _ => None,
    }
}

/// A pane key as it enters markup: only `[a-z0-9-]`, which [`crate::workspace::validate`]
/// already holds every key to; anything else is refused rather than escaped.
fn pane_key(node: &Node) -> Result<&str, Error> {
    let key = layout(node, crate::workspace::PANE).unwrap_or_default();
    if crate::workspace::is_key(key) {
        Ok(key)
    } else {
        Err(Error::Endpoint(format!("`{key}` is not a pane key")))
    }
}

/// Text for an attribute or an element's content.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A layout child's lead pane: its key and its label (a pane's own; a tabs group's active
/// pane's; a split's first child's), the pane a splitter names for the space it sizes.
fn lead(node: &Node) -> Result<Option<(&str, &str)>, Error> {
    if layout(node, crate::workspace::PANE).is_some() {
        let key = pane_key(node)?;
        return Ok(Some((key, text_of(node, "label").unwrap_or(key))));
    }
    if let Some(active) = layout(node, crate::workspace::TABS) {
        for child in &node.children {
            if pane_key(child)? == active {
                return lead(child);
            }
        }
        return Ok(None);
    }
    match node.children.first() {
        Some(first) if layout(node, crate::workspace::SPLIT).is_some() => lead(first),
        _ => Ok(None),
    }
}

/// A share as a percentage in words: `30%`, or `33.3%`.
fn percent(share: u32) -> String {
    if share.is_multiple_of(10) {
        format!("{}%", share / 10)
    } else {
        format!("{}.{}%", share / 10, share % 10)
    }
}

/// The splitter between a split's children `i` and `i + 1` (ledger #3951, design section 5A
/// "Resize by dragging"): a `role="separator"` whose value is child `i`'s share in thousandths,
/// from [`crate::workspace::MIN_SHARE`] to what leaves the other its least, said in words
/// ("Dashboard 30%, Session 70%") and naming the two panes it sizes. It is not focusable in
/// markup: with no script nothing would move it, and the "Layout" form sizes every pane. The
/// shell's script (section 8) puts it in the tab order and moves it by pointer and keyboard,
/// saving through that form. None beside a collapsed child, which keeps its share.
fn splitter(node: &Node, shares: &[&str], i: usize) -> Result<String, Error> {
    let (Some(a), Some(b)) = (node.children.get(i), node.children.get(i + 1)) else {
        return Ok(String::new());
    };
    if [a, b]
        .iter()
        .any(|c| c.hint.contains_key(crate::workspace::COLLAPSED))
    {
        return Ok(String::new());
    }
    let share = |j: usize| -> Result<u32, Error> {
        shares
            .get(j)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| Error::Endpoint(format!("a split's share {j} is not a number")))
    };
    let (now, next) = (share(i)?, share(i + 1)?);
    let (Some((key_a, label_a)), Some((key_b, label_b))) = (lead(a)?, lead(b)?) else {
        return Ok(String::new());
    };
    let orientation =
        match layout(node, crate::workspace::SPLIT).and_then(|s| s.split_whitespace().next()) {
            Some("column") => "horizontal",
            _ => "vertical",
        };
    let min = crate::workspace::MIN_SHARE;
    Ok(format!(
        "<div class=\"ui-splitter\" role=\"separator\" data-ui-splitter=\"{i}\" \
         aria-orientation=\"{orientation}\" aria-label=\"Resize {} and {}\" \
         aria-controls=\"pane-{key_a} pane-{key_b}\" aria-valuenow=\"{now}\" \
         aria-valuemin=\"{min}\" aria-valuemax=\"{}\" aria-valuetext=\"{} {}, {} {}\"></div>",
        escape(label_a),
        escape(label_b),
        (now + next).saturating_sub(min),
        escape(label_a),
        percent(now),
        escape(label_b),
        percent(next),
    ))
}

/// A split child's share as a class from a fixed set: `ui-share-{n}`, the share to the nearest
/// ten thousandths, from 50 to 1000 (the door's CSP allows no inline style).
fn share_class(share: &str) -> String {
    let n: u32 = share.parse().unwrap_or(crate::workspace::WHOLE / 2);
    let n = (n + 5) / 10 * 10;
    format!(
        "ui-share-{}",
        n.clamp(crate::workspace::MIN_SHARE, crate::workspace::WHOLE)
    )
}

/// A property's text, with the defaults a template relies on.
fn property(node: &Node, name: &str) -> Option<String> {
    let text = |v: &Value| match v {
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Text(s) => s.clone(),
    };
    // A claimed element (kept whole by the ladder): its own arguments, as text.
    if model::is_element(&node.kind) {
        return node.properties.get(name).map(text);
    }
    let kind = model::kind(&node.kind)?;
    match name {
        "fallback" => node.properties.get(kind.fallback).map(text),
        "invalid" => Some(node.properties.contains_key("error").to_string()),
        _ => node
            .properties
            .get(name)
            .map(text)
            .or_else(|| match (kind.name, name) {
                ("field", "input") => Some("text".into()),
                ("field" | "choice", "required") => Some("false".into()),
                _ => None,
            }),
    }
}

fn text_of<'a>(node: &'a Node, name: &str) -> Option<&'a str> {
    match node.properties.get(name) {
        Some(Value::Text(s)) => Some(s),
        _ => None,
    }
}

/// A form's submit URL: its `action` when it has one, else its `resource` through the `html`
/// descriptor's submit rule ([`crate::target::Descriptor::submit`]).
async fn submit(inv: &Invocation<'_>, node: &Node) -> Result<Option<String>, Error> {
    if let Some(action) = text_of(node, "action") {
        return Ok(Some(action.to_string()));
    }
    let Some(resource) = text_of(node, "resource") else {
        return Ok(None);
    };
    let descriptor = crate::target::read_descriptor(inv, "html").await?;
    Ok(descriptor.submit_url(resource))
}

/// A form's HTTP method: its `method` when it has one, else from its `verb` the way the
/// ikigai-web door maps methods to verbs: `source` is GET and `sink` (the default) POST. An
/// HTML form has no method for `new` or `delete`, so the html face refuses them.
pub fn form_method(node: &Node) -> Result<String, Error> {
    if let Some(method) = text_of(node, "method") {
        return Ok(method.to_string());
    }
    match text_of(node, "verb") {
        None | Some("sink") => Ok("post".into()),
        Some("source") => Ok("get".into()),
        Some(verb) => Err(Error::InvalidArgument {
            name: "verb".into(),
            detail: format!(
                "the html face submits a form by GET (source) or POST (sink); an HTML form has \
                 no method for {verb}"
            ),
        }),
    }
}

/// A view's [`crate::lens::HOLDS`] hint (`{held} {of} {view}`): two numbers, `held <= of`, and
/// the view's name, else none.
fn holds(node: &Node) -> Option<(usize, usize, &str)> {
    let mut parts = hint_text(node, crate::lens::HOLDS)?.splitn(3, ' ');
    let n = parts.next()?.parse().ok()?;
    let of = parts.next()?.parse().ok()?;
    let view = parts.next().unwrap_or_default();
    (n <= of && of > 0).then_some((n, of, view))
}

pub(crate) fn property_endpoint(renders: Renders) -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "ui-html-property",
        move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            let renders = renders.clone();
            Box::pin(async move {
                let renders = &renders;
                let at = inv.bindings.get("node").unwrap_or_default();
                let node = &node_at(inv, renders, at).await?;
                // An option's choice, the only parent a property reads (ledger #3537).
                let parent = match parent_of(at) {
                    Some(parent) if node.kind == "option" => {
                        node_at(inv, renders, parent).await.ok()
                    }
                    _ => None,
                };
                let name = inv.bindings.get("property").unwrap_or_default();
                let value = match (node.kind.as_str(), name) {
                    (crate::meter::IRI, "control-id") => Some(format!("ui-meter-{at}")),
                    (crate::meter::IRI, "description") => {
                        Some(crate::meter::Reading::parse(node)?.description(node))
                    }
                    (crate::meter::IRI, "value" | "min" | "max" | "low" | "high" | "optimum") => {
                        let reading = crate::meter::Reading::parse(node)?;
                        Some(reading.property(name).to_string())
                    }
                    ("form", "submit") => submit(inv, node).await?,
                    ("group", "axis") => layout(node, crate::workspace::SPLIT)
                        .and_then(|s| s.split_whitespace().next())
                        .filter(|a| ["row", "column"].contains(a))
                        .map(str::to_string),
                    ("group", "pane-key") => Some(pane_key(node)?.to_string()),
                    // How many of the selection a view holds, and of how many (ledger #3942):
                    // two numbers only enter markup.
                    ("text", "holds") => holds(node).map(|(n, of, _)| format!("{n} {of}")),
                    ("text", "holds-view") => holds(node).map(|(_, _, view)| view.to_string()),
                    // The roles a pane follows (ledger #3955): only `[a-z0-9-]` words.
                    ("group", "follows") => Some(
                        layout(node, crate::workspace::FOLLOWS)
                            .unwrap_or_default()
                            .split_whitespace()
                            .filter(|r| crate::workspace::is_key(r))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                    // A selection link's role and the home link kept beside it (ledger #3955).
                    ("link", "select-role") => select_link(node).map(|(r, _)| r.to_string()),
                    ("link", "select-open") => select_link(node).map(|(_, h)| h.to_string()),
                    ("link", "select-open-name") => Some(format!(
                        "Open {}",
                        text_of(node, "label").unwrap_or_default()
                    )),
                    // Collapsed to its header (ledger #3953): a fixed word, never the hint's text.
                    ("group", "collapsed") => Some(
                        if node.hint.contains_key(crate::workspace::COLLAPSED) {
                            "true"
                        } else {
                            "false"
                        }
                        .to_string(),
                    ),
                    // The places a drag may drop on this pane (ledger #3952): only the words of
                    // [`crate::workspace::PLACES`] enter markup.
                    ("group", "drop") => Some(
                        layout(node, crate::workspace::DROP)
                            .unwrap_or_default()
                            .split_whitespace()
                            .filter(|p| crate::workspace::PLACES.contains(p))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                    // A header toggle's state attribute and value (ledger #3953): fixed words only.
                    ("form", "toggle-attr" | "toggle-state") => {
                        let hint = hint_text(node, crate::workspace::TOGGLE).unwrap_or_default();
                        let (attr, state) = match hint {
                            "expanded true" => ("aria-expanded", "true"),
                            "expanded false" => ("aria-expanded", "false"),
                            "pressed true" => ("aria-pressed", "true"),
                            "pressed false" => ("aria-pressed", "false"),
                            other => {
                                return Err(Error::Endpoint(format!(
                                    "`{other}` is not a pane toggle"
                                )))
                            }
                        };
                        Some(if name == "toggle-attr" { attr } else { state }.to_string())
                    }
                    ("group", "menu-key") => {
                        let key = layout(node, crate::workspace::MENU).unwrap_or_default();
                        if !crate::workspace::is_key(key) {
                            return Err(Error::Endpoint(format!("`{key}` is not a pane key")));
                        }
                        Some(key.to_string())
                    }
                    ("form", "method") => Some(form_method(node)?),
                    ("scene", "datum-url") => match text_of(node, "datum") {
                        Some(datum) => crate::target::read_descriptor(inv, "html")
                            .await?
                            .submit_url(datum),
                        None => None,
                    },
                    // A boolean HTML attribute: only these fixed strings enter markup. The model
                    // carries only the initial state; the browser keeps it from then on.
                    (DISCLOSURE, "open") => Some(
                        if node.properties.get("open") == Some(&Value::Bool(true)) {
                            " open"
                        } else {
                            ""
                        }
                        .to_string(),
                    ),
                    // A checkbox's initial state, from the html face's hint (ledger #3531).
                    ("field", "checked") => Some(
                        if node.hint.get(crate::lens::CHECKED)
                            == Some(&model::Hint::Plain(Value::Text("checked".into())))
                        {
                            " checked"
                        } else {
                            ""
                        }
                        .to_string(),
                    ),
                    // A radio option's group is its choice's name (ledger #3537).
                    ("option", "group") => parent
                        .as_ref()
                        .and_then(|parent| text_of(parent, "name"))
                        .map(str::to_string),
                    ("option", "selected" | "checked") => {
                        // A choice with no value selects the option whose value is empty (a
                        // preference's "No preference", ledger #5203), if it has one.
                        let selected = parent.as_ref().is_some_and(|parent| {
                            parent.kind == "choice"
                                && text_of(parent, "value").unwrap_or("")
                                    == text_of(node, "value").unwrap_or("")
                        });
                        // A boolean HTML attribute: only these fixed strings enter markup.
                        Some(
                            if !selected {
                                ""
                            } else if name == "checked" {
                                " checked"
                            } else {
                                " selected"
                            }
                            .to_string(),
                        )
                    }
                    _ => property(node, name),
                };
                let value =
                    value.ok_or_else(|| Error::NotFound(format!("{at}: no property {name}")))?;
                Ok(answer(
                    inv,
                    renders,
                    Representation::new(ReprType::new(crate::TEXT), value.into_bytes()).cacheable(),
                ))
            })
        },
    )
    .with_description(
        Description::new("ui-html-property")
            .title("A UI node's property, as text")
            .summary(
                "One property of a screen's node as plain text, for a kind template to splice \
                 escaped. `fallback` is the kind's fallback text and `invalid` whether the node \
                 carries an error; a form's `submit` is its action, else its resource through \
                 the html descriptor's submit rule, and its `method` get or post from its verb; \
                 an option's `selected` is a fixed attribute when its value is its choice's value; \
                 an absent property is NotFound unless the kind defaults it.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(screen_arg())
            .input(node_arg())
            .input(argument("property", "the property's name"))
            .output(crate::TEXT),
    )
}

pub(crate) fn child_endpoint(renders: Renders) -> AsyncFnEndpoint {
    AsyncFnEndpoint::new(
        "ui-html-child",
        move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            let renders = renders.clone();
            Box::pin(async move {
                let renders = &renders;
                let at = inv.bindings.get("node").unwrap_or_default();
                let node = &node_at(inv, renders, at).await?;
                let screen = inv.bindings.get("screen").unwrap_or_default();
                let child_view = |path: String| async move {
                    let iri = Iri::parse(format!("{SCREEN_PREFIX}{screen}:node:{path}"))
                        .map_err(|e| Error::Endpoint(e.to_string()))?;
                    let rep = inv.issue(Request::new(Verb::Source, iri)).await?;
                    String::from_utf8(rep.bytes)
                        .map_err(|_| Error::Endpoint(format!("{path}: not UTF-8")))
                };
                let mut out = String::new();
                let shares: Vec<&str> = layout(node, crate::workspace::SPLIT)
                    .map(|s| s.split_whitespace().skip(1).collect())
                    .unwrap_or_default();
                // A tabs group (ledger #3950): a real tab list first, a link per pane so it
                // works with no script (the shell's script adds the arrow keys), then each pane
                // in its tab panel. The active key is the hint's.
                let active = layout(node, crate::workspace::TABS);
                if let Some(active) = active {
                    let label = text_of(node, "label").unwrap_or_default();
                    out.push_str(&format!(
                        "<div role=\"tablist\" aria-label=\"{}\">",
                        escape(label)
                    ));
                    for child in &node.children {
                        let key = pane_key(child)?;
                        let selected = key == active;
                        out.push_str(&format!(
                            "<a role=\"tab\" id=\"tab-{key}\" href=\"#pane-{key}\" \
                             aria-controls=\"panel-{key}\" aria-selected=\"{selected}\">{}</a>",
                            escape(text_of(child, "label").unwrap_or(key))
                        ));
                    }
                    out.push_str("</div>");
                }
                if node.kind == "scene" && node.replacement.is_some() {
                    out.push_str(&child_view(format!("{at}.r")).await?);
                }
                // A map (ledger #3887, [`crate::map`]): the figure first, drawn from the
                // group's own table rows and linked to them, then the rows themselves.
                let map = crate::map::is_map(node);
                if map {
                    let tiles = match inv
                        .issue(Request::new(
                            Verb::Source,
                            Iri::parse(crate::map::TILES).expect("an IRI"),
                        ))
                        .await
                    {
                        Ok(rep) => Some(crate::map::Tiles::parse(&rep.bytes)),
                        Err(Error::NotFound(_) | Error::Unresolved(_)) => None,
                        Err(Error::Denied(_)) => {
                            Some(Err("its tiles are withheld from you".to_string()))
                        }
                        // A tile service that fails costs the base map, never the places.
                        Err(_) => Some(Err("its tiles could not be read".to_string())),
                    };
                    out.push_str(&crate::map::figure(
                        text_of(node, "label").unwrap_or_default(),
                        &crate::map::places(node),
                        tiles,
                        &format!("ui-{at}-places"),
                    ));
                    out.push_str(&format!(
                        "<div class=\"ui-map-places\" id=\"ui-{at}-places\">"
                    ));
                }
                for (i, child) in node.children.iter().enumerate() {
                    let path = format!("{at}.{i}");
                    // An item's or a row's role (ledger #3521): a class from a fixed set, kept
                    // by [`screen`] only when the descriptor claims the role hints. Its text
                    // says the same, so the class is never the only carrier.
                    // A row that holds the selection (ledger #3942) adds `ui-selected`: its
                    // text says "(selected)" too.
                    let classes: Vec<String> = model::role(child)
                        .map(|r| format!("ui-role-{r}"))
                        .into_iter()
                        .chain(model::is_selected(child).then(|| "ui-selected".to_string()))
                        .collect();
                    let class = if classes.is_empty() {
                        String::new()
                    } else {
                        format!(" class=\"{}\"", classes.join(" "))
                    };
                    match node.kind.as_str() {
                        "list" | "nav" => {
                            out.push_str(&format!("<li{class}>"));
                            out.push_str(&child_view(path).await?);
                            out.push_str("</li>");
                        }
                        "table" => {
                            let header = child.properties.get("header").and_then(|v| match v {
                                Value::Text(s) => Some(s.as_str()),
                                _ => None,
                            });
                            out.push_str(&format!("<tr{class}>"));
                            for j in 0..child.children.len() {
                                let cell = child_view(format!("{path}.{j}")).await?;
                                let (open, close) = match (header, j) {
                                    (Some("column"), _) => ("<th scope=\"col\">", "</th>"),
                                    (Some("row"), 0) => ("<th scope=\"row\">", "</th>"),
                                    _ => ("<td>", "</td>"),
                                };
                                out.push_str(open);
                                out.push_str(&cell);
                                out.push_str(close);
                            }
                            out.push_str("</tr>");
                        }
                        _ if active.is_some() => {
                            let key = pane_key(child)?;
                            let state = if Some(key) == active {
                                "ui-tabpanel-active"
                            } else {
                                "ui-tabpanel-inactive"
                            };
                            out.push_str(&format!(
                                "<div role=\"tabpanel\" id=\"panel-{key}\" \
                                 aria-labelledby=\"tab-{key}\" class=\"ui-tabpanel {state}\">"
                            ));
                            out.push_str(&child_view(path).await?);
                            out.push_str("</div>");
                        }
                        _ if !shares.is_empty() => {
                            // Between two split children, the splitter (ledger #3951).
                            if i > 0 {
                                out.push_str(&splitter(node, &shares, i - 1)?);
                            }
                            let mut class = share_class(shares.get(i).copied().unwrap_or_default());
                            if child.hint.contains_key(crate::workspace::COLLAPSED) {
                                class.push_str(" ui-share-collapsed");
                            }
                            out.push_str(&format!("<div class=\"ui-share {class}\">"));
                            out.push_str(&child_view(path).await?);
                            out.push_str("</div>");
                        }
                        _ => out.push_str(&child_view(path).await?),
                    }
                }
                if map {
                    out.push_str("</div>");
                }
                Ok(answer(inv, renders, html_rep(out.into_bytes())))
            })
        },
    )
    .with_description(
        Description::new("ui-html-child")
            .title("A UI node's children, as HTML")
            .summary(
                "The views of a screen node's children, in order: one <li> each in a list or \
                 nav; one <tr> per row in a table (either with a ui-role-{role} class when the \
                 child carries urn:iki:ui:hint:role:mark), its cells <td>, or <th scope=col> in a \
                 header=column row and <th scope=row> first in a header=row row.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(screen_arg())
            .input(node_arg())
            .output(crate::HTML),
    )
}

#[cfg(test)]
mod decoded {
    use super::*;
    use futures::executor::block_on;
    use ikigai_core::{Capability, EndpointSpace, Exact, Fallback, Kernel};

    #[test]
    fn eviction_decodes_again_and_mounts_do_not_share_nodes() {
        let renders = Renders::default();
        let bytes = Bytes::from_static(br#"{"kind":"text"}"#);
        let first = renders.decode(bytes.clone(), "n").unwrap();
        assert!(Arc::ptr_eq(
            &first,
            &renders.decode(bytes.clone(), "n").unwrap()
        ));
        assert!(!Arc::ptr_eq(
            &first,
            &Renders::default().decode(bytes.clone(), "n").unwrap()
        ));
        for i in 0..MAX_DECODED {
            let next = Bytes::from(format!(
                r#"{{"kind":"text","properties":{{"content":"{i}"}}}}"#
            ));
            renders.decode(next, "n").unwrap();
        }
        assert_eq!(renders.table().decoded.len(), MAX_DECODED);
        assert!(!Arc::ptr_eq(&first, &renders.decode(bytes, "n").unwrap()));
    }

    #[test]
    fn decoded_nodes_grow_linearly_with_table_rows() {
        for n in [32, 100, 1000] {
            let rows: Vec<_> = (0..n)
                .map(|i| {
                    serde_json::json!({
                        "kind":"group", "properties":{"label":format!("Row {i}")},
                        "children":[{"kind":"text","properties":{"content":format!("Value {i}")}}]
                    })
                })
                .collect();
            let data = serde_json::to_vec(&serde_json::json!({
                "kind":"table", "properties":{"caption":"Rows"}, "children":rows
            }))
            .unwrap();
            let screens = EndpointSpace::new().bind(
                Exact::new("urn:iki:ui:screen:name:cost"),
                FnEndpoint::new("cost", move |_: &Invocation<'_>| {
                    Ok(
                        Representation::new(ReprType::new(model::MEDIA_TYPE), data.clone())
                            .cacheable(),
                    )
                }),
            );
            // No slots for live pages. A cacheable table needs none.
            let renders = Renders::at_most(0);
            let kernel = Kernel::new(Arc::new(Fallback::new(vec![
                Arc::new(screens),
                Arc::new(crate::space_holding(renders.clone())),
            ])));
            let iri = Iri::parse("urn:iki:ui:html:screen:cost").unwrap();
            let rep = block_on(kernel.issue(Request::new(Verb::Source, iri), &Capability::root()))
                .unwrap();
            assert!(String::from_utf8_lossy(&rep.bytes).contains(&format!("Value {}", n - 1)));
            let decoded = renders.table().decoded_nodes;
            eprintln!("{n} rows: {decoded} nodes decoded");
            // The table (2n + 1), each row (2) and each cell (1).
            assert!(
                (2 * n + 1..=5 * n + 1).contains(&decoded),
                "{n} rows: {decoded} nodes decoded"
            );
        }
    }
}

#[cfg(test)]
mod held {
    //! The held live model (ledger #4775): removed with the page, read only under the
    //! capability it was read under, never cached, and the mount's own.
    use super::*;
    use futures::executor::block_on;
    use ikigai_core::{Capability, EndpointSpace, Expiry, Kernel, UriTemplate};

    fn kernel(renders: &Renders) -> Kernel {
        Kernel::new(Arc::new(EndpointSpace::new().bind(
            UriTemplate::parse("urn:iki:ui:html:screen:{screen}:model:{node}").expect("a template"),
            model_endpoint(renders.clone()),
        )))
    }

    fn page() -> Arc<Node> {
        let node: Node = serde_json::from_str(
            r#"{"kind":"stack","children":[{"kind":"text","properties":{"text":"held"}}]}"#,
        )
        .expect("a node");
        Arc::new(node)
    }

    fn child(kernel: &Kernel, name: &str, cap: &Capability) -> Result<Representation, Error> {
        let iri = Iri::parse(format!("urn:iki:ui:html:screen:{name}:model:n.0")).expect("an IRI");
        block_on(kernel.issue(Request::new(Verb::Source, iri), cap))
    }

    fn viewer() -> Capability {
        Capability::scoped(["urn:cap:ui:view"])
    }

    #[test]
    fn a_held_model_is_never_cached_and_gone_with_its_page() {
        let renders = Renders::default();
        let kernel = kernel(&renders);
        let rendering = renders.hold(page(), &viewer()).expect("room to hold");
        let rep = child(&kernel, &rendering.name, &viewer()).expect("held for its page");
        assert!(String::from_utf8_lossy(&rep.bytes).contains("held"));
        assert_eq!(
            rep.expiry,
            Expiry::Always,
            "the model door's answer is never cached"
        );
        assert_eq!(
            kernel.cache_len(),
            0,
            "nothing under a held name enters the cache"
        );
        let name = rendering.name.clone();
        drop(rendering);
        assert_eq!(renders.len(), 0, "the page's return removes its model");
        assert!(
            child(&kernel, &name, &viewer()).is_err(),
            "a held name answers nothing once its page returned"
        );
    }

    #[test]
    fn a_held_model_answers_only_its_own_capability() {
        let renders = Renders::default();
        let kernel = kernel(&renders);
        let rendering = renders.hold(page(), &viewer()).expect("room to hold");
        for other in [Capability::root(), Capability::scoped(["urn:cap:ui:other"])] {
            assert!(
                matches!(
                    child(&kernel, &rendering.name, &other),
                    Err(Error::InvalidArgument { .. })
                ),
                "{other:?} reads a model held for another capability"
            );
        }
    }

    #[test]
    fn a_second_kernel_cannot_reach_a_held_model() {
        let ours = Renders::default();
        let theirs = Renders::default();
        let rendering = ours
            .hold(page(), &Capability::root())
            .expect("room to hold");
        assert!(child(&kernel(&theirs), &rendering.name, &Capability::root()).is_err());
    }

    /// The review of 77b5b2e: the reserved-name refusal repeated a name bounded but not
    /// escaped. U+202E (RIGHT-TO-LEFT OVERRIDE) is escaped, and a long name bounded.
    #[test]
    fn the_reserved_refusal_escapes_and_bounds_the_name() {
        let e = refuse_reserved("screen", "render-\u{202e}x")
            .expect_err("reserved")
            .to_string();
        assert!(!e.contains('\u{202e}'), "{e:?}");
        assert!(e.contains("`render-\\u{202e}x`: a name beginning"), "{e}");
        for c in ['\u{2028}', '\u{2029}'] {
            let e = refuse_reserved("screen", &format!("render-{c}x"))
                .expect_err("reserved")
                .to_string();
            assert!(!e.contains(c), "{:x}: {e:?}", c as u32);
        }
        let long = format!("render-{}", "b".repeat(20_000));
        let e = refuse_reserved("screen", &long)
            .expect_err("reserved")
            .to_string();
        let shown = e.split('`').nth(3).unwrap();
        assert_eq!(shown.chars().count(), crate::echo::ECHO + 1, "{shown}");
        assert!(shown.ends_with('…'));
    }

    /// The review of 9a818e6: `render-0` was a legal screen name, so a screen truly named so
    /// was taken for the page in flight under that name. Now the name is reserved: a host's
    /// screen `render-0` is refused in words, never served the other page's model and never
    /// told "no page is rendering".
    #[test]
    fn a_screen_named_like_a_held_page_is_refused_not_served() {
        let renders = Renders::default();
        let kernel = Kernel::new(Arc::new(
            EndpointSpace::new()
                .bind(
                    UriTemplate::parse("urn:iki:ui:html:screen:{screen}:model:{node}")
                        .expect("a template"),
                    model_endpoint(renders.clone()),
                )
                .bind(
                    ikigai_core::Exact::new("urn:iki:ui:screen:name:render-0"),
                    ikigai_core::FnEndpoint::new("a-screen-named-render-0", |_| {
                        Ok(Representation::new(
                            ReprType::new(model::MEDIA_TYPE),
                            br#"{"kind":"text","properties":{"text":"the real one"}}"#.to_vec(),
                        ))
                    }),
                ),
        ));
        let rendering = renders.hold(page(), &viewer()).expect("room to hold");
        assert_eq!(
            rendering.name, "render-0",
            "the page in flight takes the name"
        );
        let words = |e: Error| e.to_string();
        // The screen itself, asked for by anyone, root included: refused, never read.
        let iri = Iri::parse("urn:iki:ui:html:screen:render-0:model:n").expect("an IRI");
        for cap in [Capability::root(), viewer()] {
            let e = block_on(kernel.issue(Request::new(Verb::Source, iri.clone()), &cap))
                .expect_err("a screen named render-0 is refused");
            assert!(
                words(e).contains("`render-0`: a name beginning `render-` is reserved"),
                "{cap:?}"
            );
        }
        // A node of it, under another capability: the same words, not the page in flight.
        let e = child(&kernel, "render-0", &Capability::root()).expect_err("not the held one");
        let e = words(e);
        assert!(
            e.contains("is reserved for a page the html face is rendering"),
            "{e}"
        );
        assert!(
            !e.contains("held") && !e.contains("no page is rendering"),
            "{e}"
        );
        drop(rendering);
        let e = child(&kernel, "render-0", &viewer()).expect_err("nothing in flight");
        assert!(words(e).contains("is reserved"));
    }

    #[test]
    fn a_live_page_past_the_bound_is_refused_in_words() {
        let e = too_many_rendering(MAX_HELD).to_string();
        assert_eq!(
            e,
            "retry later: 64 pages of a live screen are rendering on this face now, the most \
             it renders at once; try again when one has finished"
        );
    }

    #[test]
    fn the_table_is_bounded() {
        let renders = Renders::default();
        let held: Vec<_> = (0..MAX_HELD)
            .map(|_| renders.hold(page(), &viewer()).expect("room to hold"))
            .collect();
        assert!(renders.hold(page(), &viewer()).is_none());
        drop(held);
        assert_eq!(renders.len(), 0);
    }
}
