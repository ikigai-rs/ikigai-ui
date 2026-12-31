//! The "choose a demo person" step (ledger #5205): three seeded people with different grants,
//! and a page the HOST draws where a visitor picks one.
//!
//! **This is a demonstration, not authentication, and must never be copied into a real host.**
//! The chosen person rides between requests in a cookie ([`COOKIE`]) whose value is the
//! person's name: a bearer value anyone can write. That is acceptable only because this is a
//! demonstration served on the loopback address, with no real identity and no real data behind
//! it: the step is refused on a door bound to any other address ([`refuse_unless_loopback`]),
//! and the cookie is ignored on a request whose peer is not loopback. While the step is on,
//! the door also answers only to its own loopback names ([`hosts`]) and refuses a write another
//! site started ([`door::admit_fn`]). A real host carries a credential bound to its holder (a
//! passkey's signed session), never a name.
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:uidemo:person` | service | the step: Source draws the page, Sink chooses a person (or nobody) and sets the cookie |
//!
//! Every grant each person holds is in one file, `demo/people.json` ([`FILE`]). After choosing,
//! every request composes under that person's capability, resolved per request from the cookie
//! by the door's capability hook ([`People::cap_fn`]); the person's IRI is minted into it as
//! the principal ([`People::principal_fn`]), which partitions the kernel's cache per person.
//! Nobody chosen holds the door's public grant ([`public_grant`]), as with the step off.
//!
//! The step is a trusted path: it is not a screen any ui-config can reach. Its name as a host
//! screen ([`STEP_SCREEN`]) is never in [`crate::REPLACEABLE`], it opens no slot, and the page
//! is drawn here, not composed from a screen source, so a config cannot replace it, restyle it
//! beyond the theme or place an element in it.

use std::sync::Arc;

use ikigai_core::{
    ActionSpec, ArgSpec, Capability, Description, EndpointSpace, Error, Exact, FnEndpoint,
    Invocation, ReprType, Representation, Verb,
};
use ikigai_fn::html::{form_pairs, html_text};

/// The file every person's grants are listed in.
pub const FILE: &str = include_str!("../people.json");
/// The cookie that names the chosen person. A bearer value: see the module's notes.
pub const COOKIE: &str = "uidemo-person";
/// How long a choice lasts, in seconds: one hour.
pub const MAX_AGE: u64 = 3600;
/// A grant to write a person's own workspace starts so: never part of a preview's grant set.
pub const OWN_WORKSPACE: &str = "urn:cap:ui:workspace:write:person:";
/// The step's address at the door.
pub const STEP_PATH: &str = "/person";
/// The step's name in the kernel.
pub const STEP: &str = "urn:iki:uidemo:person";
/// The step's name as a host screen: never replaceable by a ui-config.
pub const STEP_SCREEN: &str = "person";
/// The chosen person's own workspace, at the door.
pub const MY_WORKSPACE_PATH: &str = "/my/workspace";
/// A chosen person's preferences are posted to `{PREFERENCE_PERSON_PATH}{iri}`.
pub const PREFERENCE_PERSON_PATH: &str = "/preference/person/";
/// The step page's title.
pub const TITLE: &str = "Choose a demo person: a demonstration, not authentication";
/// The sentence at the top of the step page, read before its controls.
pub const NOTICE: &str = "This is a demonstration, not authentication. Choosing a person here \
only shows what that person's grants allow: nobody signs in and nothing proves who you are. \
It works only on this computer's loopback address.";

/// One demo person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// The short name the cookie carries: `owner`, `reader`, `narrow`.
    pub name: String,
    /// What the page calls them.
    pub label: String,
    /// Their IRI, the principal their requests carry.
    pub iri: String,
    /// What they may do, in a sentence.
    pub summary: String,
    /// Every scope they hold.
    pub grant: Vec<String>,
}

impl Person {
    /// The capability this person's requests compose under.
    pub fn capability(&self) -> Capability {
        Capability::scoped(self.grant.clone())
            .with_principal(&self.iri)
            .expect("a person's IRI is a principal")
    }
}

/// The demo's people, read from [`FILE`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct People(Arc<Vec<Person>>);

/// What nobody chosen holds: the door's public grant, the same as with the step off.
pub fn public_grant() -> Vec<String> {
    vec![
        crate::CONTACT_WRITE.to_string(),
        crate::WORKSPACE_WRITE.to_string(),
    ]
}

fn text(v: &serde_json::Value, key: &str) -> Result<String, String> {
    v.get(key)
        .and_then(|s| s.as_str())
        .map(str::to_string)
        .ok_or_else(|| format!("a person has no `{key}`"))
}

impl People {
    /// The people the demo ships ([`FILE`]).
    pub fn shipped() -> Self {
        People::parse(FILE).expect("demo/people.json is valid")
    }

    /// People from a file's text: `{"person": [{name, label, iri, summary, grant}]}`.
    pub fn parse(file: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(file).map_err(|e| e.to_string())?;
        let list = v
            .get("person")
            .and_then(|p| p.as_array())
            .ok_or("no `person` list")?;
        let mut people = Vec::new();
        for p in list {
            let person = Person {
                name: text(p, "name")?,
                label: text(p, "label")?,
                iri: text(p, "iri")?,
                summary: text(p, "summary")?,
                grant: p
                    .get("grant")
                    .and_then(|g| g.as_array())
                    .ok_or("a person has no `grant` list")?
                    .iter()
                    .map(|g| g.as_str().map(str::to_string).ok_or("a grant is not text"))
                    .collect::<Result<_, _>>()?,
            };
            if !person
                .name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                return Err(format!("`{}` is not a short name", person.name));
            }
            if people.iter().any(|q: &Person| q.name == person.name) {
                return Err(format!("`{}` is named twice", person.name));
            }
            ikigai_core::principal_scope(&person.iri)
                .map_err(|e| format!("`{}` is not a principal: {e:?}", person.iri))?;
            people.push(person);
        }
        Ok(People(Arc::new(people)))
    }

    /// Every person, in the file's order.
    pub fn all(&self) -> &[Person] {
        &self.0
    }

    /// Each person's grants as a grant set a ui-config may be previewed under (ledger #5534,
    /// [`ikigai_ui::config::GrantSet`]), named and labeled as the person, in this file's order.
    /// A person's own workspace grant ([`OWN_WORKSPACE`]) is left out: it is a write a preview
    /// never makes, and keeping it would refuse everyone else a preview as that person, since
    /// no one else holds it.
    pub fn grant_sets(&self) -> Vec<ikigai_ui::config::GrantSet> {
        self.0
            .iter()
            .map(|p| {
                let grants: Vec<&str> = p
                    .grant
                    .iter()
                    .map(String::as_str)
                    .filter(|g| !g.starts_with(OWN_WORKSPACE))
                    .collect();
                ikigai_ui::config::GrantSet::new(&p.name, &p.label, &grants)
                    .expect("a person's grants are a grant set")
            })
            .collect()
    }

    /// The person named `name`.
    pub fn by_name(&self, name: &str) -> Option<&Person> {
        self.0.iter().find(|p| p.name == name)
    }

    /// The person whose IRI is `iri`.
    pub fn by_iri(&self, iri: &str) -> Option<&Person> {
        self.0.iter().find(|p| p.iri == iri)
    }

    /// The person the caller's capability names, if it names one of these.
    pub fn of(&self, cap: &Capability) -> Option<&Person> {
        cap.principal().and_then(|p| self.by_iri(p))
    }

    /// The step's endpoint: the page (Source) and the choice (Sink).
    pub fn space(&self) -> EndpointSpace {
        let people = self.clone();
        EndpointSpace::new().bind(
            Exact::new(STEP),
            FnEndpoint::new("uidemo-person", move |inv: &Invocation<'_>| {
                if inv.request.verb == Verb::Sink {
                    return people.choose(inv);
                }
                // The theme is the one thing a visitor changes about the step's look.
                let theme = inv
                    .optional_str("theme")?
                    .filter(|t| ikigai_ui::THEMES.contains(t))
                    .unwrap_or("auto");
                let page = people.page(people.of(inv.capability), theme);
                Ok(Representation::new(
                    ReprType::new("text/html; charset=utf-8"),
                    page.into_bytes(),
                ))
            })
            .with_description(
                Description::new("uidemo-person")
                    .title("Choose a demo person")
                    .summary(
                        "A demonstration, not authentication: the page where a visitor picks \
                         one of the demo's people, and the choice, which sets a cookie naming \
                         that person on this loopback door.",
                    )
                    .verb(Verb::Source)
                    .verb(Verb::Sink)
                    .verb(Verb::Meta)
                    .input(
                        ArgSpec::new("theme")
                            .summary("the palette")
                            .class("http://www.w3.org/2001/XMLSchema#string")
                            .optional(),
                    )
                    .action(
                        ActionSpec::new(Verb::Sink)
                            .summary("Choose a demo person, or nobody.")
                            .input(
                                ArgSpec::new("content")
                                    .class("http://www.w3.org/2001/XMLSchema#string"),
                            )
                            .envelope("content")
                            .output("text/html"),
                    )
                    .output("text/html"),
            ),
        )
    }

    /// The step's page: a whole document the host draws, the notice first, then one form.
    pub fn page(&self, chosen: Option<&Person>, theme: &str) -> String {
        let now = match chosen {
            Some(p) => format!("Now: {}.", html_text(&p.label)),
            None => "Now: nobody chosen (the public grant).".to_string(),
        };
        let mut options = String::new();
        for p in self.all() {
            let checked = if chosen.map(|c| &c.name) == Some(&p.name) {
                " checked"
            } else {
                ""
            };
            options.push_str(&format!(
                "<div class=\"uidemo-person-option\"><input type=\"radio\" name=\"person\" \
                 id=\"person-{n}\" value=\"{n}\" aria-describedby=\"person-{n}-summary\"{checked}> \
                 <label for=\"person-{n}\">{label}</label> \
                 <span id=\"person-{n}-summary\">{summary}</span></div>\n",
                n = html_text(&p.name),
                label = html_text(&p.label),
                summary = html_text(&p.summary),
            ));
        }
        let nobody = if chosen.is_none() { " checked" } else { "" };
        format!(
            "<!doctype html>\n<html lang=\"en\" data-theme=\"{theme}\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <title>{title}</title>\n<link rel=\"stylesheet\" href=\"/ui/tokens.css\">\n\
             <link rel=\"stylesheet\" href=\"/ui/base.css\">\n</head>\n\
             <body>\n<a class=\"ui-skip\" href=\"#main\">Skip to content</a>\n\
             <header><a href=\"/\">ikigai-ui demo</a></header>\n<main id=\"main\" tabindex=\"-1\">\n\
             <h1>Choose a demo person</h1>\n<p id=\"notice\"><strong>{notice}</strong></p>\n\
             <p id=\"now\">{now}</p>\n\
             <form method=\"post\" action=\"{STEP_PATH}\" aria-describedby=\"notice\">\n\
             <fieldset>\n<legend>Demo person</legend>\n{options}\
             <div class=\"uidemo-person-option\"><input type=\"radio\" name=\"person\" \
             id=\"person-nobody\" value=\"\"{nobody}> <label for=\"person-nobody\">Nobody</label> \
             <span>The public grant, as with no step.</span></div>\n</fieldset>\n\
             <button type=\"submit\">Use this person</button>\n</form>\n</main>\n</body>\n</html>\n",
            title = html_text(TITLE),
            notice = html_text(NOTICE),
        )
    }

    /// The Sink: `person={name}` chooses one, `person=` chooses nobody. Answers 303 to the
    /// gallery, setting (or clearing) the cookie.
    fn choose(&self, inv: &Invocation<'_>) -> Result<Representation, Error> {
        let body = inv.inline_arg("content").unwrap_or_default();
        let body = std::str::from_utf8(body).map_err(|_| invalid("not UTF-8"))?;
        let pairs = form_pairs(body).map_err(|e| invalid(&e.to_string()))?;
        let name = pairs
            .iter()
            .find(|(k, _)| k == "person")
            .map(|(_, v)| v.trim())
            .ok_or_else(|| invalid("name a person, or none to leave"))?;
        let person = match name {
            "" => None,
            n => Some(
                self.by_name(n)
                    .ok_or_else(|| invalid("no demo person has that name"))?,
            ),
        };
        let said = match person {
            Some(p) => format!("You are now the demo person {}.", html_text(&p.label)),
            None => "You left: nobody is chosen.".to_string(),
        };
        let page = Representation::new(
            ReprType::new("text/html; charset=utf-8"),
            format!("<p role=\"status\">{said}</p>").into_bytes(),
        );
        door::answer(page, &cookie(person))
    }
}

fn invalid(detail: &str) -> Error {
    Error::InvalidArgument {
        name: "person".into(),
        detail: detail.into(),
    }
}

/// The `Set-Cookie` value for choosing `person`, or for leaving (`None`, which expires it).
/// `HttpOnly`, `SameSite=Strict`, `Path=/`, one hour. No `Secure`: the step is loopback only,
/// over plain HTTP.
pub fn cookie(person: Option<&Person>) -> String {
    match person {
        Some(p) => format!(
            "{COOKIE}={}; Path=/; Max-Age={MAX_AGE}; HttpOnly; SameSite=Strict",
            p.name
        ),
        None => format!("{COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict"),
    }
}

/// The cookie's value in a `Cookie` header's text, if it is there.
pub fn cookie_value(header: &str) -> Option<&str> {
    header.split(';').find_map(|pair| {
        let (k, v) = pair.trim().split_once('=')?;
        (k == COOKIE).then_some(v.trim())
    })
}

/// Refuse to serve the step on any address but loopback, in words.
pub fn refuse_unless_loopback(addr: std::net::SocketAddr) -> Result<(), String> {
    if addr.ip().is_loopback() {
        return Ok(());
    }
    Err(format!(
        "--person-step is refused on {addr}: choosing a demo person is a demonstration, not \
         authentication, and its cookie is a bearer value anyone can write, so the step is \
         served only on a loopback address (127.0.0.1 or ::1). Bind to loopback, or leave the \
         step off."
    ))
}

/// What a request naming any other host is told, with the step on.
pub const WRONG_HOST: &str = "This demo door answers only to 127.0.0.1, [::1] or localhost \
with its own port, so a page that points another name at this computer cannot use the demo \
person step.";

/// The `Host` values a door on loopback `port` answers to with the step on: `127.0.0.1`,
/// `[::1]` and `localhost`, each with the port (and bare too on port 80, where a browser
/// leaves it out).
pub fn hosts(port: u16) -> Vec<String> {
    let mut hosts = Vec::new();
    for name in ["127.0.0.1", "[::1]", "localhost"] {
        hosts.push(format!("{name}:{port}"));
        if port == 80 {
            hosts.push(name.to_string());
        }
    }
    hosts
}

/// The cookie's request side, at the door.
#[cfg(not(target_arch = "wasm32"))]
pub mod door {
    use super::*;
    use ikigai_web::{AdmitFn, CapFn, HttpRequest, OriginCheck, PrincipalFn, Refusal};

    /// The `Referrer-Policy` a door with the step sends: `same-origin`, not the default
    /// `no-referrer`. Under `no-referrer` a browser's form post (a navigation) carries
    /// `Origin: null`, which [`OriginCheck`] refuses as opaque, so the step's form and "Leave"
    /// would never work without script. Under `same-origin` the browser names this door's
    /// origin on its own writes and still sends no referrer to any other origin.
    pub const REFERRER_POLICY: &str = "same-origin";

    /// Put the step's door rules on `door`, listening on loopback `port`: [`admit_fn`] and
    /// [`REFERRER_POLICY`].
    pub fn guard(door: &mut ikigai_web::EdgeConfig, port: u16) {
        door.admit_fn = Some(admit_fn(port));
        if let Some(security) = door.security.as_mut() {
            security.referrer_policy = Some(REFERRER_POLICY.to_string());
        }
    }

    /// The door's admission rule with the step on, for a door listening on loopback `port`.
    /// First the `Host`: one header naming one of [`hosts`], else `421` with [`WRONG_HOST`],
    /// so a name another site points at 127.0.0.1 (DNS rebinding) reaches nothing. Then every
    /// write (any method but GET, HEAD, OPTIONS) passes [`OriginCheck`] over this door's own
    /// origins: a form another site submits is refused `403`, so it cannot choose a person,
    /// and a form on this door's own page, which the browser sends with its `Origin`, works
    /// without script.
    pub fn admit_fn(port: u16) -> AdmitFn {
        let hosts = super::hosts(port);
        let origins = OriginCheck::new(hosts.iter().map(|h| format!("http://{h}")))
            .expect("loopback origins parse");
        Arc::new(move |req: &HttpRequest| {
            let mut named = req.headers.iter().filter(|(k, _)| k == "host");
            let host = match (named.next(), named.next()) {
                (Some((_, h)), None) => h.trim(),
                _ => "",
            };
            if !hosts.iter().any(|h| h.eq_ignore_ascii_case(host)) {
                return Some(Refusal {
                    status: 421,
                    reason: WRONG_HOST.to_string(),
                });
            }
            origins.check(req)
        })
    }

    pub(super) fn answer(page: Representation, cookie: &str) -> Result<Representation, Error> {
        ikigai_web::with_headers(page, &[("Set-Cookie", cookie), ("Location", "/")])
            .map_err(|e| Error::Endpoint(e.to_string()))
    }

    impl People {
        /// The person a request's cookie names. Only on a request from a loopback peer: the
        /// cookie is never accepted from anywhere else.
        pub fn chosen(&self, req: &HttpRequest) -> Option<&Person> {
            if !req.peer.is_some_and(|p| p.is_loopback()) {
                return None;
            }
            req.headers
                .iter()
                .filter(|(k, _)| k == "cookie")
                .find_map(|(_, v)| cookie_value(v))
                .and_then(|name| self.by_name(name))
        }

        /// The door's capability hook: the chosen person's grants, resolved per request, or
        /// the public grant when nobody is chosen.
        pub fn cap_fn(&self) -> CapFn {
            let people = self.clone();
            Arc::new(move |req: &HttpRequest| match people.chosen(req) {
                Some(p) => Capability::scoped(p.grant.clone()),
                None => Capability::scoped(public_grant()),
            })
        }

        /// The door's principal hook: the chosen person's IRI.
        pub fn principal_fn(&self) -> PrincipalFn {
            let people = self.clone();
            Arc::new(move |req: &HttpRequest| people.chosen(req).map(|p| p.iri.clone()))
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod door {
    use super::*;
    pub(super) fn answer(_: Representation, _: &str) -> Result<Representation, Error> {
        Err(Error::Endpoint("the person step needs a door".into()))
    }
}
