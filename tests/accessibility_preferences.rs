//! Facts `docs/design/accessibility-preferences.md` relies on (ledger #5198). The design says
//! every new preference's default equals today's behavior, and reads today's behavior from
//! these: the five settings and their defaults (as members, so a new name breaks nothing), a name
//! that is not a setting refused, the browser preferences the token stylesheet already follows,
//! and which face advertises motion.
//! When one of these changes, the design's tables change with it.

use ikigai_ui::setting;
use ikigai_ui::target::Descriptor;

#[test]
fn the_five_settings_exist_with_todays_defaults() {
    // Containment, not equality: the design (and docs/design/ui-config.md) adds setting names,
    // and a new name must not break this.
    for (name, default) in [
        ("target", "html"),
        ("theme", "auto"),
        ("locale", "en"),
        ("density", "comfortable"),
        ("viewer", "anonymous"),
    ] {
        assert!(setting::NAMES.contains(&name), "{name} is not a setting");
        assert!(
            setting::DEFAULTS.contains(&(name, default)),
            "{name}'s default is not {default}"
        );
    }
}

#[test]
fn a_name_that_is_not_a_setting_is_refused() {
    // A new preference needs a new setting name: the screen space refuses a name outside the
    // settings. `not-a-setting` is a name no design proposes, so widening the names (as the
    // setting stack does) leaves this true.
    let refused = setting::screen_space("urn:test:space:a11y", &[("not-a-setting", "on")]);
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
    // Only what the design relies on: html advertises motion and gpui does not. Other
    // capabilities may come and go.
    assert!(names(&html).iter().any(|n| n == "motion"));
    assert!(!names(&gpui).iter().any(|n| n == "motion"));
}
