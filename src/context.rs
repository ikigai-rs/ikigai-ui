//! Named contexts (ledger #3943; `urn:iki:ui:context` itself is the model's JSON-LD context,
//! [`crate::model::CONTEXT_IRI`], so a view's context is `urn:iki:ui:view-context:…`): a lensed view issued as of an instant, as a narrowed
//! principal, over a corpus.
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:view-context:name:{name}` | data (a host's) | a context resource, [`Context`] as JSON |
//! | `urn:iki:ui:view-context:in-force` | data (the host's corridor) | the context IN FORCE, the same JSON; unbound in the root, which means the present, the viewer's own grant and each lens's own graphs |
//!
//! A context is a small closed JSON document. Unknown fields are refused, naming the field:
//!
//! ```json
//! {"label": "Before the release", "as-of": "2026-03-01T00:00:00Z",
//!  "scopes": ["urn:cap:ledger:read:default"], "corpus": ["urn:iki:ledger:default:events"]}
//! ```
//!
//! - **`label`** (required) says the context in words, in every lensed view issued in it.
//! - **`as-of`** is an RFC 3339 instant, held as UTC. A lens shows it only when the lens
//!   declares the variable its query binds to the instant (the lens's `as-of`, bound as an
//!   `xsd:dateTime` TERM, never spliced). A lens that declares none REFUSES an as-of context,
//!   in words, instead of showing the present. As-of is real only for sources that only append
//!   (ledger events, layer feeds, log segments, git): the store keeps no snapshots, so a lens
//!   declares `as-of` only when everything it reads only appends, and its query keeps only
//!   what was there at the instant.
//! - **`scopes`** narrows the principal: everything is read under the VIEWER's capability
//!   attenuated to these scopes ([`ikigai_core::Capability::attenuate`]). "As another
//!   principal" is only ever an attenuation of the viewer's own grant: [`Context::capability`]
//!   refuses a context naming a grant the viewer does not hold, and attenuation can never widen.
//! - **`corpus`** is the graphs a lens may read in the context: a lens over named graphs reads
//!   only those of them in the corpus (none in it is said in words, and nothing runs), and a
//!   lens naming no graphs reads the corpus.
//!
//! **The host turns a context into corridors.** Only the kernel's holder can place a space
//! ahead of the root, so a host reads (or holds) the context, and issues the request with
//! [`issue`]: the context's corridor ([`scope`], binding `urn:iki:ui:view-context:in-force`) injected with
//! `Kernel::issue_in`, under the viewer's capability narrowed by [`Context::capability`]. The
//! corridor's space is named by the SHA-256 of the context's canonical JSON, so two contexts
//! never share a cached answer, and the same context always does. A region passes the context
//! in force into its narrowed space, as it passes the settings ([`crate::region`]).
//!
//! The lens's own reads also attenuate to the context's scopes ([`crate::lens`]), so a host that
//! injects the corridor under the viewer's whole grant still gets the narrowing where a lens
//! reads.

use std::sync::Arc;

use ikigai_core::{
    is_deny_scope, Capability, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation,
    Iri, Kernel, ReprType, Representation, Request, Scope, Verb,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A host's context resource is this plus `{name}`.
pub const NAME: &str = "urn:iki:ui:view-context:name:";
/// The context in force, answered by the host's corridor.
pub const IN_FORCE: &str = "urn:iki:ui:view-context:in-force";
/// A context's corridor space is named this plus the hex SHA-256 of its canonical JSON.
pub const SPACE_PREFIX: &str = "urn:iki:ui:view-context:sha256:";
/// What a context is served as.
pub const MEDIA_TYPE: &str = "application/json";
/// The `xsd:dateTime` datatype an instant is bound as.
pub const XSD_DATE_TIME: &str = "http://www.w3.org/2001/XMLSchema#dateTime";
/// The most scopes a context names.
pub const MAX_SCOPES: usize = 16;
/// The most graphs a context's corpus names.
pub const MAX_CORPUS: usize = 16;
/// The longest label, in bytes.
pub const MAX_LABEL: usize = 256;
/// The largest context, in bytes.
pub const MAX_BYTES: usize = 16 * 1024;

/// A context: an instant, a narrowed principal and a corpus, each optional, and its label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Context {
    /// The context in words.
    pub label: String,
    /// The instant, RFC 3339, held as UTC.
    #[serde(default, rename = "as-of", skip_serializing_if = "Option::is_none")]
    pub as_of: Option<String>,
    /// The scopes the viewer's grant is attenuated to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<Vec<String>>,
    /// The graphs a lens may read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpus: Option<Vec<String>>,
}

fn refuse(detail: impl Into<String>) -> Error {
    Error::InvalidArgument {
        name: "context".into(),
        detail: detail.into(),
    }
}

/// `instant` as RFC 3339 in UTC (`…Z`), or why it is not one.
pub fn instant(instant: &str) -> Result<String, Error> {
    let at = chrono::DateTime::parse_from_rfc3339(instant).map_err(|e| {
        refuse(format!(
            "`as-of`: `{instant}` is not an RFC 3339 instant: {e}"
        ))
    })?;
    Ok(at
        .with_timezone(&chrono::Utc)
        .to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true))
}

impl Context {
    /// A bounded, closed context, its instant held as UTC. Unknown fields, an empty label, an
    /// instant that is not RFC 3339, 0 or more than [`MAX_SCOPES`] scopes, a scope or corpus
    /// graph that is not an IRI, a scope with a wildcard, or 0 or more than [`MAX_CORPUS`]
    /// graphs are refused.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_BYTES {
            return Err(refuse("the context is too large"));
        }
        let mut c: Self =
            serde_json::from_slice(bytes).map_err(|e| refuse(format!("not a context: {e}")))?;
        if c.label.trim().is_empty()
            || c.label.len() > MAX_LABEL
            || c.label.chars().any(char::is_control)
        {
            return Err(refuse(format!(
                "a context's `label` is 1..={MAX_LABEL} bytes of text"
            )));
        }
        if let Some(at) = &c.as_of {
            c.as_of = Some(instant(at)?);
        }
        if let Some(scopes) = &c.scopes {
            if scopes.is_empty() || scopes.len() > MAX_SCOPES {
                return Err(refuse(format!("`scopes` names 1 to {MAX_SCOPES} scopes")));
            }
            for s in scopes {
                Iri::parse(s).map_err(|e| refuse(format!("scope `{s}` is not an IRI: {e}")))?;
                // A family form is a presence test, not a grant: a narrowing names grants.
                if s.contains('*') {
                    return Err(refuse(format!(
                        "scope `{s}`: a context narrows to grants, never a wildcard"
                    )));
                }
            }
        }
        if let Some(corpus) = &c.corpus {
            if corpus.is_empty() || corpus.len() > MAX_CORPUS {
                return Err(refuse(format!("`corpus` names 1 to {MAX_CORPUS} graphs")));
            }
            for g in corpus {
                Iri::parse(g)
                    .map_err(|e| refuse(format!("corpus graph `{g}` is not an IRI: {e}")))?;
            }
        }
        Ok(c)
    }

    /// Its canonical JSON: the bytes its corridor answers and its space is named by.
    pub fn canonical(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a context serializes")
    }

    /// The name of its corridor's space: [`SPACE_PREFIX`] plus the SHA-256 of [`canonical`](Self::canonical).
    pub fn space_name(&self) -> Iri {
        let hex: String = Sha256::digest(self.canonical())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Iri::parse(format!("{SPACE_PREFIX}{hex}")).expect("a context space's IRI")
    }

    /// The capability a viewer holding `viewer` reads under in this context: `viewer` itself
    /// when the context names no scopes, else `viewer` attenuated to them. A context naming a
    /// grant `viewer` does not hold is refused, naming it: a context only ever narrows the
    /// viewer's own grant. (An exclusion, which only narrows, is always admitted.)
    pub fn capability(&self, viewer: &Capability) -> Result<Capability, Error> {
        let Some(scopes) = &self.scopes else {
            return Ok(viewer.clone());
        };
        for s in scopes {
            if !is_deny_scope(s) && !viewer.allows(s) {
                return Err(Error::Denied(
                    format!(
                        "the context `{}` names `{s}`, which the viewer does not hold: a context \
                         only narrows the viewer's own grant",
                        self.label
                    )
                    .into(),
                ));
            }
        }
        Ok(viewer.attenuate(scopes.iter().cloned()))
    }

    /// The context in words, for a lensed view: "In the context “{label}”: as of {instant};
    /// read under {n} scopes; over {n} graphs."
    pub fn words(&self) -> String {
        let mut parts = Vec::new();
        match &self.as_of {
            Some(at) => parts.push(format!("as of {at}")),
            None => parts.push("now".to_string()),
        }
        if let Some(s) = &self.scopes {
            parts.push(format!(
                "read under {} of your scopes ({})",
                s.len(),
                s.join(", ")
            ));
        }
        if let Some(c) = &self.corpus {
            parts.push(format!(
                "over {} ({})",
                plural(c.len(), "graph"),
                c.join(", ")
            ));
        }
        format!("In the context “{}”: {}.", self.label, parts.join("; "))
    }

    /// The graphs a lens reading `graphs` reads in this context: `graphs` itself with no
    /// corpus; with one, those of `graphs` in it, or the corpus when `graphs` is empty.
    pub fn graphs(&self, graphs: &[String]) -> Vec<String> {
        match &self.corpus {
            None => graphs.to_vec(),
            Some(c) if graphs.is_empty() => c.clone(),
            Some(c) => graphs.iter().filter(|g| c.contains(g)).cloned().collect(),
        }
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// The corridor `context` is issued in: a space named [`Context::space_name`] binding
/// [`IN_FORCE`] to the context's canonical JSON.
pub fn corridor(context: &Context) -> EndpointSpace {
    let bytes = context.canonical();
    EndpointSpace::new().named(context.space_name()).bind(
        Exact::new(IN_FORCE),
        FnEndpoint::new("ui-view-context", move |_: &Invocation<'_>| {
            Ok(Representation::new(ReprType::new(MEDIA_TYPE), bytes.clone()).cacheable())
        })
        .with_description(
            Description::new("ui-view-context")
                .title("The context in force")
                .summary(
                    "The named context a request was issued in (as-of instant, narrowed \
                     principal, corpus), as JSON, bound by the host's corridor.",
                )
                .verb(Verb::Source)
                .verb(Verb::Meta)
                .output(MEDIA_TYPE),
        ),
    )
}

/// The scope a host issues a request in for `context`: its [`corridor`] ahead of the root.
pub fn scope(context: &Context) -> Scope {
    Scope::empty().with(Arc::new(corridor(context)))
}

/// Issue `request` in `context` for a viewer holding `viewer`: under
/// [`Context::capability`], in [`scope`]. The host's one call.
pub async fn issue(
    kernel: &Kernel,
    request: Request,
    viewer: &Capability,
    context: &Context,
) -> Result<Representation, Error> {
    let capability = context.capability(viewer)?;
    kernel.issue_in(request, &capability, scope(context)).await
}

/// The context `inv` runs in, or `None` (the present, the viewer's own grant, each lens's own
/// graphs) where no corridor binds one.
pub async fn in_force(inv: &Invocation<'_>) -> Result<Option<Context>, Error> {
    let at = Iri::parse(IN_FORCE).expect("the context's IRI");
    match inv.issue(Request::new(Verb::Source, at)).await {
        Ok(r) => Ok(Some(Context::parse(&r.bytes)?)),
        Err(Error::NotFound(_) | Error::Unresolved(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The columns [`diff()`] adds to a lens result's own, which its query may not project.
pub const DIFF_COLUMNS: [&str; 7] = [
    "key",
    "change",
    "role",
    "before",
    "after",
    "beforeJson",
    "afterJson",
];

/// Compare one SELECT lens result in two contexts. `request` is its Source result request,
/// including any selected facets; `key` names a projected variable uniquely identifying rows.
/// Both reads use the viewer's grant narrowed independently by the respective context. The
/// answer is SPARQL results JSON with `key` (the row's key value), `change` (`Added`,
/// `Removed` or `Changed`, in words), `role` (`added`, `removed` or `changed`), the original
/// columns (from the new row, or the old row for a removal), `before` and `after` (each
/// row's bindings as readable text, `name: value; ...` in projection order, `None` when
/// absent), and `beforeJson` and `afterJson` (the complete SPARQL bindings as JSON text,
/// including RDF term types).
///
/// Unbound, duplicate, or blank-node keys, different projected columns, reserved column
/// names ([`DIFF_COLUMNS`]), non-SELECT results and truncated answer windows are refused:
/// they cannot be compared reliably. A query's own LIMIT still defines its answer, as it does for ordinary lens results.
pub async fn diff(
    kernel: &Kernel,
    request: Request,
    viewer: &Capability,
    before: &Context,
    after: &Context,
    key: &str,
) -> Result<Representation, Error> {
    use serde_json::{json, Value};
    use std::collections::{BTreeMap, BTreeSet};
    let bad = |detail: String| Error::InvalidArgument {
        name: "diff".into(),
        detail,
    };
    let target = request.target.as_str();
    let name = target
        .strip_prefix(crate::lens::NAME)
        .and_then(|s| s.split_once(":focus:"))
        .map(|(name, _)| name)
        .filter(|name| !name.is_empty() && !name.contains(':'))
        .ok_or_else(|| bad("expected a lens result request".into()))?;
    if request.verb != Verb::Source {
        return Err(bad("expected a Source request".into()));
    }
    let lens_request = Request::new(
        Verb::Source,
        Iri::parse(format!("{}{name}", crate::lens::NAME))
            .map_err(|e| bad(format!("invalid lens name: {e}")))?,
    );
    let first_lens = issue(kernel, lens_request.clone(), viewer, before).await?;
    let second_lens = issue(kernel, lens_request, viewer, after).await?;
    let l1 = crate::lens::Lens::parse(&first_lens.bytes, name)?;
    let l2 = crate::lens::Lens::parse(&second_lens.bytes, name)?;
    if first_lens.bytes != second_lens.bytes {
        return Err(bad("lens definitions differ between contexts".into()));
    }
    let a = issue(kernel, request.clone(), viewer, before).await?;
    let b = issue(kernel, request, viewer, after).await?;
    fn read(
        rep: &Representation,
        bound: usize,
        key: &str,
    ) -> Result<(Vec<String>, BTreeMap<String, Value>), Error> {
        let bad = |detail: String| Error::InvalidArgument {
            name: "diff".into(),
            detail,
        };
        if rep.repr_type.media_type != crate::lens::RESULTS {
            return Err(bad("only SELECT results can be compared".into()));
        }
        let doc: Value =
            serde_json::from_slice(&rep.bytes).map_err(|e| bad(format!("invalid result: {e}")))?;
        let vars: Vec<String> = doc
            .pointer("/head/vars")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("missing projected variables".into()))?
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| bad("invalid variable".into()))
            })
            .collect::<Result<_, _>>()?;
        let unique: BTreeSet<_> = vars.iter().collect();
        if unique.len() != vars.len()
            || !vars.iter().any(|v| v == key)
            || vars.iter().any(|v| DIFF_COLUMNS.contains(&v.as_str()))
        {
            return Err(bad(format!(
                "key must be projected, variables unique, and {} reserved",
                DIFF_COLUMNS.join(", ")
            )));
        }
        let bindings = doc
            .pointer("/results/bindings")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("only SELECT results can be compared".into()))?;
        if bindings.len() > bound {
            return Err(bad(
                "lens answer exceeds its bound; comparison would be incomplete".into(),
            ));
        }
        let mut rows = BTreeMap::new();
        for row in bindings {
            let obj = row.as_object().ok_or_else(|| bad("invalid row".into()))?;
            if obj.keys().any(|v| !vars.contains(v)) {
                return Err(bad("unprojected binding".into()));
            }
            let term = obj
                .get(key)
                .and_then(Value::as_object)
                .ok_or_else(|| bad("unbound key".into()))?;
            if !matches!(
                term.get("type").and_then(Value::as_str),
                Some("uri" | "literal" | "typed-literal")
            ) || term.get("value").and_then(Value::as_str).is_none()
            {
                return Err(bad(
                    "key must be a bound IRI or literal, never a blank node".into(),
                ));
            }
            let identity = serde_json::to_string(term).expect("JSON term");
            if rows.insert(identity, row.clone()).is_some() {
                return Err(bad("duplicate key".into()));
            }
        }
        Ok((vars, rows))
    }
    let (vars, old) = read(&a, l1.bound, key)?;
    let (other_vars, new) = read(&b, l2.bound, key)?;
    if vars != other_vars {
        return Err(bad("projected variables differ between contexts".into()));
    }
    let keys: BTreeSet<_> = old.keys().chain(new.keys()).collect();
    let mut changes = Vec::new();
    for k in keys {
        let (left, right) = (old.get(k), new.get(k));
        let change = match (left, right) {
            (None, Some(_)) => "Added",
            (Some(_), None) => "Removed",
            (Some(x), Some(y)) if x != y => "Changed",
            _ => continue,
        };
        let mut row = right.or(left).unwrap().as_object().unwrap().clone();
        let readable = |side: Option<&Value>| match side {
            None => "None".to_string(),
            Some(r) => vars
                .iter()
                .filter_map(|v| {
                    let value = r.get(v)?.get("value")?.as_str()?;
                    Some(format!("{v}: {value}"))
                })
                .collect::<Vec<_>>()
                .join("; "),
        };
        let key_value = row[key]["value"].as_str().unwrap_or_default().to_string();
        for (column, value) in [
            ("key", key_value),
            ("change", change.to_string()),
            ("role", change.to_lowercase()),
            ("before", readable(left)),
            ("after", readable(right)),
            ("beforeJson", left.map(Value::to_string).unwrap_or_default()),
            ("afterJson", right.map(Value::to_string).unwrap_or_default()),
        ] {
            row.insert(column.into(), json!({"type":"literal", "value":value}));
        }
        changes.push(Value::Object(row));
    }
    let mut columns: Vec<String> = DIFF_COLUMNS[..3].iter().map(|c| c.to_string()).collect();
    columns.extend(vars);
    columns.extend(DIFF_COLUMNS[3..].iter().map(|c| c.to_string()));
    Ok(Representation::new(
        ReprType::new(crate::lens::RESULTS),
        serde_json::to_vec(&json!({"head":{"vars":columns},"results":{"bindings":changes}}))
            .expect("diff JSON"),
    ))
}
