//! The page navigation as the native face reads it (ledger #5313): the host's entries in the
//! active ui-config's arrangement, `urn:iki:ui:navigation:arranged:page:{p}`, the same data the
//! HTML face draws. The native face draws every form as `bar` does: the groups in order, each
//! with its label, each entry with its count in words, the current page marked.

use ikigai_core::Error;

/// A count as read: its number and the words that go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    /// The number.
    pub value: u64,
    /// Its words ("messages received").
    pub words: String,
}

/// One entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// What a person is shown.
    pub label: String,
    /// Where it goes.
    pub href: String,
    /// Whether it is the page shown.
    pub current: bool,
    /// Its count, when it has one that could be read: an unreadable one shows no number.
    pub count: Option<Count>,
}

impl Entry {
    /// What the entry says: its label, then its count in words when it has one.
    pub fn text(&self) -> String {
        match &self.count {
            Some(c) => format!("{} {} {}", self.label, c.value, c.words),
            None => self.label.clone(),
        }
    }
}

/// One group, in the arrangement's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Its label.
    pub label: String,
    /// Its entries, in order.
    pub entries: Vec<Entry>,
}

/// The navigation for one page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Navigation {
    /// The form the active config picks (`bar`, `board`, `rail`, `place`): the native face
    /// draws each as `bar`.
    pub form: String,
    /// The groups, in order, "More" last.
    pub groups: Vec<Group>,
}

impl Navigation {
    /// Read the arranged navigation's JSON. Refused when it is not that shape.
    pub fn from_json(bytes: &[u8]) -> Result<Self, Error> {
        let bad = |detail: &str| Error::InvalidArgument {
            name: "navigation".into(),
            detail: detail.into(),
        };
        let v: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|e| bad(&e.to_string()))?;
        let str_of = |v: &serde_json::Value, k: &str| -> Result<String, Error> {
            v[k].as_str()
                .map(str::to_string)
                .ok_or_else(|| bad(&format!("`{k}` is not a string")))
        };
        let mut groups = Vec::new();
        for g in v["groups"].as_array().ok_or_else(|| bad("no groups"))? {
            let mut entries = Vec::new();
            for e in g["entries"].as_array().ok_or_else(|| bad("no entries"))? {
                let count = match (&e["count"]["value"], &e["count"]["words"]) {
                    (serde_json::Value::Number(n), serde_json::Value::String(w)) => {
                        n.as_u64().map(|value| Count {
                            value,
                            words: w.clone(),
                        })
                    }
                    _ => None,
                };
                entries.push(Entry {
                    label: str_of(e, "label")?,
                    href: str_of(e, "href")?,
                    current: e["current"].as_bool().unwrap_or(false),
                    count,
                });
            }
            groups.push(Group {
                label: str_of(g, "label")?,
                entries,
            });
        }
        Ok(Navigation {
            form: v["form"].as_str().unwrap_or("bar").to_string(),
            groups,
        })
    }
}
