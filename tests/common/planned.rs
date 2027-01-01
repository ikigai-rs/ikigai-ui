//! An example host shared by the form tests and the axe site.
use crate::common;
use ikigai_core::{
    AsyncFnEndpoint, EndpointSpace, Error, Exact, Fallback, FnEndpoint, Invocation, InvokeFuture,
    Kernel, ReprType, Representation, Verb,
};
use ikigai_ui::{
    form::{Answer, Control, Field, Options, Plan, Submission},
    html, model,
};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub const READ: &str = "urn:cap:test:list";
pub const EDIT: &str = "urn:test:edit";
const NAMES: &str = "urn:test:names";
pub const RIGHTS: &str = "urn:test:rights";
const KEYS: &str = "urn:test:key-names";
pub const SCREEN: &str = "urn:iki:ui:screen:name:edit";
pub const HTML: &str = "urn:iki:ui:html:screen:edit";

pub const FIELDS: &[Field<'_>] = &[
    Field {
        name: "source",
        label: "Source",
        control: Control::Choice(Options::Resource(NAMES)),
        required: true,
        when: None,
    },
    Field {
        name: "rights",
        label: "Permissions",
        control: Control::Many(Options::ForChoice {
            resource: RIGHTS,
            choice: "source",
        }),
        required: true,
        when: None,
    },
    Field {
        name: "kind",
        label: "Kind",
        control: Control::Choice(Options::Fixed(&[
            ("folder", "Folder"),
            ("machine", "Machine"),
        ])),
        required: true,
        when: None,
    },
    Field {
        name: "directory",
        label: "Directory",
        control: Control::Text,
        required: true,
        when: Some(("kind", "folder")),
    },
    Field {
        name: "socket",
        label: "Socket",
        control: Control::Text,
        required: true,
        when: Some(("kind", "machine")),
    },
    Field {
        name: "tags",
        label: "Tags",
        control: Control::List,
        required: false,
        when: None,
    },
    Field {
        name: "key",
        label: "Secret name",
        control: Control::SecretName(KEYS),
        required: true,
        when: None,
    },
];

pub fn json_rep(value: impl serde::Serialize) -> Representation {
    Representation::new(
        ReprType::new("application/json"),
        serde_json::to_vec(&value).unwrap(),
    )
}

pub fn two_forms() -> Kernel {
    host_at(
        FIELDS,
        json_rep(["backup_1", "work-key"]),
        Arc::default(),
        "n.1",
    )
}

pub fn host_at(
    fields: &'static [Field<'static>],
    keys: Representation,
    reads: Arc<AtomicUsize>,
    at: &'static str,
) -> Kernel {
    let plan = Plan {
        label: "Edit",
        resource: EDIT,
        fields,
    };
    let (ui, renderer) = html::forms();
    let names = FnEndpoint::new("names", |inv: &Invocation<'_>| {
        assert_eq!(inv.inline_str("as")?, "application/json");
        if !inv.capability.allows(READ) {
            return Err(Error::Denied("cannot list".into()));
        }
        Ok(json_rep(json!([{"label":"Public <data>","value":"public"},"archive"])).cacheable())
    });
    let rights = FnEndpoint::new("rights", move |inv: &Invocation<'_>| {
        reads.fetch_add(1, Ordering::SeqCst);
        match inv.inline_str("source")? {
            "public" => Ok(json_rep(
                json!([{"value":"read","label":"Read files"},{"value":"add","label":"Add files"}]),
            )),
            "archive" => Ok(json_rep(["restore"])),
            _ => panic!("an unchecked choice reached the catalog"),
        }
    });
    let keys_only = FnEndpoint::new("names-only", move |_: &Invocation<'_>| Ok(keys.clone()));
    let screen = AsyncFnEndpoint::new(
        "edit-screen",
        move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
            Box::pin(async move {
                let form = plan.render(inv).await?;
                let form = if at == "n.1" {
                    let first = Plan {
                        label: "Search",
                        resource: "urn:test:search",
                        fields: &[Field {
                            name: "query",
                            label: "Search terms",
                            control: Control::Text,
                            required: false,
                            when: None,
                        }],
                    }
                    .render(inv)
                    .await?;
                    model::Node {
                        kind: "group".into(),
                        properties: [("label".into(), model::Value::Text("Settings".into()))]
                            .into(),
                        children: vec![first, form],
                        hint: Default::default(),
                        replacement: None,
                    }
                } else {
                    form
                };
                Ok(Representation::new(
                    ReprType::new(model::MEDIA_TYPE),
                    serde_json::to_vec(&form).unwrap(),
                ))
            })
        },
    );
    let edit = AsyncFnEndpoint::new("edit", move |inv: &Invocation<'_>| -> InvokeFuture<'_> {
        let renderer = renderer.clone();
        Box::pin(async move {
            let pairs = ikigai_fn::html::form_pairs(inv.inline_str("content")?).map_err(|_| {
                Error::InvalidArgument {
                    name: "content".into(),
                    detail: "Expected URL-encoded form fields.".into(),
                }
            })?;
            match plan.submit(inv, pairs).await? {
                Submission::Update(form) => renderer.render(inv, form, at).await,
                Submission::Ready(answers) => {
                    // Echo the checked answers so the test can inspect exactly what a host would write.
                    let mut result = json!({});
                    for (name, answer) in answers {
                        result[name.as_str()] = match answer {
                            Answer::One(v) => json!(v),
                            Answer::Many(v) => json!(v),
                            Answer::SecretName(v) => json!({"name":v}),
                            _ => unreachable!("unexpected answer"),
                        };
                    }
                    Ok(json_rep(result))
                }
                _ => unreachable!("unexpected submission"),
            }
        })
    });
    let app = EndpointSpace::new()
        .bind(Exact::new(NAMES), names)
        .bind(Exact::new(RIGHTS), rights)
        .bind(Exact::new(KEYS), keys_only)
        .bind(Exact::new(SCREEN), screen)
        .bind(Exact::new(EDIT), edit);
    common::kernel(Arc::new(Fallback::new(vec![Arc::new(ui), Arc::new(app)])))
}

pub fn post(k: &Kernel, body: &str) -> Result<Representation, Error> {
    common::issue(k, Verb::Sink, EDIT, &[("content", body.as_bytes())])
}
