//! One declaration to draw, update and check a form.
mod common;
#[path = "common/planned.rs"]
mod planned;

use futures::executor::block_on;
use ikigai_core::{
    ArgRef, Capability, Error, Iri, Kernel, ReprType, Representation, Request, Verb,
};
use ikigai_ui::{
    form::{Control, Field, Options},
    model, sexpr,
};
use planned::*;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn host(
    fields: &'static [Field<'static>],
    keys: Representation,
    reads: Arc<AtomicUsize>,
) -> Kernel {
    host_at(fields, keys, reads, "n")
}

fn fixture() -> Kernel {
    host(FIELDS, json_rep(["backup_1", "work-key"]), Arc::default())
}

const VALID: &str = "source=public&rights.add=on&rights.read=on&kind=folder&directory=%2Ftmp\
                     &tags=red%2Cblue%0D%0A%0D%0Ared%0Ared&key=backup_1";

#[test]
fn a_script_free_update_only_draws_active_fields_and_preserves_the_draft() {
    let reads = Arc::new(AtomicUsize::new(0));
    let k = host(FIELDS, json_rep(["backup_1"]), reads.clone());
    let screen = common::source(&k, SCREEN).unwrap();
    let words = sexpr::print(&model::parse(&screen.bytes).unwrap()).unwrap();
    assert!(words.contains("Public <data>") && words.contains("Choose a secret name."));
    let html = common::text(&k, HTML, &[]);
    for fragment in [
        "method=\"post\"",
        "action=\"/resolution/iri/urn%3Atest%3Aedit\"",
        "<select",
        "Public &lt;data&gt;",
        "Choose an option, then select Update fields.",
        "name=\"_action\" value=\"update\">Update fields",
        "<textarea",
        "Enter one value per line.",
        ">Secret name</label> <select",
    ] {
        assert!(html.contains(fragment), "missing {fragment} in {html}");
    }
    assert!(!html.contains("Directory") && !html.contains("Socket"));
    assert_eq!(reads.load(Ordering::SeqCst), 0);
    let update = post(&k, &format!("_action=update&{VALID}")).unwrap();
    assert_eq!(update.expiry, ikigai_core::Expiry::Always);
    let html = String::from_utf8(update.bytes).unwrap();
    for fragment in [
        ">Directory</label>",
        "value=\"public\" selected",
        "Read files",
        "Add files",
        "name=\"rights.read\" type=\"checkbox\" value=\"on\" checked",
        "red,blue\nred\nred</textarea>",
        "value=\"backup_1\" selected",
    ] {
        assert!(html.contains(fragment), "missing {fragment} in {html}");
    }
    assert!(!html.contains("Socket"));
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    let changed = "_action=update&kind=machine&directory=old&source=archive&rights.add=on\
                   &tags=%3C%2Ftextarea%3E%3Cscript%3E";
    let html = String::from_utf8(post(&k, changed).unwrap().bytes).unwrap();
    assert!(html.contains(">Socket</label>") && html.contains("restore"));
    assert!(!html.contains(">Directory</label>") && !html.contains("Add files"));
    assert!(html.contains("&lt;/textarea&gt;&lt;script&gt;") && !html.contains("<script>"));
}

#[test]
fn lists_keep_values_in_order_and_a_secret_is_only_a_name() {
    let k = fixture();
    let result = post(&k, &format!("{VALID}&_action=submit")).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&result.bytes).unwrap(),
        json!({
            "source":"public","kind":"folder","directory":"/tmp","tags":["red,blue","red","red"],
            "rights":["read","add"],"key":{"name":"backup_1"}
        })
    );
    let result = post(
        &k,
        "source=public&kind=machine&socket=abc&rights.add=true&rights.read=false&key=work-key",
    )
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&result.bytes).unwrap(),
        json!({
            "source":"public","kind":"machine","socket":"abc","tags":[],"rights":["add"],"key":{"name":"work-key"}
        })
    );
}

#[test]
fn stale_forged_duplicate_hidden_and_missing_answers_are_refused() {
    let k = fixture();
    for body in [
        VALID.replace("public", "archive"),
        VALID.replace("backup_1", "pasted-value%ZZ"),
        VALID.replace("rights.add=on", "rights.remove=on"),
        VALID.replace("rights.add=on", "rights.add=bad"),
        VALID.replace("rights.add=on&rights.read=on&", ""),
        VALID.replace("kind=folder", "kind=hidden"),
        VALID.replace("directory=%2Ftmp", "directory="),
        format!("{VALID}&socket=hidden"),
        format!("{VALID}&bogus=x"),
        format!("{VALID}&key=work-key"),
        format!("{VALID}&_action=no"),
        VALID.replace("backup_1", "pasted-value"),
        "_action=update&key=pasted-value".into(),
    ] {
        let e = post(&k, &body).unwrap_err();
        assert!(matches!(e, Error::InvalidArgument { .. }), "{e}");
        assert!(!e.to_string().contains("pasted-value"));
    }
}

#[test]
fn the_viewers_grant_is_checked_on_read_and_again_on_submission() {
    let k = fixture();
    let allowed = Capability::scoped([READ]);
    let denied = Capability::scoped(["urn:cap:test:other"]);
    for request in [
        Request::new(Verb::Source, Iri::parse(HTML).unwrap()),
        Request::new(Verb::Sink, Iri::parse(EDIT).unwrap())
            .with_arg("content", ArgRef::Inline(VALID.as_bytes().to_vec())),
    ] {
        block_on(k.issue(request.clone(), &allowed)).unwrap();
        let e = block_on(k.issue(request, &denied)).unwrap_err();
        assert!(matches!(e, Error::Denied(_)), "{e}");
    }
}

#[test]
fn a_forged_parent_does_not_reach_the_dependent_resource() {
    let reads = Arc::new(AtomicUsize::new(0));
    let k = host(FIELDS, json_rep(["valid"]), reads.clone());
    for body in ["source=forged", "_action=update&source=forged"] {
        assert!(post(&k, body).is_err());
    }
    assert_eq!(reads.load(Ordering::SeqCst), 0);
}

#[test]
fn malformed_or_value_bearing_catalogs_never_reach_the_form_or_errors() {
    for rep in [
        json_rep(json!([{"label":"ok","value":"sensitive"}])),
        json_rep(json!([{"name":"ok","secret":"sensitive"}])),
        json_rep(["name=sensitive"]),
        json_rep(["name", "name"]),
        json_rep([""]),
        json_rep((0..257).map(|n| format!("name{n}")).collect::<Vec<_>>()),
        Representation::new(ReprType::new("text/plain"), br#"["sensitive"]"#.to_vec()),
        Representation::new(
            ReprType::new("application/json"),
            b"malformed sensitive".to_vec(),
        ),
        Representation::new(
            ReprType::new("application/json"),
            vec![b' '; model::MAX_BYTES + 1],
        ),
    ] {
        let k = host(FIELDS, rep, Arc::default());
        let e = common::source(&k, SCREEN).unwrap_err();
        assert!(matches!(e, Error::InvalidArgument { .. }), "{e}");
        assert!(!e.to_string().contains("sensitive"));
    }
}

#[test]
fn ambiguous_declarations_and_dependencies_are_refused() {
    const BAD: &[&[Field<'_>]] = &[
        &[FIELDS[0], FIELDS[0]],
        &[FIELDS[1]],
        &[
            FIELDS[2],
            Field {
                when: Some(("kind", "other")),
                ..FIELDS[3]
            },
        ],
        &[Field {
            control: Control::Choice(Options::Fixed(&[("a\nb", "A")])),
            ..FIELDS[2]
        }],
        &[FIELDS[3], FIELDS[2]],
        &[Field {
            name: "_action",
            ..FIELDS[0]
        }],
        &[Field {
            name: "as",
            ..FIELDS[0]
        }],
        &[Field {
            name: "a.b",
            ..FIELDS[0]
        }],
        &[Field {
            label: "",
            ..FIELDS[0]
        }],
        &[Field {
            control: Control::Choice(Options::Fixed(&[("a", "A"), ("a", "B")])),
            ..FIELDS[0]
        }],
        &[Field {
            control: Control::Choice(Options::Fixed(&[("a", " ")])),
            ..FIELDS[0]
        }],
    ];
    for fields in BAD {
        let k = host(fields, json_rep(["key"]), Arc::default());
        assert!(matches!(
            common::source(&k, SCREEN),
            Err(Error::InvalidArgument { .. })
        ));
    }
}

#[test]
fn a_dependent_select_resets_a_stale_draft_but_refuses_the_same_write() {
    const FIELDS_WITH_SELECT: &[Field<'_>] = &[
        FIELDS[0],
        Field {
            control: Control::Choice(Options::ForChoice {
                resource: RIGHTS,
                choice: "source",
            }),
            ..FIELDS[1]
        },
    ];
    let k = host(
        FIELDS_WITH_SELECT,
        json_rep(Vec::<String>::new()),
        Arc::default(),
    );
    let ready = post(&k, "source=public&rights=read").unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&ready.bytes).unwrap(),
        json!({"source":"public","rights":"read"})
    );
    let draft = post(&k, "_action=update&source=archive&rights=read").unwrap();
    let html = String::from_utf8(draft.bytes).unwrap();
    assert!(html.contains("restore") && !html.contains("Read files"));
    assert!(post(&k, "source=archive&rights=read").is_err());
}

#[test]
fn inactive_catalogs_are_never_read_and_required_lists_cannot_be_blank() {
    const CONDITIONAL: &[Field<'_>] = &[
        FIELDS[2],
        Field {
            when: Some(("kind", "machine")),
            ..FIELDS[6]
        },
        Field {
            required: true,
            ..FIELDS[5]
        },
    ];
    let k = host(CONDITIONAL, json_rep(["invalid=name"]), Arc::default());
    common::source(&k, SCREEN).unwrap();
    post(&k, "kind=folder&tags=one").unwrap();
    for body in [
        "kind=folder&tags=%0A+",
        "kind=folder&tags=one&key=hidden",
        "kind=machine&tags=one",
    ] {
        assert!(post(&k, body).is_err());
    }
}

#[test]
fn an_empty_catalog_says_so_and_never_becomes_a_free_text_field() {
    const SIMPLE: &[Field<'_>] = &[FIELDS[6]];
    let k = host(SIMPLE, json_rep(Vec::<String>::new()), Arc::default());
    let html = common::text(&k, HTML, &[]);
    assert!(html.contains("No options available") && !html.contains("<input"));
    assert!(!html.contains("Update fields"));
    assert!(post(&k, "key=unlisted").is_err());
    assert!(post(&k, "_action=update").is_err());
}

#[tokio::test(flavor = "current_thread")]
async fn a_browser_post_through_the_door_updates_then_submits_the_form() {
    use ikigai_web::{fixed_cap, EdgeConfig, Route, RouteTable};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let k = fixture();
    let page = common::text(&k, HTML, &[]);
    let target = common::attribute(&page, "action");
    let config = EdgeConfig {
        routes: RouteTable::new(vec![Route {
            pattern: "/resolution/iri/{+iri}".into(),
            iri_template: "{+iri}".into(),
            redirect: None,
            cap: None,
            cors: None,
            csp: None,
        }]),
        ..EdgeConfig::default()
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(ikigai_web::serve_with_listener(
        Arc::new(k),
        fixed_cap(vec![READ.into()]),
        listener,
        config,
    ));
    let send = |body: String| async move {
        let request = format!("POST {target} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply
    };
    let update = send("source=public&kind=folder&tags=&key=&_action=update".into()).await;
    assert!(
        update.starts_with("HTTP/1.1 200")
            && update.contains("Read files")
            && update.contains("Directory"),
        "{update}"
    );
    let sent = send(format!("{VALID}&_action=submit")).await;
    assert!(
        sent.starts_with("HTTP/1.1 200") && sent.contains(r#""rights":["read","add"]"#),
        "{sent}"
    );
    for body in [
        VALID.replace("backup_1", "pasted-value"),
        VALID.replace("%2Ftmp", "pasted-value%0Aline"),
        VALID.replace("%2Ftmp", "pasted-value%00"),
        VALID.replace("red%2Cblue", "pasted-value%00"),
    ] {
        let refused = send(body).await;
        assert!(
            refused.starts_with("HTTP/1.1 400") && !refused.contains("pasted-value"),
            "{refused}"
        );
    }
}

#[test]
fn second_form_keeps_its_position() {
    let k = two_forms();
    let initial = common::text(&k, HTML, &[]);
    let draft = String::from_utf8(post(&k, "_action=update&kind=folder").unwrap().bytes).unwrap();
    for html in [initial, draft] {
        assert!(html.contains(r#"<form id="ui-n.1""#));
        assert!(html.contains(r#"for="ui-n.1.0""#));
    }
}

#[test]
fn missing_dependent_answer_names_the_next_step_and_label() {
    let error = post(&fixture(), &VALID.replace("kind=folder", "kind=machine")).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Select Update fields, then fill in Socket."),
        "{error}"
    );
}

#[test]
fn malformed_text_and_lines_are_not_echoed_or_accepted() {
    let k = fixture();
    for (field, bad) in [
        ("directory", "%0A"),
        ("directory", "%0D"),
        ("directory", "%00"),
        ("tags", "%00"),
    ] {
        for action in ["update", "submit"] {
            let body = VALID.replace(&format!("{field}="), &format!("{field}=private{bad}"));
            let error = post(&k, &format!("{body}&_action={action}")).unwrap_err();
            assert!(matches!(&error, Error::InvalidArgument {name,..} if name == field));
            assert!(!error.to_string().contains("private"));
        }
    }
}

#[test]
fn draft_positions_are_canonical_screen_paths() {
    for at in ["", "ui-n.1", "n.", "n.01", "n.+1", "n.1:child", "n.1?x"] {
        let k = host_at(FIELDS, json_rep(["key"]), Arc::default(), at);
        assert!(
            matches!(post(&k, "_action=update"), Err(Error::InvalidArgument { name, .. }) if name == "at"),
            "{at}"
        );
    }
    let k = host_at(FIELDS, json_rep(["key"]), Arc::default(), "n.2.r.3");
    let draft = String::from_utf8(post(&k, "_action=update").unwrap().bytes).unwrap();
    assert!(draft.contains(r#"<form id="ui-n.2.r.3""#));
}
