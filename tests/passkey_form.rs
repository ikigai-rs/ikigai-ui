//! A form submission confirmed by a passkey (ledger #5654). A form declares `confirm`, the path
//! on the page's own origin that issues a challenge; the html face draws it as a plain POST form
//! marked `data-ui-passkey`, with no htmx attributes and a sentence saying saving needs script;
//! the shell's script runs the two steps. ikigai-ui does not verify: the host does. The
//! contract a host meets (docs/design/passkey-form.md) is tested here against a small stub host,
//! each refusal included. The browser side runs in axe/passkey.spec.mjs with a virtual
//! authenticator.

mod common;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use ikigai_core::{EndpointSpace, Exact, Invocation, ReprType, Representation};
use ikigai_ui::model::{self, Node, Value};
use ikigai_ui::testkit::render;
use sha2::{Digest, Sha256};

const CHALLENGE: &str = "/passkey/challenge";
const ACTION: &str = "/settings/save";

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

fn node(kind: &str, properties: &[(&str, Value)], children: Vec<Node>) -> Node {
    Node {
        replacement: None,
        hint: Default::default(),
        kind: kind.into(),
        properties: properties
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        children,
    }
}

fn confirmed_form(confirm: &str) -> Node {
    node(
        "form",
        &[
            ("label", text("Host name")),
            ("action", text(ACTION)),
            ("method", text("post")),
            ("confirm", text(confirm)),
        ],
        vec![
            node(
                "field",
                &[("label", text("Name")), ("name", text("name"))],
                vec![],
            ),
            node("button", &[("label", text("Save"))], vec![]),
        ],
    )
}

// --- the model ------------------------------------------------------------------------------

#[test]
fn a_form_declares_a_challenge_path_on_its_own_origin() {
    assert!(model::validate(&confirmed_form(CHALLENGE)).is_ok());
    assert!(model::validate(&confirmed_form("/passkey/challenge?for=name")).is_ok());
}

#[test]
fn a_challenge_address_off_the_pages_origin_is_refused() {
    for off in [
        "https://elsewhere.example/challenge",
        "//elsewhere.example/challenge",
        "/\\elsewhere.example/challenge",
        "challenge",
        "./challenge",
        "javascript:alert(1)",
        "/with space",
        "",
    ] {
        let err = model::validate(&confirmed_form(off)).unwrap_err();
        assert!(err.to_string().contains("confirm"), "{off}: {err}");
        assert!(!model::is_same_origin_path(off), "{off}");
    }
}

#[test]
fn a_confirmed_form_is_a_write() {
    let mut get = confirmed_form(CHALLENGE);
    get.properties.insert("method".into(), text("get"));
    assert!(model::validate(&get)
        .unwrap_err()
        .to_string()
        .contains("post"));
    let mut source = confirmed_form(CHALLENGE);
    source.properties.remove("method");
    source.properties.insert("verb".into(), text("source"));
    assert!(model::validate(&source).is_err());
}

#[test]
fn the_form_shape_names_confirm() {
    let shape = include_str!("../assets/kind/form.ttl");
    assert!(shape.contains("<urn:iki:ui:kind:name:form:property:name:confirm> sh:path"));
}

// --- the html face ----------------------------------------------------------------------------

fn host(form: Node) -> ikigai_core::Kernel {
    let bytes = serde_json::to_vec(&form).unwrap();
    let screen = ikigai_core::FnEndpoint::new("test-passkey-screen", move |_: &Invocation<'_>| {
        Ok(Representation::new(
            ReprType::new(model::MEDIA_TYPE),
            bytes.clone(),
        ))
    });
    let extra = EndpointSpace::new().bind(Exact::new("urn:iki:ui:screen:name:passkey"), screen);
    common::kernel(common::root(None, vec![Arc::new(extra)]))
}

fn html(form: Node) -> String {
    render::source(&host(form), "urn:iki:ui:html:screen:passkey", &[]).unwrap()
}

#[test]
fn a_confirmed_form_is_drawn_for_the_shell_not_for_htmx() {
    let html = html(confirmed_form(CHALLENGE));
    assert!(
        html.starts_with("<form id=\"ui-n\" class=\"ui-form\" method=\"post\""),
        "{html}"
    );
    assert_eq!(common::attribute(&html, "action"), ACTION);
    assert_eq!(common::attribute(&html, "data-ui-passkey"), CHALLENGE);
    // Never htmx's: its retry, swap and resend rules do not apply to this form.
    assert!(!html.contains("hx-"), "{html}");
    assert!(!html.contains("data-ui-form"), "{html}");
    // It says, in its own text, that saving needs script, and why; the form points at it.
    assert_eq!(common::attribute(&html, "aria-describedby"), "ui-n-passkey");
    assert!(
        html.contains(
            "<p class=\"ui-hint\" id=\"ui-n-passkey\">Saving asks for your passkey, so that \
             each change is confirmed by you. Only this page's script can ask your browser for \
             a passkey: with script turned off, saving is refused.</p>"
        ),
        "{html}"
    );
    assert!(html.contains("<button type=\"submit\""), "{html}");
}

#[test]
fn a_form_without_the_declaration_is_drawn_as_before() {
    let mut plain = confirmed_form(CHALLENGE);
    plain.properties.remove("confirm");
    let html = html(plain);
    assert_eq!(common::attribute(&html, "hx-post"), ACTION);
    assert!(html.contains("data-ui-form"), "{html}");
    assert!(!html.contains("data-ui-passkey"), "{html}");
    assert!(!html.contains("passkey"), "{html}");
}

// --- the shell --------------------------------------------------------------------------------

fn shell() -> &'static str {
    std::str::from_utf8(ikigai_ui::artifact("urn:iki:ui:shell.js").unwrap().bytes).unwrap()
}

/// The shell's passkey section alone.
fn section() -> &'static str {
    let js = shell();
    let at = js
        .find("// ---- 15. a form confirmed by a passkey")
        .expect("the passkey section");
    &js[at..]
}

#[test]
fn the_shell_sends_the_contracts_fields_and_keeps_no_assertion() {
    let s = section();
    for field in ASSERTION_FIELDS {
        assert!(s.contains(&format!("\"{field}\"")), "{field}");
    }
    assert!(s.contains("navigator.credentials.get({ publicKey: options })"));
    // Never stored, logged or put in an address.
    for kept in [
        "localStorage",
        "sessionStorage",
        "console.",
        "history.",
        "location.assign",
        "location.href =",
        "searchParams",
        "document.cookie",
    ] {
        assert!(!s.contains(kept), "the passkey section uses {kept}");
    }
    // Submitted by the shell alone: htmx never sees it.
    assert!(s.contains("e.preventDefault();\n    e.stopImmediatePropagation();"));
    // A second press while one is pending starts nothing.
    assert!(
        s.contains("pending.has(form) : form.getAttribute(\"aria-busy\") === \"true\") return;")
    );
    // The fields are read once, then compared before the assertion is sent.
    assert!(s.contains("now.toString() !== body"));
}

#[test]
fn every_ending_is_one_plain_sentence() {
    let s = section();
    for sentence in [
        "Nothing was saved: the passkey request was canceled, or no passkey was chosen.",
        "Nothing was saved: the passkey request timed out. Save again to retry.",
        "Nothing was saved: no passkey for this site is available on this device.",
        "Nothing was saved: this browser cannot use passkeys.",
        "Nothing was saved: passkeys work only on a secure (https) page, and this page is not one.",
        "Nothing was saved: the site would not start the passkey check (status ",
        "Nothing was saved: the site refused it. Your passkey did not confirm this change, or you may not make it.",
        "Nothing was saved: this was changed somewhere else since you opened it. Reload the page to see the latest, then save again.",
        "Nothing was saved: what you edited is no longer the latest version. Reload the page to see the latest, then save again.",
        "Nothing was saved: the form changed while your passkey was asked for. Check it and save again.",
        "Nothing was saved: this form's passkey check is not on this site, and this page sends it nowhere else.",
    ] {
        assert!(s.contains(sentence), "{sentence}");
    }
    // Every sentence goes to #status, and focus returns to the submit button.
    assert!(s.contains("document.getElementById(\"status\")"));
    assert!(s.contains("b.focus()"));
}

#[test]
fn the_shell_keeps_a_challenge_on_its_own_origin() {
    let s = section();
    assert!(s.contains("url.origin === location.origin ? url.href : null"));
    assert!(s.contains("path.charAt(1) === \"/\""));
}

// --- the contract, against a stub host -------------------------------------------------------

/// The assertion's fields, each base64url without padding (the user handle may be empty).
const ASSERTION_FIELDS: [&str; 5] = [
    "passkey-id",
    "passkey-client-data",
    "passkey-authenticator-data",
    "passkey-signature",
    "passkey-user-handle",
];

/// How long a challenge is kept, in seconds.
const WINDOW: u64 = 120;

fn b64url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

/// Base64url without padding, strictly: anything else (padding, `+`, `/`) is not it.
fn unb64url(s: &str) -> Option<Vec<u8>> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    };
    if s.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::new();
    for chunk in s.as_bytes().chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= (value(*c)? as u32) << (18 - 6 * i);
        }
        for i in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    (b64url(&out) == s).then_some(out)
}

fn fields(body: &str) -> Vec<(String, String)> {
    body.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (k.to_string(), v.to_string())
        })
        .collect()
}

/// The request's own fields, without the assertion, as the shell sent them to the challenge.
fn request_of(body: &str) -> String {
    fields(body)
        .into_iter()
        .filter(|(k, _)| !k.starts_with("passkey-"))
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&")
}

/// What a host answers: its status, as the shell reads it.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    Ok(String),
    Refused(u16, &'static str),
}

/// A stub host. It issues a challenge that is the digest of the request (a nonce, then the
/// fields), keeps it for [`WINDOW`] seconds and accepts it once. Its "verification" stands in for
/// `ikigai-passkey`: the signature is the SHA-256 of the authenticator data and the client data's
/// hash, under the one credential it knows.
struct StubHost {
    now: u64,
    nonce: u64,
    issued: HashMap<String, (String, u64)>,
    stored: BTreeMap<String, String>,
}

const CREDENTIAL: &[u8] = b"credential-1";

impl StubHost {
    fn new() -> Self {
        StubHost {
            now: 1_000,
            nonce: 0,
            issued: HashMap::new(),
            stored: BTreeMap::new(),
        }
    }

    /// Step 1: the same fields the form would submit; the request options.
    fn challenge(&mut self, body: &str) -> Answer {
        self.nonce += 1;
        let mut h = Sha256::new();
        h.update(self.nonce.to_be_bytes());
        h.update(body.as_bytes());
        let challenge = b64url(&h.finalize());
        self.issued
            .insert(challenge.clone(), (body.to_string(), self.now));
        Answer::Ok(
            serde_json::json!({ "publicKey": {
                "challenge": challenge,
                "timeout": WINDOW * 1000,
                "rpId": "localhost",
                "allowCredentials": [{ "type": "public-key", "id": b64url(CREDENTIAL) }],
                "userVerification": "required",
            }})
            .to_string(),
        )
    }

    /// Step 2: the same fields and the assertion.
    fn submit(&mut self, body: &str) -> Answer {
        const NO: u16 = 403;
        let got: BTreeMap<String, String> = fields(body).into_iter().collect();
        let mut assertion = Vec::new();
        for f in ASSERTION_FIELDS {
            let Some(v) = got.get(f) else {
                return Answer::Refused(NO, "no assertion");
            };
            let Some(bytes) = unb64url(v) else {
                return Answer::Refused(NO, "not base64url without padding");
            };
            assertion.push(bytes);
        }
        let [id, client, auth, signature, _user] = &assertion[..] else {
            unreachable!()
        };
        let Ok(client_data) = serde_json::from_slice::<serde_json::Value>(client) else {
            return Answer::Refused(NO, "client data is not JSON");
        };
        let challenge = client_data["challenge"].as_str().unwrap_or_default();
        // Accepted once: taken out as it is read.
        let Some((asked, at)) = self.issued.remove(challenge) else {
            return Answer::Refused(NO, "a challenge not issued, or used");
        };
        if self.now > at + WINDOW {
            return Answer::Refused(NO, "an expired challenge");
        }
        if request_of(body) != asked {
            return Answer::Refused(NO, "fields differ from the challenged ones");
        }
        let mut h = Sha256::new();
        h.update(auth);
        h.update(Sha256::digest(client));
        if id.as_slice() != CREDENTIAL || signature.as_slice() != h.finalize().as_slice() {
            return Answer::Refused(NO, "the assertion does not verify");
        }
        for (k, v) in fields(&asked) {
            self.stored.insert(k, v);
        }
        Answer::Ok("<p data-ui-said>Saved the host name.</p>".into())
    }
}

/// What the browser's authenticator returns over `challenge`, as the shell encodes it.
fn assert_over(challenge: &str) -> String {
    let client =
        serde_json::json!({ "type": "webauthn.get", "challenge": challenge, "origin": "https://localhost" })
            .to_string();
    let auth = b"authenticator-data".to_vec();
    let mut h = Sha256::new();
    h.update(&auth);
    h.update(Sha256::digest(client.as_bytes()));
    let signature = h.finalize();
    format!(
        "&passkey-id={}&passkey-client-data={}&passkey-authenticator-data={}&passkey-signature={}&passkey-user-handle=",
        b64url(CREDENTIAL),
        b64url(client.as_bytes()),
        b64url(&auth),
        b64url(&signature)
    )
}

fn challenge_of(answer: Answer) -> String {
    let Answer::Ok(json) = answer else {
        panic!("{answer:?}")
    };
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let c = v["publicKey"]["challenge"].as_str().unwrap().to_string();
    assert!(
        unb64url(&c).is_some(),
        "the challenge is base64url without padding"
    );
    c
}

const BODY: &str = "name=hearth&if-match=%22v1%22";

#[test]
fn the_stub_host_accepts_a_submission_with_the_assertion_over_its_fields() {
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    let answer = host.submit(&format!("{BODY}{}", assert_over(&c)));
    assert_eq!(
        answer,
        Answer::Ok("<p data-ui-said>Saved the host name.</p>".into())
    );
    assert_eq!(host.stored["name"], "hearth");
}

#[test]
fn the_stub_host_refuses_a_submission_without_an_assertion() {
    let mut host = StubHost::new();
    let _ = host.challenge(BODY);
    // What a browser with script off sends: the form's own fields alone.
    assert_eq!(host.submit(BODY), Answer::Refused(403, "no assertion"));
    assert!(host.stored.is_empty());
}

#[test]
fn the_stub_host_refuses_a_used_challenge() {
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    let sent = format!("{BODY}{}", assert_over(&c));
    assert!(matches!(host.submit(&sent), Answer::Ok(_)));
    assert_eq!(
        host.submit(&sent),
        Answer::Refused(403, "a challenge not issued, or used")
    );
}

#[test]
fn the_stub_host_refuses_a_challenge_it_never_issued() {
    let mut host = StubHost::new();
    let sent = format!("{BODY}{}", assert_over(&b64url(b"made up")));
    assert_eq!(
        host.submit(&sent),
        Answer::Refused(403, "a challenge not issued, or used")
    );
}

#[test]
fn the_stub_host_refuses_an_expired_challenge() {
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    host.now += WINDOW + 1;
    assert_eq!(
        host.submit(&format!("{BODY}{}", assert_over(&c))),
        Answer::Refused(403, "an expired challenge")
    );
    // Within the window it is accepted.
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    host.now += WINDOW;
    assert!(matches!(
        host.submit(&format!("{BODY}{}", assert_over(&c))),
        Answer::Ok(_)
    ));
}

#[test]
fn the_stub_host_refuses_fields_that_differ_from_the_challenged_ones() {
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    let changed = "name=elsewhere&if-match=%22v1%22";
    assert_eq!(
        host.submit(&format!("{changed}{}", assert_over(&c))),
        Answer::Refused(403, "fields differ from the challenged ones")
    );
    // The If-Match value is part of what was challenged.
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    assert_eq!(
        host.submit(&format!("name=hearth&if-match=%22v2%22{}", assert_over(&c))),
        Answer::Refused(403, "fields differ from the challenged ones")
    );
}

#[test]
fn the_stub_host_refuses_an_assertion_that_does_not_verify() {
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    let sent = format!("{BODY}{}", assert_over(&c)).replace(
        &format!("passkey-id={}", b64url(CREDENTIAL)),
        &format!("passkey-id={}", b64url(b"another")),
    );
    assert_eq!(
        host.submit(&sent),
        Answer::Refused(403, "the assertion does not verify")
    );
}

#[test]
fn the_stub_host_refuses_padded_base64() {
    let mut host = StubHost::new();
    let c = challenge_of(host.challenge(BODY));
    let sent = format!("{BODY}{}", assert_over(&c)).replace(
        &format!("passkey-id={}", b64url(CREDENTIAL)),
        &format!("passkey-id={}==", b64url(CREDENTIAL)),
    );
    assert_eq!(
        host.submit(&sent),
        Answer::Refused(403, "not base64url without padding")
    );
}

#[test]
fn base64url_round_trips_without_padding() {
    for n in 0..40u8 {
        let bytes: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
        let e = b64url(&bytes);
        assert!(!e.contains('=') && !e.contains('+') && !e.contains('/'));
        assert_eq!(unb64url(&e).unwrap(), bytes);
    }
}

#[test]
fn the_contract_document_names_every_field_and_refusal() {
    let doc = include_str!("../docs/design/passkey-form.md");
    for field in ASSERTION_FIELDS {
        assert!(doc.contains(&format!("`{field}`")), "{field}");
    }
    for words in [
        "base64url without padding",
        "without an assertion",
        "used",
        "expired",
        "differ",
        "two minutes",
        "403",
        "409",
        "412",
    ] {
        assert!(doc.contains(words), "{words}");
    }
}
