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
    Metadata {
        ids: Vec<i64>,
        caption: Option<String>,
        credit: Option<String>,
        alt: Option<String>,
    },
    Tags {
        ids: Vec<i64>,
        tags: Vec<String>,
    },
    Move {
        ids: Vec<i64>,
        folder: String,
    },
    Create {
        path: String,
    },
    Remove {
        path: String,
    },
}
fn valid_tags(tags: &[String]) -> bool {
    tags.len() <= 16
        && tags.iter().all(|t| {
            !t.is_empty()
                && t.len() <= 80
                && t.trim() == t
                && !t.contains(',')
                && !t.chars().any(char::is_control)
                && t.split(':').all(|s| !s.trim().is_empty())
        })
        && tags
            .iter()
            .map(|t| t.to_lowercase())
            .collect::<std::collections::HashSet<_>>()
            .len()
            == tags.len()
}
fn valid_ids(ids: &[i64]) -> bool {
    (1..=50).contains(&ids.len())
        && ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len()
            == ids.len()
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
        Command::Metadata {
            ids,
            caption,
            credit,
            alt,
        } => {
            if !valid_ids(&ids)
                || (caption.is_none() && credit.is_none() && alt.is_none())
                || caption.as_ref().is_some_and(|s| s.len() > 2048)
                || credit.as_ref().is_some_and(|s| s.len() > 256)
                || alt.as_ref().is_some_and(|s| s.len() > 512)
            {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            for id in &ids {
                if query("INSERT INTO media_meta(id,caption,credit) SELECT id,COALESCE($1,''),COALESCE($2,'') FROM media WHERE id=$3 ON CONFLICT(id) DO UPDATE SET caption=COALESCE($1,media_meta.caption),credit=COALESCE($2,media_meta.credit)").bind(caption.as_deref()).bind(credit.as_deref()).bind(id).execute(&mut *tx).await?.rows_affected()!=1{return Ok(Code::CONFLICT.into_response())}
                if let Some(text) = &alt {
                    query("INSERT INTO media_descriptions(id,alt) VALUES($1,$2) ON CONFLICT(id) DO UPDATE SET alt=excluded.alt").bind(id).bind(text).execute(&mut *tx).await?;
                }
            }
            ("media.metadata", format!("{ids:?}"))
        }
        Command::Tags { ids, tags } => {
            if !valid_ids(&ids) || !valid_tags(&tags) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            let value = serde_json::to_string(&tags).unwrap();
            for id in &ids {
                if query("INSERT INTO media_meta(id,tags) SELECT id,$1 FROM media WHERE id=$2 ON CONFLICT(id) DO UPDATE SET tags=excluded.tags").bind(&value).bind(id).execute(&mut *tx).await?.rows_affected()!=1{return Ok(Code::CONFLICT.into_response())}
            }
            ("media.tags", format!("{ids:?}"))
        }
        Command::Move { ids, folder } => {
            if !valid_ids(&ids) || (!folder.is_empty() && !folders.contains(&folder)) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            let value = folder;
            for id in &ids {
                if query("INSERT INTO media_meta(id,folder) SELECT id,$1 FROM media WHERE id=$2 ON CONFLICT(id) DO UPDATE SET folder=excluded.folder").bind(&value).bind(id).execute(&mut *tx).await?.rows_affected()!=1{return Ok(Code::CONFLICT.into_response())}
            }
            ("media.folder", format!("{ids:?}"))
        }
        Command::Remove { path } => {
            if query_scalar::<_, i64>("SELECT COUNT(*) FROM media_meta WHERE folder=$1")
                .bind(&path)
                .fetch_one(&mut *tx)
                .await?
                > 0
            {
                return Ok(Code::CONFLICT.into_response());
            }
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
