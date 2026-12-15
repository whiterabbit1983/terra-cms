//! Explicitly enabled deployment writes. Clients name committed elements, never paths.
use super::ROOT;
use crate::{SAVE, audit, site, store::digest, user};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use laravel::prelude::Session;
use serde::Deserialize;
use serde_json::json;
use std::{
    io::{Read, Write},
    path::Path,
};

pub fn enabled() -> bool {
    std::env::var("TERRA_ELEMENT_WRITE").as_deref() == Ok("1")
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Command {
    History {
        reference: String,
        before: Option<i64>,
    },
    Revision {
        reference: String,
        id: i64,
    },
    Read {
        reference: String,
    },
    Write {
        reference: String,
        version: u64,
        hash: String,
        source: String,
    },
}

fn replace(path: &str, hash: &str, source: &str) -> Result<(), StatusCode> {
    let root = ROOT.get().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let path = Path::new(path);
    let mut prefix = std::path::PathBuf::new();
    for component in path.components() {
        prefix.push(component);
        if !root
            .symlink_metadata(&prefix)
            .is_ok_and(|m| !m.is_symlink())
        {
            return Err(StatusCode::CONFLICT);
        }
    }
    let metadata = root.metadata(path).map_err(|_| StatusCode::CONFLICT)?;
    if !metadata.is_file() || metadata.permissions().readonly() {
        return Err(StatusCode::FORBIDDEN);
    }
    let temp = path.with_file_name(format!(".terra-{:032x}", rand::random::<u128>()));
    let mut options = cap_std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let io = |_| StatusCode::SERVICE_UNAVAILABLE;
    let mut output = root.open_with(&temp, &options).map_err(io)?;
    let result = (|| {
        output.write_all(source.as_bytes()).map_err(io)?;
        output.sync_all().map_err(io)?;
        drop(output);
        let mut current = String::new();
        root.open(path)
            .map_err(io)?
            .take(1_000_001)
            .read_to_string(&mut current)
            .map_err(io)?;
        if digest(&current) != hash {
            return Err(StatusCode::CONFLICT);
        }
        root.rename(&temp, root, path).map_err(io)
    })();
    if result.is_err() {
        let _ = root.remove_file(&temp);
    }
    result
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let _guard = SAVE.lock().await;
    let Some(admin) = user(&s).await.filter(|u| u.admin() && enabled()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let current = site();
    let reference = match &cmd {
        Command::History { reference, .. }
        | Command::Revision { reference, .. }
        | Command::Read { reference }
        | Command::Write { reference, .. } => reference.clone(),
    };
    let Some(path) = current.element_files.get(&reference).cloned() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let pool = &crate::db().0;
    let reply = |value| ([("cache-control", "private, no-store")], Json(value)).into_response();
    if let Command::History { before, .. } = cmd {
        return match sqlx::query_as::<_,(i64,String,i64)>("SELECT id,actor,ts FROM file_versions WHERE reference=$1 AND path=$2 AND id<$3 ORDER BY id DESC LIMIT 25").bind(&reference).bind(&path).bind(before.unwrap_or(i64::MAX)).fetch_all(pool).await{
            Ok(rows)=>reply(json!(rows)),
            Err(_)=>StatusCode::SERVICE_UNAVAILABLE.into_response()
        };
    }
    if let Command::Revision { id, .. } = cmd {
        return match sqlx::query_scalar::<_, String>(
            "SELECT source FROM file_versions WHERE reference=$1 AND path=$2 AND id=$3",
        )
        .bind(&reference)
        .bind(&path)
        .bind(id)
        .fetch_optional(pool)
        .await
        {
            Ok(Some(source)) => reply(json!({"source":source})),
            Ok(None) => StatusCode::NOT_FOUND.into_response(),
            Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        };
    }
    let sources = match current.bindings(None).await {
        Ok(data) => data,
        Err(msg) => return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response(),
    };
    let existing = &sources[&reference];
    let Command::Write {
        version,
        hash,
        source,
        ..
    } = cmd
    else {
        return (
            [("cache-control", "private, no-store")],
            Json(json!({"source":existing,"hash":digest(existing),"version":current.version})),
        )
            .into_response();
    };
    let Ok(_backup) = crate::files::backup_guard() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if version != current.version || hash != digest(existing) {
        return (
            StatusCode::CONFLICT,
            "Файл или сайт изменён. Скопируйте правки и перечитайте файл.",
        )
            .into_response();
    }
    let script = path.ends_with(".rhai");
    let total: usize = current
        .element_files
        .iter()
        .map(|(key, file)| {
            if file == &path {
                source.len()
            } else {
                sources[key].len()
            }
        })
        .sum();
    if total > 4_000_000
        || source.len() > if script { 16384 } else { 1_000_000 }
        || script && crate::render::check(&source).is_err()
    {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            "Проверьте размер и синтаксис файла.",
        )
            .into_response();
    }
    let Ok(id) = audit::archive_file(&admin.name, &reference, &path, existing).await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let next = digest(&source);
    let result = tokio::task::spawn_blocking(move || {
        let _guard = _backup;
        replace(&path, &hash, &source)
    })
    .await
    .unwrap_or(Err(StatusCode::SERVICE_UNAVAILABLE));
    if audit::finish_file(id, result.is_ok()).await.is_err() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    match result {
        Ok(()) => Json(json!({"hash":next})).into_response(),
        Err(status) => status.into_response(),
    }
}
