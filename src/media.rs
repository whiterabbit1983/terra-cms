//! Virtual organization of public images; membership never changes URLs.
use crate::{audit, db, user};
use axum::{
    Json,
    http::StatusCode as Code,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{query, query_scalar};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Folders,
    Create { path: String },
    Remove { path: String },
}
fn valid_path(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').count() <= 8
        && path.split('/').all(|part| {
            !part.is_empty()
                && part.len() <= 80
                && part.trim() == part
                && !matches!(part, "." | "..")
                && !part.contains('\\')
                && !part.chars().any(char::is_control)
        })
}
fn reply(data: Value) -> Response {
    ([("cache-control", "no-store")], Json(data)).into_response()
}

async fn execute(actor: &str, cmd: Command) -> sqlx::Result<Response> {
    let mut tx = db().0.begin().await?;
    let folders = query_scalar::<_, String>("SELECT path FROM media_folders ORDER BY path")
        .fetch_all(&mut *tx)
        .await?;
    let (event, target) = match cmd {
        Command::Folders => return Ok(reply(json!(folders))),
        Command::Create { path } => {
            if !valid_path(&path)
                || folders.len() >= 256
                || path
                    .rsplit_once('/')
                    .is_some_and(|(p, _)| !folders.iter().any(|f| f == p))
            {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            if folders.contains(&path) {
                return Ok(Code::CONFLICT.into_response());
            }
            query("INSERT INTO media_folders(path) VALUES($1)")
                .bind(&path)
                .execute(&mut *tx)
                .await?;
            ("media.folder_create", path)
        }
        Command::Remove { path } => {
            if !folders.contains(&path)
                || folders.iter().any(|f| f.starts_with(&format!("{path}/")))
            {
                return Ok(Code::CONFLICT.into_response());
            }
            query("DELETE FROM media_folders WHERE path=$1")
                .bind(&path)
                .execute(&mut *tx)
                .await?;
            ("media.folder_remove", path)
        }
    };
    audit::record(&mut tx, actor, event, &target, 0).await?;
    tx.commit().await?;
    Ok(reply(json!(true)))
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = crate::SAVE.lock().await;
    let Some(u) = user(&s).await else {
        return Code::UNAUTHORIZED.into_response();
    };
    if !u.admin() && !matches!(cmd, Command::Folders) {
        return Code::FORBIDDEN.into_response();
    }
    execute(&u.name, cmd)
        .await
        .unwrap_or_else(|_| Code::INTERNAL_SERVER_ERROR.into_response())
}
