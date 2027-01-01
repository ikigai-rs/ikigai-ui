//! Resource work happens on dedicated OS threads, including synchronous compositions.
use std::{
    collections::BTreeMap,
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
};

use ikigai_core::{ArgRef, Capability, Error, Iri, Kernel, Request, Scope, Verb};
use ikigai_ui::model::Node;

use crate::{text, theme::Tokens, Snapshot};

/// Nonblocking result of resource work. Poll it from the UI's timer/task.
pub struct Pending<T>(Receiver<Result<T, Error>>);
impl<T> Pending<T> {
    /// A result some other OS thread sends (the scene's painter, ledger #3516).
    #[cfg(feature = "scene")]
    pub(crate) fn from_receiver(receiver: Receiver<Result<T, Error>>) -> Self {
        Self(receiver)
    }

    /// `None` means still working. Never waits for a resource.
    pub fn poll(&self) -> Option<Result<T, Error>> {
        match self.0.try_recv() {
            Ok(value) => Some(value),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err(Error::Endpoint("resource worker stopped".into())))
            }
        }
    }
}

fn spawn<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Pending<T> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    Pending(receiver)
}

/// A host's kernel and authority, used only by background jobs.
#[derive(Clone)]
pub struct Worker {
    kernel: Arc<Kernel>,
    capability: Capability,
    scope: Scope,
    navigation: bool,
}
impl Worker {
    /// Use the same authority and resolution corridor for loading and submitting.
    pub fn new(kernel: Arc<Kernel>, capability: Capability, scope: Scope) -> Self {
        Self {
            kernel,
            capability,
            scope,
            navigation: false,
        }
    }

    /// This worker, reading the host's declared navigation for each screen when `on` (ledger
    /// #5313): a host turns it on where its HTML pages show it
    /// (`ikigai_ui::config::Configs::declares_navigation`), so a host that shows none keeps its
    /// windows as they were.
    pub fn with_navigation(mut self, on: bool) -> Self {
        self.navigation = on;
        self
    }

    /// Whether this worker reads the navigation ([`Worker::with_navigation`]).
    pub fn reads_navigation(&self) -> bool {
        self.navigation
    }

    /// The navigation arranged for page `page`, `urn:iki:ui:navigation:arranged:page:{page}`,
    /// read under the host's capability: `None` when the host binds no navigation.
    pub fn navigation(&self, page: &str) -> Pending<Option<crate::navigation::Navigation>> {
        let this = self.clone();
        let page = page.to_string();
        spawn(move || {
            let iri =
                Iri::parse(format!("{}{page}", ikigai_ui::navigation::ARRANGED)).map_err(|e| {
                    Error::InvalidArgument {
                        name: "page".into(),
                        detail: e.to_string(),
                    }
                })?;
            match futures::executor::block_on(this.kernel.issue_in(
                Request::new(Verb::Source, iri),
                &this.capability,
                this.scope,
            )) {
                Ok(rep) => crate::navigation::Navigation::from_json(&rep.bytes).map(Some),
                Err(Error::NotFound(_)) | Err(Error::Unresolved(_)) => Ok(None),
                Err(other) => Err(other),
            }
        })
    }

    /// Resolve the GPUI target face completely before publishing a snapshot.
    pub fn load(&self, screen: &str) -> Pending<Snapshot> {
        let this = self.clone();
        let screen = screen.to_string();
        spawn(move || {
            // Simple host screen names, or a canonical lensed screen validated by the
            // same route decoder as HTML. Neither path accepts an arbitrary resource.
            let lensed = ikigai_ui::lens::parse_screen(&screen)
                .and_then(Result::ok)
                .and_then(|(name, chosen, resource)| {
                    ikigai_ui::lens::screen_from_href(&ikigai_ui::lens::html_href(
                        &name, &resource, &chosen,
                    ))
                    .ok()
                })
                .is_some_and(|canonical| canonical == screen);
            let simple = !screen.is_empty()
                && screen
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
            if !simple && !lensed {
                return Err(Error::InvalidArgument {
                    name: "screen".into(),
                    detail: "expected a screen name or canonical lensed screen".into(),
                });
            }
            let iri = Iri::parse(format!("urn:iki:ui:face:target:gpui:screen:{screen}"))
                .map_err(|e| Error::Endpoint(e.to_string()))?;
            let rep = futures::executor::block_on(this.kernel.issue_in(
                Request::new(Verb::Source, iri),
                &this.capability,
                this.scope,
            ))?;
            Snapshot::from_face(&rep.bytes)
        })
    }

    /// Read the palette `urn:iki:ui:palette:{name}` through the kernel, so a host's override of
    /// a palette reaches the native face as it reaches the HTML face.
    pub fn palette(&self, name: &str) -> Pending<Tokens> {
        let this = self.clone();
        let name = name.to_string();
        spawn(move || {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(Error::InvalidArgument {
                    name: "palette".into(),
                    detail: "expected a palette name".into(),
                });
            }
            let iri = Iri::parse(format!("urn:iki:ui:palette:{name}"))
                .map_err(|e| Error::Endpoint(e.to_string()))?;
            let rep = futures::executor::block_on(this.kernel.issue_in(
                Request::new(Verb::Source, iri),
                &this.capability,
                this.scope,
            ))?;
            let text = std::str::from_utf8(&rep.bytes).map_err(|e| Error::InvalidArgument {
                name: "palette".into(),
                detail: e.to_string(),
            })?;
            Tokens::parse(&name, text)
        })
    }

    /// Read a `scene` node's datum (ledger #3516), `urn:iki:ui:scene:graph:{graph}`, under the
    /// host's capability, and validate it. Only a scene datum is read: a node cannot make the
    /// window fetch an arbitrary resource.
    pub fn scene(&self, datum: &str) -> Pending<ikigai_ui::scene::Scene> {
        let this = self.clone();
        let datum = datum.to_string();
        spawn(move || {
            if !datum.starts_with(ikigai_ui::scene::SCENE_PREFIX) {
                return Err(Error::InvalidArgument {
                    name: "datum".into(),
                    detail: format!("expected a {}… scene datum", ikigai_ui::scene::SCENE_PREFIX),
                });
            }
            let iri = Iri::parse(datum).map_err(|e| Error::InvalidArgument {
                name: "datum".into(),
                detail: e.to_string(),
            })?;
            let rep = futures::executor::block_on(this.kernel.issue_in(
                Request::new(Verb::Source, iri),
                &this.capability,
                this.scope,
            ))?;
            let scene: ikigai_ui::scene::Scene =
                serde_json::from_slice(&rep.bytes).map_err(|e| Error::InvalidArgument {
                    name: "datum".into(),
                    detail: e.to_string(),
                })?;
            ikigai_ui::scene::validate(&scene)?;
            Ok(scene)
        })
    }

    /// Submit named values directly to the form's Sink, under the host's capability.
    /// HTML `action` URLs are never interpreted or executed by the native renderer.
    pub fn submit(&self, form: &Node, values: BTreeMap<String, String>) -> Pending<()> {
        let this = self.clone();
        let form = form.clone();
        spawn(move || this.send(&form, values).map(|_| ()))
    }

    /// An Update fields button requests the new controls from the same Sink.
    /// An ordinary submission still only reports success or refusal.
    pub(crate) fn submit_form(
        &self,
        form: &Node,
        values: BTreeMap<String, String>,
    ) -> Pending<Option<Snapshot>> {
        let this = self.clone();
        let form = form.clone();
        spawn(move || {
            let update = values.get("_action").is_some_and(|v| v == "update");
            let reply = this.send(&form, values)?;
            if !update || reply.repr_type.media_type != ikigai_ui::model::MEDIA_TYPE {
                return Ok(None);
            }
            updated_form(&form, &reply.bytes).map(Some)
        })
    }

    fn send(
        self,
        form: &Node,
        values: BTreeMap<String, String>,
    ) -> Result<ikigai_core::Representation, Error> {
        if form.kind != "form" || text(form, "verb").unwrap_or("sink") != "sink" {
            return Err(Error::InvalidArgument {
                name: "form".into(),
                detail: "native forms require a Sink resource".into(),
            });
        }
        let resource = text(form, "resource").ok_or_else(|| Error::InvalidArgument {
            name: "form".into(),
            detail: "this form has no Sink resource".into(),
        })?;
        let iri = Iri::parse(resource).map_err(|e| Error::InvalidArgument {
            name: "resource".into(),
            detail: e.to_string(),
        })?;
        let mut request = Request::new(Verb::Sink, iri);
        for (name, value) in values {
            request = request.with_arg(name, ArgRef::Inline(value.into_bytes()));
        }
        futures::executor::block_on(self.kernel.issue_in(request, &self.capability, self.scope))
    }
}

fn updated_form(form: &Node, bytes: &[u8]) -> Result<Snapshot, Error> {
    let snapshot = Snapshot::from_face(bytes)?;
    let next = snapshot.root();
    // A draft may change the controls, never the destination or operation.
    if next.kind != "form"
        || text(next, "resource") != text(form, "resource")
        || text(next, "verb") != Some("sink")
        || text(next, "method") != Some("post")
        || !next.children.iter().all(form_control)
    {
        return Err(Error::InvalidArgument {
            name: "form".into(),
            detail: "Expected updated controls for the same form.".into(),
        });
    }
    Ok(snapshot)
}

fn form_control(node: &Node) -> bool {
    matches!(
        node.kind.as_str(),
        "field" | "choice" | "option" | "text" | "group" | "button"
    ) && !node.properties.contains_key("resource")
        && node.children.iter().all(form_control)
}

/// Presentation state for a completed submission. Field refusals retain their names.
#[derive(Default, Debug)]
pub struct Feedback {
    /// Errors keyed by the service's argument names.
    pub fields: BTreeMap<String, String>,
    /// A success message or a refusal not associated with a particular field.
    pub message: String,
}
impl Feedback {
    /// Replace earlier feedback, preserving the user's input values in the view.
    pub fn complete(&mut self, result: Result<(), Error>) {
        self.fields.clear();
        self.message.clear();
        match result {
            Ok(()) => self.message = "Submitted successfully.".into(),
            Err(Error::InvalidArgument { name, detail }) => {
                self.message = format!("Please check {name}: {detail}");
                self.fields.insert(name, detail);
            }
            Err(error) => self.message = error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_update_cannot_redirect_a_write_or_install_another_operation() {
        let form = ikigai_ui::form::form("Edit", "", "urn:test:edit", &[]).unwrap();
        let valid = serde_json::to_value(&form).unwrap();
        let check = |v| updated_form(&form, &serde_json::to_vec(&v).unwrap());
        check(valid.clone()).unwrap();
        for (name, value) in [
            ("resource", "urn:test:other"),
            ("method", "get"),
            ("verb", "source"),
        ] {
            let mut draft = valid.clone();
            draft["properties"][name] = json!(value);
            assert!(check(draft).is_err());
        }
        for child in [
            valid.clone(),
            json!({"kind":"field","properties":{"name":"other","label":"Other","resource":"urn:test:other"}}),
            json!({"kind":"link","properties":{"label":"Other","href":"/other"}}),
        ] {
            let mut draft = valid.clone();
            draft["children"] =
                json!([{"kind":"group","properties":{"label":"More"},"children":[child]}]);
            assert!(check(draft).is_err());
        }
    }
}
