//! How a refusal repeats a name it was given (ledger #4775): at most [`ECHO`] characters, then
//! `…`, with each control character (Unicode Cc), each format character a reader cannot see
//! (Cf: the bidi controls U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069 among them) and
//! the line and paragraph separators (U+2028, U+2029) escaped as `\u{…}`. So a refusal can
//! neither run on for pages, nor split its line in a log, nor reorder or hide its own words on
//! the screen or in a log that shows it.

/// The most characters of a refused name a refusal repeats.
pub(crate) const ECHO: usize = 120;

/// Whether `c` is a format character (Unicode category Cf) a refusal must not repeat raw.
/// Listed by hand: the standard library has no category lookup and this crate takes no
/// dependency for one. The list is the Cf characters of Unicode 15 below U+E0000, and the
/// tag characters above it.
fn format(c: char) -> bool {
    matches!(c,
        '\u{00AD}'
        | '\u{0600}'..='\u{0605}'
        | '\u{061C}'
        | '\u{06DD}'
        | '\u{070F}'
        | '\u{0890}'..='\u{0891}'
        | '\u{08E2}'
        | '\u{180E}'
        | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2064}'
        | '\u{2066}'..='\u{206F}'
        | '\u{FEFF}'
        | '\u{FFF9}'..='\u{FFFB}'
        | '\u{110BD}'
        | '\u{110CD}'
        | '\u{13430}'..='\u{1343F}'
        | '\u{1BCA0}'..='\u{1BCA3}'
        | '\u{1D173}'..='\u{1D17A}'
        | '\u{E0001}'
        | '\u{E0020}'..='\u{E007F}')
}

/// Whether `c` is the line or paragraph separator (U+2028, U+2029), which split a line in a
/// log as a newline does.
fn separator(c: char) -> bool {
    matches!(c, '\u{2028}' | '\u{2029}')
}

/// `name` as a refusal repeats it: bounded to [`ECHO`] characters and escaped.
pub(crate) fn echo(name: &str) -> String {
    let bounded: String = name.chars().take(ECHO).collect();
    let mut shown = escape(&bounded);
    if name.chars().nth(ECHO).is_some() {
        shown.push('…');
    }
    shown
}

/// `text` escaped as [`echo`] escapes a name, but not bounded: for a reason in words that may
/// repeat what a file said (a config's refusal), so it keeps all its words and still carries
/// no control character to a terminal or a log.
pub(crate) fn escape(text: &str) -> String {
    let mut shown = String::new();
    for c in text.chars() {
        if c.is_control() || format(c) || separator(c) {
            shown.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            shown.push(c);
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_and_bidi_controls_are_escaped() {
        let bidi = [
            '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}',
            '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}', '\u{2028}', '\u{2029}',
        ];
        for c in bidi {
            let shown = echo(&format!("a{c}b"));
            assert!(!shown.contains(c), "{:x}: {shown:?}", c as u32);
            assert_eq!(shown, format!("a\\u{{{:x}}}b", c as u32));
        }
        assert_eq!(echo("a\u{1b}[2J\u{7}"), "a\\u{1b}[2J\\u{7}");
        assert_eq!(
            echo("urn:é,ü"),
            "urn:é,ü",
            "letters are repeated as they are"
        );
    }

    #[test]
    fn a_long_name_is_bounded() {
        let shown = echo(&"b".repeat(20_000));
        assert_eq!(shown.chars().count(), ECHO + 1);
        assert!(shown.ends_with('…'));
        assert_eq!(
            echo(&"b".repeat(ECHO)),
            "b".repeat(ECHO),
            "no mark at the bound"
        );
    }
}
