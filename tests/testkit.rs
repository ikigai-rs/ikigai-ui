//! The test kit tests itself: the vectors are ikigai-fn's file verbatim and pass against
//! `ikigai_fn::html`, snapshots write once and then hold, and the lints find what they say.

mod common;

use sha2::{Digest, Sha256};

use ikigai_ui::palette::{Kind, Palette, LIGHT};
use ikigai_ui::testkit::{contrast, lint, snapshot, vectors};

#[test]
fn the_vectors_are_ikigai_fns_file_verbatim() {
    let digest: String = Sha256::digest(vectors::HTML_VECTORS.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(digest, vectors::HTML_VECTORS_SHA256);
    for kind in vectors::KINDS {
        assert!(!vectors::cases(kind).is_empty(), "{kind} has cases");
    }
}

#[test]
fn ikigai_fn_passes_every_vector() {
    let failures = vectors::check_rust();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_snapshot_is_written_once_then_held() {
    let dir = common::scratch("snap");
    assert_eq!(
        snapshot::check(&dir, "a.html", "<p>one</p>\n").unwrap(),
        snapshot::Outcome::Written
    );
    assert_eq!(
        snapshot::check(&dir, "a.html", "<p>one</p>\n").unwrap(),
        snapshot::Outcome::Same
    );
    assert_eq!(
        snapshot::check(&dir, "a.html", "<p>two</p>\n").unwrap(),
        snapshot::Outcome::Differs {
            line: 1,
            want: "<p>one</p>".to_string(),
            got: "<p>two</p>".to_string()
        }
    );
    assert!(matches!(
        snapshot::check(&dir, "a.html", "<p>one</p>").unwrap(),
        snapshot::Outcome::Differs { line: 2, .. }
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_contrast_check_fails_a_palette_below_the_floor() {
    let mut weak: Palette = LIGHT;
    weak.name = "weak";
    weak.colors[3] = ("muted", "#aaaaaa"); // 2.32:1 on white
    let failing = contrast::failures(&[weak]);
    assert!(failing
        .iter()
        .any(|r| r.fg == "muted" && r.bg == "bg" && r.kind == Kind::Text));
    // A token a palette lacks is a failure, not a silence.
    weak.colors[0] = ("background", "#ffffff");
    assert!(contrast::failures(&[weak])
        .iter()
        .any(|r| r.bg == "bg" && r.ratio == 0.0));
}

#[test]
fn the_lints_find_hex_colors_and_undefined_vars() {
    let css = ".a{color:#c0ffee;background:var(--surface)} .b #bad {border:1px solid var(--nope)}";
    assert_eq!(lint::hex_colors(css), ["#c0ffee"]);
    assert_eq!(
        lint::undefined_vars(&[css]).into_iter().collect::<Vec<_>>(),
        ["nope"]
    );
    assert!(lint::undefined_vars(&[css, ":root{--nope: 1px}"]).is_empty());
}

#[test]
fn the_hex_lint_skips_comments_and_still_finds_colors() {
    // A ledger cite in a comment is not a color (ledger #2901): JS line and block comments,
    // a CSS comment, an HTML comment.
    assert!(lint::hex_colors("// ledger #2899\nel.focus();\n").is_empty());
    assert!(lint::hex_colors("  x = 1; // see ledger #2899; then\nif (a) { b(); }").is_empty());
    assert!(lint::hex_colors("/* ledger #2899; */ el.focus();").is_empty());
    assert!(lint::hex_colors("a { color: red; } /* was #abc; */").is_empty());
    assert!(lint::hex_colors("<!-- ledger #2899; --><p>x</p>").is_empty());
    // A color outside a comment is still a color, in CSS and in a JS string.
    assert_eq!(lint::hex_colors("a{color: #289}"), ["#289"]);
    assert_eq!(lint::hex_colors("/* #abc; */ a{color:#fff}"), ["#fff"]);
    assert_eq!(
        lint::hex_colors("// ok\nel.style.cssText = \"color: #fff;\";"),
        ["#fff"]
    );
    // `//` in a URL is not a comment, so what follows it on the line is still read.
    assert_eq!(
        lint::hex_colors("a{background:url(https://x.test/a.png);color:#fff}"),
        ["#fff"]
    );
    assert_eq!(
        lint::hex_colors("a{background:url(//x.test/a.png);color:#fff}"),
        ["#fff"]
    );
}

#[test]
fn keyboard_tasks_keep_the_order_and_only_the_checks_requested() {
    use ikigai_ui::testkit::keyboard::{self, Step, Task};
    let dir = common::scratch("keyboard");
    keyboard::write(
        &dir,
        &[Task {
            name: "Go back",
            page: "/nested/start.html",
            script: false,
            steps: &[
                Step::press("Tab"),
                Step::press("Tab").focus("#next"),
                Step::press("Shift+Tab")
                    .focus("#back")
                    .text("#back", "Back"),
            ],
        }],
    )
    .unwrap();
    let bytes = std::fs::read(dir.join("_keyboard.json")).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(),
        serde_json::json!([{
            "name": "Go back", "page": "/nested/start.html", "script": false,
            "steps": [
                {"key": "Tab"},
                {"key": "Tab", "focus": "#next"},
                {"key": "Shift+Tab", "focus": "#back", "within": "#back", "text": "Back"}
            ]
        }])
    );
    std::fs::remove_dir_all(dir).unwrap();
}
