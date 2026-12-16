use super::bundle::Bundle;
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Gallery {
        version: u64,
    },
    Activate {
        version: u64,
        name: String,
        ids: Vec<u32>,
        approval: Option<String>,
    },
    Preview {
        version: u64,
        name: String,
        id: u32,
    },
    Export {
        version: u64,
        keys: Vec<String>,
    },
    Import {
        version: u64,
        bundle: Box<Bundle>,
        approval: Option<String>,
    },
}
fn eligible(p: &super::Page) -> bool {
    !p.deleted
        && matches!(p.resource, super::Resource::Document)
        && matches!(
            p.format,
            super::routes::Format::Default | super::routes::Format::Html
        )
        && p.model.is_empty()
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = crate::user(&s).await.filter(|u| u.admin()) else {
        return Code::FORBIDDEN.into_response();
    };
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let version = match &cmd {
        Command::Gallery { version }
        | Command::Activate { version, .. }
        | Command::Preview { version, .. }
        | Command::Export { version, .. }
        | Command::Import { version, .. } => *version,
    };
    if old.version != version {
        return Code::CONFLICT.into_response();
    }
    let headers = [("cache-control", "no-store")];
    match cmd {
        Command::Gallery { .. } => {
            let mut themes = vec![];
            for raw in [
                include_str!("../../resources/themes/Folio.json"),
                include_str!("../../resources/themes/Orbit.json"),
                include_str!("../../resources/themes/Grove.json"),
            ] {
                let Ok(bundle) = serde_json::from_str::<Bundle>(raw) else {
                    return Code::INTERNAL_SERVER_ERROR.into_response();
                };
                themes.push(bundle);
            }
            (headers, Json(themes)).into_response()
        }
        Command::Activate {
            name,
            ids,
            approval,
            ..
        } => {
            let mut selected = ids
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>();
            if !(1..=256).contains(&ids.len()) || selected.len() != ids.len() {
                return Code::UNPROCESSABLE_ENTITY.into_response();
            }
            let Some(template) = old.themes.get(&name) else {
                return Code::NOT_FOUND.into_response();
            };
            let mut next = (*old).clone();
            let mut changes = Vec::new();
            for p in &mut next.pages {
                if !selected.remove(&p.id) {
                    continue;
                }
                if !eligible(p) {
                    return Code::UNPROCESSABLE_ENTITY.into_response();
                }
                if p.template != *template {
                    changes.push(json!({"id":p.id,"title":p.title,"from":p.template,"to":template,"published":p.published}));
                    p.template.clone_from(template);
                }
            }
            if !selected.is_empty() || changes.is_empty() {
                return Code::UNPROCESSABLE_ENTITY.into_response();
            }
            if let Err(message) = next.validate() {
                return (Code::UNPROCESSABLE_ENTITY, message).into_response();
            }
            let token = crate::store::digest(
                &serde_json::to_string(&("activate", version, name, ids, &changes)).unwrap(),
            );
            let Some(approval) = approval else {
                return (headers, Json(json!({"changes":changes,"approval":token})))
                    .into_response();
            };
            if approval != token {
                return Code::CONFLICT.into_response();
            }
            crate::commit(&u, &old, next, false).await
        }
        Command::Preview { name, id, .. } => {
            let mut next = (*old).clone();
            let Some(template) = next.themes.get(&name) else {
                return Code::NOT_FOUND.into_response();
            };
            let Some(page) = next.pages.iter_mut().find(|p| p.id == id && eligible(p)) else {
                return Code::UNPROCESSABLE_ENTITY.into_response();
            };
            page.template = template.clone();
            if let Err(message) = next.validate() {
                return (Code::UNPROCESSABLE_ENTITY, message).into_response();
            }
            drop(_guard);
            match next.output(next.by_id(id).unwrap(), true).await {
                Ok(super::Output::Html { body, .. }) => {
                    (headers, Json(json!({"html":body}))).into_response()
                }
                _ => Code::UNPROCESSABLE_ENTITY.into_response(),
            }
        }
        Command::Export { keys, .. } => match Bundle::select(&old, &keys) {
            Some(out) => (headers, Json(out)).into_response(),
            None => Code::UNPROCESSABLE_ENTITY.into_response(),
        },
        Command::Import {
            bundle, approval, ..
        } => {
            if bundle.format != Some(2) || !bundle.valid() {
                return Code::UNPROCESSABLE_ENTITY.into_response();
            }
            let mut next = (*old).clone();
            let conflicts = bundle.stage(&mut next, None);
            let token = crate::store::digest(
                &serde_json::to_string(&("components", version, &bundle)).unwrap(),
            );
            let Some(approval) = approval else {
                return (headers,Json(json!({"items":bundle.inventory(false),"conflicts":conflicts,"approval":token}))).into_response();
            };
            if approval != token || !conflicts.is_empty() {
                return Code::CONFLICT.into_response();
            }
            crate::commit(&u, &old, next, false).await
        }
    }
}
