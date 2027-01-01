//! A form's 412, kept (ledger #5655): the person's values stay, what is stored now is shown
//! beside each field that differs, as text, and the form offers "Use mine" and "Start again".

mod common;

use std::sync::Arc;

use ikigai_core::{EndpointSpace, Exact, FnEndpoint, Invocation, ReprType, Representation};
use ikigai_ui::conflict::{self, kept};
use ikigai_ui::model::{self, Node, Value};

fn node(json: serde_json::Value) -> Node {
    serde_json::from_value(json).unwrap()
}

/// A settings form: a name, a size choice, a checkbox, a password, the version, and Save.
fn form() -> Node {
    node(serde_json::json!({
        "kind": "form",
        "properties": {"label": "Settings", "action": "/settings", "method": "post",
                       "resource": "urn:iki:demo:settings", "verb": "sink",
                       "description": "What this host is called."},
        "children": [
            {"kind": "field", "properties": {"label": "Name", "name": "name", "value": "Old",
                                             "description": "Shown in the title."}},
            {"kind": "choice", "properties": {"label": "Size", "name": "size", "value": "s"},
             "children": [
                {"kind": "option", "properties": {"label": "Small", "value": "s"}},
                {"kind": "option", "properties": {"label": "Large", "value": "l"}}]},
            {"kind": "field", "properties": {"label": "Public", "name": "public",
                                             "input": "checkbox", "value": "on"}},
            {"kind": "field", "properties": {"label": "Secret", "name": "secret",
                                             "input": "password"}},
            {"kind": "field", "properties": {"label": "Version", "name": "if-match",
                                             "input": "hidden", "value": "\"v1\""}},
            {"kind": "button", "properties": {"label": "Save"}}
        ]
    }))
}

fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
    p.iter()
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect()
}

fn mine() -> Vec<(String, String)> {
    pairs(&[
        ("name", "Mine"),
        ("size", "l"),
        ("secret", "hunter2"),
        ("if-match", "\"v1\""),
    ])
}

fn stored() -> Vec<(String, String)> {
    pairs(&[
        ("name", "Theirs"),
        ("size", "s"),
        ("public", "on"),
        ("secret", "the-stored-secret"),
        ("if-match", "\"v2\""),
        ("owner-only", "not for this viewer"),
    ])
}

fn text<'a>(n: &'a Node, p: &str) -> Option<&'a str> {
    match n.properties.get(p) {
        Some(Value::Text(t)) => Some(t),
        _ => None,
    }
}

fn child<'a>(form: &'a Node, name: &str) -> &'a Node {
    form.children
        .iter()
        .find(|c| text(c, "name") == Some(name))
        .unwrap_or_else(|| panic!("no {name}"))
}

/// Draw `n` through the html face, as the screen `kept`.
fn draw(n: &Node) -> String {
    let bytes = serde_json::to_vec(n).unwrap();
    let screen = FnEndpoint::new("kept-screen", move |_: &Invocation<'_>| {
        Ok(Representation::new(
            ReprType::new(model::MEDIA_TYPE),
            bytes.clone(),
        ))
    });
    let extra = EndpointSpace::new().bind(Exact::new("urn:iki:ui:screen:name:kept"), screen);
    let kernel = common::host_with(None, vec![Arc::new(extra)]);
    common::text(&kernel, "urn:iki:ui:html:screen:kept", &[])
}

#[test]
fn the_persons_values_are_kept() {
    let k = kept(&form(), &mine(), &stored(), "/settings").unwrap();
    assert_eq!(text(child(&k, "name"), "value"), Some("Mine"));
    assert_eq!(text(child(&k, "size"), "value"), Some("l"));
    // A checkbox is sent only when checked: not in `mine`, so not checked.
    assert!(!child(&k, "public")
        .hint
        .contains_key(ikigai_ui::lens::CHECKED));
    model::validate(&k).unwrap();
}

#[test]
fn what_is_stored_now_is_shown_beside_each_field_that_differs_as_text() {
    let k = kept(&form(), &mine(), &stored(), "/settings").unwrap();
    assert_eq!(
        text(child(&k, "name"), "description"),
        Some("Stored now: Theirs. Shown in the title.")
    );
    // A choice says the option's label, not its value.
    assert_eq!(
        text(child(&k, "size"), "description"),
        Some("Stored now: Small.")
    );
    assert_eq!(
        text(child(&k, "public"), "description"),
        Some("Stored now: checked.")
    );
    // A field the same as stored says nothing more.
    let same = kept(&form(), &pairs(&[("name", "Theirs")]), &stored(), "/s").unwrap();
    assert_eq!(
        text(child(&same, "name"), "description"),
        Some("Shown in the title.")
    );
    // An empty stored value is said in words.
    let empty = kept(&form(), &mine(), &pairs(&[("name", "")]), "/s").unwrap();
    assert_eq!(
        text(child(&empty, "name"), "description"),
        Some("Stored now: empty. Shown in the title.")
    );
    // And the person emptying a field keeps it empty.
    let cleared = kept(&form(), &pairs(&[]), &stored(), "/s").unwrap();
    assert_eq!(text(child(&cleared, "name"), "value"), None);
}

#[test]
fn use_mine_is_checked_against_the_version_stored_now() {
    let k = kept(&form(), &mine(), &stored(), "/settings").unwrap();
    assert_eq!(text(child(&k, "if-match"), "value"), Some("\"v2\""));
    assert_eq!(text(child(&k, "if-match"), "description"), None);
    // The form's own buttons are replaced: one submit, Use mine, then Start again.
    let kinds: Vec<(&str, Option<&str>)> = k
        .children
        .iter()
        .filter(|c| c.kind == "button" || c.kind == "link")
        .map(|c| (c.kind.as_str(), text(c, "label")))
        .collect();
    assert_eq!(
        kinds,
        [
            ("button", Some(conflict::USE_MINE)),
            ("link", Some(conflict::START_AGAIN))
        ]
    );
    assert_eq!(text(k.children.last().unwrap(), "href"), Some("/settings"));
    assert_eq!(text(&k, "description"), Some(conflict::KEPT));
    // Everything else about the form is the form's: it posts where it did.
    assert_eq!(text(&k, "action"), Some("/settings"));
    assert_eq!(text(&k, "resource"), Some("urn:iki:demo:settings"));
}

#[test]
fn a_password_is_never_sent_back_and_nothing_stored_is_shown() {
    let k = kept(&form(), &mine(), &stored(), "/settings").unwrap();
    let secret = child(&k, "secret");
    assert_eq!(text(secret, "value"), None);
    assert_eq!(text(secret, "description"), Some(conflict::ENTER_AGAIN));
    let json = serde_json::to_string(&k).unwrap();
    assert!(!json.contains("hunter2"), "{json}");
    assert!(!json.contains("the-stored-secret"), "{json}");
}

#[test]
fn a_stored_name_the_form_does_not_hold_is_never_shown() {
    let k = kept(&form(), &mine(), &stored(), "/settings").unwrap();
    let json = serde_json::to_string(&k).unwrap();
    assert!(!json.contains("owner-only"), "{json}");
    assert!(!json.contains("not for this viewer"), "{json}");
    // Nor a name the person sent that the form does not hold.
    let extra = kept(
        &form(),
        &pairs(&[("admin", "true")]),
        &stored(),
        "/settings",
    )
    .unwrap();
    assert!(!serde_json::to_string(&extra).unwrap().contains("admin"));
}

#[test]
fn a_fields_old_refusal_goes() {
    let mut f = form();
    f.children[0]
        .properties
        .insert("error".into(), Value::Text("Too short.".into()));
    let k = kept(&f, &mine(), &stored(), "/settings").unwrap();
    assert_eq!(text(child(&k, "name"), "error"), None);
}

#[test]
fn what_is_not_a_posted_form_is_refused() {
    let err = |r: Result<Node, ikigai_core::Error>| match r {
        Err(ikigai_core::Error::InvalidArgument { name, detail }) => {
            assert_eq!(name, "form");
            detail
        }
        other => panic!("not refused: {other:?}"),
    };
    let button = node(serde_json::json!({"kind": "button", "properties": {"label": "Go"}}));
    assert!(err(kept(&button, &mine(), &stored(), "/s")).contains("not a form"));
    let mut get = form();
    get.properties
        .insert("method".into(), Value::Text("get".into()));
    assert!(err(kept(&get, &mine(), &stored(), "/s")).contains("posts"));
    let mut none = form();
    none.properties.remove("method");
    err(kept(&none, &mine(), &stored(), "/s"));
}

#[test]
fn start_again_must_stay_on_the_pages_origin() {
    for again in [
        "https://elsewhere.example/settings",
        "//elsewhere.example/settings",
        "/\\elsewhere.example",
        "settings",
        "",
        "/set tings",
        "javascript:alert(1)",
    ] {
        assert!(
            kept(&form(), &mine(), &stored(), again).is_err(),
            "{again:?} was accepted"
        );
    }
    assert!(kept(&form(), &mine(), &stored(), "/settings?tab=2").is_ok());
}

#[test]
fn the_kept_form_draws_as_the_same_form_with_its_text() {
    let before = draw(&form());
    let after = draw(&kept(&form(), &mine(), &stored(), "/settings").unwrap());
    // Same form id and the same field ids, so the shell swaps it in the sent form's place.
    assert!(
        before.starts_with("<form id=\"ui-n\" class=\"ui-form\""),
        "{before}"
    );
    assert!(
        after.starts_with("<form id=\"ui-n\" class=\"ui-form\""),
        "{after}"
    );
    assert!(after.contains("data-ui-form"), "{after}");
    for needle in [
        "<input id=\"ui-n.0\" name=\"name\" type=\"text\" value=\"Mine\"",
        // The stored text is the field's description, which the field points at.
        "aria-describedby=\"ui-n.0-description ui-n.0-error\"",
        "<p class=\"ui-hint\" id=\"ui-n.0-description\">Stored now: Theirs. Shown in the title.</p>",
        "<option value=\"l\" selected>Large</option>",
        "<p class=\"ui-hint\" id=\"ui-n.1-description\">Stored now: Small.</p>",
        "<input type=\"hidden\" name=\"if-match\" value=\"&quot;v2&quot;\">",
        "<button type=\"submit\" name=\"\" value=\"\">Use mine</button>",
        "<a href=\"/settings\">Start again</a>",
    ] {
        assert!(after.contains(needle), "missing {needle} in {after}");
    }
    assert!(
        after.contains(&format!(
            "<p class=\"ui-hint\">{}</p>",
            conflict::KEPT.replace('"', "&quot;").replace('\'', "&#39;")
        )),
        "{after}"
    );
    assert!(!after.contains("hunter2") && !after.contains("the-stored-secret"));
}

#[test]
fn stored_text_is_text_never_markup() {
    let k = kept(
        &form(),
        &pairs(&[("name", "<b>mine</b>")]),
        &pairs(&[("name", "<script>x</script>")]),
        "/settings",
    )
    .unwrap();
    let html = draw(&k);
    assert!(!html.contains("<script>x"), "{html}");
    assert!(
        html.contains("Stored now: &lt;script&gt;x&lt;/script&gt;."),
        "{html}"
    );
    assert!(html.contains("value=\"&lt;b&gt;mine&lt;/b&gt;\""), "{html}");
}

#[test]
fn the_shell_swaps_a_kept_412_in_and_says_it_once() {
    let shell = include_str!("../assets/shell.js");
    let at = shell
        .find("// ---- 2b. a form's 412, kept")
        .expect("the section");
    let section = &shell[at..shell[at..].find("// ---- 5.").unwrap() + at];
    for needle in [
        // Only a 412, only a ui form, only the form of its own id.
        "d.xhr.status !== 412",
        "elt.matches(\"form[data-ui-form]\")",
        "doc.getElementById(elt.id)",
        "form.matches(\"form[data-ui-form]\")",
        "d.selectOverride = \"#\"",
        // Swapped, not said as a refusal.
        "d.shouldSwap = true;",
        "d.isError = false;",
        // Said once, politely, in #status; focus on the first field.
        "status(squash(hint.textContent), false);",
        "focusOn(field)",
    ] {
        assert!(section.contains(needle), "missing {needle}");
    }
    // Nothing from the answer is written as markup by the shell itself.
    assert!(!section.contains("innerHTML"));
}
