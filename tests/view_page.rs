//! A resource's own view as a page (ledger #5404): `Pages::views(true)` serves
//! `{base}page:view:resource:{iri}`, the shell over the html face of
//! `urn:iki:ui:view:resource:{iri}`, titled by the view's label, under the caller's capability.
//! One resource of each kind: readable, needs an argument, written to, nothing answers, denied.
mod common;

use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    ActionSpec, ArgSpec, Capability, Description, EndpointSpace, Error, Exact, FnEndpoint,
    Invocation, Iri, Kernel, ReprType, Representation, Request, Verb,
};

const WRITE: &str = "urn:cap:demo:note:write";
const SECRET: &str = "4111 1111 1111 1111";
/// A value a refusal carries, which a view must never echo.
const VALUE: &str = "the-value-sent-was-hunter2";

fn described(id: &'static str, title: &str, sink: bool) -> Description {
    let mut d = Description::new(id)
        .title(title)
        .summary(format!("The {id} resource."))
        .verb(Verb::Source)
        .verb(Verb::Meta)
        .output("application/json");
    if sink {
        d = d.verb(Verb::Sink).action(
            ActionSpec::new(Verb::Sink)
                .summary("Leave a note.")
                .requires(WRITE)
                .input(ArgSpec::new("note"))
                .output("text/plain"),
        );
    }
    d
}

fn space() -> EndpointSpace {
    EndpointSpace::new()
        .bind(
            Exact::new("urn:demo:readable"),
            FnEndpoint::new("readable", |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new("application/json"),
                    br#"{"colour": "teal"}"#.to_vec(),
                )
                .cacheable())
            })
            .with_description(described("readable", "Readable thing", false)),
        )
        .bind(
            Exact::new("urn:demo:needs"),
            FnEndpoint::new("needs", |_: &Invocation<'_>| {
                Err(Error::MissingArgument("query".into()))
            })
            .with_description(described("needs", "Needs a query", false)),
        )
        // Written to, as the demo's contact service: a plain read is refused for an argument
        // with a value in its detail.
        .bind(
            Exact::new("urn:demo:written"),
            FnEndpoint::new("written", |_: &Invocation<'_>| {
                Err(Error::InvalidArgument {
                    name: "note".into(),
                    detail: format!("say who you are: {VALUE}"),
                })
            })
            .with_description(described("written", "Notes", true)),
        )
        .bind(
            Exact::new("urn:demo:denied"),
            FnEndpoint::new("denied", |inv: &Invocation<'_>| {
                if !inv.capability.allows("urn:cap:demo:card:read") {
                    return Err(Error::Denied("urn:cap:demo:card:read is needed".into()));
                }
                Ok(Representation::new(
                    ReprType::new("application/json"),
                    format!(r#"{{"number": "{SECRET}"}}"#).into_bytes(),
                ))
            })
            .with_description(described("denied", "Card", false)),
        )
        .bind(
            Exact::new("urn:demo:marked"),
            FnEndpoint::new("marked", |_: &Invocation<'_>| {
                Ok(Representation::new(
                    ReprType::new("application/json"),
                    b"{}".to_vec(),
                ))
            })
            .with_description(described(
                "marked",
                "<script>alert(1)</script> & <b>bold</b>",
                false,
            )),
        )
}

fn kernel() -> Kernel {
    common::host_with(None, vec![Arc::new(space())])
}

fn page(kernel: &Kernel, iri: &str, cap: &Capability) -> Result<String, Error> {
    let at = Iri::parse(format!("urn:demo:page:view:resource:{iri}")).unwrap();
    let rep = block_on(kernel.issue(Request::new(Verb::Source, at), cap))?;
    assert!(
        rep.repr_type.media_type.starts_with("text/html"),
        "{}",
        rep.repr_type.media_type
    );
    Ok(String::from_utf8(rep.bytes).unwrap())
}

fn title(page: &str) -> &str {
    let at = page.find("<title>").expect("a title") + 7;
    &page[at..at + page[at..].find("</title>").unwrap()]
}

fn main_of(page: &str) -> &str {
    let at = page.find("<main").expect("a main");
    &page[at..at + page[at..].find("</main>").unwrap()]
}

fn one_h1(page: &str) {
    assert_eq!(page.matches("<h1").count(), 1, "{page}");
}

#[test]
fn a_readable_resource_is_a_page_titled_by_its_view() {
    let kernel = kernel();
    let page = page(&kernel, "urn:demo:readable", &Capability::scoped([WRITE])).unwrap();
    assert_eq!(title(&page), "Readable thing");
    one_h1(&page);
    let main = main_of(&page);
    assert!(main.contains("<h1>Readable thing</h1>"), "{main}");
    assert!(main.contains("The readable resource."), "{main}");
    assert!(main.contains("colour: teal"), "{main}");
    assert!(
        page.contains("href=\"/demo/demo.css\"") || page.contains("<link"),
        "the shell"
    );
    // Percent-encoded, as one door segment: decoded once, the same page.
    let encoded = self::page(
        &kernel,
        "urn%3Ademo%3Areadable",
        &Capability::scoped([WRITE]),
    );
    assert_eq!(title(&encoded.unwrap()), "Readable thing");
}

#[test]
fn a_resource_that_needs_an_argument_says_so_and_names_it() {
    let kernel = kernel();
    let page = page(&kernel, "urn:demo:needs", &Capability::scoped([WRITE])).unwrap();
    assert_eq!(title(&page), "Needs a query");
    one_h1(&page);
    let main = main_of(&page);
    assert!(main.contains("The needs resource."), "{main}");
    assert!(main.contains("Contract"), "{main}");
    assert!(
        main.contains("This resource cannot be shown without its query argument."),
        "{main}"
    );
    assert!(!main.contains("<form"), "no Sink, no form: {main}");
}

#[test]
fn a_resource_written_to_has_its_form_and_never_the_refusals_value() {
    let kernel = kernel();
    let page = page(&kernel, "urn:demo:written", &Capability::scoped([WRITE])).unwrap();
    assert_eq!(title(&page), "Notes");
    one_h1(&page);
    let main = main_of(&page);
    assert!(main.contains("<form"), "the caller may write it: {main}");
    assert!(main.contains("name=\"note\""), "{main}");
    assert!(
        main.contains("This resource cannot be shown without its note argument."),
        "{main}"
    );
    assert!(!page.contains(VALUE), "{page}");
    assert!(!page.contains("say who you are"), "{page}");
    // A caller who may not write it gets no form.
    let narrow = self::page(
        &kernel,
        "urn:demo:written",
        &Capability::scoped(["urn:cap:x"]),
    );
    assert!(!main_of(&narrow.unwrap()).contains("<form"));
}

#[test]
fn a_name_nothing_answers_says_so_in_one_sentence() {
    let kernel = kernel();
    let page = page(&kernel, "urn:demo:nothing", &Capability::scoped([WRITE])).unwrap();
    one_h1(&page);
    let main = main_of(&page);
    assert!(main.contains("<h1>urn:demo:nothing</h1>"), "{main}");
    assert!(main.contains(ikigai_ui::view::NOTHING), "{main}");
}

#[test]
fn a_denied_resource_shows_nothing_of_itself() {
    let kernel = kernel();
    // The denial passes through, as every view's does: the door answers it 403, in words that
    // name the scope and nothing of the resource.
    let e = page(&kernel, "urn:demo:denied", &Capability::scoped([WRITE])).unwrap_err();
    assert!(matches!(e, Error::Denied(_)), "{e}");
    assert!(!e.to_string().contains(SECRET), "{e}");
    // The title says nothing of it either.
    let at = Iri::parse("urn:iki:ui:view:title:resource:urn:demo:denied").unwrap();
    let t = block_on(kernel.issue(Request::new(Verb::Source, at), &Capability::scoped([WRITE])))
        .unwrap();
    assert_eq!(t.bytes, b"View");
    // Under the grant, it shows.
    let page = self::page(
        &kernel,
        "urn:demo:denied",
        &Capability::scoped([WRITE, "urn:cap:demo:card:read"]),
    )
    .unwrap();
    assert!(page.contains(SECRET), "{page}");
}

#[test]
fn markup_in_a_resources_name_is_escaped_in_title_and_body() {
    let kernel = kernel();
    let page = page(&kernel, "urn:demo:marked", &Capability::scoped([WRITE])).unwrap();
    assert!(!page.contains("<script>alert"), "{page}");
    assert!(!page.contains("<b>bold"), "{page}");
    assert_eq!(
        title(&page),
        "&lt;script&gt;alert(1)&lt;/script&gt; &amp; &lt;b&gt;bold&lt;/b&gt;"
    );
    assert!(
        main_of(&page)
            .contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &lt;b&gt;bold&lt;/b&gt;"),
        "{page}"
    );
    // A name nothing answers, with markup-significant characters in it, is escaped too.
    let page = self::page(
        &kernel,
        "urn:demo:a&amp;b='c'",
        &Capability::scoped([WRITE]),
    )
    .unwrap();
    assert!(title(&page).contains("&amp;amp;"), "{}", title(&page));
    assert!(!main_of(&page).contains("b='c'"), "{page}");
}

#[test]
fn a_page_iri_is_decoded_once_and_checked_before_anything_is_read() {
    let kernel = kernel();
    for bad in [
        "urn%253Ademo%253Areadable",
        "urn:demo:a%3Cb%3E",
        "urn:demo:a%20b",
        "nocolon",
    ] {
        let e = page(&kernel, bad, &Capability::scoped([WRITE])).unwrap_err();
        assert!(matches!(e, Error::InvalidArgument { .. }), "{bad}: {e}");
    }
}

#[test]
fn off_by_default() {
    let family = ikigai_ui::Pages::new("plain", "urn:plain:")
        .build()
        .unwrap();
    let root = Arc::new(ikigai_core::Fallback::new(vec![
        Arc::new(ikigai_ui::space()) as Arc<dyn ikigai_core::Space>,
        Arc::new(family),
        Arc::new(space()),
    ]));
    let kernel = common::kernel(root);
    let at = Iri::parse("urn:plain:page:view:resource:urn:demo:readable").unwrap();
    let e = block_on(kernel.issue(Request::new(Verb::Source, at), &Capability::root()));
    // Without the option the name is an ordinary page name, which the host never bound.
    let e = e.map(|r| String::from_utf8_lossy(&r.bytes).into_owned());
    assert!(
        e.as_ref()
            .map(|p| !p.contains("Readable thing"))
            .unwrap_or(true),
        "{e:?}"
    );
}
