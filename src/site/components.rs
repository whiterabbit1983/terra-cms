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
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = crate::user(&s).await.filter(|u| u.admin()) else {
        return Code::FORBIDDEN.into_response();
    };
    let old = crate::site();
    let version = match &cmd {
        Command::Export { version, .. } | Command::Import { version, .. } => *version,
    };
    if old.version != version {
        return Code::CONFLICT.into_response();
    }
    let headers = [("cache-control", "no-store")];
    match cmd {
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
