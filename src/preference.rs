//! A person's preferences and profiles (ledger #5203, design `docs/design/ui-config.md`,
//! sections 1, 2 and 7, and the owner's decisions of 2026-12-23 recorded in
//! `docs/design/accessibility-preferences.md`, decision 12).
//!
//! | Name | Kind | What it is |
//! |---|---|---|
//! | `urn:iki:ui:preference:person:{p}` | resource | person `p`'s preferences, ONE resource: Source answers `name value` lines, Sink sets only the names its body gives (an empty value removing one; decision 27), Delete clears it, Exists says whether any pair is stored; by that person only ([`Preferences`]) |
//! | `urn:iki:ui:profile:name:{profile}` | list of names | a profile's setting values, one `name value` per line, from `assets/profile/` ([`PROFILES`]) |
//!
//! Saving one preference changes only that one (decision 27, ledger #5284): a Sink's body is a
//! patch ([`parse_patch`]), merged into the stored set ([`merge`]) in one step under the
//! store's lock. A name the body leaves out stays as stored, a stored name this version does
//! not know (written by a newer version, or a `config` the host no longer offers) included; a
//! name with an empty value ("No preference" on the form) removes that name; a body that names
//! nothing changes nothing and says so; one bad name or value writes nothing.
//!
//! The pairs are the resource's BODY, never part of its name, so a write's name (in a trace or
//! door line) never says which setting a person set. A stored `profile` pair names the profile
//! the person chose.
//!
//! A preference is readable and writable only by its person ([`ikigai_core::Capability::acts_as`]).
//! Anyone else is answered `NotFound`, as if it did not exist: the endpoint is declared
//! existence-sensitive. No value is ever written to a log line or put in an error message.
//!
//! The host's root capability reads, writes and deletes every person's preferences
//! ([`ikigai_core::Capability::acts_as`] is true of root for everyone). Preferences are held in memory ([`Preferences`]) and lost when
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

/// A person's preferences are `{PREFIX}{p}`.
pub const PREFIX: &str = "urn:iki:ui:preference:person:";
/// A profile is `{PROFILE}{profile}`.
pub const PROFILE: &str = "urn:iki:ui:profile:name:";
/// The pair whose value is a profile name.
pub const PROFILE_SETTING: &str = "profile";
/// The longest body a Sink takes, in bytes, checked before it is parsed.
pub const MAX_BODY: usize = 1024;
/// What Source answers, and what a Sink takes with no `content-type`: `name value` lines.
pub const MEDIA_TYPE: &str = setting::MEDIA_TYPE;
/// The form body a Sink takes, as an HTML form posts it.
pub const FORM: &str = "application/x-www-form-urlencoded";
/// The profiles this crate ships, as data files: name and `name value` lines.
pub const PROFILES: &[(&str, &str)] = &[
    ("calm", include_str!("../assets/profile/calm.txt")),
    (
        "low-vision",
        include_str!("../assets/profile/low-vision.txt"),
    ),
];

/// Person `person`'s preferences, `urn:iki:ui:preference:person:{p}`. Refused when `person` is
/// not an IRI (or holds a space, a brace, an angle bracket, a quote or a control character).
pub fn name(person: &str) -> Result<String, Error> {
    let segment = !person.is_empty()
        && !person.contains([' ', '{', '}', '<', '>', '"'])
        && !person.chars().any(char::is_control);
    if !segment || ikigai_core::Iri::parse(person).is_err() {
        return Err(Error::InvalidArgument {
            name: "p".into(),
            detail: "not a person's IRI".into(),
        });
    }
    Ok(key(person))
}

/// A preferences IRI's person, or `None` when it is not one.
pub fn parse_name(iri: &str) -> Option<&str> {
    let person = iri.strip_prefix(PREFIX)?;
    name(person).ok().map(|_| person)
}

/// A person's preferences' name, unchecked: the thread a Sink to it cuts.
fn key(person: &str) -> String {
    format!("{PREFIX}{person}")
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

/// The values a person may choose for `setting`: its closed list, the themes, or the profiles.
pub fn choices(setting: &str) -> Vec<&'static str> {
    match setting {
        PROFILE_SETTING => PROFILES.iter().map(|(n, _)| *n).collect(),
        "theme" => crate::THEMES.to_vec(),
        other => setting::values_of(other).unwrap_or_default().to_vec(),
    }
}

/// Whether `value` may be stored for `setting`: one of [`choices`].
fn admits(setting: &str, value: &str) -> bool {
    settable(setting) && choices(setting).contains(&value)
}

/// One person's stated pairs, by setting.
pub type Pairs = BTreeMap<String, String>;

/// What one Sink changes, by setting: `Some(value)` sets the name, `None` (the body's empty
/// value) removes it. A name not in it is left as it is stored (decision 27).
pub type Patch = BTreeMap<String, Option<String>>;

/// `held` with `patch` laid over it: each name in `patch` set or removed, every other name in
/// `held` kept, a name this version does not know included (decision 27, rule 6).
pub fn merge(held: &mut Pairs, patch: &Patch) {
    for (name, value) in patch {
        match value {
            Some(v) => {
                held.insert(name.clone(), v.clone());
            }
            None => {
                held.remove(name);
            }
        }
    }
}

/// A body's stated pairs, as a replace of an empty set would store them: [`parse_patch`]'s
/// set values, and a body with no pair refused. A screen reads a set this way; a Sink does not
/// (it merges [`parse_patch_offering`]'s patch, decision 27).
pub fn parse_body(content: &[u8], content_type: Option<&str>) -> Result<Pairs, Error> {
    parse_body_offering(content, content_type, &[])
}

/// [`parse_body`] where the host offers the ui-configs `configs` ([`parse_patch_offering`]).
pub fn parse_body_offering(
    content: &[u8],
    content_type: Option<&str>,
    configs: &[String],
) -> Result<Pairs, Error> {
    let patch = parse_patch_offering(content, content_type, configs)?;
    if patch.is_empty() {
        return Err(Error::InvalidArgument {
            name: "content".into(),
            detail: "no pair".into(),
        });
    }
    Ok(patch
        .into_iter()
        .filter_map(|(n, v)| Some((n, v?)))
        .collect())
}

/// Check a Sink's body, all or nothing: at most [`MAX_BODY`] bytes (checked before it is
/// parsed), `name value` lines ([`MEDIA_TYPE`], or no media type) or a form body ([`FORM`]),
/// each name once and one a person sets ([`settable_names`]), each value admitted. A name with
/// a value sets it; a name with an empty value removes it (`None`); a name the body leaves out
/// is not in the patch, so a Sink leaves it as stored ([`merge`], decision 27). A form field
/// with no name (a submit button's) is no pair; a body with no pair is the empty patch, which
/// changes nothing.
/// A refusal never repeats a token from the body it did not know: a name that is not one a
/// person sets is refused without quoting it (it may be a value, `reduce motion`). The two
/// refusals about a known setting (given twice, not one of its values) name the setting, so
/// the person is told which control is in error, and never the value.
pub fn parse_patch(content: &[u8], content_type: Option<&str>) -> Result<Patch, Error> {
    parse_patch_offering(content, content_type, &[])
}

/// [`parse_patch`] where the host offers the ui-configs `configs` (ledger #5204): `config` is
/// then a name a person sets, its value one of `configs`. With none offered (switching off),
/// a body naming `config` is refused as any name a person does not set, never quoting it (a
/// `config` already stored is kept by a Sink all the same: [`merge`]).
pub fn parse_patch_offering(
    content: &[u8],
    content_type: Option<&str>,
    configs: &[String],
) -> Result<Patch, Error> {
    let settable = |n: &str| settable(n) || (n == crate::setting::CONFIG && !configs.is_empty());
    let admits = |n: &str, v: &str| {
        if n == crate::setting::CONFIG {
            configs.iter().any(|c| c == v)
        } else {
            admits(n, v)
        }
    };
    let refuse = |detail: String| Error::InvalidArgument {
        name: "content".into(),
        detail,
    };
    if content.len() > MAX_BODY {
        return Err(refuse(format!("over {MAX_BODY} bytes")));
    }
    let text = std::str::from_utf8(content).map_err(|_| refuse("not UTF-8".into()))?;
    let media = content_type
        .map(|t| {
            t.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .filter(|t| !t.is_empty());
    let pairs: Vec<(String, String)> = match media.as_deref() {
        None | Some("text/plain") => text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| {
                let (n, v) = l.split_once(' ').unwrap_or((l, ""));
                (n.to_string(), v.trim().to_string())
            })
            .collect(),
        // A field with no name carries nothing: htmx sends the clicked submit button, which has
        // none, as `=`.
        Some(FORM) => ikigai_fn::html::form_pairs(text.trim())
            .map_err(|_| refuse("not a form body".into()))?
            .into_iter()
            .filter(|(n, _)| !n.is_empty())
            .map(|(n, v)| (n, v.trim().to_string()))
            .collect(),
        Some(_) => {
            return Err(refuse(format!(
                "not a media type preferences take ({MEDIA_TYPE}, {FORM})"
            )))
        }
    };
    let mut stated = Patch::new();
    for (n, v) in pairs {
        if !settable(&n) {
            // Never quoted: what stands in the name's place may be a value (`reduce motion`).
            return Err(refuse(
                "a name in the body is not a setting a person sets".into(),
            ));
        }
        if stated.contains_key(&n) {
            return Err(refuse(format!("`{n}` is given twice")));
        }
        if v.is_empty() {
            stated.insert(n, None);
            continue;
        }
        if !admits(&n, &v) {
            return Err(refuse(format!("not a value of `{n}`")));
        }
        stated.insert(n, Some(v));
    }
    Ok(stated)
}

/// Pairs as Source answers them: `name value` lines, in name order.
pub fn lines(pairs: &Pairs) -> String {
    pairs.iter().map(|(n, v)| format!("{n} {v}\n")).collect()
}

/// The host's store of every person's preferences, in memory: person to their pairs. Cloning
/// shares it.
#[derive(Clone, Default)]
pub struct Preferences {
    held: Arc<Mutex<BTreeMap<String, Pairs>>>,
    /// The host's ui-configs, when it offers them ([`Preferences::offering`]).
    configs: Option<crate::config::Configs>,
}

/// A count only: never a person's id or a value.
impl std::fmt::Debug for Preferences {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preferences")
            .field("people", &self.held().len())
            .finish()
    }
}

impl Preferences {
    /// The empty store.
    pub fn new() -> Self {
        Self::default()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Pairs>> {
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `person`'s stated pairs (empty when they stated none).
    pub fn of(&self, person: &str) -> Pairs {
        self.held().get(person).cloned().unwrap_or_default()
    }

    /// These preferences with the host's ui-configs (ledger #5204): `config` joins the names a
    /// person sets, its choices [`crate::config::Configs::choosable`] (none when switching is
    /// off: the host pins it, so the preferences screen does not offer it and a body naming it
    /// is refused), and [`Preferences::space`] layers the active config's setting defaults in at
    /// [`Source::UiConfig`], read from its source through the kernel. Shares the store.
    pub fn offering(mut self, configs: crate::config::Configs) -> Self {
        self.configs = Some(configs);
        self
    }

    /// The configs a person may choose here: empty unless the host offers a choice.
    pub fn config_choices(&self) -> Vec<String> {
        match &self.configs {
            Some(c) if c.offers_choice() => c.choosable(),
            _ => Vec::new(),
        }
    }

    /// `stack` with `person`'s preferences layered in at [`Source::Preference`]: their
    /// profile's values, then each single preference over them. One read of the store. When the
    /// host offers ui-configs ([`Preferences::offering`]), its policy too
    /// ([`crate::config::Configs::host`]: `config` is the host's default, pinned when switching
    /// is off).
    ///
    /// The active config's setting defaults are NOT here: they are its source's, read through
    /// the kernel when a setting is asked ([`Preferences::space`],
    /// [`crate::config::Configs::layer`]), so an edit to the source reaches every answer that
    /// took a value from it. They sit below the person's preference, so a config's default for
    /// an accessibility setting applies only where the person stated nothing.
    pub fn stack(&self, person: &str, stack: Stack) -> Stack {
        let stack = self.stack_pairs(person, stack);
        match &self.configs {
            Some(configs) => configs.host(stack),
            None => stack,
        }
    }

    fn stack_pairs(&self, person: &str, stack: Stack) -> Stack {
        let mine = self.of(person);
        let mut stack = stack;
        if let Some(chosen) = mine.get(PROFILE_SETTING) {
            for (s, v) in profile(chosen).unwrap_or_default() {
                stack = stack.clone().set(Source::Preference, s, v).unwrap_or(stack);
            }
        }
        for (s, v) in mine.iter().filter(|(s, _)| *s != PROFILE_SETTING) {
            stack = stack.clone().set(Source::Preference, s, v).unwrap_or(stack);
        }
        stack
    }

    /// The screen space for `person`: named `id` alone (one id per person, never a value),
    /// binding every setting. Each setting reads `person`'s current preferences when asked,
    /// layered over `base` ([`Preferences::stack`]), and hangs its answer from the person's one
    /// preferences resource, so a Sink or Delete to it cuts every setting and every page that
    /// read one: the same scope then answers the new value.
    ///
    /// Only for `person`: a caller for whom [`ikigai_core::Capability::acts_as`] is false
    /// (another person handed this space by mistake) gets `base`'s answer, never `person`'s.
    ///
    /// Its answers are cacheable and keyed on the id, never on `base`: two spaces with one id and
    /// different bases SERVE EACH OTHER'S VALUES. So a host gives one id to one person and one
    /// fixed base, and never puts a request's explicit values into `base`: it injects them as a
    /// second, UNNAMED space ahead of this one ([`setting::request_space`]), so a value given
    /// once is never served to a later request without it ([`Preferences::request_space`],
    /// which binds no accessibility setting the person stated: their stated value holds against
    /// the request as it does against a pin).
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
            Arc::new(
                move |inv: &Invocation<'_>, setting: &'static str| -> setting::AnswerFuture<'_> {
                    let store = store.clone();
                    let person = person.clone();
                    let base = base_for.clone();
                    Box::pin(async move {
                        if !inv.capability.acts_as(&person) {
                            return base.resolve(setting);
                        }
                        inv.depends_on(self::key(&person));
                        let stack = store.stack(&person, base);
                        match &store.configs {
                            // `config` itself is the choice as the stack resolves it (the
                            // host's pin, the person's pair): where it is not available here,
                            // the host's screens fall back and say so ([`crate::config`]).
                            Some(_) if setting == setting::CONFIG => stack.resolve(setting),
                            // The active config's defaults, read from its source through the
                            // kernel under this caller's capability: the source is then this
                            // answer's dependency too, so an edit to it cuts the answer.
                            Some(configs) => configs.layer(inv, stack).await.0.resolve(setting),
                            None => stack.resolve(setting),
                        }
                    })
                },
            ),
        )
    }

    /// One request's explicit values for `person`, as an UNNAMED space a host injects ahead of
    /// [`Preferences::space`] ([`setting::request_space`] over [`Preferences::stack`]): it binds
    /// no setting `base` pins and no accessibility setting ([`setting::is_accessibility`]) the
    /// person stated, by a pair (`auto` included) or their profile, so their stated value holds
    /// and the request fills only what they left unstated. Refused, naming the setting and never
    /// the value, as [`setting::request_space`] is.
    pub fn request_space(
        &self,
        person: &str,
        base: &Stack,
        values: &[(&str, &str)],
    ) -> Result<ikigai_core::EndpointSpace, crate::ConfigError> {
        setting::request_space(&self.stack(person, base.clone()), values)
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

    /// The endpoint a host binds at `urn:iki:ui:preference:person:{p}`.
    ///
    /// Source answers the stated pairs as `name value` lines ([`MEDIA_TYPE`]); Sink takes
    /// `content` ([`parse_patch`]) and changes ONLY the names it gives (decision 27): a value
    /// sets that name, an empty value removes it, and every stored name the body leaves out,
    /// one this version does not know included, stays as it is. It answers one sentence
    /// ([`SAID`]): [`SAVED_SENTENCE`], or [`NOTHING_NAMED`] when the body names nothing (and
    /// nothing is written). The read of the stored set and the write of the merged one are one
    /// step under the store's lock. Delete clears every pair; Exists says whether any pair is
    /// stored.
    ///
    /// Every verb requires `urn:cap:principal:*` (root holds every scope) and is
    /// existence-sensitive. Who answers what:
    ///
    /// - a caller with NO principal fails the kernel's capability floor, and the kernel, as the
    ///   action is existence-sensitive, answers `Unresolved` (the endpoint never runs);
    /// - a caller with TWO principals passes the floor (it holds a principal scope), and the
    ///   handler answers `NotFound`: [`ikigai_core::Capability::acts_as`] admits no one-of-two;
    /// - another person passes the floor, and the handler answers `NotFound`;
    /// - the person themself, or root, is served.
    ///
    /// `Unresolved` and `NotFound` both say the name does not exist; neither says whether it
    /// does.
    pub fn endpoint(&self) -> FnEndpoint {
        let store = self.clone();
        FnEndpoint::new("ui-preference", move |inv: &Invocation<'_>| {
            let iri = inv.request.target.to_string();
            // The kernel cuts a write's target whenever this ran, unless it is told nothing was
            // written: every return that stores nothing says so, so a refused write (another
            // person's, or a refused body) never recomputes the person's settings and pages.
            let Some(person) = parse_name(&iri) else {
                inv.nothing_written();
                return Err(Error::NotFound(iri));
            };
            // Only the person: anyone else learns nothing, not even whether it exists.
            if !inv.capability.acts_as(person) {
                inv.nothing_written();
                return Err(Error::NotFound(iri));
            }
            let person = person.to_string();
            let empty = || Representation::new(ReprType::new(MEDIA_TYPE), Vec::new());
            match inv.request.verb {
                Verb::Source => {
                    let mine = store.of(&person);
                    if mine.is_empty() {
                        return Err(Error::NotFound(iri));
                    }
                    Ok(Representation::new(
                        ReprType::new(MEDIA_TYPE),
                        lines(&mine).into_bytes(),
                    ))
                }
                Verb::Exists => {
                    if store.held().contains_key(&person) {
                        Ok(empty())
                    } else {
                        Err(Error::NotFound(iri))
                    }
                }
                Verb::Sink => {
                    let parsed = (|| {
                        let content = crate::args::inline_arg(inv, "content")?.to_vec();
                        let media = if crate::args::given(inv, "content-type") {
                            Some(crate::args::inline_str(inv, "content-type")?.to_string())
                        } else {
                            None
                        };
                        parse_patch_offering(&content, media.as_deref(), &store.config_choices())
                    })();
                    let patch = parsed.inspect_err(|_| inv.nothing_written())?;
                    if patch.is_empty() {
                        inv.nothing_written();
                        return Ok(said(NOTHING_NAMED));
                    }
                    // The read of the stored set and the write of the merged one are one step:
                    // the store's lock is held from one to the other, so two saves naming
                    // different settings, sent at once, both land.
                    let mut held = store.held();
                    let mut mine = held.remove(&person).unwrap_or_default();
                    merge(&mut mine, &patch);
                    if !mine.is_empty() {
                        held.insert(person, mine);
                    }
                    Ok(said(SAVED_SENTENCE))
                }
                Verb::Delete => {
                    store.held().remove(&person);
                    Ok(empty())
                }
                _ => {
                    inv.nothing_written();
                    Err(Error::NotFound(iri))
                }
            }
        })
        .with_description(description())
    }
}

/// The scope every verb of a preference requires: a caller carrying a principal. A narrower
/// scope name (one for preferences alone) is an open decision.
pub const REQUIRES: &str = "urn:cap:principal:*";

fn verb(verb: Verb, summary: &str) -> ActionSpec {
    ActionSpec::new(verb)
        .summary(summary)
        .requires(REQUIRES)
        .existence_sensitive()
        .input(
            ArgSpec::new("p")
                .summary("the person, an IRI")
                .class("http://www.w3.org/2001/XMLSchema#anyURI")
                .binding(),
        )
}

fn description() -> Description {
    Description::new("ui-preference")
        .title("A person's preferences")
        .summary(
            "One person's preferences for the UI settings, the profile they chose among them, \
             as `name value` lines. Readable and writable only by that person; anyone else is \
             answered NotFound.",
        )
        .action(
            verb(Verb::Source, "The stated pairs, one `name value` per line.").output(MEDIA_TYPE),
        )
        .action(
            verb(
                Verb::Sink,
                "Set only the names the body gives: `name value` lines, or a form body. A \
                 name with an empty value removes that name's value; every name the body \
                 leaves out stays as stored. A body naming nothing changes nothing and says \
                 so. One bad name or value writes nothing. Answers one sentence.",
            )
            .input(
                ArgSpec::new("content")
                    .summary("the pairs, at most 1024 bytes")
                    .class(crate::XSD_STRING),
            )
            .input(
                ArgSpec::new("content-type")
                    .summary("the body's media type, as a door names it: text/plain or a form's")
                    .class(crate::XSD_STRING)
                    .optional(),
            )
            .output(SAID),
        )
        .action(verb(Verb::Delete, "Clear every pair.").output(MEDIA_TYPE))
        .action(verb(Verb::Exists, "Whether the person stated any.").output(MEDIA_TYPE))
        .verb(Verb::Meta)
}

/// A Sink's answer: its one sentence, for the person who made the change, marked for the
/// shell's script to say in the page's status region ([`screen_at`]).
fn said(sentence: &str) -> Representation {
    Representation::new(
        ReprType::new(SAID),
        format!(
            "<p data-ui-said data-ui-keep>{}</p>",
            ikigai_fn::html::html_text(sentence)
        )
        .into_bytes(),
    )
}

/// A Sink's sentence when it stored its patch.
pub const SAVED_SENTENCE: &str = "Your preferences are saved.";
/// A Sink's sentence when its body named no preference: nothing was changed.
pub const NOTHING_NAMED: &str = "Nothing was changed: no preference was named.";

/// What a Sink answers: one HTML sentence.
pub const SAID: &str = "text/html; charset=utf-8";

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

/// The label of the "nothing stated" option every choice opens with.
pub const NO_PREFERENCE: &str = "No preference";

/// The preferences screen for `person` ([`screen_at`]), posting through the html face's submit
/// rule (`/resolution/iri/{name}`).
pub fn screen(person: &str, stated: &Pairs) -> Result<Node, Error> {
    screen_at(person, stated, None)
}

/// The preferences screen for `person`, generated from the settings' own contracts: ONE form
/// posting to the person's preferences, with a choice per setting a person sets
/// ([`settable_names`]: the accessibility settings, the theme, then the profile), each labeled
/// by the setting and opening with [`NO_PREFERENCE`] (an empty value), the stated value
/// selected, and one Save. The form sends every name it holds, and a save changes only the
/// names sent (decision 27), so choosing "No preference" clears that one and a stored name the
/// form does not hold is kept. `action` is a door path of the host's (`None`: the html face's submit rule).
///
/// Every setting on it is an accessibility setting ([`setting::is_accessibility`]), whose
/// stated value neither a host's pin nor a request's value overrides, so each is always a
/// choice here, never "This host fixes it", and what the person states holds on every screen.
///
/// A Sink answers one sentence
/// marked `data-ui-said data-ui-keep`: the shell's script swaps the form for its re-rendered
/// self and says the sentence in the page's one status region (`#status`).
pub fn screen_at(person: &str, stated: &Pairs, action: Option<&str>) -> Result<Node, Error> {
    screen_offering(person, stated, action, &[])
}

/// [`screen_at`] where the host offers the ui-configs `configs` (ledger #5204): the same ONE
/// form, with a "Layout" choice among `configs` after the others, so saving it sends every
/// name and never clears the person's other preferences. With no configs (switching off) it
/// is [`screen_at`]'s screen exactly.
pub fn screen_offering(
    person: &str,
    stated: &Pairs,
    action: Option<&str>,
    configs: &[String],
) -> Result<Node, Error> {
    let names: Vec<&str> = settable_names()
        .chain((!configs.is_empty()).then_some(crate::setting::CONFIG))
        .collect();
    let inputs: Vec<crate::form::Input> = names
        .into_iter()
        .map(|name| crate::form::Input {
            name: name.to_string(),
            summary: if name == PROFILE_SETTING {
                "A profile sets several settings at once; a single preference beats it.".into()
            } else if name == crate::setting::CONFIG {
                "The arrangement of screens your pages open in.".into()
            } else {
                String::new()
            },
            required: false,
            input: crate::form::InputType::Text,
            one_of: Some(if name == crate::setting::CONFIG {
                configs.to_vec()
            } else {
                choices(name).iter().map(|v| v.to_string()).collect()
            }),
            default: stated.get(name).cloned(),
        })
        .collect();
    let mut form = crate::form::form(
        "Your preferences",
        if configs.is_empty() {
            "Each setting you state holds on every screen: neither this host nor a request overrides it."
        } else {
            "Each setting you state holds on every screen: neither this host nor a request overrides it. The layout is yours to choose among this host's."
        },
        &key(person),
        &inputs,
    )?;
    for child in &mut form.children {
        match child.kind.as_str() {
            "choice" => {
                let name = match child.properties.get("name") {
                    Some(Value::Text(n)) => n.clone(),
                    _ => continue,
                };
                child
                    .properties
                    .insert("label".into(), Value::Text(label(&name)));
                child.children.insert(0, no_preference());
            }
            "button" => {
                child
                    .properties
                    .insert("label".into(), Value::Text("Save preferences".into()));
            }
            _ => {}
        }
    }
    if let Some(path) = action {
        form.properties
            .insert("action".into(), Value::Text(path.to_string()));
    }
    crate::model::validate(&form)?;
    Ok(form)
}

/// The option that states nothing: an empty `value`, so the face submits the empty string, and
/// it is the one selected while the choice has no value.
fn no_preference() -> Node {
    Node {
        kind: "option".into(),
        hint: BTreeMap::new(),
        replacement: None,
        properties: [
            ("label".to_string(), Value::Text(NO_PREFERENCE.into())),
            ("value".to_string(), Value::Text(String::new())),
        ]
        .into(),
        children: Vec::new(),
    }
}

/// A setting's label on the preferences screen.
pub fn label(name: &str) -> String {
    match name {
        "motion" => "Motion",
        "text-scale" => "Text scale (percent)",
        "spacing" => "Spacing",
        "target-size" => "Target size",
        "theme" => "Theme",
        PROFILE_SETTING => "Profile",
        crate::setting::CONFIG => "Layout",
        other => other,
    }
    .to_string()
}
