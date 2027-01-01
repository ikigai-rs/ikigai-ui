//! Any resource's Turtle face as a lens source (ledger #5647): `urn:iki:ui:lens:turtle:{iri}`
//! reads `{iri}` `as=text/turtle` under the viewer's capability, cached or live as the
//! resource's own answer says, and refuses what is not a Turtle face.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use futures_executor::block_on;
use ikigai_core::{
    Capability, Description, EndpointSpace, Exact, Expiry, FnEndpoint, Invocation, Iri, ReprType,
    Representation, Request, Space, UriTemplate, Verb,
};
use ikigai_ui::model::{Node, Value};

const READ: &str = "urn:cap:test:status:read";
const LIVE: &str = "urn:test:status:live";
const KEPT: &str = "urn:test:status:kept";
const GUARDED: &str = "urn:test:status:guarded";
const PAGE_ONLY: &str = "urn:test:status:page-only";

/// A host's status resource: its default face is its own JSON type, and it answers Turtle when
/// asked. `kept` is cacheable, `live` is not; `guarded` needs [`READ`]; `page-only` has no
/// Turtle face and answers HTML whatever it is asked.
fn statuses(reads: Arc<AtomicUsize>) -> EndpointSpace {
    EndpointSpace::new().bind(
        UriTemplate::parse("urn:test:status:{name}").unwrap(),
        FnEndpoint::new("test-status", move |inv: &Invocation<'_>| {
            reads.fetch_add(1, Ordering::SeqCst);
            let name = inv.bindings.get("name").unwrap_or_default().to_string();
            if name == "guarded" && !inv.capability.allows(READ) {
                return Err(ikigai_core::Error::Denied(
                    format!("needs {READ}").into(),
                ));
            }
            let turtle = inv.inline_str("as").ok() == Some("text/turtle");
            let rep = if name == "page-only" {
                Representation::new(ReprType::new("text/html"), b"<p>up</p>".to_vec())
            } else if turtle {
                let body = format!(
                    "<urn:test:status:{name}> <http://www.w3.org/2000/01/rdf-schema#label> \"{name} is up\" ."
                );
                Representation::new(ReprType::new("text/turtle"), body.into_bytes())
            } else {
                Representation::new(
                    ReprType::new("application/vnd.test.status+json"),
                    format!(r#"{{"name":"{name}","up":true}}"#).into_bytes(),
                )
            };
            Ok(if name == "live" {
                rep.with_expiry(Expiry::Always)
            } else {
                rep.cacheable()
            })
        })
        .with_description(
            Description::new("test-status")
                .title("A status")
                .summary("a status")
                .verb(Verb::Source)
                .output("application/vnd.test.status+json"),
        ),
    )
}

fn fixed(id: &str, media: &'static str, bytes: String) -> FnEndpoint {
    FnEndpoint::new(id, move |_: &Invocation<'_>| {
        Ok(Representation::new(ReprType::new(media), bytes.clone().into_bytes()).cacheable())
    })
    .with_description(
        Description::new(id)
            .title(id)
            .summary(id)
            .verb(Verb::Source)
            .output(media),
    )
}

/// Two lenses over the same query: `face` names the Turtle source, `plain` names the resource.
fn lenses() -> EndpointSpace {
    let query = "PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>\nSELECT ?focus ?s ?label WHERE { GRAPH ?g { ?s rdfs:label ?label } }";
    let mut space = EndpointSpace::new();
    for (name, graph) in [
        ("face", "urn:iki:ui:lens:turtle:{focus}"),
        ("plain", "{focus}"),
    ] {
        space = space
            .bind(
                Exact::new(format!("urn:iki:ui:lens:name:{name}")),
                fixed(
                    &format!("test-lens-{name}"),
                    "application/json",
                    format!(
                        r#"{{"renderer": "table", "bound": 5, "legend": "Status", "graphs": ["{graph}"]}}"#
                    ),
                ),
            )
            .bind(
                Exact::new(format!("urn:iki:ui:lens:name:{name}:query")),
                fixed(
                    &format!("test-lens-{name}-query"),
                    "application/sparql-query",
                    query.into(),
                ),
            );
    }
    space
}

fn host() -> (ikigai_core::Kernel, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    let k = common::host_with(
        None,
        vec![
            Arc::new(lenses()) as Arc<dyn Space>,
            Arc::new(statuses(reads.clone())),
        ],
    );
    (k, reads)
}

fn issue(
    k: &ikigai_core::Kernel,
    iri: &str,
    cap: &Capability,
) -> ikigai_core::Result<Representation> {
    block_on(k.issue(Request::new(Verb::Source, Iri::parse(iri).unwrap()), cap))
}

fn face(resource: &str) -> String {
    format!("{}{resource}", ikigai_ui::lens::TURTLE)
}

fn said(n: &Node, out: &mut Vec<String>) {
    for v in n.properties.values() {
        if let Value::Text(s) = v {
            out.push(s.clone());
        }
    }
    for c in &n.children {
        said(c, out);
    }
}

fn view(k: &ikigai_core::Kernel, lens: &str, resource: &str, cap: &Capability) -> String {
    let at = format!("urn:iki:ui:view:lens:{lens}:resource:{resource}");
    let r = issue(k, &at, cap).unwrap_or_else(|e| panic!("{at}: {e}"));
    let n: Node = serde_json::from_slice(&r.bytes).unwrap();
    let mut out = Vec::new();
    said(&n, &mut out);
    out.join(" | ")
}

#[test]
fn the_source_reads_the_turtle_face_of_a_resource_whose_default_is_not_rdf() {
    let (k, _) = host();
    let r = issue(&k, &face(KEPT), &Capability::root()).unwrap();
    assert_eq!(r.repr_type.media_type.as_str(), "text/turtle");
    assert!(String::from_utf8_lossy(&r.bytes).contains("kept is up"));
}

#[test]
fn a_lens_draws_a_resource_through_its_turtle_face() {
    let (k, _) = host();
    let s = view(&k, "face", KEPT, &Capability::root());
    assert!(s.contains("kept is up"), "{s}");
}

#[test]
fn naming_the_resource_itself_does_not_reach_its_turtle_face() {
    // The gap this source closes: `urn:sparql:*` asks a `graph=` source for Turtle only when its
    // default face is plain JSON, so a lens over the resource itself never sees its triples.
    let (k, _) = host();
    let at = format!("urn:iki:ui:view:lens:plain:resource:{KEPT}");
    match issue(&k, &at, &Capability::root()) {
        Err(_) => {}
        Ok(r) => {
            let n: Node = serde_json::from_slice(&r.bytes).unwrap();
            let mut out = Vec::new();
            said(&n, &mut out);
            let s = out.join(" | ");
            assert!(!s.contains("kept is up"), "{s}");
        }
    }
}

#[test]
fn a_cacheable_resource_stays_cached_through_the_source() {
    let (k, reads) = host();
    let r = issue(&k, &face(KEPT), &Capability::root()).unwrap();
    assert_eq!(r.expiry, Expiry::Never);
    let before = reads.load(Ordering::SeqCst);
    issue(&k, &face(KEPT), &Capability::root()).unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), before, "read again");
}

#[test]
fn a_live_resource_stays_live_through_the_source() {
    let (k, reads) = host();
    let r = issue(&k, &face(LIVE), &Capability::root()).unwrap();
    assert_eq!(r.expiry, Expiry::Always);
    let before = reads.load(Ordering::SeqCst);
    issue(&k, &face(LIVE), &Capability::root()).unwrap();
    assert!(reads.load(Ordering::SeqCst) > before, "served from a cache");
}

#[test]
fn the_source_reads_under_the_callers_capability() {
    let (k, _) = host();
    // Read and cached under a capability that holds the scope first, so a cached answer would
    // show if the cache ignored who asks.
    let holder = Capability::scoped([READ]);
    let r = issue(&k, &face(GUARDED), &holder).unwrap();
    assert!(String::from_utf8_lossy(&r.bytes).contains("guarded is up"));
    let stranger = Capability::scoped(["urn:cap:test:nothing"]);
    let e = issue(&k, &face(GUARDED), &stranger)
        .expect_err("a caller without the scope read the resource");
    assert!(
        matches!(e, ikigai_core::Error::Denied(_)),
        "not a denial: {e}"
    );
    // And a lens over it says so in words, never the triples.
    let s = view(&k, "face", GUARDED, &stranger);
    assert!(
        s.contains("withheld") && !s.contains("guarded is up"),
        "{s}"
    );
    let s = view(&k, "face", GUARDED, &holder);
    assert!(s.contains("guarded is up"), "{s}");
}

#[test]
fn an_answer_that_is_not_turtle_is_refused() {
    let (k, _) = host();
    let e = issue(&k, &face(PAGE_ONLY), &Capability::root())
        .expect_err("an HTML answer was passed as Turtle");
    let s = e.to_string();
    assert!(
        s.contains("has no Turtle face") && s.contains("text/html"),
        "{s}"
    );
}

#[test]
fn a_turtle_face_of_a_turtle_face_is_refused() {
    let (k, _) = host();
    let e = issue(&k, &face(&face(KEPT)), &Capability::root()).expect_err("a nested face answered");
    assert!(e.to_string().contains("is already a Turtle face"), "{e}");
}

#[test]
fn a_name_that_is_not_an_iri_is_refused() {
    let (k, _) = host();
    // The template binds `{iri}` from the request's own IRI, so the subject parses as an IRI
    // only when it has a scheme.
    let e = issue(&k, &face("no-scheme"), &Capability::root())
        .expect_err("a name with no scheme answered");
    assert!(e.to_string().contains("is not an IRI"), "{e}");
}

#[test]
fn a_lens_over_a_resource_with_no_turtle_face_is_refused_in_words() {
    // Never an empty table: the view says which resource and what it answered instead.
    let (k, _) = host();
    let at = format!("urn:iki:ui:view:lens:face:resource:{PAGE_ONLY}");
    let e =
        issue(&k, &at, &Capability::root()).expect_err("a lens over an HTML page drew a result");
    assert_eq!(
        e.to_string(),
        format!(
            "invalid argument `iri`: `{PAGE_ONLY}` has no Turtle face: asked for text/turtle, it \
             answered text/html"
        )
    );
}
