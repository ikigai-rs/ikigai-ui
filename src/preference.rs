//! A person's preferences and profiles (ledger #5203, design `docs/design/ui-config.md`,
//! sections 1, 2 and 7).
//!
//! | Name | Kind | What it is |
//! |---|---|---|
//! | `urn:iki:ui:preference:person:{p}:name:{setting}` | ATOM | person `p`'s value for a setting: Source, Sink (`value=`) and Delete, by that person only ([`Preferences`]) |
//! | `urn:iki:ui:preference:person:{p}:name:profile` | the same atom | a preference whose value is a profile name |
//! | `urn:iki:ui:profile:name:{profile}` | list of names | a profile's setting values, one `name value` per line, from `assets/profile/` ([`PROFILES`]) |
//!
//! A preference is readable and writable only by its person ([`ikigai_core::Capability::acts_as`]).
//! Anyone else is answered `NotFound`, as if it did not exist: the endpoint is declared
//! existence-sensitive. No value is ever written to a log line or put in an error message.
//!
//! The host's root capability reads every preference ([`ikigai_core::Capability::acts_as`] is
//! true of root for everyone). Preferences are held in memory ([`Preferences`]) and lost when
//! the host restarts.
//!
//! The host stores nothing here but holds a [`Preferences`] (in memory) and, for each request,
//! layers the person's values into a [`crate::setting::Stack`] ([`Preferences::stack`]) at
//! [`crate::setting::Source::Preference`]: the profile's values first, single preferences over
//! them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ikigai_core::{
    ActionSpec, ArgSpec, Description, Error, FnEndpoint, Invocation, ReprType, Representation, Verb,
};

use crate::model::{Node, Value};
use crate::setting::{self, Source, Stack};

/// A person's preference is `{PREFIX}{p}:name:{setting}`.
pub const PREFIX: &str = "urn:iki:ui:preference:person:";
/// A profile is `{PROFILE}{profile}`.
pub const PROFILE: &str = "urn:iki:ui:profile:name:";
/// The preference whose value is a profile name.
pub const PROFILE_SETTING: &str = "profile";
/// The profiles this crate ships, as data files: name and `name value` lines.
pub const PROFILES: &[(&str, &str)] = &[
    ("calm", include_str!("../assets/profile/calm.txt")),
    (
        "low-vision",
        include_str!("../assets/profile/low-vision.txt"),
    ),
];

/// A preference's name, `urn:iki:ui:preference:person:{p}:name:{setting}`. Refused when
/// `person` is not an IRI (or holds a space, a brace, an angle bracket, a quote or a control
/// character) or `setting` is not one a person may set ([`settable`]).
pub fn name(person: &str, setting: &str) -> Result<String, Error> {
    let segment = !person.is_empty()
        && !person.contains([' ', '{', '}', '<', '>', '"'])
        && !person.chars().any(char::is_control);
    if !segment || ikigai_core::Iri::parse(person).is_err() {
        return Err(Error::InvalidArgument {
            name: "p".into(),
            detail: "not a person's IRI".into(),
        });
    }
    if !settable(setting) {
        return Err(Error::InvalidArgument {
            name: "setting".into(),
            detail: format!("`{setting}` is not a setting a person sets"),
        });
    }
    Ok(key(person, setting))
}

/// A preference IRI's person and setting, split on the LAST `:name:` (a person's IRI may hold
/// `:name:` itself), or `None` when it is not one.
pub fn parse_name(iri: &str) -> Option<(&str, &str)> {
    let (person, setting) = iri.strip_prefix(PREFIX)?.rsplit_once(":name:")?;
    name(person, setting).ok().map(|_| (person, setting))
}

/// A preference's name, unchecked: the thread a Sink to it cuts.
fn key(person: &str, setting: &str) -> String {
    format!("{PREFIX}{person}:name:{setting}")
}

/// Profile `name`'s `(setting, value)` pairs, or `None` when there is no such profile.
pub fn profile(name: &str) -> Option<Vec<(&'static str, &'static str)>> {
    let (_, text) = PROFILES.iter().find(|(n, _)| *n == name)?;
    Some(
        text.lines()
            .filter_map(|l| l.trim().split_once(' '))
            .collect(),
    )
}

/// The settings a person may set: those with a closed list a person chooses from (the
/// accessibility settings of [`setting::ACCESS`], `theme` from the theme chooser's
/// [`crate::THEMES`]) and the profile. `target` and `viewer` are the host's; `locale` and
/// `density` have no closed list yet, so they are not a person's to set until they do.
pub fn settable_names() -> impl Iterator<Item = &'static str> {
    setting::ACCESS
        .iter()
        .map(|(n, _, _)| *n)
        .chain(["theme", PROFILE_SETTING])
}

/// Whether a person may set `setting` ([`settable_names`]).
pub fn settable(setting: &str) -> bool {
    settable_names().any(|n| n == setting)
}

/// Whether `value` may be stored for `setting`: one of its closed values, or a profile's name.
fn admits(setting: &str, value: &str) -> bool {
    match setting {
        PROFILE_SETTING => profile(value).is_some(),
        "theme" => crate::THEMES.contains(&value),
        other => setting::values_of(other).is_some_and(|v| v.contains(&value)),
    }
}

/// The host's store of every person's preferences, in memory. Cloning shares it.
#[derive(Clone, Default)]
pub struct Preferences {
    held: Arc<Mutex<BTreeMap<(String, String), String>>>,
}

/// A count only: never a person's id or a value.
impl std::fmt::Debug for Preferences {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preferences")
            .field("held", &self.held().len())
            .finish()
    }
}

impl Preferences {
    /// The empty store.
    pub fn new() -> Self {
        Self::default()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<(String, String), String>> {
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `stack` with `person`'s preferences layered in at [`Source::Preference`]: their
    /// profile's values, then each single preference over them.
    pub fn stack(&self, person: &str, stack: Stack) -> Stack {
        let held = self.held();
        let mine: Vec<(String, String)> = held
            .iter()
            .filter(|((p, _), _)| p == person)
            .map(|((_, s), v)| (s.clone(), v.clone()))
            .collect();
        drop(held);
        let mut stack = stack;
        if let Some((_, chosen)) = mine.iter().find(|(s, _)| s == PROFILE_SETTING) {
            for (s, v) in profile(chosen).unwrap_or_default() {
                stack = stack.clone().set(Source::Preference, s, v).unwrap_or(stack);
            }
        }
        for (s, v) in mine.iter().filter(|(s, _)| s != PROFILE_SETTING) {
            stack = stack.clone().set(Source::Preference, s, v).unwrap_or(stack);
        }
        stack
    }

    /// The screen space for `person`: named `id` alone (one id per person, never a value),
    /// binding every setting. Each setting reads `person`'s current preferences when asked,
    /// layered over `base` ([`Preferences::stack`]), and hangs its answer from the setting's
    /// preference atom and the profile's, so a Sink or Delete to either cuts the setting and
    /// every page that read it: the same scope then answers the new value.
    pub fn space(
        &self,
        person: &str,
        base: &Stack,
        id: &str,
    ) -> Result<ikigai_core::EndpointSpace, crate::ConfigError> {
        let store = self.clone();
        let person = person.to_string();
        let base_for = base.clone();
        setting::stack_space(
            id,
            base,
            Arc::new(move |inv: &Invocation<'_>, setting: &str| {
                inv.depends_on(self::key(&person, setting));
                inv.depends_on(self::key(&person, PROFILE_SETTING));
                store.stack(&person, base_for.clone()).resolve(setting)
            }),
        )
    }

    /// The scope a host issues `person`'s face requests in: [`Preferences::space`] injected
    /// ahead of the root.
    pub fn scope(
        &self,
        person: &str,
        base: &Stack,
        id: &str,
    ) -> Result<ikigai_core::Scope, crate::ConfigError> {
        Ok(ikigai_core::Scope::empty().with(Arc::new(self.space(person, base, id)?)))
    }

    /// The endpoint a host binds at `urn:iki:ui:preference:person:{p}:name:{setting}`.
    ///
    /// Every verb requires `urn:cap:principal:*` (a caller with exactly one principal; root
    /// holds every scope) and is existence-sensitive, so the kernel collapses a refusal of that
    /// floor to `NotFound`; the handler then admits only the person themself
    /// ([`ikigai_core::Capability::acts_as`]), answering anyone else `NotFound` too.
    pub fn endpoint(&self) -> FnEndpoint {
        let store = self.clone();
        FnEndpoint::new("ui-preference", move |inv: &Invocation<'_>| {
            // The template binds `{p}` up to the FIRST `:name:`; a person's IRI may hold one,
            // so the name is split on the last ([`parse_name`]).
            let iri = inv.request.target.to_string();
            let Some((person, name)) = parse_name(&iri) else {
                return Err(Error::NotFound(iri));
            };
            // Only the person: anyone else learns nothing, not even whether it exists.
            if !inv.capability.acts_as(person) {
                return Err(Error::NotFound(iri));
            }
            let name = name.to_string();
            let key = (person.to_string(), name.clone());
            let empty = || Representation::new(ReprType::new(setting::MEDIA_TYPE), Vec::new());
            match inv.request.verb {
                Verb::Source => {
                    let value = store.held().get(&key).cloned();
                    value
                        .map(|v| Representation::new(ReprType::new(setting::MEDIA_TYPE), v))
                        .ok_or(Error::NotFound(iri))
                }
                Verb::Exists => {
                    if store.held().contains_key(&key) {
                        Ok(empty())
                    } else {
                        Err(Error::NotFound(iri))
                    }
                }
                Verb::Sink => {
                    let value = sunk_value(inv)?;
                    if !admits(&name, &value) {
                        // The setting is named; the value never is.
                        return Err(Error::InvalidArgument {
                            name: "value".into(),
                            detail: format!("not a value of `{name}`"),
                        });
                    }
                    store.held().insert(key, value);
                    Ok(empty())
                }
                Verb::Delete => {
                    store.held().remove(&key);
                    Ok(empty())
                }
                _ => Err(Error::NotFound(iri)),
            }
        })
        .with_description(description())
    }
}

/// The scope every verb of a preference requires: a caller carrying a principal. A narrower
/// scope name (one for preferences alone) is an open decision.
pub const REQUIRES: &str = "urn:cap:principal:*";

fn bindings() -> [ArgSpec; 2] {
    [
        ArgSpec::new("p")
            .summary("the person, an IRI")
            .class("http://www.w3.org/2001/XMLSchema#anyURI")
            .binding(),
        ArgSpec::new("setting")
            .summary("the setting, or `profile`")
            .class(crate::XSD_STRING)
            .binding()
            .one_of(settable_names()),
    ]
}

fn verb(verb: Verb, summary: &str) -> ActionSpec {
    let [p, s] = bindings();
    ActionSpec::new(verb)
        .summary(summary)
        .requires(REQUIRES)
        .existence_sensitive()
        .input(p)
        .input(s)
}

fn description() -> Description {
    Description::new("ui-preference")
        .title("A person's preference")
        .summary(
            "One person's value for one UI setting, or the profile they chose. Readable and \
             writable only by that person; anyone else is answered NotFound.",
        )
        .action(verb(Verb::Source, "The value.").output(setting::MEDIA_TYPE))
        .action(
            verb(
                Verb::Sink,
                "Store the value, given as `value` or as `content`.",
            )
            .input(
                ArgSpec::new("value")
                    .summary("one of the setting's values")
                    .class(crate::XSD_STRING)
                    .optional(),
            )
            .input(
                ArgSpec::new("content")
                    .summary("the value, as a body (a piped value)")
                    .class(crate::XSD_STRING)
                    .optional(),
            )
            .output(setting::MEDIA_TYPE),
        )
        .action(verb(Verb::Delete, "Clear the preference.").output(setting::MEDIA_TYPE))
        .action(verb(Verb::Exists, "Whether the person set it.").output(setting::MEDIA_TYPE))
        .verb(Verb::Meta)
}

/// The value a Sink carries: `value`, else the `content` body.
fn sunk_value(inv: &Invocation<'_>) -> Result<String, Error> {
    let bytes = if inv.request.args.contains_key("value") {
        inv.inline_str("value")?.as_bytes().to_vec()
    } else if inv.request.args.contains_key("content") {
        inv.inline_arg("content")?.to_vec()
    } else {
        return Err(Error::MissingArgument("value".into()));
    };
    if bytes.len() > setting::MAX_VALUE + 2 {
        return Err(Error::InvalidArgument {
            name: "value".into(),
            detail: format!("over {} bytes", setting::MAX_VALUE),
        });
    }
    String::from_utf8(bytes)
        .map(|v| v.trim().to_string())
        .map_err(|_| Error::InvalidArgument {
            name: "value".into(),
            detail: "not UTF-8".into(),
        })
}

/// `urn:iki:ui:profile:name:{profile}` in the root: a profile's lines.
pub(crate) fn profile_endpoint() -> FnEndpoint {
    FnEndpoint::new("ui-profile-name", |inv: &Invocation<'_>| {
        let name = inv.bindings.get("profile").unwrap_or_default();
        let (_, text) = PROFILES
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| Error::NotFound(format!("{PROFILE}{name}")))?;
        Ok(
            Representation::new(ReprType::new(setting::MEDIA_TYPE), text.as_bytes().to_vec())
                .cacheable(),
        )
    })
    .with_description(
        Description::new("ui-profile-name")
            .title("A UI profile")
            .summary("A named set of setting values, one `name value` per line.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                ArgSpec::new("profile")
                    .summary("the profile")
                    .class(crate::XSD_STRING)
                    .binding()
                    .one_of(PROFILES.iter().map(|(n, _)| *n)),
            )
            .output(setting::MEDIA_TYPE),
    )
}

/// The preferences screen for `person`, generated from the settings' own contracts: one form
/// per setting ([`setting::ACCESS`], then the profile), each a choice of its closed values with
/// the person's current answer selected, posting `value=` to the person's preference. The page's
/// one status region announces a change; the form keeps focus (the HTML face's form handling).
pub fn screen(person: &str, stack: &Stack) -> Result<Node, Error> {
    let mut forms = Vec::new();
    for (name, _, values) in setting::ACCESS {
        let current = stack.resolve(name).map(|r| r.value);
        let input = crate::form::Input {
            name: "value".into(),
            summary: format!("The {name} setting."),
            required: true,
            input: crate::form::InputType::Text,
            one_of: Some(values.iter().map(|v| v.to_string()).collect()),
            default: current,
        };
        forms.push(crate::form::form(
            &label(name),
            &format!("Your preference for {name}."),
            &self::key(person, name),
            &[input],
        )?);
    }
    let profiles = crate::form::Input {
        name: "value".into(),
        summary: "A profile sets several settings at once.".into(),
        required: true,
        input: crate::form::InputType::Text,
        one_of: Some(PROFILES.iter().map(|(n, _)| n.to_string()).collect()),
        default: None,
    };
    forms.push(crate::form::form(
        "Profile",
        "A profile applies several settings; a single preference beats it.",
        &self::key(person, PROFILE_SETTING),
        &[profiles],
    )?);
    let node = Node {
        kind: "group".into(),
        hint: BTreeMap::new(),
        replacement: None,
        properties: [("label".to_string(), Value::Text("Preferences".into()))].into(),
        children: forms,
    };
    crate::model::validate(&node)?;
    Ok(node)
}

fn label(name: &str) -> String {
    match name {
        "motion" => "Motion",
        "contrast" => "Contrast",
        "text-scale" => "Text scale (percent)",
        "spacing" => "Spacing",
        "target-size" => "Target size",
        other => other,
    }
    .to_string()
}
