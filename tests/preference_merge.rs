//! Decision 27 of `docs/design/accessibility-preferences.md` (ledger #5284): saving one
//! preference changes only that one. A Sink sets the names in its body and leaves every other
//! stored name as it is; an empty value removes that name; a body naming nothing changes
//! nothing and says so; one bad name or value writes nothing; the read and the write are one
//! step. Rule 6 (a stored name this version does not know is kept) is in `tests/config.rs`,
//! `a_save_keeps_a_stored_name_this_host_does_not_know`, where a host offering configs is at
//! hand; the served form's tests are in `demo/tests/door.rs`.
mod common;

use std::sync::{Arc, Barrier};

use futures::executor::block_on;
use ikigai_core::{
    ArgRef, Capability, EndpointSpace, Error, Iri, Kernel, Representation, Request, UriTemplate,
    Verb,
};
use ikigai_ui::preference::{self, Pairs, Preferences};

const ALICE: &str = "urn:person:alice";

fn host(prefs: &Preferences) -> Kernel {
    let space = EndpointSpace::new().bind(
        UriTemplate::parse(format!("{}{{p}}", preference::PREFIX)).unwrap(),
        prefs.endpoint(),
    );
    common::host_with(None, vec![Arc::new(space)])
}

fn alice() -> Capability {
    Capability::scoped(["urn:cap:demo:ui"])
        .with_principal(ALICE)
        .unwrap()
}

fn issue(kernel: &Kernel, req: Request) -> Result<Representation, Error> {
    block_on(kernel.issue(req, &alice()))
}

fn target() -> Iri {
    Iri::parse(preference::name(ALICE).unwrap()).unwrap()
}

/// A Sink of `body` as `content_type` (`None`: `name value` lines), answering its sentence.
fn sink_as(kernel: &Kernel, body: &str, content_type: Option<&str>) -> Result<String, Error> {
    let mut r = Request::new(Verb::Sink, target())
        .with_arg("content", ArgRef::Inline(body.as_bytes().to_vec()));
    if let Some(t) = content_type {
        r = r.with_arg("content-type", ArgRef::Inline(t.as_bytes().to_vec()));
    }
    issue(kernel, r).map(|got| String::from_utf8(got.bytes.to_vec()).unwrap())
}

fn sink(kernel: &Kernel, body: &str) -> Result<String, Error> {
    sink_as(kernel, body, None)
}

fn form(kernel: &Kernel, body: &str) -> Result<String, Error> {
    sink_as(kernel, body, Some(preference::FORM))
}

fn pairs(items: &[(&str, &str)]) -> Pairs {
    items
        .iter()
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect()
}

const SAVED: &str = "Your preferences are saved.";

#[test]
fn rule_1_a_save_sets_only_the_names_in_its_body() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, "motion reduce\ntext-scale 150\nprofile calm").unwrap();
    // A client that sends only a theme keeps everything else the person chose.
    let said = sink(&kernel, "theme high-contrast").unwrap();
    assert!(said.contains(SAVED), "{said}");
    assert_eq!(
        prefs.of(ALICE),
        pairs(&[
            ("motion", "reduce"),
            ("profile", "calm"),
            ("text-scale", "150"),
            ("theme", "high-contrast"),
        ])
    );
    // A form body naming one setting changes that one alone.
    form(&kernel, "spacing=wide&=").unwrap();
    // A name given a new value is changed, the rest kept.
    form(&kernel, "motion=auto").unwrap();
    assert_eq!(
        prefs.of(ALICE),
        pairs(&[
            ("motion", "auto"),
            ("profile", "calm"),
            ("spacing", "wide"),
            ("text-scale", "150"),
            ("theme", "high-contrast"),
        ])
    );
}

#[test]
fn rule_2_an_empty_value_removes_that_name_alone() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, "motion reduce\nspacing wide").unwrap();
    // "No preference" on the form sends the empty value.
    form(&kernel, "motion=").unwrap();
    assert_eq!(prefs.of(ALICE), pairs(&[("spacing", "wide")]));
    // In lines, a name with no value.
    sink(&kernel, "spacing").unwrap();
    assert!(prefs.of(ALICE).is_empty());
    // Removing the last name leaves nothing stored: Exists says so.
    assert!(issue(&kernel, Request::new(Verb::Exists, target())).is_err());
    // Removing a name never stated is no error.
    form(&kernel, "theme=").unwrap();
    assert!(prefs.of(ALICE).is_empty());
}

#[test]
fn rule_3_a_body_naming_nothing_changes_nothing_and_says_so() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, "motion reduce").unwrap();
    for (body, media) in [
        ("", None),
        ("\n\n", None),
        ("", Some(preference::FORM)),
        ("=", Some(preference::FORM)),
    ] {
        let said = sink_as(&kernel, body, media).unwrap();
        assert!(
            said.contains("Nothing was changed: no preference was named."),
            "{body:?}: {said}"
        );
        assert!(!said.contains(SAVED), "{said}");
        assert_eq!(prefs.of(ALICE), pairs(&[("motion", "reduce")]), "{body:?}");
    }
    // A Delete still clears the whole set.
    issue(&kernel, Request::new(Verb::Delete, target())).unwrap();
    assert!(prefs.of(ALICE).is_empty());
}

#[test]
fn rule_4_one_bad_name_or_value_writes_nothing_and_quotes_nothing() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    sink(&kernel, "motion reduce\ntheme dark").unwrap();
    let before = prefs.of(ALICE);
    for (body, media) in [
        ("spacing wide\nzqxname reduce", None),
        ("spacing wide\nmotion zqxvalue", None),
        ("spacing=wide&zqxname=reduce", Some(preference::FORM)),
        ("spacing=wide&motion=zqxvalue", Some(preference::FORM)),
        ("spacing=wide&spacing=zqxvalue", Some(preference::FORM)),
        ("spacing wide\nconfig zqxvalue", None),
    ] {
        let err = sink_as(&kernel, body, media).unwrap_err();
        assert!(
            matches!(err, Error::InvalidArgument { .. }),
            "{body:?}: {err:?}"
        );
        for shown in [format!("{err}"), format!("{err:?}")] {
            assert!(!shown.contains("zqx"), "{body:?} quoted: {shown}");
            assert!(!shown.contains("wide"), "{body:?} quoted: {shown}");
        }
        assert_eq!(prefs.of(ALICE), before, "{body:?} wrote");
    }
}

/// Two saves naming different settings, sent at once, both land: the read of the stored set
/// and the write of the merged one are one step under the store's lock.
#[test]
fn rule_5_two_saves_at_once_both_land() {
    let prefs = Preferences::new();
    let kernel = host(&prefs);
    for round in 0..200 {
        issue(&kernel, Request::new(Verb::Delete, target())).unwrap();
        let gate = Barrier::new(2);
        std::thread::scope(|s| {
            for body in ["motion reduce", "spacing wide"] {
                let (kernel, gate) = (&kernel, &gate);
                s.spawn(move || {
                    gate.wait();
                    sink(kernel, body).unwrap();
                });
            }
        });
        assert_eq!(
            prefs.of(ALICE),
            pairs(&[("motion", "reduce"), ("spacing", "wide")]),
            "round {round}"
        );
    }
}

/// A body written by an older client that sends every name (the preferences form always does)
/// stores exactly what a replace stored: the body's nonempty pairs, whatever was there before.
#[test]
fn a_body_naming_every_name_stores_what_a_replace_stored() {
    let names: Vec<&str> = preference::settable_names().collect();
    let befores = [
        "",
        "motion reduce",
        "motion reduce\ntext-scale 200\nspacing wide\ntarget-size large\ntheme dark\nprofile calm",
    ];
    let bodies = [
        names
            .iter()
            .map(|n| format!("{n}="))
            .collect::<Vec<_>>()
            .join("&"),
        names
            .iter()
            .map(|n| match *n {
                "motion" => "motion=auto".to_string(),
                "theme" => "theme=high-contrast".to_string(),
                other => format!("{other}="),
            })
            .collect::<Vec<_>>()
            .join("&"),
        names
            .iter()
            .map(|n| format!("{n}={}", preference::choices(n)[0]))
            .collect::<Vec<_>>()
            .join("&")
            + "&=",
    ];
    for before in befores {
        for body in &bodies {
            let prefs = Preferences::new();
            let kernel = host(&prefs);
            if !before.is_empty() {
                sink(&kernel, before).unwrap();
            }
            form(&kernel, body).unwrap();
            // What the replace stored: the body's nonempty pairs, nothing else.
            let replaced: Pairs = body
                .split('&')
                .filter_map(|f| f.split_once('='))
                .filter(|(n, v)| !n.is_empty() && !v.is_empty())
                .map(|(n, v)| (n.to_string(), v.to_string()))
                .collect();
            assert_eq!(prefs.of(ALICE), replaced, "{before:?} then {body:?}");
        }
    }
}
