//! Facts `docs/design/accessibility-preferences.md` relies on (ledger #5198). The design says
//! every new preference's default equals today's behavior, and reads today's behavior from
//! these: the five settings and their defaults, a setting name outside them refused, the
//! browser preferences the token stylesheet already follows, and which face advertises motion.
//! When one of these changes, the design's tables change with it.

use ikigai_ui::setting;
use ikigai_ui::target::Descriptor;

#[test]
fn the_settings_are_five_and_their_defaults_are_todays_behavior() {
    assert_eq!(
        setting::NAMES,
        ["target", "theme", "locale", "density", "viewer"]
    );
    assert_eq!(
        setting::DEFAULTS,
        [
            ("target", "html"),
            ("theme", "auto"),
            ("locale", "en"),
            ("density", "comfortable"),
            ("viewer", "anonymous"),
        ]
    );
}

#[test]
fn a_preference_that_is_not_a_setting_name_is_refused() {
    // A host cannot bind `text-scale` (or any preference the design proposes) until the
    // setting names widen: the screen space refuses a name outside `NAMES`.
    let refused = setting::screen_space("urn:test:space:a11y", &[("text-scale", "150")]);
    assert!(refused.is_err());
    assert!(setting::screen_space("urn:test:space:a11y", &[("theme", "high-contrast")]).is_ok());
}

#[test]
fn the_token_stylesheet_follows_three_browser_preferences() {
    let tokens = include_str!("../assets/tokens.template.css");
    for feature in [
        "@media (prefers-color-scheme: dark)",
        "@media (prefers-contrast: more)",
        "@media (prefers-reduced-motion: reduce)",
    ] {
        assert!(
            tokens.contains(feature),
            "tokens.template.css lacks {feature}"
        );
    }
    // Not followed today: the design proposes them, so it must not claim them.
    for feature in ["prefers-reduced-transparency", "prefers-reduced-data"] {
        assert!(
            !tokens.contains(feature),
            "tokens.template.css now has {feature}"
        );
    }
    let base = include_str!("../assets/base.css");
    assert!(base.contains("@media (forced-colors: active)"));
}

#[test]
fn only_the_html_face_advertises_motion() {
    let html = Descriptor::parse(include_bytes!("../assets/target/html.json"), "html").unwrap();
    let gpui = Descriptor::parse(include_bytes!("../assets/target/gpui.json"), "gpui").unwrap();
    let names = |d: &Descriptor| {
        d.capabilities
            .iter()
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&html), ["hover", "motion"]);
    assert_eq!(names(&gpui), ["hover", "multi-window"]);
}
