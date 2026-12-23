//! Settings as resources (ledger #3361): a screen's target, theme, locale, density and viewer,
//! and the accessibility settings of [`ACCESS`] (ledger #5203: motion, text-scale, spacing,
//! target-size, each a closed list; contrast is asked for through the theme, `high-contrast`),
//! are names, `urn:iki:ui:setting:name:{name}`, answered by the SPACE the screen runs in, never
//! passed to a face as an argument.
//!
//! [`crate::space`] answers every setting ([`all_names`]) with its default ([`DEFAULTS`],
//! [`ACCESS`]), from the root. A host that runs a screen in another binding builds a SCREEN SPACE ([`screen_space`],
//! a named space binding some of the names) and injects it for the request with
//! `Kernel::issue_in` ([`scope`]): the screen space sits ahead of the root, so it answers the
//! names it binds and the root answers the rest. Only the kernel's holder can place a corridor
//! ahead of the root (an endpoint can only narrow: `Invocation::confine`), which is why the host
//! injects it and a face never does.
//!
//! The face `urn:iki:ui:face:screen:{screen}` ([`crate::target`]) reads
//! [`TARGET`] from the space it runs in. Each screen space is named, and the name is part of
//! every cache key under it, so two bindings of the settings cache separately; within one,
//! every answer stays keyed on the caller's capability fingerprint.
//!
//! A value is text: nonempty, at most [`MAX_VALUE`] bytes, no control characters.
//!
//! [`Stack`] is the full order (design `docs/design/ui-config.md`, section 2), nearest last:
//! the library's default, the host's configuration, the active ui-config's defaults (empty
//! until that resource exists), the person's preference ([`crate::preference`]), an explicit
//! value in the request. The last present wins, with one exception: an accessibility setting
//! ([`is_accessibility`]) the person stated is theirs, and neither a host's pin nor a request
//! value overrides it (decided 2026-12-23). A host can pin a setting. [`Stack::space`] is named by its id alone,
//! never by a value; a host that layers a person's preferences in uses
//! [`crate::preference::Preferences::space`], whose settings read the person's current values
//! when asked and hang from their one preferences resource, so a write recomputes every page
//! that read one. No face reads an accessibility setting yet: only each one's default holds.

use std::sync::Arc;

use ikigai_core::{
    ArgSpec, AsyncFnEndpoint, Description, EndpointSpace, Error, Exact, FnEndpoint, Invocation,
    InvokeFuture, Iri, ReprType, Representation, Request, Scope, Verb,
};

/// A setting's name is this plus `{name}`.
pub const PREFIX: &str = "urn:iki:ui:setting:name:";
/// The face's target, a [`crate::target::NAMES`] name.
pub const TARGET: &str = "urn:iki:ui:setting:name:target";
/// The settings a screen runs under.
pub const NAMES: [&str; 5] = ["target", "theme", "locale", "density", "viewer"];
/// Each setting's default, the root's answer, in [`NAMES`]' order.
pub const DEFAULTS: [(&str, &str); 5] = [
    ("target", "html"),
    ("theme", "auto"),
    ("locale", "en"),
    ("density", "comfortable"),
    ("viewer", "anonymous"),
];
/// The accessibility settings (ledger #5203): each name, its default (today's behavior) and its
/// closed list of values. `auto` defers to what the face already follows: on the HTML face the
/// browser's stated preference (`prefers-reduced-motion`), through the token stylesheet's media
/// queries. Contrast is not among them: it is asked for through the theme (`high-contrast`),
/// which `prefers-contrast: more` already selects under `auto`.
pub const ACCESS: &[(&str, &str, &[&str])] = &[
    ("motion", "auto", &["auto", "reduce", "full"]),
    ("text-scale", "100", &["100", "125", "150", "200"]),
    ("spacing", "normal", &["normal", "wide"]),
    ("target-size", "standard", &["standard", "large"]),
];
/// The active ui-config ([`crate::config`], ledger #5204): `urn:iki:ui:setting:name:config`,
/// read through the stack like any setting. Its library default is [`CONFIG_DEFAULT`]; a host
/// names its own default at [`Source::Host`] and pins it when switching is off. Not an
/// accessibility setting.
pub const CONFIG: &str = "config";
/// The library's default ui-config.
pub const CONFIG_DEFAULT: &str = "default";
/// The stack's sources, in order, nearest last ([`Stack`]).
pub const SOURCES: &[Source] = &[
    Source::Library,
    Source::Host,
    Source::UiConfig,
    Source::Preference,
    Source::Request,
];
/// The longest setting value, in bytes.
pub const MAX_VALUE: usize = 256;
/// What a setting is served as.
pub const MEDIA_TYPE: &str = "text/plain; charset=utf-8";

/// Whether `name` is an accessibility setting, whose stated value neither a host's pin nor a
/// request value overrides ([`Stack`]): the [`ACCESS`] settings and `theme`, which carries contrast
/// (`high-contrast`). Decided 2026-12-23; the list is closed.
pub fn is_accessibility(name: &str) -> bool {
    name == "theme" || ACCESS.iter().any(|(n, _, _)| *n == name)
}

/// Every setting name: [`NAMES`], then [`ACCESS`]'s, then [`CONFIG`].
pub fn all_names() -> impl Iterator<Item = &'static str> {
    NAMES
        .into_iter()
        .chain(ACCESS.iter().map(|(n, _, _)| *n))
        .chain([CONFIG])
}

/// Whether `name` is a setting.
pub fn is_setting(name: &str) -> bool {
    all_names().any(|n| n == name)
}

/// The library's default for setting `name`.
pub fn default_of(name: &str) -> Option<&'static str> {
    DEFAULTS
        .iter()
        .map(|(n, v)| (*n, *v))
        .chain(ACCESS.iter().map(|(n, v, _)| (*n, *v)))
        .chain([(CONFIG, CONFIG_DEFAULT)])
        .find(|(n, _)| *n == name)
        .map(|(_, v)| v)
}

/// The closed list of values for setting `name`, if it has one (the [`ACCESS`] settings).
pub fn values_of(name: &str) -> Option<&'static [&'static str]> {
    ACCESS
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, _, v)| *v)
}

/// Whether `value` is a value of setting `name`: a setting value, and one of its closed list
/// when it has one.
pub fn admits(name: &str, value: &str) -> bool {
    value_ok(value) && values_of(name).is_none_or(|values| values.contains(&value))
}

fn invalid(detail: impl Into<String>) -> crate::ConfigError {
    crate::ConfigError(detail.into())
}

fn constant(id: &'static str, value: String) -> FnEndpoint {
    FnEndpoint::new(id, move |_: &Invocation<'_>| {
        Ok(Representation::new(ReprType::new(MEDIA_TYPE), value.clone().into_bytes()).cacheable())
    })
    .with_description(
        Description::new(id)
            .title("A UI setting")
            .summary("One setting a screen runs under, as text, bound by the host's screen space.")
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(MEDIA_TYPE),
    )
}

/// Whether `value` is a setting value.
pub fn value_ok(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_VALUE && !value.chars().any(char::is_control)
}

/// A screen space named `id` binding each `(name, value)` of `settings` at
/// `urn:iki:ui:setting:name:{name}`. A name that is not a setting ([`is_setting`]), a name
/// given twice, an invalid value or an `id` that is not an IRI is refused. For the full order
/// and pins, build a [`Stack`] instead.
pub fn screen_space(
    id: &str,
    settings: &[(&str, &str)],
) -> Result<EndpointSpace, crate::ConfigError> {
    let id = Iri::parse(id).map_err(|e| invalid(format!("`{id}` is not an IRI: {e}")))?;
    let mut space = EndpointSpace::new().named(id);
    let mut seen = Vec::new();
    for (name, value) in settings {
        if !is_setting(name) {
            return Err(invalid(format!(
                "`{name}` is not a setting ({})",
                all_names().collect::<Vec<_>>().join(", ")
            )));
        }
        if seen.contains(name) {
            return Err(invalid(format!("`{name}` is set twice")));
        }
        if !admits(name, value) {
            return Err(invalid(format!("`{name}`: not a setting value")));
        }
        seen.push(*name);
        space = space.bind(
            Exact::new(format!("{PREFIX}{name}")),
            constant("ui-setting", value.to_string()),
        );
    }
    Ok(space)
}

/// The scope a host issues a face request in: [`screen_space`] injected ahead of the root.
pub fn scope(id: &str, settings: &[(&str, &str)]) -> Result<Scope, crate::ConfigError> {
    Ok(Scope::empty().with(Arc::new(screen_space(id, settings)?)))
}

/// Read setting `name` in the space `inv` runs in.
pub async fn read(inv: &Invocation<'_>, name: &str) -> Result<String, Error> {
    let iri = Iri::parse(format!("{PREFIX}{name}")).map_err(|e| Error::InvalidArgument {
        name: "setting".into(),
        detail: e.to_string(),
    })?;
    let rep = inv.issue(Request::new(Verb::Source, iri)).await?;
    let value = String::from_utf8(rep.bytes).map_err(|_| Error::InvalidArgument {
        name: "setting".into(),
        detail: format!("{name}: not UTF-8"),
    })?;
    let value = value.trim().to_string();
    if !value_ok(&value) {
        return Err(Error::InvalidArgument {
            name: "setting".into(),
            detail: format!("{name}: not a setting value"),
        });
    }
    Ok(value)
}

/// `urn:iki:ui:setting:name:{name}` in the root: the default.
pub(crate) fn default_endpoint() -> FnEndpoint {
    FnEndpoint::new("ui-setting-name", |inv: &Invocation<'_>| {
        let name = inv.bindings.get("name").unwrap_or_default();
        let value = default_of(name)
            .ok_or_else(|| Error::NotFound(format!("{PREFIX}{name}: not a setting")))?;
        Ok(Representation::new(ReprType::new(MEDIA_TYPE), value.as_bytes().to_vec()).cacheable())
    })
    .with_description(
        Description::new("ui-setting-name")
            .title("A UI setting's default")
            .summary(
                "A setting a screen runs under (target, theme, locale, density, viewer, motion, \
                 text-scale, spacing, target-size, config), its default as text. A host's \
                 screen space, injected ahead of the root, answers the names it binds instead.",
            )
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .input(
                ArgSpec::new("name")
                    .summary("the setting")
                    .class(crate::XSD_STRING)
                    .binding()
                    .one_of(all_names()),
            )
            .output(MEDIA_TYPE),
    )
}

// --- the setting stack (ledger #5203, design `docs/design/ui-config.md`, section 2) --------

/// Where a setting's value came from: the stack's sources, farthest first. The last one present
/// wins, unless the host pinned the setting or it is an accessibility setting the person stated
/// ([`Stack`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Source {
    /// The library's default ([`default_of`]).
    Library,
    /// The host's configuration.
    Host,
    /// The active ui-config's setting defaults (ledger #5204,
    /// [`crate::config::Configs::layer`]): after the host's configuration, before the person's
    /// preference. Not the operator's configuration: that is [`Source::Host`].
    UiConfig,
    /// The person's own preference (a pair in `urn:iki:ui:preference:person:{p}`), or the
    /// value of the profile they chose, which a preference for one setting beats.
    Preference,
    /// An explicit value in the request. It wins over every other source, except for an
    /// accessibility setting ([`is_accessibility`]) the person stated: it fills such a setting
    /// only where the person stated none.
    Request,
}

impl Source {
    /// The source's word, as Meta states it.
    pub fn word(self) -> &'static str {
        match self {
            Source::Library => "library",
            Source::Host => "host",
            Source::UiConfig => "ui-config",
            Source::Preference => "preference",
            Source::Request => "request",
        }
    }
}

/// One setting's answer from a [`Stack`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Resolved {
    /// The value.
    pub value: String,
    /// The source it came from.
    pub source: Source,
    /// Whether the host pinned it, so the ui-config's defaults and the request were ignored,
    /// and, unless it is an accessibility setting ([`is_accessibility`]), the person's
    /// preference too. A pinned accessibility setting the person stated comes from
    /// [`Source::Preference`].
    pub pinned: bool,
}

/// The setting stack a host builds for one request and injects as a screen space ([`Stack::space`],
/// [`Stack::scope`]), as it does a [`screen_space`].
///
/// A setting resolves in one order, nearest last: the library's default, the host's
/// configuration, the active ui-config's defaults, the person's preference (a profile's values
/// first, then single preferences over them), an explicit value in the request. The last one
/// present wins, with one exception below. A setting the host pins keeps the host's value (or
/// the library's, if the host set none) and ignores the ui-config's defaults and the request;
/// its Meta says it is pinned.
///
/// An accessibility setting ([`is_accessibility`]) the person stated is theirs (decided
/// 2026-12-23): neither a host's pin nor an explicit value in the request overrides it.
/// "Stated" means [`Source::Preference`] holds it ([`Stack::states`]): a stored pair, `auto`
/// included, or the value of the profile they chose. A pin or a request value fills such a
/// setting only where the person stated none. Any other pinned setting ignores the person too,
/// and any other setting follows the request.
///
/// The stack holds values, never names of who set them: a person's preference is resolved into
/// it by the host, and nothing here writes a value to a log line or an error message. Its
/// `Debug` shows counts only, never a value (a stack can hold a person's preferences).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Stack {
    layers: std::collections::BTreeMap<Source, std::collections::BTreeMap<String, String>>,
    pinned: std::collections::BTreeSet<String>,
}

/// Counts only: how many values each source holds and how many settings are pinned, never a
/// value (a stack can hold a person's preferences) nor which settings were set.
impl std::fmt::Debug for Stack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("Stack");
        for (source, layer) in &self.layers {
            d.field(source.word(), &layer.len());
        }
        d.field("pinned", &self.pinned.len()).finish()
    }
}

impl Stack {
    /// The empty stack: every setting is the library's default.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set `name` to `value` at `source`, replacing what that source said before. A name that is
    /// not a setting, or a value the setting does not admit, is refused, naming the setting and
    /// never echoing the value. [`Source::Library`] is fixed and refused.
    pub fn set(
        mut self,
        source: Source,
        name: &str,
        value: &str,
    ) -> Result<Self, crate::ConfigError> {
        if source == Source::Library {
            return Err(invalid("the library's defaults are fixed"));
        }
        if !is_setting(name) {
            return Err(invalid(format!("`{name}` is not a setting")));
        }
        if !admits(name, value) {
            return Err(invalid(format!("`{name}`: not one of its values")));
        }
        self.layers
            .entry(source)
            .or_default()
            .insert(name.to_string(), value.to_string());
        Ok(self)
    }

    /// Remove what `source` says of `name`, if anything: a host drops a person's stored choice
    /// of ui-config that no longer loads ([`crate::config::Configs::layer`]).
    pub fn unset(mut self, source: Source, name: &str) -> Self {
        if let Some(layer) = self.layers.get_mut(&source) {
            layer.remove(name);
        }
        self
    }

    /// Set each `(name, value)` of `settings` at `source` ([`Stack::set`]).
    pub fn set_all(
        self,
        source: Source,
        settings: &[(&str, &str)],
    ) -> Result<Self, crate::ConfigError> {
        settings
            .iter()
            .try_fold(self, |stack, (n, v)| stack.set(source, n, v))
    }

    /// The host pins `name`: the ui-config's defaults and the request are ignored for it, and the
    /// person's preference too unless `name` is an accessibility setting ([`is_accessibility`]),
    /// which a pin never takes from a person who stated it.
    pub fn pin(mut self, name: &str) -> Result<Self, crate::ConfigError> {
        if !is_setting(name) {
            return Err(invalid(format!("`{name}` is not a setting")));
        }
        self.pinned.insert(name.to_string());
        Ok(self)
    }

    /// Setting `name`'s answer, or `None` when it is not a setting: the last source present, a
    /// pin ignoring every source after the host's, and an accessibility setting the person
    /// stated ignoring the pin and the request ([`Stack`]).
    pub fn resolve(&self, name: &str) -> Option<Resolved> {
        let mut answer = Resolved {
            value: default_of(name)?.to_string(),
            source: Source::Library,
            pinned: self.pinned.contains(name),
        };
        // An accessibility setting the person stated is theirs: neither a pin nor the request
        // overrides it (decided 2026-12-23).
        let person_holds = is_accessibility(name);
        let person_stated = person_holds && self.states(Source::Preference, name);
        for &source in SOURCES {
            if answer.pinned
                && source > Source::Host
                && !(person_holds && source == Source::Preference)
            {
                continue;
            }
            if person_stated && source == Source::Request {
                continue;
            }
            if let Some(value) = self.layers.get(&source).and_then(|l| l.get(name)) {
                answer.value = value.clone();
                answer.source = source;
            }
        }
        Some(answer)
    }

    /// Every setting's answer, in [`all_names`]' order.
    pub fn resolved(&self) -> Vec<(&'static str, Resolved)> {
        all_names()
            .map(|n| (n, self.resolve(n).expect("a setting")))
            .collect()
    }

    /// The screen space for this stack: a space named `id`, binding every setting at
    /// `urn:iki:ui:setting:name:{name}` to its answer, each pinned setting's Meta saying so.
    ///
    /// The name is `id` alone and carries no value, nor any digest of one: the kernel writes a
    /// space's name into every trace event. The kernel keys its cache on that name and takes the
    /// name as a claim that the doors behind it are the same, so a host gives one id to one
    /// fixed stack. A stack that holds a person's preferences is
    /// [`crate::preference::Preferences::space`], whose settings read the person's current
    /// value when asked.
    ///
    /// Its answers are cacheable and keyed on the id, never on the stack: two spaces with one id
    /// and different stacks SERVE EACH OTHER'S VALUES. So a value that changes per request (an
    /// explicit value in the request) never goes into a stack a named space is built from: a
    /// host injects request values as a second, UNNAMED space ahead of this one
    /// ([`request_space`]), which the kernel fingerprints afresh each time it is built, so a
    /// value given once is never served to a later request without it. That space binds no
    /// accessibility setting the person stated.
    pub fn space(&self, id: &str) -> Result<EndpointSpace, crate::ConfigError> {
        let me = self.clone();
        stack_space(
            id,
            self,
            Arc::new(
                move |_: &Invocation<'_>, name: &'static str| -> AnswerFuture<'_> {
                    let answer = me.resolve(name);
                    Box::pin(async move { answer })
                },
            ),
        )
    }

    /// The scope a host issues a face request in: [`Stack::space`] injected ahead of the root.
    pub fn scope(&self, id: &str) -> Result<Scope, crate::ConfigError> {
        Ok(Scope::empty().with(Arc::new(self.space(id)?)))
    }

    /// Where a pinned setting's pinned value comes from (the host's configuration, or the
    /// library's default when the host set none), or `None` when `name` is not pinned. Never
    /// [`Source::Preference`]: what Meta states of a pin is the host's alone.
    pub fn pin_source(&self, name: &str) -> Option<Source> {
        if !self.pinned.contains(name) {
            return None;
        }
        let host = self
            .layers
            .get(&Source::Host)
            .is_some_and(|l| l.contains_key(name));
        Some(if host { Source::Host } else { Source::Library })
    }

    /// Whether the host pinned `name`.
    pub fn is_pinned(&self, name: &str) -> bool {
        self.pinned.contains(name)
    }

    /// Whether `source` holds a value for `name`. For [`Source::Preference`]: whether the
    /// person stated `name`, by a stored pair (`auto` included) or the profile they chose.
    pub fn states(&self, source: Source, name: &str) -> bool {
        self.layers
            .get(&source)
            .is_some_and(|l| l.contains_key(name))
    }

    /// Whether the request may set `name` over this stack: not when the host pinned it, nor when
    /// it is an accessibility setting ([`is_accessibility`]) the person stated.
    pub fn yields_to_request(&self, name: &str) -> bool {
        let stated = is_accessibility(name) && self.states(Source::Preference, name);
        !(self.is_pinned(name) || stated)
    }
}

/// The explicit values of one request, as a space a host injects ahead of a stack's named
/// space ([`Stack::space`], [`crate::preference::Preferences::space`]): UNNAMED, so the kernel
/// fingerprints it afresh each time it is built and nothing computed through it is served to a
/// request without it.
///
/// `base` is the stack the request lands on, with the person's preferences layered in
/// ([`crate::preference::Preferences::stack`], or [`crate::preference::Preferences::request_space`],
/// which does that for you). A name `base` pins is not bound (a pin ignores the request), nor an
/// accessibility setting ([`is_accessibility`]) the person stated, by a pair (`auto` included)
/// or their profile: a request value fills such a setting only where the person stated none
/// ([`Stack::yields_to_request`]). A name that is not a setting, or a value it does not admit,
/// is refused, naming the setting and never the value.
pub fn request_space(
    base: &Stack,
    values: &[(&str, &str)],
) -> Result<EndpointSpace, crate::ConfigError> {
    let mut space = EndpointSpace::new();
    let mut seen = Vec::new();
    for (name, value) in values {
        if !is_setting(name) {
            return Err(invalid(format!("`{name}` is not a setting")));
        }
        if seen.contains(name) {
            return Err(invalid(format!("`{name}` is set twice")));
        }
        if !admits(name, value) {
            return Err(invalid(format!("`{name}`: not one of its values")));
        }
        seen.push(*name);
        if !base.yields_to_request(name) {
            continue;
        }
        space = space.bind(
            Exact::new(format!("{PREFIX}{name}")),
            constant("ui-setting-request", value.to_string()),
        );
    }
    Ok(space)
}

/// What an [`Answer`] gives: setting `name`'s resolution, once it has read what it reads.
pub(crate) type AnswerFuture<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Option<Resolved>> + Send + 'a>>;

/// How a stack space answers setting `name` for one invocation. Async, so an answer may read
/// through the kernel (a ui-config's source, [`crate::config::Configs::layer`]) and the kernel
/// records what it read as the answer's dependency.
pub(crate) type Answer =
    Arc<dyn for<'a, 'b> Fn(&'a Invocation<'b>, &'static str) -> AnswerFuture<'a> + Send + Sync>;

/// A space named `id` binding every setting to `answer`, which runs when the setting is asked
/// (so it may read live state and hang its answer from it). `stack` says which are pinned.
pub(crate) fn stack_space(
    id: &str,
    stack: &Stack,
    answer: Answer,
) -> Result<EndpointSpace, crate::ConfigError> {
    let name = Iri::parse(id).map_err(|e| invalid(format!("`{id}` is not an IRI: {e}")))?;
    let mut space = EndpointSpace::new();
    for n in all_names() {
        space = space.bind(
            Exact::new(format!("{PREFIX}{n}")),
            stacked(n, stack.pin_source(n), answer.clone()),
        );
    }
    // Named after the last binding: `bind` drops a name given before it.
    Ok(space.named(name))
}

fn stacked(name: &'static str, pin: Option<Source>, answer: Answer) -> AsyncFnEndpoint {
    // Meta states what the host fixed (a pin and its source), never a person's value, nor
    // whether the person stated one: it is the same for every person.
    let summary = match pin {
        Some(source) if is_accessibility(name) => format!(
            "The setting `{name}`, as text. Pinned by the host: the ui-config's defaults and the \
             request are ignored; a person's own stated value, an accessibility setting's, \
             still holds, and the pin fills it only where they stated none. Pinned source: {}.",
            source.word()
        ),
        Some(source) => format!(
            "The setting `{name}`, as text. Pinned by the host: every source after the host's \
             configuration is ignored. Pinned source: {}.",
            source.word()
        ),
        None => format!("The setting `{name}`, as text, the last source present in the stack."),
    };
    let title = if pin.is_some() {
        "A UI setting (pinned)"
    } else {
        "A UI setting"
    };
    AsyncFnEndpoint::new(
        "ui-setting-stack",
        move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            let answer = answer.clone();
            Box::pin(async move {
                let value = answer(inv, name)
                    .await
                    .ok_or_else(|| Error::NotFound(format!("{PREFIX}{name}")))?
                    .value;
                Ok(Representation::new(ReprType::new(MEDIA_TYPE), value.into_bytes()).cacheable())
            })
        },
    )
    .with_description(
        Description::new("ui-setting-stack")
            .title(title)
            .summary(summary)
            .verb(Verb::Source)
            .verb(Verb::Meta)
            .output(MEDIA_TYPE),
    )
}
