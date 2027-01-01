//! Keyboard tasks for the reusable axe workflow. Write them after [`super::site::write`].
//! Each task starts in a fresh Chromium context on a page already rendered for the viewer.
//! The checker presses keys in order and stops that task at the first unmet expectation.

use serde::Serialize;
use std::{io, path::Path};

/// One keyboard path. The checker requires a nonempty name and at least one step.
#[derive(Serialize)]
pub struct Task<'a> {
    /// A description for the test report.
    pub name: &'a str,
    /// Site path of an existing HTML file, including the leading slash.
    pub page: &'a str,
    /// Whether page scripts run. Use a second task to check the other mode.
    pub script: bool,
    /// Keys in order, with at least one focus or text expectation across the task.
    pub steps: &'a [Step<'a>],
}

/// One Playwright key press and the expectations immediately after it.
#[derive(Serialize)]
pub struct Step<'a> {
    key: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    focus: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    within: Option<&'a str>,
}

impl<'a> Step<'a> {
    /// Press a key or chord, such as `Tab` or `Shift+Tab`, without moving focus first.
    pub fn press(key: &'a str) -> Self {
        Self {
            key,
            focus: None,
            text: None,
            within: None,
        }
    }

    /// Expect the one element matching this CSS selector to have focus.
    pub fn focus(mut self, selector: &'a str) -> Self {
        self.focus = Some(selector);
        self
    }

    /// Expect the visible element matching this CSS selector to contain these words
    /// in its rendered text (case sensitive, whitespace normalized).
    pub fn text(mut self, selector: &'a str, words: &'a str) -> Self {
        self.within = Some(selector);
        self.text = Some(words);
        self
    }
}

/// Write `_keyboard.json` in the axe site. The checker validates the tasks before running them.
// ambient: fs: test kit writes only in the site directory the test supplies.
#[allow(clippy::disallowed_methods)]
pub fn write(dir: &Path, tasks: &[Task<'_>]) -> io::Result<()> {
    std::fs::write(
        dir.join("_keyboard.json"),
        serde_json::to_vec_pretty(tasks)?,
    )
}
