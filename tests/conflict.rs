//! A form's 412, kept (ledger #5655): the person's values stay, what is stored now is shown
//! beside each field that differs, as text, and the form offers "Use my version" and "Start again".

mod common;

use std::sync::Arc;

use ikigai_core::{EndpointSpace, Exact, FnEndpoint, Invocation, ReprType, Representation};
use ikigai_ui::conflict::{self, kept, Version};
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

/// `kept` with the version in the hidden field `if-match` and the default first sentence.
fn keep(
    form: &Node,
    mine: &[(String, String)],
    stored: &[(String, String)],
    again: &str,
) -> Result<Node, ikigai_core::Error> {
    kept(form, mine, stored, Version::Field("if-match"), again, None)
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
    let k = keep(&form(), &mine(), &stored(), "/settings").unwrap();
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
    let k = keep(&form(), &mine(), &stored(), "/settings").unwrap();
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
    let same = keep(&form(), &pairs(&[("name", "Theirs")]), &stored(), "/s").unwrap();
    assert_eq!(
        text(child(&same, "name"), "description"),
        Some("Shown in the title.")
    );
    // An empty stored value is said in words.
    let empty = keep(
        &form(),
        &mine(),
        &pairs(&[("name", ""), ("if-match", "v2")]),
        "/s",
    )
    .unwrap();
    assert_eq!(
        text(child(&empty, "name"), "description"),
        Some("Stored now: empty. Shown in the title.")
    );
    // And the person emptying a field keeps it empty.
    let cleared = keep(&form(), &pairs(&[]), &stored(), "/s").unwrap();
    assert_eq!(text(child(&cleared, "name"), "value"), None);
}

#[test]
fn use_mine_is_checked_against_the_version_stored_now() {
    let k = keep(&form(), &mine(), &stored(), "/settings").unwrap();
    assert_eq!(text(child(&k, "if-match"), "value"), Some("\"v2\""));
    assert_eq!(text(child(&k, "if-match"), "description"), None);
    // The form's own buttons are replaced: one submit, Use my version, then Start again.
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
    let k = keep(&form(), &mine(), &stored(), "/settings").unwrap();
    let secret = child(&k, "secret");
    assert_eq!(text(secret, "value"), None);
    assert_eq!(text(secret, "description"), Some(conflict::ENTER_AGAIN));
    let json = serde_json::to_string(&k).unwrap();
    assert!(!json.contains("hunter2"), "{json}");
    assert!(!json.contains("the-stored-secret"), "{json}");
}

#[test]
fn a_stored_name_the_form_does_not_hold_is_never_shown() {
    let k = keep(&form(), &mine(), &stored(), "/settings").unwrap();
    let json = serde_json::to_string(&k).unwrap();
    assert!(!json.contains("owner-only"), "{json}");
    assert!(!json.contains("not for this viewer"), "{json}");
    // Nor a name the person sent that the form does not hold.
    let extra = keep(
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
    let k = keep(&f, &mine(), &stored(), "/settings").unwrap();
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
    assert!(err(keep(&button, &mine(), &stored(), "/s")).contains("not a form"));
    let mut get = form();
    get.properties
        .insert("method".into(), Value::Text("get".into()));
    assert!(err(keep(&get, &mine(), &stored(), "/s")).contains("posts"));
    let mut none = form();
    none.properties.remove("method");
    err(keep(&none, &mine(), &stored(), "/s"));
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
            keep(&form(), &mine(), &stored(), again).is_err(),
            "{again:?} was accepted"
        );
    }
    assert!(keep(&form(), &mine(), &stored(), "/settings?tab=2").is_ok());
}

#[test]
fn the_kept_form_draws_as_the_same_form_with_its_text() {
    let before = draw(&form());
    let after = draw(&keep(&form(), &mine(), &stored(), "/settings").unwrap());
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
        "<button type=\"submit\" name=\"\" value=\"\">Use my version</button>",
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
    let k = keep(
        &form(),
        &pairs(&[("name", "<b>mine</b>")]),
        &pairs(&[("name", "<script>x</script>"), ("if-match", "v2")]),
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
        // htmx is handed the one form, into the sent form, with no title.
        "d.serverResponse = form.outerHTML;",
        "d.target = elt;",
        "d.ignoreTitle = true;",
        "d.swapOverride = \"outerHTML\";",
        "s.remove();",
        "\"hx-swap-oob\"",
        // Swapped, not said as a refusal.
        "d.shouldSwap = true;",
        "d.isError = false;",
        // Said once, politely, in #status; focus on the first field.
        "status(squash(hint.textContent), false, true);",
        "focusOn(field)",
    ] {
        assert!(section.contains(needle), "missing {needle}");
    }
    // Nothing from the answer is written as markup by the shell itself.
    assert!(!section.contains("innerHTML"));
}

fn refused(r: Result<Node, ikigai_core::Error>) -> String {
    match r {
        Err(ikigai_core::Error::InvalidArgument { name, detail }) => {
            assert_eq!(name, "form");
            detail
        }
        other => panic!("not refused: {other:?}"),
    }
}

fn post(children: serde_json::Value) -> Node {
    node(serde_json::json!({
        "kind": "form",
        "properties": {"label": "Post", "action": "/post", "method": "post"},
        "children": children
    }))
}

fn nth<'a>(form: &'a Node, name: &str, at: usize) -> &'a Node {
    form.children
        .iter()
        .filter(|c| text(c, "name") == Some(name))
        .nth(at)
        .unwrap_or_else(|| panic!("no {name} {at}"))
}

fn checked(n: &Node) -> bool {
    n.hint.contains_key(ikigai_ui::lens::CHECKED)
}

#[test]
fn checkboxes_of_one_name_are_matched_by_value_sent_and_stored() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Red", "name": "tag", "input": "checkbox", "value": "red"}},
        {"kind": "field", "properties": {"label": "Green", "name": "tag", "input": "checkbox", "value": "green"}},
        {"kind": "field", "properties": {"label": "Blue", "name": "tag", "input": "checkbox", "value": "blue"}}
    ]));
    let k = kept(
        &f,
        &pairs(&[("tag", "green")]),
        &pairs(&[("tag", "red"), ("tag", "green")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    let state: Vec<bool> = (0..3).map(|i| checked(nth(&k, "tag", i))).collect();
    assert_eq!(state, [false, true, false]);
    assert_eq!(
        text(nth(&k, "tag", 0), "description"),
        Some("Stored now: checked.")
    );
    assert_eq!(text(nth(&k, "tag", 1), "description"), None);
    assert_eq!(text(nth(&k, "tag", 2), "description"), None);
}

#[test]
fn text_fields_of_one_name_are_matched_in_the_order_sent_and_stored() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "First line", "name": "line"}},
        {"kind": "field", "properties": {"label": "Second line", "name": "line"}}
    ]));
    let k = kept(
        &f,
        &pairs(&[("line", "one"), ("line", "two")]),
        &pairs(&[("line", "one"), ("line", "2")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    assert_eq!(text(nth(&k, "line", 0), "value"), Some("one"));
    assert_eq!(text(nth(&k, "line", 1), "value"), Some("two"));
    assert_eq!(text(nth(&k, "line", 0), "description"), None);
    assert_eq!(
        text(nth(&k, "line", 1), "description"),
        Some("Stored now: 2.")
    );
}

#[test]
fn a_write_only_field_is_a_password_typed_or_stored() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Token", "name": "token", "resource": "urn:iki:demo:token"}},
        {"kind": "field", "properties": {"label": "Pin", "name": "pin", "input": "Password"}}
    ]));
    let k = kept(
        &f,
        &pairs(&[("token", "typed-token"), ("pin", "1234")]),
        &pairs(&[("token", "stored-token"), ("pin", "9999")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    for name in ["token", "pin"] {
        assert_eq!(text(child(&k, name), "value"), None);
        assert_eq!(
            text(child(&k, name), "description"),
            Some(conflict::ENTER_AGAIN)
        );
    }
    let json = serde_json::to_string(&k).unwrap();
    for secret in ["typed-token", "stored-token", "1234", "9999"] {
        assert!(!json.contains(secret), "{json}");
    }
    // Left empty, a stored value is not shown either.
    let empty = kept(
        &f,
        &pairs(&[]),
        &pairs(&[("token", "stored-token")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    assert!(!serde_json::to_string(&empty)
        .unwrap()
        .contains("stored-token"));
}

#[test]
fn only_the_named_version_field_takes_the_stored_value() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Title", "name": "title"}},
        {"kind": "field", "properties": {"label": "Parent", "name": "parent", "input": "hidden", "value": "/a"}},
        {"kind": "field", "properties": {"label": "Version", "name": "v", "input": "HIDDEN", "value": "1"}}
    ]));
    let sent = pairs(&[("title", "x"), ("parent", "/a"), ("v", "1")]);
    let k = kept(
        &f,
        &sent,
        &pairs(&[("parent", "/a"), ("v", "2")]),
        Version::Field("v"),
        "/post",
        None,
    )
    .unwrap();
    assert_eq!(text(child(&k, "v"), "value"), Some("2"));
    assert_eq!(text(child(&k, "parent"), "value"), Some("/a"));
    // A hidden field stored differently is refused, by name.
    let moved = refused(kept(
        &f,
        &sent,
        &pairs(&[("parent", "/b"), ("v", "2")]),
        Version::Field("v"),
        "/post",
        None,
    ));
    assert!(moved.contains("`parent`"), "{moved}");
    // The version field missing from the form or from what is stored.
    let missing = refused(kept(
        &f,
        &sent,
        &pairs(&[("v", "2")]),
        Version::Field("etag"),
        "/post",
        None,
    ));
    assert!(
        missing.contains("`etag`") && missing.contains("not in the form"),
        "{missing}"
    );
    let unstored = refused(kept(
        &f,
        &sent,
        &pairs(&[("parent", "/a")]),
        Version::Field("v"),
        "/post",
        None,
    ));
    assert!(unstored.contains("no stored value"), "{unstored}");
    // With the version in a header, every hidden field keeps what was sent.
    let header = kept(
        &f,
        &sent,
        &pairs(&[("parent", "/a")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    assert_eq!(text(child(&header, "v"), "value"), Some("1"));
    let header_moved = refused(kept(
        &f,
        &sent,
        &pairs(&[("v", "2")]),
        Version::Header,
        "/post",
        None,
    ));
    assert!(header_moved.contains("`v`"), "{header_moved}");
}

#[test]
fn the_words_are_the_designs_and_the_first_sentence_is_the_hosts() {
    assert_eq!(conflict::USE_MINE, "Use my version");
    assert_eq!(conflict::START_AGAIN, "Start again");
    assert_eq!(
        conflict::KEPT,
        "This changed after you opened the page. Your changes are not saved. They are still in \
         this form, and each field that differs shows what is stored now."
    );
    assert_eq!(
        conflict::KEPT,
        format!("{} {}", conflict::CHANGED, conflict::NOT_SAVED)
    );
    let own = "calendar.toml was changed on disk at 10:41, after this page was opened.";
    let k = kept(
        &form(),
        &mine(),
        &stored(),
        Version::Field("if-match"),
        "/settings",
        Some(own),
    )
    .unwrap();
    assert_eq!(
        text(&k, "description"),
        Some(format!("{own} {}", conflict::NOT_SAVED).as_str())
    );
    let bidi = kept(
        &form(),
        &mine(),
        &stored(),
        Version::Field("if-match"),
        "/settings",
        Some("a\u{202E}b"),
    )
    .unwrap();
    assert!(text(&bidi, "description")
        .unwrap()
        .starts_with("a\\u{202e}b "));
    refused(kept(
        &form(),
        &mine(),
        &stored(),
        Version::Field("if-match"),
        "/settings",
        Some("  "),
    ));
}

#[test]
fn a_checkboxs_stored_value_is_true_false_or_its_own() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Public", "name": "public", "input": "checkbox", "value": "yes"}}
    ]));
    let with = |sent: &[(&str, &str)], s: &str| {
        kept(
            &f,
            &pairs(sent),
            &pairs(&[("public", s)]),
            Version::Header,
            "/post",
            None,
        )
    };
    let k = with(&[("public", "yes")], "false").unwrap();
    assert!(checked(child(&k, "public")));
    assert!(child(&k, "public")
        .hint
        .contains_key(ikigai_ui::lens::GPUI_CHECKED));
    assert_eq!(
        text(child(&k, "public"), "description"),
        Some("Stored now: not checked.")
    );
    for on in ["true", "yes"] {
        let k = with(&[], on).unwrap();
        assert!(!checked(child(&k, "public")));
        assert!(!child(&k, "public")
            .hint
            .contains_key(ikigai_ui::lens::GPUI_CHECKED));
        assert_eq!(
            text(child(&k, "public"), "description"),
            Some("Stored now: checked.")
        );
    }
    assert!(refused(with(&[], "on")).contains("not true, false or its own value"));
}

#[test]
fn use_my_version_is_the_button_that_was_pressed() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Body", "name": "body"}},
        {"kind": "button", "properties": {"label": "Publish", "name": "op", "value": "publish"}},
        {"kind": "button", "properties": {"label": "Draft", "name": "op", "value": "draft"}}
    ]));
    let k = kept(
        &f,
        &pairs(&[("body", "x"), ("op", "draft")]),
        &pairs(&[]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    let use_mine = k.children.iter().find(|c| c.kind == "button").unwrap();
    assert_eq!(text(use_mine, "label"), Some(conflict::USE_MINE));
    assert_eq!(text(use_mine, "name"), Some("op"));
    assert_eq!(text(use_mine, "value"), Some("draft"));
    assert_eq!(k.children.iter().filter(|c| c.kind == "button").count(), 1);
    let html = draw(&k);
    assert!(
        html.contains(
            "<button type=\"submit\" name=\"op\" value=\"draft\">Use my version</button>"
        ),
        "{html}"
    );
}

#[test]
fn stored_text_shown_is_escaped_and_shortened() {
    assert_eq!(conflict::shown("a\u{202E}b\u{7}c"), "a\\u{202e}b\\u{7}c");
    let long = "x".repeat(conflict::SHOWN + 5);
    assert_eq!(
        conflict::shown(&long),
        format!(
            "{}… (5 more characters not shown)",
            "x".repeat(conflict::SHOWN)
        )
    );
    let k = keep(
        &form(),
        &mine(),
        &pairs(&[("name", "evil\u{202E}txt"), ("if-match", "v2")]),
        "/s",
    )
    .unwrap();
    assert_eq!(
        text(child(&k, "name"), "description"),
        Some("Stored now: evil\\u{202e}txt. Shown in the title.")
    );
}

#[test]
fn files_choices_no_longer_offered_and_line_endings() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Photo", "name": "photo", "input": "file"}},
        {"kind": "field", "properties": {"label": "Notes", "name": "notes", "input": "textarea"}},
        {"kind": "choice", "properties": {"label": "Size", "name": "size"},
         "children": [
            {"kind": "option", "properties": {"label": "Small", "value": "s"}},
            {"kind": "option", "properties": {"label": "Large", "value": "l"}}]}
    ]));
    let k = kept(
        &f,
        &pairs(&[("photo", "me.jpg"), ("notes", "a\r\nb"), ("size", "xl")]),
        &pairs(&[("notes", "a\nb"), ("size", "m")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    assert_eq!(
        text(child(&k, "photo"), "description"),
        Some(conflict::CHOOSE_AGAIN)
    );
    assert_eq!(text(child(&k, "photo"), "value"), None);
    // CRLF and LF are the same text.
    assert_eq!(text(child(&k, "notes"), "description"), None);
    assert_eq!(
        text(child(&k, "size"), "description"),
        Some("Your choice, xl, is no longer offered. Stored now: m, no longer offered.")
    );
}

#[test]
fn start_again_is_the_same_path_rule_as_a_confirmed_form() {
    // A `\` anywhere (the first round refused it only right after the first `/`).
    for again in ["/a\\b", "/\u{7}", "/a\tb", "./settings", "/\u{a0}"] {
        assert!(
            keep(&form(), &mine(), &stored(), again).is_err(),
            "{again:?}"
        );
    }
}

#[test]
fn a_checkbox_naming_no_value_keeps_its_tick() {
    // The html face draws it `value=""`, so a browser sends it empty.
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Public", "name": "public", "input": "checkbox"}}
    ]));
    assert!(draw(&f).contains("type=\"checkbox\" value=\"\""));
    for sent in ["", "on"] {
        let k = kept(
            &f,
            &pairs(&[("public", sent)]),
            &pairs(&[("public", "false")]),
            Version::Header,
            "/post",
            None,
        )
        .unwrap();
        assert!(checked(child(&k, "public")), "{sent:?}");
        assert_eq!(
            text(child(&k, "public"), "description"),
            Some("Stored now: not checked.")
        );
    }
}

#[test]
fn a_hidden_field_beside_its_checkbox_is_not_refused() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "No", "name": "public", "input": "hidden", "value": "false"}},
        {"kind": "field", "properties": {"label": "Public", "name": "public", "input": "checkbox", "value": "true"}}
    ]));
    let k = kept(
        &f,
        &pairs(&[("public", "false")]),
        &pairs(&[("public", "true")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    assert!(!checked(nth(&k, "public", 1)));
    assert_eq!(
        text(nth(&k, "public", 1), "description"),
        Some("Stored now: checked.")
    );
}

#[test]
fn a_password_never_moves_to_the_next_field_of_its_name() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Key", "name": "key", "input": "password"}},
        {"kind": "field", "properties": {"label": "Note", "name": "key"}}
    ]));
    let k = kept(
        &f,
        &pairs(&[("key", "TYPED"), ("key", "note")]),
        &pairs(&[("key", "STORED"), ("key", "old")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    let drawn = draw(&k);
    assert!(
        !drawn.contains("TYPED") && !drawn.contains("STORED"),
        "{drawn}"
    );
    assert_eq!(text(nth(&k, "key", 1), "value"), Some("note"));
}

#[test]
fn the_button_pressed_wins_over_a_hidden_default_of_its_name() {
    let f = post(serde_json::json!([
        {"kind": "field", "properties": {"label": "Op", "name": "op", "input": "hidden", "value": "publish"}},
        {"kind": "button", "properties": {"label": "Publish", "name": "op", "value": "publish"}},
        {"kind": "button", "properties": {"label": "Draft", "name": "op", "value": "draft"}}
    ]));
    let k = kept(
        &f,
        &pairs(&[("op", "publish"), ("op", "draft")]),
        &pairs(&[]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    let button = k.children.iter().find(|c| c.kind == "button").unwrap();
    assert_eq!(text(button, "value"), Some("draft"));
}

#[test]
fn a_choice_never_made_is_not_said_to_be_gone() {
    let f = post(serde_json::json!([
        {"kind": "choice", "properties": {"label": "Size", "name": "size"}, "children": [
            {"kind": "option", "properties": {"label": "Small", "value": "s"}}]}
    ]));
    let k = kept(
        &f,
        &pairs(&[]),
        &pairs(&[("size", "s")]),
        Version::Header,
        "/post",
        None,
    )
    .unwrap();
    assert_eq!(
        text(child(&k, "size"), "description"),
        Some("Stored now: Small.")
    );
}

#[test]
fn a_version_field_the_page_cannot_send_back_is_refused() {
    let hidden = serde_json::json!({"kind": "field", "properties": {"label": "V", "name": "v", "input": "hidden", "value": "1"}});
    for (what, fields) in [
        (
            "password",
            serde_json::json!([{"kind": "field", "properties": {"label": "V", "name": "v", "input": "Password"}}]),
        ),
        (
            "checkbox",
            serde_json::json!([{"kind": "field", "properties": {"label": "V", "name": "v", "input": "checkbox"}}]),
        ),
        (
            "write-only",
            serde_json::json!([{"kind": "field", "properties": {"label": "V", "name": "v", "resource": "urn:x:v"}}]),
        ),
        (
            "choice",
            serde_json::json!([{"kind": "choice", "properties": {"label": "V", "name": "v"}, "children": [
                {"kind": "option", "properties": {"label": "One", "value": "1"}}]}]),
        ),
        ("twice", serde_json::json!([hidden, hidden])),
    ] {
        let refused = kept(
            &post(fields),
            &pairs(&[("v", "1")]),
            &pairs(&[("v", "2")]),
            Version::Field("v"),
            "/post",
            None,
        );
        let said = refused.expect_err(what).to_string();
        assert!(said.contains("version field `v`"), "{what}: {said}");
    }
}
